pub mod engine;
pub mod models;
mod rules;
use crate::{
    cli::Options,
    device::{Port, esp},
    monitor::{self, Sample},
};
use models::{Finding, Report, State};
#[cfg(unix)]
use nix::unistd::{AccessFlags, access};
fn rx(s: &Sample) -> State {
    if s.bytes > 0 {
        State::Pass
    } else {
        State::Unknown
    }
}
fn host(r: &mut Report, name: &'static str, status: State, e: &str, a: &'static str) {
    let id = match name {
        "Access permissions" => "host.permissions",
        "USB metadata" => "host.usb",
        "MCU identity" => "probe.chip",
        "Transport bytes" | "Serial reception" => "serial.rx",
        "Decoded serial text" => "serial.text",
        "Port opened" => "serial.open",
        "Boot/runtime messages" => "log.coverage",
        "Capture interrupted" => "serial.interrupted",
        _ => "host.port",
    };
    let mut f = Finding::log(
        id,
        "Host",
        status,
        name,
        "No physical cause established.",
        a,
    );
    f.evidence = e.into();
    f.source = if id == "probe.chip" && status == State::Pass {
        "Authorized esptool probe"
    } else {
        "Host diagnostic"
    };
    f.strength = match status {
        State::Unknown | State::NotTested => "Insufficient evidence",
        _ => "Direct observation",
    };
    r.add(f)
}
pub fn run(p: Option<&Port>, count: usize, o: &Options) -> Report {
    use State::*;
    let mut r = Report::new("Host diagnostic");
    let mut finding = |n, s, e: &str, a| host(&mut r, n, s, e, a);
    let Some(p) = p else {
        finding(
            "USB serial availability",
            if count == 0 || o.port.is_some() {
                Fail
            } else {
                Pass
            },
            &format!("{count} endpoints enumerated; none selected or matched"),
            "Run detect; connect your board and select its exact path.",
        );
        for name in [
            "Access permissions",
            "USB metadata",
            "Serial reception",
            "MCU identity",
            "Boot/runtime messages",
        ] {
            finding(
                name,
                NotTested,
                "No selected endpoint",
                "Select your port with --port.",
            )
        }
        return r;
    };
    let present = p.path.exists();
    finding(
        "Serial availability",
        if present { Pass } else { Fail },
        &format!("{}: device node present = {present}", p.path.display()),
        "Re-run detect after any USB reconnect.",
    );

    #[cfg(unix)]
    let modes = if o.probe {
        AccessFlags::R_OK | AccessFlags::W_OK
    } else {
        AccessFlags::R_OK
    };
    #[cfg(unix)]
    let access_result = access(&p.path, modes);
    #[cfg(windows)]
    let access_result: std::io::Result<()> = std::fs::OpenOptions::new()
        .read(true)
        .open(&p.path)
        .map(|_| ());
    #[cfg(unix)]
    let evidence = format!("OS access check allows {modes:?}; port not opened by check");
    #[cfg(windows)]
    let evidence = "COM port metadata is readable; port was not opened by this check".to_string();
    match access_result {
        Ok(()) => finding(
            "Access permissions",
            Pass,
            &evidence,
            "Close competing serial clients before use.",
        ),
        Err(e) => finding(
            "Access permissions",
            Fail,
            &e.to_string(),
            "Inspect the node's ACL and group; avoid running as root.",
        ),
    }
    finding(
        "USB metadata",
        if p.manufacturer.is_some() && p.product.is_some() {
            Pass
        } else {
            Unknown
        },
        &format!(
            "{}:{}; manufacturer: {}; product: {}",
            p.vid,
            p.pid,
            p.manufacturer.as_deref().unwrap_or("Unknown"),
            p.product.as_deref().unwrap_or("Unknown")
        ),
        "Treat descriptors as USB endpoint identity, not board identification.",
    );
    r.port = Some(p.path.display().to_string());
    r.usb = Some(format!(
        "{}:{} {}",
        p.vid,
        p.pid,
        p.product.as_deref().unwrap_or("Unknown")
    ));
    if o.sample || o.action == crate::cli::Action::Live {
        r.source = "Live serial capture";
        r.baud = Some(o.baud);
        match monitor::listen(
            p,
            o.baud,
            if o.action == crate::cli::Action::Live {
                monitor::Mode::Live
            } else if o.wait {
                monitor::Mode::Armed
            } else if o.manual {
                monitor::Mode::Manual
            } else {
                monitor::Mode::Capture
            },
            o.duration,
        ) {
            Ok(mut sample) => {
                let state = rx(&sample);
                r.elapsed_ms = sample.report.elapsed_ms;
                r.bytes = sample.bytes;
                r.quality = sample.report.quality.take();
                r.boot_info = sample.report.boot_info;
                host(
                    &mut r,
                    "Port opened",
                    Pass,
                    "Exclusive read-only TTY configured",
                    "Keep other serial consoles closed.",
                );
                let valid = r.quality.as_ref().unwrap().valid;
                host(
                    &mut r,
                    "Decoded serial text",
                    if valid > 0 { Pass } else { Unknown },
                    &format!("{valid} complete readable lines"),
                    "Binary output can be intentional. Verify firmware format and baud; try a safe manual reset after READY.",
                );
                r.families = sample.report.families;
                r.findings.append(&mut sample.report.findings);
                r.unknown = sample.report.unknown;
                r.omitted = sample.report.omitted;
                r.omitted_findings = sample.report.omitted_findings;
                host(
                    &mut r,
                    "Transport bytes",
                    state,
                    &format!("{} bytes at {} baud", sample.bytes, o.baud),
                    "Match the firmware baud; a quiet device may be healthy.",
                );
                if let Some(e) = sample.error {
                    host(
                        &mut r,
                        "Capture interrupted",
                        Fail,
                        &e,
                        "Check the connection and select the port again.",
                    )
                } else if crate::stopped() {
                    host(
                        &mut r,
                        "Capture interrupted",
                        Warning,
                        "Cancelled by operator; partial sample",
                        "Repeat if a longer sample is needed.",
                    )
                }
                if r.quality.as_ref().is_some_and(|q| q.recognized == 0) {
                    host(
                        &mut r,
                        "Boot/runtime messages",
                        Unknown,
                        "No recognized firmware signatures",
                        "Review unclassified output or observe a longer interval.",
                    )
                }
            }
            Err(e) => {
                host(
                    &mut r,
                    "Serial reception",
                    Fail,
                    &e.to_string(),
                    "Check access, baud and competing clients.",
                );
                host(
                    &mut r,
                    "Boot/runtime messages",
                    NotTested,
                    "Capture unavailable",
                    "Retry once the port is available.",
                )
            }
        }
    } else {
        for name in ["Serial reception", "Boot/runtime messages"] {
            host(
                &mut r,
                name,
                NotTested,
                "No serial sample requested",
                "Use --sample if opening the port is safe.",
            )
        }
    }
    if o.probe && !crate::stopped() {
        match esp::identify(p, o.baud) {
            Ok(chip) => {
                host(
                    &mut r,
                    "MCU identity",
                    Pass,
                    &chip,
                    "Use the verified chip family documentation.",
                );
                r.chip = Some(chip)
            }
            Err(e) => host(
                &mut r,
                "MCU identity",
                Fail,
                &e.to_string(),
                "Check esptool v5, access and bootloader availability.",
            ),
        }
    } else {
        host(
            &mut r,
            "MCU identity",
            NotTested,
            "No completed ROM probe",
            "Use --probe only when a reset is acceptable.",
        )
    }
    r
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn synthetic_silence_is_not_failure() {
        let mut s = Sample::default();
        assert_eq!(rx(&s), State::Unknown);
        s.bytes = 1;
        assert_eq!(rx(&s), State::Pass);
        assert_eq!(State::NotTested.style().0, "NOT TESTED")
    }
}
