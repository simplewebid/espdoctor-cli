use crate::error::{Result, err};
pub const MARK: &str = "SIMULATED SIGNAL — NOT A PHYSICAL MEASUREMENT";
pub const CASES: &str = "pwm irregular-pwm constant uart uart-framing-error i2c i2c-nack spi spi-incomplete voltage-drop";
pub fn generate(s: &str) -> Result<String> {
    let mut rows = vec![];
    match s {
        "pwm" | "irregular-pwm" | "constant" => {
            rows.push("time_us,D0".into());
            for t in 0..=50 {
                let high = if s == "constant" {
                    true
                } else if s == "irregular-pwm" && t >= 20 {
                    (t - 20) % 12 >= 8
                } else {
                    t % 10 >= 7
                };
                rows.push(format!("{t},{}", u8::from(high)));
            }
        }
        "uart" | "uart-framing-error" => {
            rows.push("time_us,TX".into());
            for t in 0..=112 {
                let slot = t / 10;
                let v = match slot {
                    0 => 1,
                    1 => 0,
                    2..=9 => (0x41 >> (slot - 2)) & 1,
                    10 if s == "uart-framing-error" => 0,
                    _ => 1,
                };
                rows.push(format!("{t},{v}"));
            }
        }
        "i2c" | "i2c-nack" => {
            rows.push("time_us,SDA,SCL".into());
            let mut push = |d: u8, c: u8| rows.push(format!("{},{d},{c}", rows.len() - 1));
            push(1, 1);
            push(0, 1);
            let mut prev = 0;
            for bit in (0..8)
                .rev()
                .map(|i| (0x78 >> i) & 1)
                .chain([u8::from(s == "i2c-nack")])
            {
                push(prev, 0);
                push(bit, 0);
                push(bit, 1);
                prev = bit;
            }
            push(prev, 0);
            push(0, 0);
            push(0, 1);
            push(1, 1);
        }
        "spi" | "spi-incomplete" => {
            rows.push("time_us,SCK,MOSI,MISO,CS".into());
            let mut push = |c: u8, o: u8, i: u8, cs: u8| {
                rows.push(format!("{},{c},{o},{i},{cs}", rows.len() - 1))
            };
            push(0, 0, 0, 1);
            push(0, 0, 0, 0);
            for j in (0..8).rev().take(if s == "spi" { 8 } else { 5 }) {
                let (o, i) = ((0xa6 >> j) & 1, (0x59 >> j) & 1);
                push(0, o, i, 0);
                push(1, o, i, 0);
                push(0, o, i, 0);
            }
            push(0, 0, 0, 1);
        }
        "voltage-drop" => rows.extend(
            [
                "time_ms,voltage_v,current_a",
                "0,3.3,0.1",
                "1,3.3,0.1",
                "2,2.7,0.2",
                "3,2.7,0.2",
                "4,3.3,0.1",
            ]
            .map(String::from),
        ),
        _ => return err("Unknown virtual probe scenario"),
    };
    let mut out = String::from("[\"espdoctor.signal.v1\",\"virtual-probe\",\"resolution_ns=1000\"");
    for row in rows {
        out.push_str(&format!(",\n\"{row}\""));
    }
    out.push_str("]\n");
    Ok(out)
}
