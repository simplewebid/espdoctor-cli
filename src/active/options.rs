use crate::error::{Result, err};
use std::collections::BTreeMap;
#[derive(Debug)]
pub struct Opt {
    pub op: String,
    pub port: String,
    pub consent: bool,
    pub circuit: bool,
    pub interval: u64,
    pub gpio: Option<(String, u8)>,
    pub project: Option<String>,
    pub log: Option<String>,
    pub repeat: u8,
    pub hz: Option<u32>,
    pub bus: Option<Bus>,
    pub report: Option<String>,
}
#[derive(Debug)]
pub struct Bus {
    pub family: String,
    pub sda: u8,
    pub scl: u8,
    pub sensor: Option<String>,
    pub address: Option<u8>,
}
impl Bus {
    pub fn pin(f: &str, n: u8) -> bool {
        match f {
            "ESP32" => matches!(n, 21 | 22 | 25 | 26 | 27 | 32 | 33),
            "ESP32-S3" => matches!(n, 4..=18),
            _ => false,
        }
    }
    pub fn pins(f: &str, a: u8, b: u8) -> bool {
        a != b && Self::pin(f, a) && Self::pin(f, b)
    }
    pub fn params(&self) -> String {
        let mut s = format!("{{\"sda\":{},\"scl\":{}", self.sda, self.scl);
        if let (Some(sensor), Some(a)) = (&self.sensor, self.address) {
            s.push_str(&format!(",\"sensor\":\"{sensor}\",\"address\":{a}"))
        }
        s.push('}');
        s
    }
}
impl Opt {
    pub fn parse(args: &[String]) -> Result<Self> {
        let mut it = args.iter();
        let op = it.next().ok_or("Expected active subcommand")?.as_str();
        if !matches!(
            op,
            "gpio-input" | "connect" | "info" | "memory" | "monitor" | "i2c-scan" | "sensor-test"
        ) {
            return err("Unknown active subcommand");
        }
        let mut kv = BTreeMap::new();
        while let Some(k) = it.next() {
            let v = if matches!(k.as_str(), "--confirm-agent" | "--confirm-circuit") {
                String::new()
            } else {
                it.next()
                    .filter(|v| !v.starts_with("--"))
                    .ok_or("Missing option value")?
                    .clone()
            };
            if kv.insert(k.as_str(), v).is_some() {
                return err("Duplicate option");
            }
        }
        let port = kv.remove("--port");
        #[cfg(unix)]
        let port = port
            .filter(|v| v.starts_with("/dev/"))
            .ok_or("Select an enumerated --port")?;
        #[cfg(windows)]
        let port = port
            .filter(|p| {
                let upper = p.to_ascii_uppercase();
                upper
                    .strip_prefix("COM")
                    .and_then(|n| n.parse::<u32>().ok())
                    .is_some_and(|n| n >= 1)
            })
            .ok_or("Select an enumerated COM --port")?;
        let consent = kv.remove("--confirm-agent").is_some();
        let report = kv.remove("--report");
        let interval = if op == "monitor" {
            kv.remove("--interval").map_or(Ok(5), |s| s.parse())?
        } else {
            5
        };
        if !(2..=3600).contains(&interval) {
            return err("Interval must be 2–3600 seconds");
        }
        let mut circuit = false;
        let (project, log) = if op == "sensor-test" {
            (kv.remove("--project"), kv.remove("--log"))
        } else {
            (None, None)
        };
        let mut repeat = 1;
        let mut hz = None;
        let gpio = if op == "gpio-input" {
            circuit = kv.remove("--confirm-circuit").is_some();
            let family = kv
                .remove("--family")
                .ok_or("Missing --family")?
                .to_uppercase();
            let pin = kv.remove("--pin").ok_or("Missing --pin")?.parse()?;
            if !Bus::pin(&family, pin) {
                return err("GPIO not allowed for this target");
            }
            Some((family, pin))
        } else {
            None
        };
        let bus = if matches!(op, "i2c-scan" | "sensor-test") {
            circuit = kv.remove("--confirm-circuit").is_some();
            repeat = kv.remove("--repeat").map_or(Ok(1), |s| s.parse())?;
            if !(1..=5).contains(&repeat) {
                return err("Repeat must be 1–5");
            };
            hz = kv.remove("--hz").map(|s| s.parse()).transpose()?;
            if !matches!(hz, None | Some(100000 | 400000)) {
                return err("Allowed clock rates: 100000 or 400000 Hz");
            };
            let f = kv
                .remove("--family")
                .ok_or("Explicit --family esp32 or esp32-s3 required")?
                .to_uppercase();
            let a = kv.remove("--sda").ok_or("Missing --sda")?.parse()?;
            let b = kv.remove("--scl").ok_or("Missing --scl")?.parse()?;
            if !Bus::pins(&f, a, b) {
                return err("GPIO pair outside conservative agent allowlist or conflicting pins");
            }
            let (sensor, address) = if op == "sensor-test" {
                let sensor = kv
                    .remove("--sensor")
                    .ok_or("Missing --sensor")?
                    .to_lowercase();
                let raw = kv.remove("--address").ok_or("Missing --address")?;
                let addr = if let Some(v) = raw.strip_prefix("0x") {
                    u8::from_str_radix(v, 16)?
                } else {
                    raw.parse()?
                };
                if !crate::profiles::get(&sensor)?.addresses.contains(&addr) {
                    return err("Unsupported sensor or address");
                }
                (Some(sensor), Some(addr))
            } else {
                (None, None)
            };
            Some(Bus {
                family: f,
                sda: a,
                scl: b,
                sensor,
                address,
            })
        } else {
            None
        };
        if !kv.is_empty() {
            return err("Option not supported for this operation");
        }
        Ok(Self {
            project,
            log,
            gpio,
            repeat,
            hz,
            op: op.into(),
            port,
            consent,
            circuit,
            interval,
            bus,
            report,
        })
    }
}
