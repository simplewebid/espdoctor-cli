use crate::diagnostics::models::{Finding, State};
pub fn family(s: &str) -> Option<&'static str> {
    let (tag, date) = s.strip_prefix("ESP-ROM:")?.rsplit_once('-')?;
    if date.len() != 8 || !date.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(match tag {
        "esp32s3" => "ESP32-S3",
        "esp32s2" => "ESP32-S2",
        "esp32c2" => "ESP32-C2",
        "esp32c3" => "ESP32-C3",
        "esp32c5" => "ESP32-C5",
        "esp32c6" => "ESP32-C6",
        "esp32h2" => "ESP32-H2",
        "esp32p4" => "ESP32-P4",
        "esp32" => "ESP32",
        _ => return None,
    })
}
pub fn reset(s: &str) -> Option<Finding> {
    if !s.starts_with("rst:0x") {
        return None;
    }
    let reason = s.split_once('(')?.1.split_once(')')?.0;
    let (id, title) = match reason {
        "POWERON" | "POWERON_RESET" => ("boot.power", "Power-on reset reported"),
        "SW_RESET" | "SW_CPU_RESET" | "RTC_SW_CPU_RST" | "RTC_SW_SYS_RST" | "SW_CPU_RST" => {
            ("boot.software", "Software reset reported")
        }
        reason if reason.contains("WDT") => ("boot.watchdog", "Watchdog reset reported"),
        _ => return None,
    };
    Some(Finding::log(
        id,
        "Boot",
        if id == "boot.watchdog" {
            State::Warning
        } else {
            State::Pass
        },
        title,
        "Reset reason supplied by firmware; trigger not independently measured.",
        "Compare the reset reason with the expected startup sequence.",
    ))
}

pub fn detail(s: &str) -> bool {
    fn hex(v: &str) -> bool {
        v.strip_prefix("0x").is_some_and(|x| {
            !x.is_empty() && x.len() <= 8 && x.bytes().all(|b| b.is_ascii_hexdigit())
        })
    }
    if let Some(v) = s.strip_prefix("Build:") {
        let t: Vec<_> = v.split_whitespace().collect();
        return matches!(t.as_slice(),["Jan"|"Feb"|"Mar"|"Apr"|"May"|"Jun"|"Jul"|"Aug"|"Sep"|"Oct"|"Nov"|"Dec",day,year] if day.parse::<u8>().is_ok_and(|n|(1..=31).contains(&n))&&year.len()==4&&year.parse::<u16>().is_ok());
    }
    if let Some(v) = s.strip_prefix("mode:") {
        return v.split_once(", clock div:").is_some_and(|(m, d)| {
            matches!(m, "DIO" | "DOUT" | "QIO" | "QOUT") && d.parse::<u8>().is_ok()
        });
    }
    if let Some(v) = s.strip_prefix("load:") {
        return v
            .split_once(",len:")
            .is_some_and(|(a, b)| hex(a) && (hex(b) || b.parse::<u32>().is_ok()));
    }
    s.strip_prefix("entry ")
        .or_else(|| s.strip_prefix("SPIWP:"))
        .is_some_and(hex)
}
