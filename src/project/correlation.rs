use super::Analysis;
use crate::{
    cli::Options,
    diagnostics::models::{Report, State},
    hardware::{boards, components},
};
pub fn attach(r: &mut Report, a: &Analysis, o: &Options) {
    let group = |key: &str| {
        let rows = a
            .rows
            .iter()
            .filter(|s| s.contains(key))
            .cloned()
            .collect::<Vec<_>>();
        if rows.is_empty() {
            "No supported observation".into()
        } else {
            rows.join("\n")
        }
    };
    r.sections.push((
        "PROJECT CONFIGURATION",
        format!(
            "Static source analysis: {} files. {}",
            a.files,
            group("PlatformIO")
        ),
    ));
    let board = o.board.as_deref().and_then(|s| boards::profile(s).ok());
    r.sections.push((
        "DEVICE",
        format!(
            "User-selected family: {:?}. Board profile: {}. {}",
            o.family,
            board.map_or("Unknown", |b| b.name),
            board.map_or("No independently verified board identity.", |b| b.note)
        ),
    ));
    r.sections
        .push(("COMPONENTS", group("Library declaration")));
    let configs = a
        .rows
        .iter()
        .filter(|s| !s.contains("PlatformIO") && !s.contains("Library declaration"))
        .cloned()
        .collect::<Vec<_>>();
    r.sections.push((
        "SOURCE CONFIGURATION",
        if configs.is_empty() {
            "No supported GPIO assignments".into()
        } else {
            configs.join("\n")
        },
    ));
    r.sections.push((
        "POTENTIAL CONFIGURATION CONFLICTS",
        group("potential overlapping"),
    ));
    let issues = r
        .findings
        .iter()
        .filter(|f| f.source == "Firmware log" && matches!(f.status, State::Warning | State::Fail))
        .map(|f| f.evidence.clone())
        .collect::<Vec<_>>();
    r.sections.push((
        "OBSERVED FIRMWARE ISSUES",
        if issues.is_empty() {
            "No explicit firmware error observed; coverage may be absent".into()
        } else {
            issues.join("\n")
        },
    ));
    r.sections.push((
        "WIRING COMPARISON",
        "No physical connections reported or independently verified.".into(),
    ));
    if r.findings.iter().any(|f| f.id == "peripheral.ssd1306") {
        let part = components::get("SSD1306").expect("bundled SSD1306");
        r.sections.push((
            "RECOMMENDED ACTIONS",
            format!(
                "{} | Component specification: {} | Static I2C evidence: {}",
                part.check,
                part.address,
                group("Wire.begin")
            ),
        ))
    } else {
        r.sections.push(("RECOMMENDED ACTIONS","Compare the selected profile, active build and reported signals with the exact schematic.".into()))
    }
    r.sections.push(("LIMITATIONS","Selected source is not verified as flashed firmware. No wiring, voltage or component health was measured.".into()));
}
