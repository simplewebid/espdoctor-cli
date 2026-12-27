use std::process::Command;
fn run(a: &[&str]) -> String {
    let o = Command::new(env!("CARGO_BIN_EXE_espdoctor"))
        .args(a)
        .env("COLUMNS", "12")
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout).unwrap()
}
#[test]
fn narrow_fallback() {
    let s = run(&[
        "signal",
        "waveform",
        "tests/fixtures/signals/pwm.csv",
        "--channel",
        "D0",
        "--ascii",
    ]);
    assert!(s.contains("4 time bins"));
}
#[test]
fn correlate_separate_sources() {
    let s = run(&[
        "correlate",
        "--project",
        "tests/fixtures/signals/project",
        "--log",
        "tests/fixtures/esp32s3-no-oled.log",
        "--signal",
        "tests/fixtures/signals/i2c.csv",
        "--sda",
        "SDA",
        "--scl",
        "SCL",
    ]);
    for v in [
        "I2C address 0x3C",
        "FIRMWARE LOG",
        "0x3C R NACK",
        "not synchronized",
    ] {
        assert!(s.contains(v), "{s}")
    }
}
#[test]
fn export_provenance_and_refuse_overwrite() {
    let p = std::env::temp_dir().join(format!("espdoctor-test-{}.json", std::process::id()));
    let path = p.to_str().unwrap();
    let a = ["simulate", "signal", "--scenario", "uart", "--export", path];
    assert!(run(&a).contains("NOT A PHYSICAL MEASUREMENT"));
    assert!(
        !Command::new(env!("CARGO_BIN_EXE_espdoctor"))
            .args(a)
            .output()
            .unwrap()
            .status
            .success()
    );
    let s = run(&[
        "decode",
        "uart",
        path,
        "--channel",
        "TX",
        "--baud",
        "100000",
    ]);
    assert!(s.contains("virtual-probe") && s.contains("payload withheld"));
    std::fs::remove_file(p).unwrap();
}
#[test]
fn virtual_payload_requires_opt_in() {
    assert!(run(&["simulate", "signal", "--scenario", "uart"]).contains("payload withheld"));
    assert!(
        run(&["simulate", "signal", "--scenario", "uart", "--show-payload"]).contains("byte 0x41")
    );
}
