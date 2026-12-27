//! Chip-level rules only. See README for the Espressif pin tables used.
use crate::error::Result;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Family {
    Esp32,
    S3,
    S2,
    C3,
    C6,
}
impl Family {
    pub fn parse(s: &str) -> Result<Self> {
        match s.to_ascii_lowercase().as_str() {
            "esp32" => Ok(Self::Esp32),
            "esp32-s3" | "esp32s3" => Ok(Self::S3),
            "esp32-s2" | "esp32s2" => Ok(Self::S2),
            "esp32-c3" | "esp32c3" => Ok(Self::C3),
            "esp32-c6" | "esp32c6" => Ok(Self::C6),
            _ => Err("Choose ESP32, ESP32-S2/S3/C3/C6 (full family name)".into()),
        }
    }
    pub fn check(self, pin: i32, output: bool) -> &'static str {
        let valid = match self {
            Self::Esp32 => matches!(pin,0..=19|21..=23|25..=27|32..=39),
            Self::S2 => matches!(pin,0..=21|26..=46),
            Self::C3 => (0..=21).contains(&pin),
            Self::C6 => (0..=30).contains(&pin),
            Self::S3 => matches!(pin,0..=21|26..=48),
        };
        if !valid {
            return "Invalid GPIO number for selected chip family";
        }
        match (self, pin) {
            (Self::S2, 46) if output => {
                "Configuration error: ESP32-S2 GPIO46 is input-only and a strapping pin"
            }
            (Self::Esp32, 34..=39) if output => {
                "Configuration error: classic ESP32 GPIO34–39 are input-only"
            }
            (Self::Esp32, 34..=39) => "Input only; no internal pulls",
            (Self::Esp32, 0 | 2 | 5 | 12 | 15)
            | (Self::S3, 0 | 3 | 45 | 46)
            | (Self::S2, 0 | 45 | 46)
            | (Self::C3, 2 | 8 | 9)
            | (Self::C6, 4 | 5 | 8 | 9 | 15) => "Strapping pin: verify external levels at reset",
            (Self::Esp32, 6..=11 | 16 | 17)
            | (Self::S3, 26..=37)
            | (Self::S2, 26..=32)
            | (Self::C3, 12..=17)
            | (Self::C6, 24..=30) => {
                "Possible flash/PSRAM reservation: check exact module and memory configuration"
            }
            (Self::S3 | Self::S2, 19 | 20) | (Self::C3, 18 | 19) | (Self::C6, 12 | 13) => {
                "Native USB pins: verify whether USB is in use"
            }
            _ => "Check board routing and header availability",
        }
    }
}
