use crate::{
    diagnostics::models::Report,
    error::Result,
    hardware::{boards, components},
    menu::input,
    project::gpio::Family,
};
use std::collections::HashMap;
fn number(s: &str) -> Result<Option<i32>> {
    if s.is_empty() {
        Ok(None)
    } else {
        Ok(Some(s.parse()?))
    }
}
fn compare(signal: &str, expected: Option<i32>, actual: Option<i32>, family: Family) -> String {
    let outcome = match (expected, actual) {
        (Some(a), Some(b)) if a != b => {
            "WARNING: reported GPIO differs from expected configuration"
        }
        (Some(_), Some(_)) => "Numbers agree; not physically verified",
        _ => "Unknown: incomplete evidence",
    };
    let cap = actual.map_or("Unknown", |n| {
        family.check(n, !matches!(signal, "ECHO" | "MISO" | "MODULE_TX"))
    });
    let fmt = |v: Option<i32>| v.map_or("Unknown".into(), |p| format!("GPIO {p}"));
    let expected = fmt(expected);
    let actual = fmt(actual);
    format!(
        "{signal}: expected {expected}, user-reported {actual} | {outcome} | chip specification: {cap}"
    )
}
pub fn run() -> Result<Report> {
    if !crate::interactive() {
        return Err("Wiring assistant requires a terminal".into());
    }
    println!(
        "Offline comparison only. Disconnect power before rewiring. Never apply unverified supply or logic levels."
    );
    let target = input("MCU family or exact board profile: ")?;
    let profile = boards::profile(&target).ok();
    let family = match profile {
        Some(p) => p.family,
        None => Family::parse(&target)?,
    };
    let p = components::get(&input("Component name/alias (components lists choices): ")?)?;
    p.show();
    let mut r = Report::new("Wiring worksheet");
    r.sections.push((
        "DEVICE",
        format!("User-selected: {target}; exact module not verified"),
    ));
    r.sections.push((
        "COMPONENTS",
        format!("Selected: {} | reference: {}", p.name, p.reference),
    ));
    if p.protocol.contains("I2C/") {
        println!("Worksheet covers the I2C variant only.")
    }
    let mut assigned = HashMap::new();
    for sig in p.pins.split_whitespace() {
        let exp = number(&input(&format!(
            "{sig} expected GPIO from your source (blank unknown): "
        ))?)?;
        let got = number(&input(&format!(
            "{sig} actual GPIO as reported (blank unknown): "
        ))?)?;
        let mut row = compare(sig, exp, got, family);
        if let Some(n) = got
            && let Some(other) = assigned.insert(n, sig)
            && other != sig
        {
            row.push_str(
                " | WARNING: different signal roles on same reported pin; verify multiplexing",
            )
        }
        r.sections.push(("WIRING COMPARISON", row));
    }
    r.sections.push((
        "RECOMMENDED ACTIONS",
        format!("{} {}", p.electrical, p.check),
    ));
    r.sections.push(("LIMITATIONS","Both columns are user entries, not measurements. Power, logic levels, firmware identity and actual wiring are unverified. No output was activated.".into()));
    Ok(r)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mismatch_is_reported_not_measured() {
        assert!(compare("SCL", Some(9), Some(10), Family::S3).contains("WARNING"));
        assert!(compare("SDA", None, None, Family::S3).contains("Unknown"))
    }
}
