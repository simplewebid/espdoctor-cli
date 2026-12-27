use crate::{error::Result, project::gpio::Family};
pub struct Profile {
    pub name: &'static str,
    pub family: Family,
    pub note: &'static str,
    pub reference: &'static str,
}
pub const PROFILES: &[Profile] = &[
    Profile {
        name: "ESP32 DevKit V1",
        family: Family::Esp32,
        note: "Third-party board label; header layout, fitted module and regulator unknown. Do not substitute the Espressif DevKitC schematic.",
        reference: "ESP32 Series Datasheet (chip only); obtain exact vendor schematic",
    },
    Profile {
        name: "ESP32-S3-DevKitC-1",
        family: Family::S3,
        note: "Check board revision and module order code. On octal-memory variants GPIO35–37 can be unavailable. N16R8 identifies a memory configuration, not a PCB.",
        reference: "Espressif ESP32-S3-DevKitC-1 User Guide, Hardware Reference",
    },
];
pub fn profile(s: &str) -> Result<&'static Profile> {
    PROFILES
        .iter()
        .find(|p| p.name.eq_ignore_ascii_case(s))
        .ok_or("Unknown development board profile".into())
}
pub struct Chip {
    pub family: Family,
    pub slug: &'static str,
    pub pins: &'static str,
    pub input: &'static str,
    pub straps: &'static str,
    pub usb: &'static str,
    pub memory: &'static str,
    pub adc: &'static str,
}
pub const CHIPS: &[Chip] = &[
    Chip {
        family: Family::Esp32,
        slug: "esp32",
        pins: "0–19,21–23,25–27,32–39",
        input: "34–39",
        straps: "0,2,5,12,15",
        usb: "No native USB peripheral",
        memory: "6–11; 16/17 depend on module",
        adc: "ADC1:32–39; ADC2:0,2,4,12–15,25–27",
    },
    Chip {
        family: Family::S2,
        slug: "esp32s2",
        pins: "0–21,26–46",
        input: "46",
        straps: "0,45,46",
        usb: "19/20 OTG",
        memory: "26–32; confirm fitted memory",
        adc: "ADC1:1–10; ADC2:11–20",
    },
    Chip {
        family: Family::S3,
        slug: "esp32s3",
        pins: "0–21,26–48",
        input: "None listed at chip level",
        straps: "0,3,45,46",
        usb: "19/20 native USB",
        memory: "26–32 and potentially 33–37 for octal memory",
        adc: "ADC1:1–10; ADC2:11–20",
    },
    Chip {
        family: Family::C3,
        slug: "esp32c3",
        pins: "0–21",
        input: "None listed at chip level",
        straps: "2,8,9",
        usb: "18/19 USB Serial/JTAG",
        memory: "12–17 usually flash",
        adc: "ADC1:0–4; ADC2:5 (consult silicon errata)",
    },
    Chip {
        family: Family::C6,
        slug: "esp32c6",
        pins: "0–30 (package dependent)",
        input: "None listed at chip level",
        straps: "4,5,8,9,15",
        usb: "12/13 USB Serial/JTAG",
        memory: "24–30 usually flash",
        adc: "ADC1:0–6",
    },
];
pub fn show() {
    println!(
        "MCU database {} | chip-level, not header numbering",
        super::REV
    );
    for c in CHIPS {
        println!(
            "{} ({:?}) | GPIO {} | input only: {}\n  Straps: {}; USB: {}; memory: {}; {}\n  Interfaces: I2C, SPI, UART. Reference: https://docs.espressif.com/projects/esp-idf/en/stable/{}/api-reference/peripherals/gpio.html",
            c.slug, c.family, c.pins, c.input, c.straps, c.usb, c.memory, c.adc, c.slug
        )
    }
    for p in PROFILES {
        println!(
            "{} | {:?}\n  {}\n  {}",
            p.name, p.family, p.note, p.reference
        )
    }
}
