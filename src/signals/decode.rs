use super::import::Rec;
use crate::error::{Result, err};
fn distinct(c: &[&str]) -> Result<()> {
    if c.iter().enumerate().any(|(i, x)| c[..i].contains(x)) {
        return err("Channel roles must be distinct");
    }
    Ok(())
}
struct Events {
    rows: Vec<String>,
    total: usize,
}
impl Events {
    fn new() -> Self {
        Self {
            rows: vec![],
            total: 0,
        }
    }
    fn add(&mut self, t: u64, v: String) {
        self.total += 1;
        if self.rows.len() < 128 {
            self.rows.push(format!("{t} ns  {v}"));
        }
    }
    fn end(self) -> String {
        format!(
            "{} events (first 128 maximum)\n{}",
            self.total,
            self.rows.join("\n")
        )
    }
}
pub fn uart(r: &Rec, n: &str, baud: u32, show: bool) -> Result<String> {
    let b = r.digital(n)?;
    if !(1..=5_000_000).contains(&baud) {
        return err("Baud outside 1..5000000");
    };
    let bit = 1e9 / baud as f64;
    let resolution = if r.edges {
        r.resolution
    } else {
        r.gap().map(|v| v.max(r.resolution.unwrap_or(0)))
    };
    if resolution.is_none_or(|x| x as f64 > bit / 8.) {
        return err(
            "Insufficient or unknown resolution for UART (8 samples/bit or equivalent timestamp precision required)",
        );
    };
    let mut e = Events::new();
    let mut until = 0.;
    let mut good = 0;
    for i in 1..b.len() {
        let t = r.time[i];
        if b[i - 1] != 1 || b[i] != 0 || (t as f64) < until {
            continue;
        }
        let stop = t as f64 + 9.5 * bit;
        until = t as f64 + 9.75 * bit;
        if stop > *r.time.last().unwrap() as f64 {
            e.add(t, "incomplete frame".into());
            break;
        }
        let sample = |k: f64| {
            let pos = t as f64 + k * bit;
            let j = r.time.partition_point(|&x| x as f64 <= pos);
            b[j - 1]
        };
        let mut val = 0u8;
        let mut unknown = false;
        for j in 0..8 {
            match sample(1.5 + j as f64) {
                0 => (),
                1 => val |= 1 << j,
                _ => unknown = true,
            }
        }
        let end = sample(9.5);
        if sample(0.5) != 0 || end != 1 || unknown {
            e.add(
                t,
                if end == 0 {
                    "framing error"
                } else {
                    "unknown or invalid frame"
                }
                .into(),
            );
        } else {
            good += 1;
            e.add(
                t,
                if show {
                    format!(
                        "byte 0x{val:02X} printable {}",
                        if val.is_ascii_graphic() {
                            val as char
                        } else {
                            '.'
                        }
                    )
                } else {
                    "valid byte (payload withheld)".into()
                },
            );
        }
    }
    Ok(format!(
        "{n}: {baud} baud 8N1 standard idle HIGH; {good} valid bytes. Parity not configured.\n{}",
        e.end()
    ))
}
pub fn i2c(r: &Rec, sda: &str, scl: &str, show: bool) -> Result<String> {
    distinct(&[sda, scl])?;
    let (d, c) = (r.digital(sda)?, r.digital(scl)?);
    let mut e = Events::new();
    let (mut active, mut address, mut bits, mut value) = (false, None, 0, 0u8);
    let mut rw = "";
    for i in 1..d.len() {
        let t = r.time[i];
        if [d[i], c[i], d[i - 1], c[i - 1]].contains(&-1) || (d[i] != d[i - 1] && c[i] != c[i - 1])
        {
            if active {
                e.add(
                    t,
                    "incomplete: unknown state or simultaneous data/clock change".into(),
                );
            }
            active = false;
            continue;
        }
        if c[i] == 1 && c[i - 1] == 1 && d[i] != d[i - 1] {
            if d[i] == 0 {
                if active && (bits > 1 || address.is_none()) {
                    e.add(t, "incomplete byte before repeated START".into());
                }
                e.add(t, if active { "repeated START" } else { "START" }.into());
                active = true;
                bits = 0;
                value = 0;
                address = None;
            } else {
                if active && (bits > 1 || address.is_none()) {
                    e.add(t, "incomplete byte before STOP".into())
                }
                e.add(t, if active { "STOP" } else { "unexpected STOP" }.into());
                active = false;
            }
            continue;
        }
        if active && c[i - 1] == 0 && c[i] == 1 {
            if bits < 8 {
                value = (value << 1) | d[i] as u8;
                bits += 1;
            } else {
                let ack = if d[i] == 0 { "ACK" } else { "NACK" };
                if address.is_none() {
                    if value & 0xf8 == 0xf0 {
                        e.add(t, "unsupported 10-bit address prefix".into());
                        active = false;
                        continue;
                    }
                    address = Some(value >> 1);
                    rw = if value & 1 == 0 { "W" } else { "R" };
                    e.add(t, format!("address 0x{:02X} {rw} {ack}", value >> 1));
                } else {
                    e.add(
                        t,
                        format!(
                            "0x{:02X} {rw} data {} {ack}",
                            address.unwrap_or(0),
                            if show {
                                format!("0x{value:02X}")
                            } else {
                                "withheld".into()
                            }
                        ),
                    );
                }
                value = 0;
                bits = 0;
            }
        }
    }
    if active {
        e.add(
            *r.time.last().unwrap(),
            format!("incomplete transaction; {bits} pending bits"),
        );
    }
    Ok(format!(
        "SDA={sda} SCL={scl}; 7-bit bus evidence only\n{}",
        e.end()
    ))
}
pub fn spi(r: &Rec, ch: [&str; 4], mode: u8, lsb: bool, show: bool) -> Result<String> {
    distinct(&ch)?;
    if mode > 3 {
        return err("SPI mode must be 0..3");
    };
    let (c, o, i, cs) = (
        r.digital(ch[0])?,
        r.digital(ch[1])?,
        r.digital(ch[2])?,
        r.digital(ch[3])?,
    );
    let idle = (mode >> 1) as i8;
    let phase = mode & 1;
    let (mut active, mut bits, mut a, mut b) = (false, 0, 0u8, 0u8);
    let mut e = Events::new();
    if cs[0] == 0 {
        e.add(r.time[0], "incomplete: capture starts selected".into());
    }
    for k in 1..cs.len() {
        let t = r.time[k];
        if cs[k - 1] == 1 && cs[k] == 0 {
            bits = 0;
            a = 0;
            b = 0;
            active = c[k] == idle && c[k - 1] == idle;
            e.add(
                t,
                if active {
                    "CS asserted"
                } else {
                    "unexpected CS/clock at assertion"
                }
                .into(),
            );
            continue;
        }
        if cs[k] == 1 && cs[k - 1] == 0 {
            if bits != 0 {
                e.add(t, format!("incomplete word ({bits} bits)"))
            }
            if c[k] != c[k - 1] {
                e.add(t, "unexpected simultaneous CS and clock change".into())
            }
            e.add(t, "CS released".into());
            active = false;
            continue;
        }
        if !active {
            continue;
        }
        if cs[k] != 0 || c[k] < 0 || c[k - 1] < 0 {
            active = false;
            e.add(t, "incomplete: unknown CS/clock".into());
            continue;
        }
        if c[k] != c[k - 1] && ((c[k] != idle) == (phase == 0)) {
            if [o[k], i[k]].contains(&-1) || o[k] != o[k - 1] || i[k] != i[k - 1] {
                active = false;
                e.add(t, "incomplete: indeterminate sampling edge".into());
                continue;
            }
            let shift = if lsb { bits } else { 7 - bits };
            a |= (o[k] as u8) << shift;
            b |= (i[k] as u8) << shift;
            bits += 1;
            if bits == 8 {
                e.add(
                    t,
                    if show {
                        format!("MOSI 0x{a:02X} MISO 0x{b:02X}")
                    } else {
                        "complete word pair (payload withheld)".into()
                    },
                );
                bits = 0;
                a = 0;
                b = 0;
            }
        }
    }
    if active {
        e.add(
            *r.time.last().unwrap(),
            format!("incomplete transaction ({bits} pending bits)"),
        )
    }
    Ok(format!(
        "SCK/MOSI/MISO/CS={}; mode {mode}, {} first, active-low CS; no peripheral identity inferred\n{}",
        ch.join("/"),
        if lsb { "LSB" } else { "MSB" },
        e.end()
    ))
}
