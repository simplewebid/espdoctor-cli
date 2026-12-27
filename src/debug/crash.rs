use super::{Report, Result, clean, err};
pub const MARK: &str = "SIMULATED CRASH LOG — NOT A PHYSICAL HARDWARE MEASUREMENT";
pub fn fixture(s: &str) -> Result<String> {
    let message = match s {
        "null-pointer" => {
            "ESP-ROM:esp32s3\nGuru Meditation Error: Core 0 panic'ed (LoadProhibited).\nPC : 0x42001000 EXCVADDR : 0x00000000\nBacktrace: 0x42001000:0x3fc91000 0x42002100:0x3fc91020"
        }
        "watchdog" => "Task watchdog got triggered.",
        "stack-overflow" => "A stack overflow in task main has been detected.",
        "brownout" => "Brownout detector was triggered",
        _ => return err("Unknown crash fixture"),
    };
    Ok(format!("{MARK}\n{message}"))
}
// Signature, architecture constraint, documented meaning, possible explanation.
const DB: &[(&str, &str, &str, &str)] = &[
    (
        "loadprohibited",
        "Xtensa",
        "Invalid memory load",
        "Invalid or inaccessible pointer",
    ),
    (
        "storeprohibited",
        "Xtensa",
        "Invalid memory store",
        "Invalid or inaccessible pointer",
    ),
    (
        "instrfetchprohibited",
        "Xtensa",
        "Instruction fetch prohibited",
        "Invalid call target",
    ),
    (
        "illegalinstruction",
        "Xtensa",
        "Illegal instruction exception",
        "Invalid control flow or task return",
    ),
    (
        "load access fault",
        "RISC-V",
        "Memory load access fault",
        "Inaccessible address",
    ),
    (
        "store access fault",
        "RISC-V",
        "Memory store access fault",
        "Inaccessible address",
    ),
    (
        "instruction access fault",
        "RISC-V",
        "Instruction access fault",
        "Invalid instruction address",
    ),
    (
        "illegal instruction",
        "RISC-V",
        "Illegal instruction trap",
        "Invalid code or control flow",
    ),
    (
        "stack canary",
        "any",
        "Stack guard reported",
        "Stack overwrite or exhausted stack",
    ),
    (
        "stack smashing",
        "any",
        "Stack protection check failed",
        "Overwrite in or near a stack frame",
    ),
    (
        "stack overflow",
        "any",
        "Stack overflow reported",
        "Task stack may be too small",
    ),
    (
        "task watchdog",
        "any",
        "Task watchdog reported",
        "A monitored task may not have yielded",
    ),
    (
        "interrupt wdt timeout",
        "any",
        "Interrupt watchdog timeout",
        "Interrupt servicing may have been delayed",
    ),
    (
        "interrupt watchdog",
        "any",
        "Interrupt watchdog reported",
        "Long critical section",
    ),
    (
        "corrupt heap",
        "any",
        "Heap integrity check failed",
        "Earlier invalid write or free",
    ),
    (
        "allocation failed",
        "any",
        "Allocation failed",
        "Insufficient available contiguous memory",
    ),
    (
        "assert failed",
        "any",
        "Assertion failed",
        "A program invariant was not met",
    ),
    (
        "assertion failed",
        "any",
        "Assertion failed",
        "A program invariant was not met",
    ),
    (
        "abort()",
        "any",
        "Program requested abort",
        "Explicit abort or failed runtime check",
    ),
    (
        "brownout",
        "any",
        "Brownout reported",
        "Supply disturbance possible, not measured",
    ),
];
pub struct Crash {
    pub frames: Vec<(u32, Option<u32>)>,
    pub arch: &'static str,
    pub synthetic: bool,
}
fn addr(s: &str) -> Option<u32> {
    let t = s.strip_prefix("0x")?;
    if t.is_empty() || t.len() > 8 {
        return None;
    }
    u32::from_str_radix(t, 16).ok()
}
pub fn analyze(b: &[u8], r: &mut Report) -> Result<Crash> {
    let text = std::str::from_utf8(b)?;
    if text.contains('\0') {
        return err("Binary crash log unsupported");
    };
    let lower = text.to_ascii_lowercase();
    let synthetic = text.contains("NOT A PHYSICAL HARDWARE MEASUREMENT");
    if synthetic {
        r.scenario = Some("crash fixture".into());
        r.sections.push(("SYNTHETIC FIXTURE", MARK.into()));
    }
    let tokens = lower.split(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_');
    let mut families = vec![];
    for word in tokens {
        let word = word.strip_prefix("esp-rom:").unwrap_or(word);
        for (prefix, f, a) in [
            ("esp32s3", "ESP32-S3", "Xtensa"),
            ("esp32s2", "ESP32-S2", "Xtensa"),
            ("esp32c3", "ESP32-C3", "RISC-V"),
            ("esp32c6", "ESP32-C6", "RISC-V"),
            ("esp32-s3", "ESP32-S3", "Xtensa"),
            ("esp32-s2", "ESP32-S2", "Xtensa"),
            ("esp32-c3", "ESP32-C3", "RISC-V"),
            ("esp32-c6", "ESP32-C6", "RISC-V"),
            ("esp32", "ESP32", "Xtensa"),
        ] {
            if (word == prefix
                || word.strip_prefix(prefix).is_some_and(|n| {
                    n.starts_with('-') && n[1..].bytes().all(|c| c.is_ascii_digit())
                }))
                && !families.contains(&(f, a))
            {
                families.push((f, a));
            }
        }
    }
    let (family, arch) = match families.as_slice() {
        [x] => *x,
        [] if lower.contains("mepc") => ("Unknown", "RISC-V"),
        _ => ("Unknown", "Unknown"),
    };
    r.sections.push((
        "OBSERVED LOG",
        format!("Family: {family}; architecture: {arch}"),
    ));
    let mut frames = vec![];
    let mut pc = None;
    let (mut panics, mut boots) = (0, 0);
    let mut seen = std::collections::BTreeSet::new();
    for l in text.lines() {
        let lo = l.to_ascii_lowercase();
        let panic = lo.contains("guru meditation");
        if panic && r.sections.len() < 100 {
            let core = lo
                .split_once("core ")
                .and_then(|(_, v)| v.split_whitespace().next()?.parse::<u8>().ok())
                .filter(|n| *n <= 1);
            if let Some(n) = core {
                r.sections
                    .push(("OBSERVED LOG", format!("Panic core: {n}")));
            }
        }
        panics += usize::from(panic);
        boots += usize::from(lo.contains("rst:"));
        let mut interesting =
            panic || lo.contains("rst:") || lo.contains("mcause") || lo.contains("excvaddr");
        for &(sig, a, m, c) in DB {
            if lo.contains(sig) {
                interesting = true;
                if seen.insert(sig) {
                    if a == "any" || arch == a {
                        r.sections.push((
                            "DOCUMENTED SPECIFICATION",
                            format!("{sig} [{a}]: {m}. See ESP-IDF Fatal Errors, {}.", family),
                        ));
                        r.sections.push(("POSSIBLE CAUSE", c.into()));
                    } else {
                        r.sections.push(("UNKNOWN",format!("{sig}: {a} interpretation withheld; architecture not confirmed or inconsistent")));
                    }
                }
            }
        }
        if let Some((_, tail)) = l.split_once("Backtrace:") {
            interesting = true;
            for t in tail.split_whitespace().take(64) {
                if let Some((p, s)) = t.split_once(':')
                    && let (Some(p), Some(s)) = (addr(p), addr(s))
                    && frames.len() < 64
                {
                    frames.push((p, Some(s)));
                }
            }
        }
        let mut fields = l.split([' ', ':', '\t']).filter(|x| !x.is_empty());
        while let Some(k) = fields.next() {
            if matches!(k, "PC" | "MEPC") {
                interesting = true;
                if let Some(v) = fields.next().and_then(addr) {
                    pc = Some(v);
                }
            }
        }
        if interesting && r.sections.len() < 100 {
            let evidence = if [
                "password",
                "token=",
                "secret",
                "credential",
                "authorization:",
            ]
            .iter()
            .any(|word| lo.contains(word))
            {
                "[supporting line withheld: may contain private data]".into()
            } else {
                clean(l.as_bytes(), 240)
                    .split_whitespace()
                    .map(|word| {
                        if word.contains('/') {
                            word.rsplit('/').next().unwrap_or("[path]")
                        } else {
                            word
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            r.sections.push(("OBSERVED LOG", evidence));
        }
    }
    if seen.is_empty() {
        r.sections.push((
            "UNKNOWN",
            "No supported exception signature; retain the original log. No cause inferred.".into(),
        ));
    }
    if frames.is_empty()
        && let Some(p) = pc
    {
        frames.push((p, None));
    }
    r.sections.push(("OBSERVED LOG",format!("Guru panic banners: {panics}; reset banners: {boots}; parsed frames: {}. Repeated banners alone do not prove a boot loop.",frames.len())));
    r.sections.push(("NEXT STEP","Keep the original log. Compare with the exact build ELF, resolve PCs, then inspect the corresponding source. Physical cause not established. Reference: ESP-IDF Programming Guide, Fatal Errors (target-specific).".into()));
    Ok(Crash {
        frames,
        arch,
        synthetic,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn decode(s: &str) -> (Crash, Report) {
        let mut r = Report::new(super::super::SOURCE);
        let c = analyze(s.as_bytes(), &mut r).unwrap();
        (c, r)
    }
    #[test]
    fn ordered_pc_sp() {
        let (c, r) = decode(include_str!("../../tests/fixtures/crashes/xtensa.log"));
        assert_eq!(
            c.frames,
            [
                (0x42001000, Some(0x3fc91000)),
                (0x42002100, Some(0x3fc91020))
            ]
        );
        assert!(c.synthetic);
        assert!(r.sections.iter().any(|(k,s)|*k=="DOCUMENTED SPECIFICATION"&&s.contains("Invalid memory load")));
    }
    #[test]
    fn incompatible_architecture() {
        let (c, r) = decode(
            "ESP-ROM:esp32c3\nGuru Meditation Error: LoadProhibited\nMEPC : 0x42000100 MCAUSE : 0x5",
        );
        assert_eq!(c.arch, "RISC-V");
        assert_eq!(c.frames, [(0x42000100, None)]);
        assert!(!r.sections.iter().any(|(k, _)| *k == "POSSIBLE CAUSE"));
    }
    #[test]
    fn incomplete_frames() {
        let (c, r) = decode(
            "Guru Meditation Error: unknown\nBacktrace: 0xnot:0x11111111\nGuru Meditation Error: incomplete",
        );
        assert!(c.frames.is_empty());
        assert!(r.sections.iter().any(|(_, s)| s.contains("banners: 2")));
    }
    #[test]
    fn other_fixtures() {
        for (s, meaning) in [
            ("brownout", "Brownout"),
            ("watchdog", "watchdog"),
            ("stack-overflow", "overflow"),
        ] {
            let (_, r) = decode(&fixture(s).unwrap());
            assert!(
                r.sections
                    .iter()
                    .any(|(k, v)| *k == "DOCUMENTED SPECIFICATION" && v.contains(meaning))
            );
        }
    }
}
