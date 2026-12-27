#![cfg(unix)]
use std::{ffi::OsStr, fs, os::unix::ffi::OsStrExt, process::Command};
const EXE: &str = env!("CARGO_BIN_EXE_espdoctor");
#[test]
fn inventory_forms() {
    for arg in ["--verbose", "--json"] {
        let out = Command::new(EXE)
            .args(["doctor", arg])
            .current_dir("/")
            .env("PATH", "")
            .env("HOME", "/nonexistent")
            .output()
            .unwrap();
        assert!(out.status.success());
        let text = String::from_utf8(out.stdout).unwrap();
        for item in [
            "ESPDOCTOR",
            "Virtual Device Simulator",
            "OPTIONAL",
            "Serial permissions",
            "addr2line",
            "Report directory",
        ] {
            assert!(text.contains(item));
        }
        assert!(!text.contains('\x1b'));
    }
    assert!(
        !Command::new(EXE)
            .args(["doctor", "--probe"])
            .output()
            .unwrap()
            .status
            .success()
    );
}
#[test]
fn invalid_argument_encoding() {
    let out = Command::new(EXE)
        .arg(OsStr::from_bytes(b"bad\xff"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("UTF-8"));
}
#[test]
fn refuses_terminal_injection() {
    let d = std::env::temp_dir().join(format!("espdoctor-control-{}", std::process::id()));
    fs::create_dir(&d).unwrap();
    let path = d.join("test.log");
    fs::write(&path, b"message\x1b]52;c;bad\x07\n").unwrap();
    let out = Command::new(EXE)
        .arg("analyze-log")
        .arg(&path)
        .arg("--verbose")
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(!out.stdout.contains(&27) && !out.stdout.contains(&7));
    fs::write(&path, "SIMULATED SIGNAL — NOT A PHYSICAL MEASUREMENT").unwrap();
    assert!(
        !Command::new(EXE)
            .arg("analyze-log")
            .arg(&path)
            .output()
            .unwrap()
            .status
            .success()
    );
    fs::remove_dir_all(d).unwrap();
}
#[test]
fn invalid_settings_are_preserved() {
    let d = std::env::temp_dir().join(format!("espdoctor-settings-{}", std::process::id()));
    fs::create_dir(&d).unwrap();
    let cfg = d.join("espdoctor");
    fs::create_dir(&cfg).unwrap();
    let path = cfg.join("settings.conf");
    fs::write(&path, "baud=whoops").unwrap();
    let out = Command::new(EXE)
        .env("XDG_CONFIG_HOME", &d)
        .args(["doctor", "--json"])
        .output()
        .unwrap();
    assert!(out.status.success() && String::from_utf8_lossy(&out.stderr).contains("safe defaults"));
    assert_eq!(fs::read_to_string(path).unwrap(), "baud=whoops");
    fs::remove_dir_all(d).unwrap();
}
