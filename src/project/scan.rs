use super::{Analysis, Family};
use crate::error::Result;
use std::collections::HashMap;
pub(super) fn ini(a: &mut Analysis, file: &str, text: &str) -> Result<()> {
    let mut section = "global";
    for (i, line) in text.lines().enumerate() {
        if let Some(key) = line
            .trim()
            .strip_prefix('[')
            .and_then(|s| s.strip_suffix(']'))
        {
            section = if key.len() < 65
                && key
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-:.".contains(&b))
            {
                key
            } else {
                "unresolved section"
            };
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let k = k.trim();
        let v = v.split(';').next().unwrap_or("").trim();
        let display = match (k, v) {
            ("monitor_speed", _) => v.parse::<u32>().ok().map(|n| n.to_string()),
            ("board", "esp32dev" | "esp32-s3-devkitc-1" | "esp32-s3-devkitm-1")
            | ("framework", "arduino" | "espidf")
            | ("platform", "espressif32") => Some(v.into()),
            ("board" | "platform" | "framework", _) => None,
            _ => continue,
        };
        a.row(
            file,
            i + 1,
            &format!(
                "PlatformIO [{section}] {k}: {} (selected environment not verified)",
                display.as_deref().unwrap_or("unresolved")
            ),
        )?
    }
    Ok(())
}
// Strip comments and quoted text, retaining line numbers. Fail closed on raw strings/continuations.
fn clean(text: &str) -> String {
    let mut chars = text.chars().peekable();
    let mut out = String::new();
    let mut block = false;
    let mut line = false;
    let mut quote = None;
    while let Some(c) = chars.next() {
        if c == '\n' {
            line = false;
            out.push(c);
            continue;
        }
        if block {
            if c == '*' && chars.next_if_eq(&'/').is_some() {
                block = false
            }
            out.push(' ')
        } else if line {
            continue;
        } else if let Some(q) = quote {
            if c == '\\' {
                chars.next();
            } else if c == q {
                quote = None
            }
            out.push(' ')
        } else if matches!(c, '"' | '\'') {
            quote = Some(c);
            out.push('?')
        } else if c == '/' && chars.next_if_eq(&'*').is_some() {
            block = true;
            out.push(' ')
        } else if c == '/' && chars.next_if_eq(&'/').is_some() {
            line = true
        } else {
            out.push(c)
        }
    }
    out
}
fn literal(v: &str) -> Option<i32> {
    if let Some(x) = v.strip_prefix("0x") {
        i32::from_str_radix(x, 16).ok()
    } else if v.len() > 1 && v.starts_with('0') {
        None
    } else {
        v.parse().ok()
    }
}
fn def(line: &str) -> Option<(&str, &str)> {
    if let Some(x) = line.strip_prefix("#define ") {
        let mut t = x.split_whitespace();
        let (k, v) = (t.next()?, t.next()?);
        return t.next().is_none().then_some((k, v));
    }
    let (lhs, v) = line.strip_suffix(';')?.split_once('=')?;
    let words: Vec<_> = lhs.split_whitespace().collect();
    match words.as_slice() {
        ["const" | "constexpr", "int" | "uint8_t" | "unsigned", k] => Some((k, v.trim())),
        _ => None,
    }
}
fn ident(v: &str) -> bool {
    !v.is_empty() && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
const CALLS: &[(&str, &[&str])] = &[
    ("Wire.begin", &["I2C SDA", "I2C SCL"]),
    ("SPI.begin", &["SPI SCK", "SPI MISO", "SPI MOSI", "SPI SS"]),
    ("Serial.begin", &["baud"]),
    ("Serial1.begin", &["baud", "format", "UART RX", "UART TX"]),
    ("Serial2.begin", &["baud", "format", "UART RX", "UART TX"]),
    ("pinMode", &["GPIO"]),
    ("digitalRead", &["GPIO input"]),
    ("digitalWrite", &["GPIO output"]),
    ("display.begin", &["display init"]),
    ("oled.begin", &["display init"]),
];
pub(super) fn source(
    a: &mut Analysis,
    file: &str,
    text: &str,
    family: Option<Family>,
) -> Result<()> {
    if text.contains("R\"") || text.lines().any(|s| s.trim_end().ends_with('\\')) {
        return a.row(
            file,
            1,
            "Skipped: raw strings or continued lines require a C++ parser",
        );
    }
    let clean = clean(text);
    let mut defs = HashMap::new();
    let mut conditional = 0usize;
    let mut braces = 0usize;
    for (i, line) in clean.lines().enumerate() {
        let line = line.trim();
        let directive = line
            .strip_prefix('#')
            .map(|s| s.split_whitespace().next().unwrap_or(""));
        if matches!(directive, Some("if" | "ifdef" | "ifndef")) {
            conditional += 1;
            continue;
        }
        if directive == Some("endif") {
            conditional = conditional.saturating_sub(1);
            continue;
        }
        if conditional == 0 {
            for part in crate::hardware::components::PARTS {
                if [
                    "Adafruit_SSD1306",
                    "Adafruit_SH1106G",
                    "Adafruit_BME280",
                    "Adafruit_BMP280",
                    "Adafruit_MPU6050",
                    "LiquidCrystal_I2C",
                ]
                .contains(&part.pattern)
                    && line
                        .strip_prefix(part.pattern)
                        .and_then(|rest| rest.strip_prefix(' '))
                        .is_some_and(|v| {
                            v.ends_with(';')
                                && v.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
                        })
                {
                    a.row(
                        file,
                        i + 1,
                        &format!(
                            "Library declaration: {} ({}) — source intent only",
                            part.name, part.pattern
                        ),
                    )?
                }
            }
        }
        if let Some((k, v)) = def(line) {
            let n = if conditional == 0 && braces == 0 && ident(k) {
                literal(v).or_else(|| defs.get(v).copied().flatten())
            } else {
                None
            };
            if defs.insert(k.to_string(), n).is_some() {
                defs.insert(k.to_string(), None);
            }
            if k.contains("PIN") || matches!(k, "SDA" | "SCL") {
                a.row(
                    file,
                    i + 1,
                    &format!(
                        "GPIO constant {k}: {}",
                        n.map_or("unresolved".into(), |v| v.to_string())
                    ),
                )?
            }
            continue;
        }
        // A different declaration/use outside the supported grammar may shadow a constant.
        // Forget it rather than substituting a stale value into later calls.
        let supported_call = line.starts_with("Wire.beginTransmission(")
            || CALLS.iter().any(|(c, _)| {
                line.strip_prefix(c)
                    .is_some_and(|s| s.trim_start().starts_with('('))
            });
        if !supported_call {
            for word in line.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
                defs.remove(word);
            }
        }
        if directive.is_some() {
            if let Some(k) = line.strip_prefix("#undef ") {
                defs.remove(k.trim());
            }
            continue;
        }
        if conditional == 0
            && let Some(arg) = line
                .strip_prefix("Wire.beginTransmission(")
                .and_then(|s| s.strip_suffix(");"))
            && let Some(addr) =
                literal(arg.trim()).or_else(|| defs.get(arg.trim()).copied().flatten())
            && (0..128).contains(&addr)
        {
            a.row(
                file,
                i + 1,
                &format!("I2C address 0x{addr:02X} in Wire.beginTransmission (source intent only)"),
            )?;
        }
        // Only complete, stand-alone one-line statements; no overload inference.
        for (call, roles) in CALLS {
            let Some(args) = line
                .strip_prefix(call)
                .and_then(|s| s.trim_start().strip_prefix('('))
                .and_then(|s| s.strip_suffix(");"))
            else {
                continue;
            };
            let args: Vec<_> = args.split(',').map(str::trim).collect();
            if *call == "Wire.begin" && args.len() != 2 {
                a.row(
                    file,
                    i + 1,
                    "Wire.begin: default or unsupported overload; pins unresolved",
                )?;
                continue;
            }
            if matches!(*call, "display.begin" | "oled.begin") {
                a.row(
                    file,
                    i + 1,
                    "Display initialization call; device type and overload not verified",
                )?;
                continue;
            }
            for (index, &role) in roles.iter().enumerate() {
                if role == "format" {
                    continue;
                }
                if matches!(*call, "Serial1.begin" | "Serial2.begin")
                    && index > 0
                    && (args.len() != 4 || args[1] != "SERIAL_8N1")
                {
                    a.row(
                        file,
                        i + 1,
                        "UART pin assignment unresolved: unsupported overload",
                    )?;
                    continue;
                }
                let v = args.get(index).copied().unwrap_or("");
                let n = if conditional == 0 {
                    literal(v).or_else(|| defs.get(v).copied().flatten())
                } else {
                    None
                };
                let Some(pin) = n else {
                    a.row(
                        file,
                        i + 1,
                        &format!("{call} {role}: unresolved/default; verify active build"),
                    )?;
                    continue;
                };
                if role == "baud" {
                    a.row(file, i + 1, &format!("{call} baud {pin}"))?;
                    continue;
                }
                if pin == -1 && matches!(*call, "SPI.begin" | "Wire.begin") {
                    a.row(
                        file,
                        i + 1,
                        &format!("{call} {role}: -1 sentinel; check overload/default"),
                    )?;
                    continue;
                }
                let role = if *call == "pinMode" {
                    match args.get(1) {
                        Some(&"OUTPUT") => "GPIO output",
                        Some(&"INPUT") => "GPIO input",
                        _ => "GPIO mode unverified",
                    }
                } else {
                    role
                };
                let output = matches!(
                    role,
                    "GPIO output"
                        | "UART TX"
                        | "I2C SDA"
                        | "I2C SCL"
                        | "SPI SCK"
                        | "SPI MOSI"
                        | "SPI SS"
                );
                let check = family.map_or("Family not selected; no capability check", |f| {
                    f.check(pin, output)
                });
                let previous = a.roles.entry(pin).or_default();
                let conflict = !previous.contains(&role)
                    && previous
                        .iter()
                        .any(|old| !old.starts_with("GPIO") || !role.starts_with("GPIO"));
                let note = if conflict {
                    "; potential overlapping assignments; verify timing and active paths"
                } else {
                    ""
                };
                if !previous.contains(&role) {
                    previous.push(role)
                }
                a.row(
                    file,
                    i + 1,
                    &format!("{call} {role} = {pin}; {check}{note}"),
                )?
            }
        }
        for c in line.chars() {
            match c {
                '{' => braces += 1,
                '}' => braces = braces.saturating_sub(1),
                _ => (),
            }
        }
    }
    Ok(())
}
