use super::{json::J, options::Bus};
use crate::error::{Result, err};
pub const CAPS: &[&str] = &[
    "system_info",
    "memory_info",
    "i2c_scan",
    "sensor_test",
    "gpio_input",
    "i2c_clock",
    "ping",
    "capabilities",
];
pub struct Agent {
    pub version: String,
    pub family: String,
    pub caps: Vec<String>,
}
impl Agent {
    pub fn hello(j: &J) -> Result<Self> {
        j.keys(&["agent", "firmware_version", "family", "capabilities"])?;
        let version = j.field("firmware_version")?.text()?;
        let family = j.field("family")?.text()?;
        if j.field("agent")?.text()? != "ESPDOCTOR"
            || !matches!(family, "ESP32" | "ESP32-S3")
            || version.split('.').count() != 3
            || !version
                .split('.')
                .all(|v| !v.is_empty() && v.len() <= 4 && v.bytes().all(|b| b.is_ascii_digit()))
        {
            return err("Incompatible identification");
        }
        let caps = Self::capabilities(j)?;
        Ok(Self {
            version: version.into(),
            family: family.into(),
            caps,
        })
    }
    pub fn capabilities(j: &J) -> Result<Vec<String>> {
        let mut caps = vec![];
        for c in j.field("capabilities")?.array()? {
            let c = c.text()?;
            if !CAPS.contains(&c) || caps.iter().any(|v| v == c) {
                return err("Invalid capabilities");
            }
            caps.push(c.to_owned())
        }
        Ok(caps)
    }
    pub fn require(&self, k: &str) -> Result<()> {
        if self.caps.iter().any(|c| c == k) {
            Ok(())
        } else {
            err("Not supported by connected agent")
        }
    }
}
fn number(j: &J, k: &str) -> Result<Option<u64>> {
    match j.field(k)? {
        J::Null => Ok(None),
        v => Ok(Some(v.num()?)),
    }
}
fn numeric(j: &J, fields: &[&str]) -> Result<String> {
    let mut rows = vec![];
    for k in fields {
        rows.push(format!(
            "{k}: {}",
            number(j, k)?.map_or("Unknown".into(), |v| v.to_string())
        ))
    }
    Ok(rows.join("\n"))
}
pub fn system(j: &J, family: &str) -> Result<String> {
    let nums = ["revision", "cores", "cpu_mhz", "uptime_ms", "reset_reason"];
    j.keys(&[
        "family",
        "sdk",
        "revision",
        "cores",
        "cpu_mhz",
        "uptime_ms",
        "reset_reason",
    ])?;
    if j.field("family")?.text()? != family {
        return err("Agent family changed");
    }
    let sdk = j.field("sdk")?.text()?;
    if sdk.len() > 80
        || !sdk
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b))
    {
        return err("Invalid SDK version");
    }
    Ok(format!(
        "family: {family}\nsdk: {sdk}\n{}",
        numeric(j, &nums)?
    ))
}
pub fn memory(j: &J) -> Result<String> {
    let keys = [
        "heap_total",
        "heap_free",
        "heap_min",
        "heap_largest",
        "flash_reported",
        "psram_usable",
        "psram_free",
    ];
    j.keys(&keys)?;
    for (lo, hi) in [
        ("heap_free", "heap_total"),
        ("heap_min", "heap_free"),
        ("heap_largest", "heap_free"),
        ("psram_free", "psram_usable"),
    ] {
        if let (Some(a), Some(b)) = (number(j, lo)?, number(j, hi)?)
            && a > b
        {
            return err("Inconsistent memory counters");
        }
    }
    numeric(j, &keys)
}
pub fn scan(j: &J) -> Result<String> {
    j.keys(&["acks"])?;
    let mut seen = vec![];
    let mut rows = vec!["ADDRESS  RESPONSE  POSSIBLE MATCH".into()];
    for a in j.field("acks")?.array()? {
        let n = a.num()?;
        if seen.contains(&n) {
            return err("Duplicate scan address");
        }
        seen.push(n);
        let hint = match n {
            0x3c | 0x3d => "SSD1306 / other device",
            0x68 | 0x69 => "MPU6050 / other device",
            _ => return err("Address outside scan scope"),
        };
        rows.push(format!("0x{n:02X}     ACK       {hint}"))
    }
    for n in [60, 61, 104, 105] {
        if !seen.contains(&n) {
            rows.push(format!("0x{n:02X}     NACK    no address ACK reported"));
        }
    }
    if seen.is_empty() {
        rows.push("No ACK in four-address scope; inconclusive.".into())
    }
    Ok(rows.join("\n"))
}
pub fn sensor(j: &J, b: &Bus) -> Result<String> {
    j.keys(&["address", "ack", "identity"])?;
    if Some(j.field("address")?.num()?) != b.address.map(u64::from) {
        return err("Wrong sensor address");
    }
    match (b.sensor.as_deref(), j.field("ack")?, j.field("identity")?) {
        (_, J::Bool(false), J::Null) => Ok("NACK: No address response; inconclusive.".into()),
        (Some("ssd1306"), J::Bool(true), J::Null) => {
            Ok("Address ACK only; display identity and functionality not established.".into())
        }
        (Some("mpu6050"), J::Bool(true), J::Num(n)) if *n <= 255 => Ok(format!(
            "WHO_AM_I: 0x{n:02X}; {}",
            if *n == 0x68 {
                "consistent with MPU6050 (not unique identification)"
            } else {
                "unexpected identity byte; verify module"
            }
        )),
        _ => err("Invalid sensor response"),
    }
}
