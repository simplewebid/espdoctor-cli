mod analysis;
mod decode;
mod import;
mod probe;
mod virtual_probe;
use crate::{
    debug,
    diagnostics::models::Report,
    error::{Result, err},
    reports,
};
use import::Rec;
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::{collections::BTreeMap, fs::OpenOptions, io::Write};
pub const SOURCE: &str = "Offline signal analysis";
type Flags<'a> = BTreeMap<&'a str, &'a str>;
fn req<'a>(f: &mut Flags<'a>, k: &str) -> Result<&'a str> {
    f.remove(k).ok_or_else(|| format!("Missing {k}").into())
}
fn export(path: &str, b: &[u8]) -> Result<()> {
    #[cfg(unix)]
    let mut f = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(path)?;
    #[cfg(windows)]
    let mut f = OpenOptions::new().create_new(true).write(true).open(path)?;
    f.write_all(b)?;
    f.sync_all()?;
    Ok(())
}
fn meta(r: &mut Report, d: &Rec, b: &[u8]) -> Result<()> {
    if d.synthetic() {
        r.scenario = Some(d.source.clone());
        r.sections
            .push(("SYNTHETIC RECORDING", virtual_probe::MARK.into()));
    }
    r.sections.push(("RECORDING",format!("Provenance: {} (file declaration, not authenticated); SHA-256 {}\nChannels: {}; input unit {}; timestamps {}; duration {} ns; uniform sample rate {} Hz; declared precision {} ns",d.source,debug::digest(b,false)?,d.names.join(", "),d.unit,d.time.len(),d.time.last().unwrap()-d.time[0],d.rate().map_or("unknown".into(),|x|format!("{x:.3}")),d.resolution.map_or("unknown".into(),|x|x.to_string()))));
    if !d.edges {
        r.sections.push((
            "SAMPLE SPACING",
            format!(
                "Maximum observed gap: {} ns; transitions inside a sample interval are unresolved.",
                d.gap()
                    .map_or_else(|| "unknown".into(), |gap| gap.to_string())
            ),
        ));
    }
    r.sections.push(("LIMITATIONS","Edges between samples can be missed. Instrument accuracy, wiring, time alignment and physical cause are not established.".into()));
    Ok(())
}
fn analyze(op: &str, d: &Rec, f: &mut Flags) -> Result<String> {
    match op {
        "inspect" | "import" => Ok("Recording validated; no physical capture performed.".into()),
        "analyze" => analysis::timing(d, req(f, "--channel")?),
        "waveform" => {
            let n = req(f, "--channel")?;
            let w = f
                .remove("--width")
                .map(str::parse)
                .transpose()?
                .unwrap_or_else(|| {
                    std::env::var("COLUMNS")
                        .ok()
                        .and_then(|s| s.parse::<usize>().ok())
                        .unwrap_or(76)
                        .saturating_sub(10)
                        .clamp(4, 160)
                });
            analysis::wave(d, n, w, f.remove("--ascii").is_some())
        }
        "uart" => {
            for (k, v) in [
                ("--data-bits", "8"),
                ("--parity", "none"),
                ("--stop-bits", "1"),
                ("--idle", "high"),
            ] {
                if f.remove(k).is_some_and(|s| s != v) {
                    return err("Only standard non-inverted 8N1 supported");
                }
            }
            decode::uart(
                d,
                req(f, "--channel")?,
                req(f, "--baud")?.parse()?,
                f.remove("--show-payload").is_some(),
            )
        }
        "i2c" => decode::i2c(
            d,
            req(f, "--sda")?,
            req(f, "--scl")?,
            f.remove("--show-payload").is_some(),
        ),
        "spi" => {
            let ch = [
                req(f, "--sck")?,
                req(f, "--mosi")?,
                req(f, "--miso")?,
                req(f, "--cs")?,
            ];
            let mode = req(f, "--mode")?.parse()?;
            let lsb = match req(f, "--order")? {
                "msb" => false,
                "lsb" => true,
                _ => return err("Choose msb or lsb"),
            };
            decode::spi(d, ch, mode, lsb, f.remove("--show-payload").is_some())
        }
        "power" => analysis::power(
            d,
            f.remove("--below-v").map(str::parse).transpose()?,
            f.remove("--above-v").map(str::parse).transpose()?,
        ),
        _ => err("Unsupported signal operation"),
    }
}
pub fn run(cmd: &str, args: &[String], last: &mut Option<Report>) -> Result<()> {
    let mut f = Flags::new();
    let mut pos = vec![];
    let mut it = args.iter();
    while let Some(k) = it.next() {
        if k.starts_with("--") {
            let v = if matches!(k.as_str(), "--ascii" | "--show-payload" | "--list") {
                ""
            } else {
                it.next()
                    .filter(|v| !v.starts_with("--"))
                    .ok_or("Missing option value")?
            };
            if f.insert(k, v).is_some() {
                return err("Duplicate option");
            }
        } else {
            pos.push(k.as_str())
        }
    }
    let dest = f.remove("--report");
    let mut output = None;
    let mut r = Report::new(SOURCE);
    match (cmd, pos.as_slice()) {
        ("probe", [op]) => {
            r.sections.push((
                "ADAPTER READINESS",
                probe::status(op, f.remove("--adapter"))?,
            ));
        }
        ("virtual", []) if f.remove("--list").is_some() => {
            r.scenario = Some("virtual-probe".into());
            r.sections.push((
                "SIMULATION",
                format!("{}\n{}", virtual_probe::MARK, virtual_probe::CASES),
            ));
        }
        ("virtual", []) => {
            let s = req(&mut f, "--scenario")?;
            let b = virtual_probe::generate(s)?;
            let d = import::parse(b.as_bytes())?;
            meta(&mut r, &d, b.as_bytes())?;
            let mut cfg = Flags::new();
            let op = match s {
                "uart" | "uart-framing-error" => {
                    cfg.extend([("--channel", "TX"), ("--baud", "100000")]);
                    "uart"
                }
                "i2c" | "i2c-nack" => {
                    cfg.extend([("--sda", "SDA"), ("--scl", "SCL")]);
                    "i2c"
                }
                "spi" | "spi-incomplete" => {
                    cfg.extend([
                        ("--sck", "SCK"),
                        ("--mosi", "MOSI"),
                        ("--miso", "MISO"),
                        ("--cs", "CS"),
                        ("--mode", "0"),
                        ("--order", "msb"),
                    ]);
                    "spi"
                }
                "voltage-drop" => "power",
                _ => {
                    cfg.insert("--channel", "D0");
                    "analyze"
                }
            };
            if matches!(op, "uart" | "i2c" | "spi") && f.remove("--show-payload").is_some() {
                cfg.insert("--show-payload", "");
            }
            r.sections
                .push(("VIRTUAL OBSERVATIONS", analyze(op, &d, &mut cfg)?));
            if let Some(p) = f.remove("--export") {
                output = Some((p, b));
            }
        }
        ("signal", [op, p]) if matches!(*op, "inspect" | "import" | "analyze" | "waveform") => {
            let b = debug::read(p.as_ref(), import::LIMIT)?;
            let d = import::parse(&b)?;
            meta(&mut r, &d, &b)?;
            r.sections
                .push(("SIGNAL OBSERVATIONS", analyze(op, &d, &mut f)?));
            if *op == "import"
                && let Some(path) = f.remove("--export")
            {
                let native = if std::str::from_utf8(&b)?.trim_start().starts_with('[') {
                    String::from_utf8(b)?
                } else {
                    let mut rows = Vec::from([
                        "espdoctor.signal.v1",
                        "imported-recording",
                        "resolution_ns=unknown",
                    ]);
                    let csv = std::str::from_utf8(&b)?;
                    rows.extend(csv.trim().lines().map(str::trim));
                    format!(
                        "[{}]\n",
                        rows.iter()
                            .map(|s| format!("\"{s}\""))
                            .collect::<Vec<_>>()
                            .join(",\n")
                    )
                };
                import::parse(native.as_bytes())?;
                output = Some((path, native));
            }
        }
        ("decode", [op, p]) if matches!(*op, "uart" | "i2c" | "spi") => {
            let b = debug::read(p.as_ref(), import::LIMIT)?;
            let d = import::parse(&b)?;
            meta(&mut r, &d, &b)?;
            r.sections
                .push(("DECODED RECORDING", analyze(op, &d, &mut f)?));
        }
        ("power", ["analyze", p]) => {
            let b = debug::read(p.as_ref(), import::LIMIT)?;
            let d = import::parse(&b)?;
            meta(&mut r, &d, &b)?;
            r.sections
                .push(("POWER OBSERVATIONS", analyze("power", &d, &mut f)?));
        }
        ("correlate", []) => {
            let b = debug::read(req(&mut f, "--signal")?.as_ref(), import::LIMIT)?;
            let d = import::parse(&b)?;
            meta(&mut r, &d, &b)?;
            let fam = f
                .remove("--family")
                .map(crate::project::gpio::Family::parse)
                .transpose()?;
            let a = crate::project::analyze(req(&mut f, "--project")?.as_ref(), fam)?;
            let log = crate::diagnostics::engine::file(req(&mut f, "--log")?.as_ref())?;
            let c = f
                .remove("--component")
                .map(crate::hardware::components::get)
                .transpose()?;
            let wiring = f.remove("--wiring");
            if wiring.is_some_and(|v| {
                v.len() > 120 || !v.bytes().all(|b| b.is_ascii_graphic() || b == 32)
            }) {
                return err("Invalid wiring note");
            };
            r.sections.push((
                "USER CONTEXT",
                format!(
                    "Selected {}: {}. Family {:?}; wiring: {}",
                    c.map_or("no component", |p| p.name),
                    c.map_or("no profile selected".into(), |p| format!(
                        "profile addresses {}; {}",
                        p.address, p.check
                    )),
                    fam,
                    wiring.unwrap_or("not provided")
                ),
            ));
            r.sections.push((
                "STATIC PROJECT",
                format!(
                    "{} files; source not verified as installed.\n{}",
                    a.files,
                    a.rows
                        .iter()
                        .filter(|s| s.contains("Wire.begin")
                            || s.contains("I2C address")
                            || s.contains("I2C SDA")
                            || s.contains("I2C SCL"))
                        .take(12)
                        .cloned()
                        .collect::<Vec<_>>()
                        .join("\n")
                ),
            ));
            r.sections.push((
                "FIRMWARE LOG",
                log.findings
                    .iter()
                    .take(12)
                    .map(|v| format!("{} x{}", v.title, v.count))
                    .collect::<Vec<_>>()
                    .join("; "),
            ));
            let protocol = f.remove("--protocol").unwrap_or("i2c");
            if !matches!(protocol, "power" | "i2c" | "uart" | "spi") {
                return err("Unknown correlation protocol");
            };
            let result = analyze(protocol, &d, &mut f)?;
            r.sections.push(("RECORDED OBSERVATIONS", result));
            let context = match protocol {
                "i2c" => {
                    "Compare the recorded address, direction and acknowledgement with the source intent and log. A NACK does not identify a failed part."
                }
                "uart" => {
                    "Compare frame status with the expected baud and format; framing errors do not establish a firmware fault."
                }
                "spi" => "Verify clock mode, bit order and CS mapping before interpreting words.",
                _ => {
                    "Compare voltage excursions with independently timed reset evidence; a threshold crossing alone does not establish a reset."
                }
            };
            r.sections.push(("INTERPRETATION",format!("{context} Recordings and logs are not synchronized or verified to be from the same board; synthetic events provide no physical evidence.")));
        }
        _ => return err("Unsupported measurement command; see docs/signal-analysis.md"),
    };
    if !f.is_empty() {
        return err("Unknown or inapplicable option");
    };
    if let Some((p, b)) = output {
        export(p, b.as_bytes())?;
    }
    if let Some(p) = dest {
        reports::export(&r, p.as_ref())?;
    }
    print!("{}", reports::text::terminal(&r));
    *last = Some(r);
    Ok(())
}

#[cfg(test)]
mod tests;
