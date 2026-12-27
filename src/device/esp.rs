use super::{Port, verify};
use crate::error::Result;
use std::{
    env, fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
fn locate(paths: &std::ffi::OsStr) -> Option<PathBuf> {
    env::split_paths(paths)
        .filter(|p| p.is_absolute())
        .map(|p| p.join("esptool"))
        .find(|p| fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0))
}
pub fn tool() -> Option<PathBuf> {
    locate(&env::var_os("PATH").unwrap_or_default())
}
fn cmd(bin: &Path) -> Command {
    let mut c = Command::new(bin);
    c.stdin(Stdio::null())
        .env("ESPTOOL_OPEN_PORT_ATTEMPTS", "1")
        .env("NO_COLOR", "1")
        .env("LC_ALL", "C");
    c
}
fn chip(s: &str) -> Option<String> {
    s.lines()
        .filter_map(|l| l.trim().strip_prefix("Chip type:"))
        .filter_map(|l| l.split_whitespace().next())
        .find(|n| {
            n.starts_with("ESP")
                && n.len() <= 48
                && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
        .map(str::to_owned)
}
pub fn identify(p: &Port, baud: u32) -> Result<String> {
    let bin = tool().ok_or("esptool not found; activate a local esptool v5 environment")?;
    let version = cmd(&bin).arg("version").output()?;
    if !version.status.success()
        || !String::from_utf8_lossy(&version.stdout)
            .split_whitespace()
            .any(|s| s.trim_start_matches('v').starts_with("5."))
    {
        return Err("Unsupported esptool version; Phase 01 supports v5".into());
    }
    verify(p)?;
    let out = cmd(&bin)
        .args(["--chip", "auto", "--port"])
        .arg(&p.path)
        .args([
            "--baud",
            &baud.to_string(),
            "--no-stub",
            "--before",
            "default-reset",
            "--after",
            "hard-reset",
            "read-mac",
        ])
        .output()?;
    if !out.status.success() {
        let msg = String::from_utf8_lossy(&out.stderr).to_lowercase()
            + &String::from_utf8_lossy(&out.stdout).to_lowercase();
        return Err(if msg.contains("permission denied") {
            "Permission denied; inspect port ACL/group"
        } else if msg.contains("busy") || msg.contains("lock port") {
            "Port busy; close other clients"
        } else {
            "Identification failed; check selected port, access, connection and bootloader support"
        }
        .into());
    }
    chip(&String::from_utf8_lossy(&out.stdout))
        .ok_or_else(|| "Unknown MCU: no recognized chip field in successful esptool output".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn synthetic_missing_dependency() {
        assert!(locate(Path::new("/synthetic/not-installed").as_os_str()).is_none())
    }
    #[test]
    fn synthetic_tool_output() {
        assert_eq!(
            chip("Chip type: ESP32-S3 (revision v0.2)").as_deref(),
            Some("ESP32-S3")
        );
        assert!(chip("Product: ESP32-S3").is_none())
    }
}
