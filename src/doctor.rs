//! Local inventory only: never execute a discovered tool or open a serial endpoint.
use crate::{
    banner, device,
    error::{Result, err},
    hardware,
    reports::json::q,
    settings::Settings,
};
#[cfg(unix)]
use nix::unistd::{AccessFlags, access};
use std::{
    env,
    path::{Path, PathBuf},
};
struct Check {
    name: &'static str,
    status: &'static str,
    detail: String,
}
fn tool(names: &[&str]) -> Option<PathBuf> {
    let path = env::var_os("PATH").unwrap_or_default();
    let caches = env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .into_iter()
        .flat_map(|home| {
            [
                "toolchain-xtensa-esp32s3",
                "toolchain-xtensa-esp32",
                "toolchain-riscv32-esp",
                "tool-openocd-esp32",
            ]
            .map(|package| home.join(".platformio/packages").join(package).join("bin"))
        });
    env::split_paths(&path)
        .chain(caches)
        .filter(|p| p.is_absolute())
        .flat_map(|dir| names.iter().map(move |n| dir.join(n)))
        .find(|p| {
            p.is_file() && {
                #[cfg(unix)]
                {
                    access(p, AccessFlags::X_OK).is_ok()
                }
                #[cfg(windows)]
                {
                    true
                }
            }
        })
}
pub fn data_dir() -> Option<PathBuf> {
    env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .map(|p| p.join(".local/share"))
        })
        .map(|p| p.join("espdoctor"))
}
pub fn report_dir() -> Option<PathBuf> {
    data_dir().map(|p| p.join("reports"))
}
fn directory(p: Option<PathBuf>) -> (&'static str, String) {
    let Some(p) = p else {
        return ("NOT TESTED", "No absolute XDG or home directory".into());
    };
    let name = banner::safe(&p.display().to_string());
    if p.is_dir() && {
        #[cfg(unix)]
        {
            access(&p, AccessFlags::W_OK | AccessFlags::X_OK).is_ok()
        }
        #[cfg(windows)]
        {
            p.metadata().is_ok()
        }
    } {
        ("READY", name)
    } else if p.exists() {
        (
            "INCOMPATIBLE",
            format!("{name}: expected an accessible writable directory"),
        )
    } else {
        ("OPTIONAL", format!("{name}: not created"))
    }
}
fn inventory() -> Vec<Check> {
    let mut rows = Vec::new();
    let mut add = |name, status, detail: String| {
        rows.push(Check {
            name,
            status,
            detail,
        })
    };
    for (name, value, expected) in [
        ("Operating system", env::consts::OS, "linux"),
        ("CPU architecture", env::consts::ARCH, "x86_64"),
    ] {
        add(
            name,
            if value == expected {
                "READY"
            } else {
                "INCOMPATIBLE"
            },
            value.into(),
        );
    }
    add("ESPDOCTOR", "READY", env!("CARGO_PKG_VERSION").into());
    match device::list() {
        Ok(ports) => {
            let n = ports.len();
            add(
                "USB serial endpoints",
                if n == 0 { "MISSING" } else { "READY" },
                format!("{n} enumerated; no port opened"),
            );
            let read = ports
                .iter()
                .filter(|p| {
                    #[cfg(unix)]
                    {
                        access(&p.path, AccessFlags::R_OK).is_ok()
                    }
                    #[cfg(windows)]
                    {
                        p.path.exists()
                    }
                })
                .count();
            let rw = ports
                .iter()
                .filter(|p| {
                    #[cfg(unix)]
                    {
                        access(&p.path, AccessFlags::R_OK | AccessFlags::W_OK).is_ok()
                    }
                    #[cfg(windows)]
                    {
                        p.path.exists()
                    }
                })
                .count();
            add(
                "Serial permissions",
                if n == 0 {
                    "NOT TESTED"
                } else if read == n && rw == n {
                    "READY"
                } else {
                    "INCOMPATIBLE"
                },
                format!("{read}/{n} readable; {rw}/{n} readable and writable; mode/ACL check only"),
            );
        }
        Err(_) => {
            add(
                "USB serial endpoints",
                "NOT TESTED",
                "Cannot read Linux tty inventory".into(),
            );
            add("Serial permissions", "NOT TESTED", "No inventory".into());
        }
    }
    for (name, choices) in [
        ("esptool", &["esptool", "esptool.py"][..]),
        ("Python", &["python3"]),
        ("PlatformIO", &["pio", "platformio"]),
        ("OpenOCD", &["openocd"]),
        (
            "GDB",
            &[
                "xtensa-esp-elf-gdb",
                "riscv32-esp-elf-gdb",
                "gdb-multiarch",
                "gdb",
            ],
        ),
        (
            "Xtensa compiler",
            &[
                "xtensa-esp32-elf-gcc",
                "xtensa-esp32s3-elf-gcc",
                "xtensa-esp-elf-gcc",
            ],
        ),
        (
            "RISC-V compiler",
            &["riscv32-esp-elf-gcc", "riscv32-unknown-elf-gcc"],
        ),
        (
            "addr2line",
            &[
                "xtensa-esp32s3-elf-addr2line",
                "xtensa-esp32-elf-addr2line",
                "riscv32-esp-elf-addr2line",
                "addr2line",
            ],
        ),
        ("sigrok-cli", &["sigrok-cli"]),
    ] {
        let found = tool(choices);
        add(
            name,
            if found.is_some() { "READY" } else { "OPTIONAL" },
            found.map_or_else(
                || "Not in PATH or checked caches; optional for offline CLI".into(),
                |p| {
                    format!(
                        "{} (not run; target/version not verified)",
                        banner::safe(&p.display().to_string())
                    )
                },
            ),
        );
    }
    let mut roots: Vec<_> = data_dir().into_iter().collect();
    if let Ok(exe) = env::current_exe()
        && let Some(profile) = exe.parent()
        && let Some(target) = profile.parent()
        && target.file_name().is_some_and(|n| n == "target")
    {
        roots.push(target.into());
    }
    let found = roots.iter().map(|p| p.join("firmware/s3-n8")).find(|p| {
        ["firmware.bin", "firmware.elf"]
            .iter()
            .all(|f| p.join(f).is_file())
    });
    add(
        "S3 N8 firmware artifacts",
        if found.is_some() { "READY" } else { "OPTIONAL" },
        found.map_or_else(
            || "Separate from host package; not found".into(),
            |p| format!("{} (presence only)", banner::safe(&p.display().to_string())),
        ),
    );
    add(
        "Component database",
        "READY",
        format!("{} built-in profiles", hardware::components::PARTS.len()),
    );
    for (name, p) in [
        (
            "Configuration directory",
            Settings::path()
                .ok()
                .and_then(|p| p.parent().map(Path::to_owned)),
        ),
        ("Report directory", report_dir()),
    ] {
        let (status, detail) = directory(p);
        add(name, status, detail);
    }
    for (name, path) in [
        ("SHA-256 recording/artifact digest", "/usr/bin/sha256sum"),
        ("MD5 partition digest", "/usr/bin/md5sum"),
    ] {
        #[cfg(unix)]
        let available = access(Path::new(path), AccessFlags::X_OK).is_ok();
        #[cfg(windows)]
        let available = false;
        add(
            name,
            if available { "READY" } else { "MISSING" },
            path.into(),
        );
    }
    add(
        "Virtual Device Simulator",
        "READY",
        "Built in; no hardware fallback".into(),
    );
    rows
}
pub fn run(args: &[String]) -> Result<()> {
    let (mut json, mut verbose) = (false, false);
    for a in args {
        match a.as_str() {
            "--json" if !json => json = true,
            "--verbose" if !verbose => verbose = true,
            _ => return err("Usage: espdoctor doctor [--verbose] [--json]"),
        }
    }
    let rows = inventory();
    if json {
        let entries = rows
            .iter()
            .map(|r| {
                format!(
                    "{{\"name\":{},\"status\":{},\"detail\":{}}}",
                    q(r.name),
                    q(r.status),
                    q(&r.detail)
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        println!("{{\"schema_version\":1,\"checks\":[{entries}]}}");
    } else {
        println!("SYSTEM READINESS · local inventory only");
        for r in rows {
            println!(
                "{}  {}{}",
                banner::label(
                    &format!("{:12}", r.status),
                    match r.status {
                        "READY" => "32",
                        "INCOMPATIBLE" => "31",
                        "MISSING" => "33",
                        _ => "90",
                    }
                ),
                r.name,
                if verbose {
                    format!(" — {}", r.detail)
                } else {
                    String::new()
                }
            );
        }
        println!("No tools executed or ports opened. Use --verbose for evidence.");
    }
    Ok(())
}
