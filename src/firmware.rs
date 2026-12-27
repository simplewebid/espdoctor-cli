//! Only build the bundled project, in a network-isolated Linux namespace, never upload.
use crate::error::{Result, err};
use std::{
    path::{Path, PathBuf},
    process::Command,
};
// Never resolve a build project against the caller's working directory.
fn checkout_agent() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let target = exe.parent()?.parent()?;
    if target.file_name()? != "target" {
        return None;
    }
    let root = target.parent()?.join("firmware/espdoctor-agent");
    (root.join("platformio.ini").is_file()).then_some(root)
}
fn target(s: &str) -> Result<&str> {
    match s {
        "devkit-v1" | "s3-n8" => Ok(s),
        _ => err("Unknown target. Use devkit-v1 or s3-n8 (no N16R8 profile)."),
    }
}
fn tool(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .filter(|p| p.is_absolute())
        .map(|p| p.join(name))
        .find(|p| p.is_file() && nix::unistd::access(p, nix::unistd::AccessFlags::X_OK).is_ok())
}
pub fn run(args: &[String]) -> Result<()> {
    match args {
        [op] if op == "list" => println!(
            "devkit-v1: DOIT ESP32 DEVKIT V1, 4 MB\ns3-n8: ESP32-S3-DevKitC-1-N8, 8 MB, no PSRAM. UART bridge. No generic S3/N16R8 profile."
        ),
        [op] if op == "doctor" => {
            let home = std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_default();
            for p in [
                "framework-arduinoespressif32",
                "toolchain-xtensa-esp32",
                "toolchain-xtensa-esp32s3",
                "framework-espidf",
            ] {
                println!(
                    "{p}: {}",
                    if home.join(".platformio/packages").join(p).is_dir() {
                        "cached"
                    } else {
                        "not cached"
                    }
                );
            }
            for cmd in ["pio", "bwrap", "sha256sum"] {
                println!(
                    "{cmd}: {}",
                    tool(cmd).map_or("not found".into(), |p| crate::banner::safe(
                        &p.display().to_string()
                    ))
                )
            }
            println!(
                "Project: {}; package availability is verified by the offline build, not inferred from tool presence.",
                checkout_agent().map_or("not bundled; build from checkout".into(), |p| {
                    crate::banner::safe(&p.display().to_string())
                })
            )
        }
        [op, flag, t] if flag == "--target" => {
            let t = target(t)?;
            match op.as_str() {
                "instructions" => println!(
                    "Target {t}. Use only a spare matching board, an authorized recovery procedure/original project, and independently confirmed flash layout. Manual installation may replace the current application; restoration is not guaranteed. Do not change security settings. See firmware/espdoctor-agent/README.md in the matching source checkout. No upload is performed."
                ),
                "build" => build(t)?,
                _ => return err("Unknown firmware operation"),
            }
        }
        _ => {
            return err(
                "firmware list | doctor | build --target TARGET | instructions --target TARGET",
            );
        }
    };
    Ok(())
}
fn build(t: &str) -> Result<()> {
    let pio =
        tool("pio").ok_or("PlatformIO Core (pio) missing; no packages installed. See docs/firmware-builds.md for the N8 offline linker and classic compiler prerequisites.")?;
    let bwrap = tool("bwrap").ok_or("Offline sandbox unavailable; build refused")?;
    let checksum = tool("sha256sum").ok_or("sha256sum missing")?;
    let root = checkout_agent().ok_or("Use the release binary built under target/release in the trusted source checkout; firmware sources are not installed with the host CLI")?.canonicalize()?;
    let out = root.join(".pio");
    std::fs::create_dir_all(&out)?;
    if out.canonicalize()? != out {
        return err("Refusing symlinked output directory");
    }
    let home = std::env::var_os("HOME").ok_or("Missing HOME")?;
    let core = std::env::var_os("PLATFORMIO_CORE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(&home).join(".platformio"))
        .canonicalize()?;
    let cache = out.join("offline-core");
    std::fs::create_dir_all(&cache)?;
    let mut cmd = Command::new(bwrap);
    cmd.env_clear()
        .env("HOME", &home)
        .env("PATH", std::env::var_os("PATH").unwrap_or_default());
    cmd.args([
        "--die-with-parent",
        "--unshare-net",
        "--ro-bind",
        "/",
        "/",
        "--dev",
        "/dev",
        "--proc",
        "/proc",
        "--tmpfs",
        "/tmp",
        "--bind",
    ])
    .arg(&out)
    .arg(&out);
    for dir in ["packages", "platforms"] {
        let src = core.join(dir);
        if !src.is_dir() {
            return err("Local PlatformIO packages/platforms missing");
        }
        let dest = cache.join(dir);
        std::fs::create_dir_all(&dest)?;
        cmd.arg("--ro-bind").arg(src).arg(dest);
    }
    let status = cmd
        .arg("--chdir")
        .arg(&root)
        .arg("--")
        .arg(pio)
        .args(["run", "-e", t])
        .env("PLATFORMIO_CORE_DIR", cache)
        .env("PLATFORMIO_SETTING_ENABLE_TELEMETRY", "no")
        .env("PLATFORMIO_SETTING_CHECK_PLATFORMIO_INTERVAL", "0")
        .status()?;
    if !status.success() {
        return err("Offline firmware build failed; no upload attempted");
    }
    let bin = out.join("build").join(t).join("firmware.bin");
    if !Command::new(checksum).arg(&bin).status()?.success() {
        return err("Checksum failed");
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn targets_are_closed() {
        assert!(target("s3-n8").is_ok());
        for t in ["upload", "../../elsewhere", "s3-n16r8"] {
            assert!(target(t).is_err())
        }
    }
}
