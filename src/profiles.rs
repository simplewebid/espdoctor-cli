//! Read-only profile catalog; only profiles with an address allowlist may run.
use crate::{
    error::{Result, err},
    hardware::components,
};
pub struct Profile {
    pub id: &'static str,
    pub addresses: &'static [u8],
    bus: &'static str,
    expected: &'static str,
    reference: &'static str,
}
const PROFILES: &[Profile] = &[
    Profile {
        id: "ssd1306",
        addresses: &[0x3c, 0x3d],
        bus: "I2C",
        expected: "Address ACK only; no identity or panel operation is established.",
        reference: "Solomon Systech SSD1306: https://www.solomon-systech.com/product/ssd1306",
    },
    Profile {
        id: "mpu6050",
        addresses: &[0x68, 0x69],
        bus: "I2C",
        expected: "ACK, then WHO_AM_I (0x75), expected 0x68 regardless of AD0. Not unique and not an accuracy check.",
        reference: "TDK InvenSense RM-MPU-6000A-00 §4.32: https://invensense.tdk.com/wp-content/uploads/2015/02/MPU-6000-Register-Map.pdf",
    },
    Profile {
        id: "bme280",
        addresses: &[],
        bus: "I2C/SPI",
        expected: "Datasheet ID 0xD0: 0x60. Not queried; pressure, humidity and calibration untested.",
        reference: "Bosch BME280 §5.4.1: https://www.bosch-sensortec.com/media/boschsensortec/downloads/datasheets/bst-bme280-ds002.pdf",
    },
    Profile {
        id: "bmp280",
        addresses: &[],
        bus: "I2C/SPI",
        expected: "Datasheet ID 0xD0: 0x58. Not queried; pressure and calibration untested.",
        reference: "Bosch BMP280: https://www.bosch-sensortec.com/media/boschsensortec/downloads/datasheets/bst-bmp280-ds001.pdf",
    },
    Profile {
        id: "ds18b20",
        addresses: &[],
        bus: "1-Wire",
        expected: "ROM family 0x28. No presence, CRC or temperature conversion test implemented.",
        reference: "Analog Devices DS18B20: https://www.analog.com/media/en/technical-documentation/data-sheets/DS18B20.pdf",
    },
    Profile {
        id: "dht11",
        addresses: &[],
        bus: "DHT timed single-wire (not Dallas 1-Wire)",
        expected: "Timed digital frame; no register identity check. Timing and measurement untested.",
        reference: "Aosong DHT11: https://www.aosong.com/en/Products/info.aspx?itemid=2257",
    },
    Profile {
        id: "dht22",
        addresses: &[],
        bus: "DHT timed single-wire (not Dallas 1-Wire)",
        expected: "AM2302 timed digital frame; no register identity check. Timing and measurement untested.",
        reference: "Aosong AM2302: https://www.aosong.com/uploadfiles/2025/04/20250417105409216.pdf",
    },
];
pub fn get(id: &str) -> Result<&'static Profile> {
    PROFILES
        .iter()
        .find(|p| p.id.eq_ignore_ascii_case(id))
        .ok_or("Unknown diagnostic profile".into())
}
pub fn run(args: &[String]) -> Result<()> {
    let selected = match args {
        [] => None,
        [id] => Some(get(id)?.id),
        _ => return err("profiles [component]"),
    };
    for p in PROFILES
        .iter()
        .filter(|p| selected.is_none_or(|id| p.id == id))
    {
        let part = components::get(p.id)?;
        println!(
            "{} | {} | {}",
            p.id,
            p.bus,
            if p.addresses.is_empty() {
                "reference only"
            } else {
                "active sensor-test"
            }
        );
        if selected.is_some() {
            println!(
                "Confirm: supply, ground, {}, interface and module pinout.\nExpected: {}\nPossible symptom: {}\nNext: {}\nReference: {}",
                part.pins, p.expected, part.symptom, part.check, p.reference
            );
        }
    }
    Ok(())
}
/// Context is explicitly supplied and never asserted to describe the flashed program.
pub fn context(
    r: &mut crate::diagnostics::models::Report,
    id: &str,
    family: &str,
    project: Option<&str>,
    log: Option<&str>,
) -> Result<()> {
    use crate::{
        diagnostics::engine,
        hardware::boards,
        project::{self, gpio::Family},
    };
    if r.scenario.is_some() {
        return err("Cannot attach physical context to a simulation");
    }
    let part = components::get(id)?;
    let board = boards::profile(if family == "ESP32-S3" {
        "ESP32-S3-DevKitC-1"
    } else {
        "ESP32 DevKit V1"
    })?;
    r.sections.push((
        "BOARD REFERENCE",
        format!(
            "Family-compatible reference only: {}. {}",
            board.name, board.note
        ),
    ));
    if let Some(dir) = project {
        let a = project::analyze(dir.as_ref(), Some(Family::parse(family)?))?;
        let rows = a
            .rows
            .iter()
            .filter(|s| s.contains("Wire.begin") || s.contains(part.pattern))
            .take(16)
            .cloned()
            .collect::<Vec<_>>();
        r.sections.push((
            "USER-SUPPLIED STATIC CONTEXT",
            format!(
                "{} files; source not verified as installed. Relevant observations: {}",
                a.files,
                if rows.is_empty() {
                    "none".into()
                } else {
                    rows.join("; ")
                }
            ),
        ));
    }
    if let Some(path) = log {
        let observed = engine::file(path.as_ref())?;
        let rows = observed
            .findings
            .iter()
            .filter(|f| f.evidence.to_ascii_lowercase().contains(id))
            .take(8)
            .map(|f| format!("{} (x{})", f.title, f.count))
            .collect::<Vec<_>>();
        r.sections.push((
            "USER-SUPPLIED PASSIVE LOG CONTEXT",
            format!(
                "Not necessarily this board/session. Profile-related messages: {}",
                if rows.is_empty() {
                    "none recognized".into()
                } else {
                    rows.join("; ")
                }
            ),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_is_closed() {
        assert_eq!(PROFILES.len(), 7);
        for p in PROFILES {
            assert!(components::get(p.id).is_ok());
            assert_eq!(
                p.addresses.is_empty(),
                !matches!(p.id, "ssd1306" | "mpu6050")
            );
        }
        assert!(get("relay").is_err());
    }
}
