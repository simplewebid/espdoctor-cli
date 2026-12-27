use crate::error::{Result, err};
use std::collections::BTreeSet;
pub const LIMIT: u64 = 4 << 20;
pub const UNKNOWN: i8 = -1;
#[derive(Default)]
pub struct Rec {
    pub names: Vec<String>,
    pub time: Vec<u64>,
    pub bits: Vec<Vec<i8>>,
    pub analog: Vec<Vec<f64>>,
    pub edges: bool,
    pub source: String,
    pub unit: String,
    pub resolution: Option<u64>,
}
impl Rec {
    pub fn digital(&self, name: &str) -> Result<&[i8]> {
        let i = self
            .names
            .iter()
            .position(|n| n == name)
            .ok_or("Missing mapped channel")?;
        self.bits
            .get(i)
            .map(Vec::as_slice)
            .ok_or("Expected digital channel".into())
    }
    pub fn synthetic(&self) -> bool {
        matches!(self.source.as_str(), "virtual-probe" | "synthetic-fixture")
    }
    pub fn gap(&self) -> Option<u64> {
        self.time.windows(2).map(|w| w[1] - w[0]).max()
    }
    pub fn rate(&self) -> Option<f64> {
        let d = self.gap()?;
        (!self.edges && self.time.windows(2).all(|w| w[1] - w[0] == d)).then(|| 1e9 / d as f64)
    }
}
fn ns(s: &str, places: u32) -> Result<u64> {
    let (a, b) = s.split_once('.').unwrap_or((s, ""));
    if a.is_empty()
        || !a.bytes().chain(b.bytes()).all(|c| c.is_ascii_digit())
        || b.trim_end_matches('0').len() > places as usize
    {
        return err("Invalid timestamp or sub-nanosecond precision");
    };
    let b = b.trim_end_matches('0');
    let fraction = if b.is_empty() {
        0
    } else {
        b.parse::<u64>()? * 10u64.pow(places - b.len() as u32)
    };
    a.parse::<u64>()?
        .checked_mul(10u64.pow(places))
        .and_then(|n| n.checked_add(fraction))
        .ok_or("Timestamp overflow".into())
}
fn number(s: &str) -> Result<f64> {
    let v: f64 = s.parse()?;
    if !v.is_finite() || v.abs() > 1e30 {
        return err("Invalid or out-of-range analog value");
    };
    Ok(v)
}
fn name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 32
        && s.as_bytes()[0].is_ascii_alphabetic()
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
fn bit(s: &str) -> Result<i8> {
    match s {
        "0" => Ok(0),
        "1" => Ok(1),
        "X" => Ok(UNKNOWN),
        _ => err("Expected state 0, 1 or X"),
    }
}
// Native v1: an array of unescaped ASCII row strings. No general JSON tree or recursion.
fn strings(mut s: &str) -> Result<Vec<&str>> {
    s = s.trim().strip_prefix('[').ok_or("Expected JSON array")?;
    let mut out = vec![];
    loop {
        s = s
            .trim_start()
            .strip_prefix('"')
            .ok_or("Expected row string")?;
        let (v, tail) = s.split_once('"').ok_or("Unterminated row")?;
        if v.len() > 2048 || !v.bytes().all(|b| (32..127).contains(&b) && b != b'\\') {
            return err("Invalid v1 row string");
        };
        out.push(v);
        if out.len() > 65540 {
            return err("Row limit");
        };
        s = tail.trim_start();
        if s == "]" {
            break;
        }
        s = s.strip_prefix(',').ok_or("Invalid array delimiter")?;
    }
    Ok(out)
}
pub fn parse(bytes: &[u8]) -> Result<Rec> {
    if bytes.len() as u64 > LIMIT {
        return err("File size limit");
    };
    let text = std::str::from_utf8(bytes)?.trim();
    let mut r = Rec {
        source: "imported-recording".into(),
        ..Rec::default()
    };
    let rows = if text.starts_with('[') {
        let mut v = strings(text)?;
        if v.first() != Some(&"espdoctor.signal.v1") || v.len() < 5 {
            return err("Invalid native header");
        };
        r.source = v[1].into();
        if !matches!(
            v[1],
            "imported-recording"
                | "external-instrument"
                | "user-observation"
                | "synthetic-fixture"
                | "virtual-probe"
        ) {
            return err("Invalid provenance");
        };
        if v[2] != "resolution_ns=unknown" {
            let n = v[2]
                .strip_prefix("resolution_ns=")
                .ok_or("Missing resolution metadata")?
                .parse()?;
            if n == 0 {
                return err("Invalid timestamp resolution");
            };
            r.resolution = Some(n);
        }
        v.drain(..3);
        v
    } else {
        let rows = text.lines().take(65538).collect::<Vec<_>>();
        if rows.len() > 65537 {
            return err("Row limit");
        };
        rows
    };
    let (header, data) = rows.split_first().ok_or("Empty recording")?;
    if header.len() > 1024 {
        return err("Header limit");
    };
    let h: Vec<_> = header.split(',').map(str::trim).collect();
    let places = match h[0] {
        "time_s" => 9,
        "time_ms" => 6,
        "time_us" => 3,
        "time_ns" => 0,
        _ => return err("Unsupported time unit"),
    };
    r.unit = h[0][5..].into();
    r.edges = h[1..] == ["channel", "state"];
    if !r.edges {
        if h.len() < 2 || h.len() > 17 {
            return err("Channel count must be 1..16");
        };
        let analog = h[1..]
            .iter()
            .any(|s| matches!(*s, "voltage_v" | "current_a"));
        let mut unique = BTreeSet::new();
        for &s in &h[1..] {
            if !name(s) || !unique.insert(s) || analog && !matches!(s, "voltage_v" | "current_a") {
                return err("Invalid, duplicate or mixed channel definition");
            };
            r.names.push(s.into());
            if analog {
                r.analog.push(vec![])
            } else {
                r.bits.push(vec![])
            }
        }
    }
    let mut seen = 0u16;
    for (i, row) in data.iter().enumerate() {
        let result = (|| -> Result<()> {
            if row.len() > 2048 {
                return err("Row too long");
            };
            let mut v = [""; 17];
            let mut fields = row.split(',').map(str::trim);
            for slot in &mut v[..h.len()] {
                *slot = fields.next().ok_or("Missing column")?;
            }
            if fields.next().is_some() {
                return err("Missing or extra column");
            };
            let t = ns(v[0], places)?;
            let last = r.time.last().copied();
            if last.is_some_and(|l| t < l || !r.edges && t == l) {
                return err("Unordered or duplicate timestamp");
            };
            if t > 9_000_000_000_000_000 {
                return err("Recording time exceeds exact analysis range");
            };
            if r.edges {
                if !name(v[1]) {
                    return err("Invalid channel");
                };
                let j = if let Some(j) = r.names.iter().position(|s| s == v[1]) {
                    j
                } else {
                    if r.names.len() >= 16 {
                        return err("Channel limit");
                    };
                    r.names.push(v[1].into());
                    r.bits.push(vec![UNKNOWN; r.time.len()]);
                    r.names.len() - 1
                };
                if last != Some(t) {
                    r.time.push(t);
                    for a in &mut r.bits {
                        a.push(*a.last().unwrap_or(&UNKNOWN));
                    }
                    seen = 0;
                }
                if seen & (1 << j) != 0 {
                    return err("Duplicate timestamp on channel");
                };
                seen |= 1 << j;
                *r.bits[j].last_mut().unwrap() = bit(v[2])?;
            } else {
                r.time.push(t);
                for (j, a) in r.bits.iter_mut().enumerate() {
                    a.push(bit(v[j + 1])?)
                }
                for (j, a) in r.analog.iter_mut().enumerate() {
                    a.push(number(v[j + 1])?)
                }
            }
            Ok(())
        })();
        result.map_err(|e| format!("Recording row {}: {e}", i + 2))?;
    }
    if r.time.is_empty() {
        return err("No observations");
    };
    Ok(r)
}
