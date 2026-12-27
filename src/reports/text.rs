use crate::diagnostics::models::{Report, State};
use std::fmt::Write;
pub fn render(r: &Report) -> String {
    format_report(r, false)
}
pub fn terminal(r: &Report) -> String {
    use std::io::IsTerminal;
    format_report(r, std::io::stdout().is_terminal())
}
fn format_report(r: &Report, tty: bool) -> String {
    let status = |s: State| {
        let (label, color) = s.style();
        crate::banner::paint(label, color, tty)
    };
    if matches!(r.source, crate::debug::SOURCE | crate::signals::SOURCE) {
        let mut out = format!("ESPDOCTOR | {}\n", r.source);
        for (k, v) in &r.sections {
            writeln!(out, "\n{k}\n{v}").unwrap();
        }
        return out;
    }
    if r.active_version.is_some() {
        let mut text = format!(
            "ESPDOCTOR | Active diagnostic report\nHost received {} bytes at 115200 baud.\n",
            r.bytes
        );
        if let Some(name) = &r.scenario {
            #[cfg(unix)]
            let mark = crate::active::simulator::MARK;
            #[cfg(windows)]
            let mark = "NOT A PHYSICAL MEASUREMENT";
            text.insert_str(0, &format!("{mark} — {name}\n"));
        }
        if let Some(p) = &r.profile {
            writeln!(text, "Selected component: {p}").unwrap();
        }
        for (label, body) in &r.sections {
            writeln!(text, "\n{label}\n{body}").unwrap()
        }
        return text;
    }
    let mut out = format!(
        "ESPDOCTOR | Diagnostic report · schema 1\nDEVICE\nSource: {}\nUSB endpoint: {} | Port: {}\nMCU family (observed ROM boot log): {}\nAuthorized probe: {} | Board model: Unknown\nCapture duration: {} | Bytes: {}\n",
        r.source,
        r.usb.as_deref().unwrap_or("Unknown"),
        r.port.as_deref().unwrap_or("Not selected"),
        if r.families.is_empty() {
            "Unknown".into()
        } else {
            r.families.join(", ")
        },
        r.chip.as_deref().unwrap_or("Unknown"),
        r.elapsed_ms
            .map_or("Not measured".into(), |v| format!("{v} ms")),
        r.bytes
    );
    out.push_str("OBSERVED ISSUES\n");
    for s in [
        State::Pass,
        State::Warning,
        State::Fail,
        State::Unknown,
        State::NotTested,
    ] {
        write!(out, "{} {}  ", status(s), r.count(s)).unwrap()
    }
    out.push('\n');
    if let Some(f) = r.main_issue() {
        writeln!(
            out,
            "Main observed issue: {} (x{})\nEvidence: {}\nSource: {}\nNext: {}",
            f.title, f.count, f.evidence, f.source, f.actions
        )
        .unwrap()
    } else {
        out.push_str("Main observed issue: none identified (not a health assessment).\n")
    }
    if let Some(q) = &r.quality {
        writeln!(
            out,
            "Port opened | {} baud | {} valid lines | {} recognized messages",
            r.baud.unwrap_or_default(),
            q.valid,
            q.recognized
        )
        .unwrap();
        writeln!(
            out,
            "Collection phases: {} pre-countdown bytes; {} active-session bytes",
            q.pre_bytes,
            r.bytes.saturating_sub(q.pre_bytes)
        )
        .unwrap();
        if q.recognized == 0 {
            out.push_str("Evidence inconclusive: no known firmware messages. Verify output format and baud; if safe, press EN/RST after READY. Binary output may be intentional.\n")
        }
        if r.verbose {
            writeln!(
                out,
                "UTF-8 errors: {} | control bytes: {} | partial fragments: {} | unclassified: {}",
                q.invalid, q.controls, q.partial, q.unclassified
            )
            .unwrap();
            if !q.preview.is_empty() {
                writeln!(out, "Unreadable sample (hex): {:02x?}", q.preview).unwrap();
            }
        }
    }
    if r.sections.is_empty() {
        let components: Vec<_> = r
            .findings
            .iter()
            .filter(|f| f.category == "Peripheral")
            .map(|f| f.title)
            .collect();
        writeln!(
            out,
            "COMPONENTS: {}",
            if components.is_empty() {
                "No explicit component observation".into()
            } else {
                components.join("; ")
            }
        )
        .unwrap();
        out.push_str("WIRING COMPARISON: no user-reported wiring.\n");
        if r.notes.is_empty() {
            out.push_str("SOURCE CONFIGURATION: not supplied.\n")
        }
        out.push_str("RECOMMENDED ACTIONS: review the cited evidence before changing hardware.\n");
    }
    for (section, body) in &r.sections {
        writeln!(out, "\n{section}\n{body}").unwrap()
    }
    for note in &r.notes {
        writeln!(out, "Source comparison: {note}").unwrap();
    }
    if !r.verbose {
        for f in &r.findings {
            if matches!(f.status, State::Fail | State::Warning)
                && r.main_issue().is_none_or(|main| !std::ptr::eq(main, f))
            {
                writeln!(
                    out,
                    "[{}] {} (x{}): {}\nNext: {}",
                    status(f.status),
                    f.title,
                    f.count,
                    f.evidence,
                    f.actions
                )
                .unwrap()
            }
        }
        out.push_str("LIMITATIONS: logs and host checks do not establish physical condition. Use --verbose for individual observations.\n");
        return out;
    }
    for (v, n) in &r.boot_info {
        writeln!(out, "Boot information x{n}: {v}").unwrap();
    }
    for f in &r.findings {
        writeln!(out,"\n[{}] {} (x{}) | {}\n  {} / {} / {}\n  Evidence: {}\n  Possible causes: {}\n  Next: {}\n  Source: {} | Strength: {}",status(f.status),f.title,f.count,f.id,f.category,f.status.severity(),f.id,f.evidence,f.causes,f.actions,f.source,f.strength).unwrap();
        if f.id == "peripheral.ssd1306" {
            writeln!(
                out,
                "  Expected address: {} | Physical cause: Not confirmed",
                f.evidence.split_whitespace().last().unwrap_or("Unknown")
            )
            .unwrap()
        }
    }
    if !r.unknown.is_empty() {
        out.push_str("\nUnclassified log lines:\n");
        for (s, n) in &r.unknown {
            writeln!(out, "  x{n} {s}").unwrap()
        }
    }
    if r.omitted + r.omitted_findings > 0 {
        writeln!(
            out,
            "Bounds reached: {} unclassified and {} finding occurrences omitted.",
            r.omitted, r.omitted_findings
        )
        .unwrap()
    }
    out
}
