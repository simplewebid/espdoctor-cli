use std::{fs, path::Path, process::Command};
#[test]
fn offline_release_contract() {
    let root = std::env::temp_dir().join(format!("espdoctor-test-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let run = |p: &Path, extra: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_espdoctor"))
            .env("XDG_CONFIG_HOME", &root)
            .args(["analyze-log"])
            .arg(p)
            .args(extra)
            .output()
            .unwrap()
    };
    let fixture = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/esp32s3-no-oled.log"
    ));
    let out = root.join("report.json");
    let args = ["--report", out.to_str().unwrap()];
    assert!(run(fixture, &args).status.success());
    let first = fs::read(&out).unwrap();
    assert!(!run(fixture, &args).status.success());
    assert_eq!(fs::read(&out).unwrap(), first);
    let bad = root.join("binary.log");
    assert!(!run(&bad, &[]).status.success());
    fs::write(&bad, b"\x00binary").unwrap();
    assert!(!run(&bad, &[]).status.success());
    fs::File::create(&bad)
        .unwrap()
        .set_len(4 * 1024 * 1024 + 1)
        .unwrap();
    assert!(!run(&bad, &[]).status.success());
    fs::remove_dir_all(root).unwrap()
}
#[test]
fn standard_verbose_and_no_color() {
    let exe = env!("CARGO_BIN_EXE_espdoctor");
    let fixture = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/esp32s3-no-oled.log"
    );
    let run = |opts: &[&str]| {
        let out = Command::new(exe)
            .args(["analyze-log", fixture])
            .args(opts)
            .env("NO_COLOR", "1")
            .output()
            .unwrap();
        assert!(out.status.success());
        String::from_utf8(out.stdout).unwrap()
    };
    let brief = run(&[]);
    let full = run(&["--verbose"]);
    assert!(brief.contains("SSD1306") && !brief.contains("peripheral.ssd1306"));
    assert!(full.contains("peripheral.ssd1306") && full.contains("Boot information"));
    assert!(!full.contains('\x1b'));
}
