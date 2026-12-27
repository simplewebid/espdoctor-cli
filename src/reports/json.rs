use crate::diagnostics::models::{Report, State};
use std::fmt::Write;
pub(crate) fn q(s: &str) -> String {
    let mut v = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => v.push_str("\\\""),
            '\\' => v.push_str("\\\\"),
            c if c.is_control() => write!(v, "\\u{:04x}", u32::from(c)).unwrap(),
            c => v.push(c),
        }
    }
    v.push('"');
    v
}
fn opt(s: Option<&str>) -> String {
    s.map(q).unwrap_or("null".into())
}
pub fn render(r: &Report) -> String {
    if r.source == crate::signals::SOURCE {
        let rows = r
            .sections
            .iter()
            .map(|(k, v)| format!("{{\"source\":{},\"observation\":{}}}", q(k), q(v)))
            .collect::<Vec<_>>()
            .join(",");
        return format!(
            "{{\"schema_version\":1,\"mode\":\"offline-signal\",\"synthetic_recording\":{},\"evidence\":[{}]}}\n",
            r.scenario.is_some(),
            rows
        );
    }
    if r.source == crate::debug::SOURCE {
        let rows = r
            .sections
            .iter()
            .map(|(k, v)| format!("{{\"source\":{},\"observation\":{}}}", q(k), q(v)))
            .collect::<Vec<_>>()
            .join(",");
        return format!(
            "{{\"schema_version\":1,\"mode\":\"offline-debug\",\"synthetic_log\":{},\"evidence\":[{}]}}\n",
            r.scenario.is_some(),
            rows
        );
    }
    if let Some(version) = &r.active_version {
        let evidence = r
            .sections
            .iter()
            .map(|(source, body)| {
                format!("{{\"source\":{},\"observation\":{}}}", q(source), q(body))
            })
            .collect::<Vec<_>>()
            .join(",");
        return format!(
            "{{\"schema_version\":1,\"mode\":{},\"synthetic\":{},\"scenario\":{},\"component_profile\":{},\"protocol\":1,\"firmware_version\":{},\"created_unix_ms\":{},\"host_received_bytes\":{},\"baud\":115200,\"evidence\":[{}]}}\n",
            q(if r.scenario.is_some() {
                "simulation"
            } else {
                "active"
            }),
            r.scenario.is_some(),
            opt(r.scenario.as_deref()),
            opt(r.profile.as_deref()),
            q(version),
            r.created_ms,
            r.bytes,
            evidence
        );
    }
    let findings=r.findings.iter().map(|f|format!("{{\"id\":{},\"category\":{},\"severity\":{},\"status\":{},\"title\":{},\"evidence\":{},\"possible_causes\":{},\"recommended_actions\":{},\"strength\":{},\"source\":{},\"occurrence_count\":{}}}",q(f.id),q(f.category),q(f.status.severity()),q(f.status.style().0),q(f.title),q(&f.evidence),q(f.causes),q(f.actions),q(f.strength),q(f.source),f.count)).collect::<Vec<_>>().join(",");
    let unknown = r
        .unknown
        .iter()
        .map(|(s, n)| format!("{{\"line\":{},\"count\":{n}}}", q(s)))
        .collect::<Vec<_>>()
        .join(",");
    let counts = [
        State::Pass,
        State::Warning,
        State::Fail,
        State::Unknown,
        State::NotTested,
    ]
    .iter()
    .map(|s| format!("{}:{}", q(s.style().0), r.count(*s)))
    .collect::<Vec<_>>()
    .join(",");
    let quality=r.quality.as_ref().map_or("null".into(),|v|format!("{{\"pre_countdown_bytes\":{},\"valid_lines\":{},\"invalid_utf8_sequences\":{},\"partial_fragments\":{},\"non_printable_bytes\":{},\"recognized_messages\":{},\"unclassified_messages\":{},\"unreadable_hex\":{}}}",v.pre_bytes,v.valid,v.invalid,v.partial,v.controls,v.recognized,v.unclassified,if r.verbose{q(&v.preview.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(" "))}else{"null".into()}));
    let boot = r
        .boot_info
        .iter()
        .map(|(s, n)| format!("{{\"line\":{},\"count\":{n}}}", q(s)))
        .collect::<Vec<_>>()
        .join(",");
    let sections = r
        .sections
        .iter()
        .map(|(k, v)| format!("{{\"section\":{},\"evidence\":{}}}", q(k), q(v)))
        .collect::<Vec<_>>()
        .join(",");
    let notes = r.notes.iter().map(|s| q(s)).collect::<Vec<_>>().join(",");
    format!(
        "{{\"schema_version\":1,\"hardware_db_revision\":\"0.4.0-1\",\"hardware_sections\":[{sections}],\"quality\":{quality},\"boot_information\":[{boot}],\"source_comparison\":[{notes}],\"created_unix_ms\":{},\"source\":{},\"port\":{},\"usb_endpoint\":{},\"rom_families\":[{}],\"probe_chip\":{},\"board_model\":null,\"capture_ms\":{},\"baud\":{},\"bytes\":{},\"counts\":{{{counts}}},\"main_issue_id\":{},\"findings\":[{findings}],\"unclassified\":[{unknown}],\"omitted_lines\":{},\"omitted_findings\":{}}}\n",
        r.created_ms,
        q(r.source),
        opt(r.port.as_deref()),
        opt(r.usb.as_deref()),
        r.families
            .iter()
            .map(|s| q(s))
            .collect::<Vec<_>>()
            .join(","),
        opt(r.chip.as_deref()),
        r.elapsed_ms.map_or("null".into(), |n| n.to_string()),
        r.baud.map_or("null".into(), |n| n.to_string()),
        r.bytes,
        opt(r.main_issue().map(|f| f.id)),
        r.omitted,
        r.omitted_findings
    )
}
