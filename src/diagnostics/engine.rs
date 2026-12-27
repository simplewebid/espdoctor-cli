use super::{
    models::{Finding, Report, State},
    rules::{boot, peripherals, runtime},
};
use crate::{
    banner::safe,
    error::{Result, err},
};
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::{fs::OpenOptions, io::Read, path::Path};
fn payload(s: &str) -> &str {
    if let Some((stamp, rest)) = s.strip_prefix('[').and_then(|s| s.split_once("] "))
        && stamp
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b':' | b'.'))
    {
        rest
    } else {
        s
    }
}
pub fn observe(r: &mut Report, line: &str) {
    classify(r, line);
}
pub fn classify(r: &mut Report, line: &str) -> bool {
    let s = payload(line).trim();
    if s.is_empty() {
        return false;
    }
    if boot::detail(s) {
        if let Some((_, n)) = r.boot_info.iter_mut().find(|(v, _)| v == s) {
            *n += 1
        } else if r.boot_info.len() < 64 {
            r.boot_info.push((s.into(), 1))
        } else {
            r.omitted += 1
        }
        return true;
    }
    let lower = s.to_ascii_lowercase();
    let f = if let Some(family) = boot::family(s) {
        if !r.families.contains(&family) {
            r.families.push(family)
        }
        let repeated = r
            .findings
            .iter()
            .any(|f| f.id == "boot.rom" && payload(&f.evidence).trim() == s);
        if repeated {
            let mut f = Finding::log(
                "boot.repeat",
                "Boot",
                State::Warning,
                "Repeated ROM boot banner",
                "A restart or replayed log; an unintended boot loop is not established.",
                "Compare timestamps and reset reasons with expected resets.",
            );
            f.evidence = s.into();
            r.add(f)
        }
        let mut f = Finding::log(
            "boot.rom",
            "Boot",
            State::Pass,
            "MCU family reported by ROM log",
            "Explicit ROM family identifier.",
            "Use the family documentation; this is not a board model or probe result.",
        );
        f.source = "Observed ROM boot log";
        Some(f)
    } else {
        boot::reset(s)
            .or_else(|| peripherals::match_line(&lower))
            .or_else(|| runtime::match_line(&lower))
            .or_else(|| {
                lower.starts_with("error:").then(|| {
                    Finding::log(
                        "app.error",
                        "Application",
                        State::Warning,
                        "Application reported an error",
                        "Application-specific condition; physical cause unknown.",
                        "Consult the firmware documentation and surrounding logs.",
                    )
                })
            })
    };
    if let Some(mut f) = f {
        f.evidence = s.into();
        r.add(f);
        true
    } else {
        r.unclassified(line);
        false
    }
}
pub const LIMIT: usize = 1024;
pub fn feed(buf: &mut Vec<u8>, data: &[u8], mut line: impl FnMut(&str)) {
    for &b in data {
        if b == b'\n' {
            flush(buf, &mut line)
        } else {
            buf.push(b);
            if buf.len() == LIMIT {
                flush(buf, &mut line)
            }
        }
    }
}
pub fn flush(buf: &mut Vec<u8>, mut line: impl FnMut(&str)) {
    if !buf.is_empty() {
        line(&safe(String::from_utf8_lossy(buf).trim_end_matches('\r')));
        buf.clear()
    }
}
pub fn file(path: &Path) -> Result<Report> {
    const MAX: u64 = 4 * 1024 * 1024;
    if !path.metadata()?.is_file() {
        return err("Expected a regular text file");
    }
    #[cfg(unix)]
    let f = OpenOptions::new()
        .read(true)
        .custom_flags(nix::libc::O_NONBLOCK | nix::libc::O_NOCTTY | nix::libc::O_NOFOLLOW)
        .open(path)?;
    #[cfg(windows)]
    let f = OpenOptions::new().read(true).open(path)?;
    if !f.metadata()?.is_file() || f.metadata()?.len() > MAX {
        return err("Expected a regular text file no larger than 4 MiB");
    }
    let mut bytes = Vec::with_capacity(f.metadata()?.len().min(MAX) as usize);
    f.take(MAX + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX || bytes.contains(&0) {
        return err("Unsupported binary or oversized log (4 MiB maximum)");
    }
    if [
        b"NOT A PHYSICAL HARDWARE MEASUREMENT".as_slice(),
        b"NOT A PHYSICAL MEASUREMENT",
    ]
    .iter()
    .any(|mark| bytes.windows(mark.len()).any(|s| s == *mark))
    {
        return err("Synthetic report is not a passive firmware log");
    }
    let mut r = Report::new("Saved text log");
    r.bytes = bytes.len() as u64;
    let mut buf = Vec::new();
    feed(&mut buf, &bytes, |s| observe(&mut r, s));
    flush(&mut buf, |s| observe(&mut r, s));
    if r.findings.is_empty() {
        let mut f = Finding::log(
            "log.unknown",
            "Log",
            State::Unknown,
            "No recognized diagnostic messages",
            "Empty log or unrecognized firmware output.",
            "Review unclassified text or collect a longer sample.",
        );
        f.evidence = format!("{} input bytes", r.bytes);
        r.add(f)
    }
    Ok(r)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn supplied_s3_log_without_external_hardware() {
        let r = file(Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/esp32s3-no-oled.log"
        )))
        .unwrap();
        assert_eq!(r.families, ["ESP32-S3"]);
        assert!(r.port.is_none() && r.chip.is_none() && r.elapsed_ms.is_none());
        assert_eq!(r.count(State::Pass), 2);
        assert_eq!(r.count(State::Fail), 0);
        let issue = r.main_issue().unwrap();
        assert_eq!(issue.id, "peripheral.ssd1306");
        assert_eq!(issue.evidence, "ERROR: SSD1306 not detected at 0x3C");
        assert!(issue.actions.contains("no repair"));
        assert!(r.boot_info.iter().any(|(s, _)| s.starts_with("load:")))
    }
    #[test]
    fn repeated_observations_group_without_diagnosing_boot_loop() {
        let mut r = Report::new("Synthetic");
        for _ in 0..3 {
            observe(&mut r, "[23:45:00.012] ESP-ROM:esp32s3-20210327");
            observe(&mut r, "ERROR: SSD1306 not detected at 0x3C")
        }
        for (id, n) in [
            ("boot.rom", 3),
            ("boot.repeat", 2),
            ("peripheral.ssd1306", 3),
        ] {
            assert_eq!(r.findings.iter().find(|f| f.id == id).unwrap().count, n)
        }
    }
    #[test]
    fn synthetic_rule_matrix() {
        for (s, id) in [
            ("Brownout detector was triggered", "runtime.brownout"),
            ("Task watchdog got triggered", "runtime.watchdog"),
            ("Guru Meditation Error", "runtime.panic"),
            ("heap allocation failed", "runtime.heap"),
            ("flash init failed", "boot.flash"),
            ("rst:0xc (SW_CPU_RESET),boot:0x8", "boot.software"),
            ("ERROR: I2C transaction failed", "bus.i2c"),
            ("SPI communication error", "bus.spi"),
            ("sensor initialization failed", "peripheral.sensor"),
            ("UART timeout", "bus.serial"),
            ("ERROR: requested mode unavailable", "app.error"),
        ] {
            let mut r = Report::new("Synthetic");
            observe(&mut r, s);
            assert_eq!(r.findings[0].id, id, "{s}")
        }
    }
    #[test]
    fn malformed_partial_and_unknown_are_visible() {
        let mut r = Report::new("Synthetic");
        let mut b = Vec::new();
        for chunk in [b"I2C".as_slice(), b" timeout\r\ncustom\xff\x1b"] {
            feed(&mut b, chunk, |s| observe(&mut r, s))
        }
        flush(&mut b, |s| observe(&mut r, s));
        assert_eq!(r.findings[0].id, "bus.i2c");
        assert_eq!(r.unknown[0].0, "custom��");
        observe(&mut r, "SPI test passed");
        assert_eq!(r.findings.len(), 1)
    }
    #[test]
    fn bounded_unknowns() {
        let mut r = Report::new("Synthetic");
        for n in 0..80 {
            observe(&mut r, &format!("custom {n}"))
        }
        assert_eq!(r.unknown.len(), 64);
        assert_eq!(r.omitted, 16)
    }
}
