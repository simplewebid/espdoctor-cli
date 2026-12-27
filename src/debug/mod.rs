mod crash;
mod elf;
mod image;
mod memory;
mod partitions;
mod tools;
use crate::{
    diagnostics::models::Report,
    error::{Result, err},
};
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::Path,
    process::{Command, Stdio},
};
pub const SOURCE: &str = "Offline embedded debugging";
fn clean(b: &[u8], limit: usize) -> String {
    b.iter()
        .copied()
        .take(limit)
        .take_while(|c| *c != 0)
        .map(|c| {
            if c.is_ascii_graphic() || c == 32 {
                c as char
            } else {
                '?'
            }
        })
        .collect()
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|v| format!("{v:02x}")).collect()
}
pub(crate) fn digest(b: &[u8], md5: bool) -> Result<String> {
    let mut p = Command::new(if md5 {
        "/usr/bin/md5sum"
    } else {
        "/usr/bin/sha256sum"
    })
    .env_clear()
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .spawn()
    .map_err(|e| {
        format!("Cannot start system digest utility ({e}); check GNU coreutils under /usr/bin")
    })?;
    p.stdin.take().ok_or("No digest pipe")?.write_all(b)?;
    let o = p.wait_with_output()?;
    if !o.status.success() {
        return err("Digest unavailable");
    };
    Ok(std::str::from_utf8(&o.stdout)?
        .split_whitespace()
        .next()
        .ok_or("Missing digest")?
        .into())
}
pub(crate) fn read(path: &Path, limit: u64) -> Result<Vec<u8>> {
    if !path.symlink_metadata()?.is_file() {
        return err("Select a regular file, not a link or device");
    };
    #[cfg(unix)]
    let f = OpenOptions::new()
        .read(true)
        .custom_flags(nix::libc::O_NONBLOCK | nix::libc::O_NOFOLLOW | nix::libc::O_NOCTTY)
        .open(path)?;
    #[cfg(windows)]
    let f = OpenOptions::new().read(true).open(path)?;
    let m = f.metadata()?;
    if !m.is_file() || m.len() > limit {
        return err("File exceeds input bound or is not regular");
    };
    let mut b = Vec::with_capacity(m.len() as usize);
    f.take(limit + 1).read_to_end(&mut b)?;
    if b.len() as u64 > limit {
        return err("Input exceeds bound");
    };
    Ok(b)
}
fn load(r: &mut Report, p: &str, label: &str, max: u64) -> Result<Vec<u8>> {
    let b = read(Path::new(p), max)?;
    r.sections.push((
        "LOCAL ARTIFACT",
        format!("{label}: {} bytes; SHA-256 {}", b.len(), digest(&b, false)?),
    ));
    Ok(b)
}
fn build(path: &str) -> Result<String> {
    let p = Path::new(path);
    if !p.symlink_metadata()?.is_dir() {
        return err("Select actual build directory");
    };
    let mut groups = BTreeMap::new();
    let mut total = 0;
    let mut rows = vec![];
    for (i, e) in fs::read_dir(p)?.enumerate() {
        if i >= 4096 {
            return err("Directory exceeds bound");
        };
        let e = e?;
        if !e.file_type()?.is_file() {
            continue;
        }
        let name = e.file_name();
        let n = name.to_string_lossy();
        let group = match n.as_ref() {
            "bootloader.bin" => "bootloader",
            "partitions.bin" | "partition-table.bin" => "partitions",
            "metadata.json" | "project_description.json" | "flasher_args.json" => "metadata",
            "boot_app0.bin" => "boot support",
            _ if n.ends_with(".bin") => "candidate image",
            _ if n.ends_with(".elf") => "ELF",
            _ if n.ends_with(".map") => "map",
            _ => continue,
        };
        if rows.len() >= 128 {
            return err("Too many artifacts");
        };
        let b = read(&e.path(), (64 << 20).min((256u64 << 20) - total))?;
        total += b.len() as u64;
        rows.push(format!(
            "{group}: {} {} bytes SHA-256 {}",
            clean(n.as_bytes(), 80),
            b.len(),
            digest(&b, false)?
        ));
        *groups.entry(group).or_insert(0) += 1;
    }
    rows.sort();
    for g in [
        "ELF",
        "candidate image",
        "partitions",
        "bootloader",
        "map",
        "metadata",
    ] {
        match groups.get(g) {
            None => rows.push(format!("{g}: missing at selected directory level")),
            Some(n) if *n > 1 => rows.push(format!("{g}: ambiguous ({n} candidates)")),
            _ => (),
        }
    }
    rows.push("Inventory only; compatibility and flashability not established.".into());
    Ok(rows.join("\n"))
}
pub fn run(cmd: &str, args: &[String], last: &mut Option<Report>) -> Result<()> {
    let mut flags = BTreeMap::new();
    let mut pos = vec![];
    let mut it = args.iter();
    while let Some(x) = it.next() {
        if x.starts_with("--") {
            let val = if x == "--verbose" {
                ""
            } else {
                it.next()
                    .filter(|x| !x.starts_with("--"))
                    .ok_or("Missing option value")?
            };
            if flags.insert(x.as_str(), val).is_some() {
                return err("Duplicate option");
            }
        } else {
            pos.push(x.as_str())
        }
    }
    let dest = flags.remove("--report");
    let verbose = flags.remove("--verbose").is_some();
    let mut r = Report::new(SOURCE);
    let mut add = |label, s| r.sections.push((label, s));
    match (cmd, pos.as_slice()) {
        ("crash-analyze", [p]) => {
            let b = load(&mut r, p, "log", 4 << 20)?;
            crash::analyze(&b, &mut r)?;
        }

        ("crash", []) => {
            let s = crash::fixture(flags.remove("--scenario").ok_or("Missing --scenario")?)?;
            crash::analyze(s.as_bytes(), &mut r)?;
        }

        ("elf-info", [p]) => {
            let b = load(&mut r, p, "ELF", 64 << 20)?;
            let e = elf::Elf::parse(&b)?;
            if let Some(name) = flags.remove("--symbol") {
                r.sections.push(("LOCAL ARTIFACT", elf::symbol(&b, name)?));
            }
            r.sections.push(("LOCAL ARTIFACT", e.describe(verbose)));
        }

        ("memory-map", []) => {
            let s = if let Some(p) = flags.remove("--elf") {
                memory::elf(&elf::Elf::parse(&load(&mut r, p, "ELF", 64 << 20)?)?)?
            } else {
                memory::map(&load(
                    &mut r,
                    flags.remove("--map").ok_or("Expected --elf or --map")?,
                    "map",
                    16 << 20,
                )?)?
            };
            r.sections.push(("LOCAL ARTIFACT", s));
        }

        ("image", [p]) => {
            let b = load(&mut r, p, "image", 32 << 20)?;
            r.sections.push(("LOCAL ARTIFACT", image::inspect(&b)?));
        }

        ("partitions", ["inspect", p]) => {
            let b = load(&mut r, p, "partition table", 65536)?;
            r.sections.push((
                "LOCAL ARTIFACT",
                partitions::inspect(
                    &b,
                    flags.remove("--flash-size").map(str::parse).transpose()?,
                )?,
            ));
        }

        ("build-inspect", [p]) => add("LOCAL ARTIFACT", build(p)?),
        ("debug", ["doctor"]) => add("LOCAL TOOL", tools::doctor()),
        ("debug", ["targets"]) => add(
            "DOCUMENTED SPECIFICATION",
            "devkit-v1: classic Xtensa;
 s3-n8: Xtensa S3. Board-specific physical JTAG not verified."
                .into(),
        ),
        ("debug", ["plan"]) => {
            let t = flags.remove("--target").ok_or("Missing target")?;
            if !matches!(t, "devkit-v1" | "s3-n8") {
                return err("Unsupported target");
            };
            add(
                "NEXT STEP",
                format!(
                    "{t}: verify module, exact board schematic, supported probe and Espressif OpenOCD target config. Check debugger version and retain the exact build ELF. Physical JTAG: PENDING. No server started, no attachment. Reference: ESP-IDF JTAG Debugging guide."
                ),
            );
        }

        ("backtrace" | "debug-report", []) => {
            let log = load(
                &mut r,
                flags.remove("--log").ok_or("Missing --log")?,
                "log",
                4 << 20,
            )?;
            let c = crash::analyze(&log, &mut r)?;
            let b = load(
                &mut r,
                flags.remove("--elf").ok_or("Missing --elf")?,
                "ELF",
                64 << 20,
            )?;
            let e = elf::Elf::parse(&b)?;
            tools::resolve(&c, &e, &b, &mut r)?;
            if cmd == "debug-report" {
                r.sections.push(("LOCAL ARTIFACT", e.describe(verbose)));
                r.sections.push(("LOCAL ARTIFACT", memory::elf(&e)?));
                if let Some(p) = flags.remove("--firmware") {
                    let b = load(&mut r, p, "image", 32 << 20)?;
                    r.sections.push(("LOCAL ARTIFACT", image::inspect(&b)?));
                }
                if let Some(p) = flags.remove("--partitions") {
                    let b = load(&mut r, p, "partitions", 65536)?;
                    r.sections
                        .push(("LOCAL ARTIFACT", partitions::inspect(&b, None)?));
                }
                if let Some(p) = flags.remove("--source") {
                    load(
                        &mut r,
                        p,
                        "selected source (association unverified;
 content omitted)",
                        4 << 20,
                    )?;
                }
            }
        }
        _ => {
            return err("Unsupported debugging command/arguments;
 see --help");
        }
    };

    if !flags.is_empty() {
        return err("Unsupported option");
    };
    if let Some(p) = dest {
        crate::reports::export(&r, p.as_ref())?;
    }
    print!("{}", crate::reports::text::terminal(&r));
    *last = Some(r);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn directory_contains_no_artifacts() {
        let t = build(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/crashes"
        ))
        .unwrap();
        assert!(t.contains("ELF: missing"));
    }
    #[test]
    fn bounded_read() {
        assert!(
            read(
                Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")),
                1
            )
            .is_err()
        );
    }
    #[test]
    fn scoped_map() {
        let t = memory::map(include_bytes!("../../tests/fixtures/crashes/example.map")).unwrap();
        assert!(t.contains("IRAM: 256"));
    }
}
