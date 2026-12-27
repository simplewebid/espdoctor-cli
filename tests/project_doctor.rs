use std::{fs, process::Command};
#[test]
fn separates_static_rom_and_firmware_evidence() {
    let dir = std::env::temp_dir().join(format!("espdoctor-04-test-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("demo.ino"),"Adafruit_SSD1306 display(128,64,&Wire,-1);\nWire.begin(8,9);\nSerial1.begin(9600, SERIAL_8N1, 3, PIN + 1);\n").unwrap();
    fs::write(dir.join("platformio.ini"),"[env:first]\nmonitor_speed=9600\n[env:second]\nmonitor_speed=115200\nbuild_flags=DO_NOT_EXPORT\n").unwrap();
    let dest = dir.join("report.json");
    let out = Command::new(env!("CARGO_BIN_EXE_espdoctor"))
        .arg("project-doctor")
        .arg(&dir)
        .args([
            "--family",
            "esp32s3",
            "--log",
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/fixtures/esp32s3-no-oled.log"
            ),
            "--report",
        ])
        .arg(&dest)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = fs::read_to_string(dest).unwrap();
    for field in [
        "env:first",
        "env:second",
        "Firmware log",
        "Observed ROM boot log",
        "Library declaration: SSD1306",
        "Wire.begin I2C SDA = 8",
        "UART TX: unresolved",
        "OBSERVED FIRMWARE ISSUES",
        "hardware_db_revision",
    ] {
        assert!(data.contains(field), "missing {field}")
    }
    assert!(!data.contains("DO_NOT_EXPORT"));
    fs::remove_dir_all(dir).unwrap();
}
