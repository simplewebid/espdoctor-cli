#![cfg(unix)]
use std::process::Command;
fn invoke(args: &[&str], ok: bool) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_espdoctor"))
        .args(args)
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.status.success(), ok, "{text}");
    assert!(
        text.contains("SIMULATED DEVICE") && text.contains("NOT A PHYSICAL HARDWARE MEASUREMENT")
    );
    text
}
macro_rules! scenario {
    ($test:ident,$name:literal,$ok:literal,$text:literal) => {
        #[test]
        fn $test() {
            assert!(invoke(&["simulate", "run", "--scenario", $name], $ok).contains($text));
        }
    };
}
scenario!(healthy, "healthy", true, "sdk: synthetic");
scenario!(missing, "i2c-missing", true, "NACK");
scenario!(
    identity_mismatch,
    "sensor-mismatch",
    true,
    "WHO_AM_I: 0x70; unexpected"
);
scenario!(low_memory, "low-memory", true, "heap_free: 256");
scenario!(unsupported, "unsupported-command", false, "Not supported");
scenario!(fragmented_and_noisy, "noisy-serial", true, "sdk: synthetic");
scenario!(unplug, "disconnection", false, "transport.disconnected");
scenario!(deadline, "timeout", false, "transport.timeout");
#[test]
fn never_takes_physical_port() {
    assert!(
        invoke(
            &[
                "simulate",
                "run",
                "--scenario",
                "healthy",
                "--port",
                "/dev/null"
            ],
            false
        )
        .contains("physical port selection is not supported")
    );
}
#[test]
fn gpio_fixture() {
    assert!(
        invoke(
            &[
                "simulate",
                "run",
                "--scenario",
                "healthy",
                "--operation",
                "gpio-input"
            ],
            true
        )
        .contains("2 observed transitions in 100 ms")
    );
}
#[test]
fn repeated_scan() {
    let t = invoke(
        &[
            "simulate",
            "run",
            "--scenario",
            "healthy",
            "--operation",
            "i2c-scan",
            "--hz",
            "400000",
            "--repeat",
            "3",
        ],
        true,
    );
    assert_eq!(t.matches("0x68     ACK").count(), 3);
    assert!(t.contains("Observation 3/3"));
}
#[test]
fn synthetic_export_cannot_be_attached_as_a_passive_log() {
    let dir = std::env::temp_dir().join(format!("espdoctor-virtual-test-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("fixture.json");
    invoke(
        &[
            "simulate",
            "run",
            "--scenario",
            "i2c-missing",
            "--report",
            file.to_str().unwrap(),
        ],
        true,
    );
    let json = std::fs::read_to_string(&file).unwrap();
    for field in [
        "\"synthetic\":true",
        "\"mode\":\"simulation\"",
        "\"component_profile\":\"ssd1306\"",
        "SYNTHETIC FIXTURE WIRING",
        "NOT A PHYSICAL HARDWARE MEASUREMENT",
    ] {
        assert!(json.contains(field));
    }
    let result = Command::new(env!("CARGO_BIN_EXE_espdoctor"))
        .arg("analyze-log")
        .arg(&file)
        .output()
        .unwrap();
    assert!(!result.status.success());
    std::fs::remove_dir_all(dir).unwrap();
}
