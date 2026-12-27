use super::{Report, Result, clean, crash::Crash, elf::Elf};
#[cfg(unix)]
use std::{
    fs::File,
    io::{Seek, Write},
};
use std::{
    io::Read,
    path::PathBuf,
    process::{Command, Stdio},
};
fn find(name: &str) -> Option<PathBuf> {
    let mut dirs = vec![PathBuf::from("/usr/bin"), PathBuf::from("/usr/local/bin")];
    if let Some(h) = std::env::var_os("HOME") {
        for p in [
            "toolchain-xtensa-esp32s3",
            "toolchain-xtensa-esp32",
            "toolchain-xtensa-esp32s2",
            "toolchain-riscv32-esp",
            "tool-openocd-esp32",
        ] {
            dirs.push(
                PathBuf::from(&h)
                    .join(".platformio/packages")
                    .join(p)
                    .join("bin"),
            );
        }
    }
    dirs.into_iter().map(|d| d.join(name)).find(|p| p.is_file())
}
fn invoke(path: PathBuf, args: &[String], stdin: Stdio) -> Option<String> {
    let mut c = Command::new("/usr/bin/timeout")
        .args([
            "-k",
            "1",
            "3",
            "/usr/bin/prlimit",
            "--as=536870912",
            "--cpu=2",
            "--core=0",
            "--",
        ])
        .arg(path)
        .args(args)
        .env_clear()
        .env("LC_ALL", "C")
        .env("HOME", "/nonexistent")
        .current_dir("/")
        .stdin(stdin)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut out = vec![];
    c.stdout.take()?.take(65537).read_to_end(&mut out).ok()?;
    if out.len() > 65536 {
        let _ = c.kill();
    }
    let ok = c.wait().ok()?.success();
    (ok && out.len() <= 65536).then(|| String::from_utf8_lossy(&out).into_owned())
}
pub fn doctor() -> String {
    let mut s = String::new();
    for n in [
        "openocd",
        "gdb",
        "xtensa-esp32-elf-gdb",
        "xtensa-esp32s3-elf-gdb",
        "riscv32-esp-elf-gdb",
        "xtensa-esp32-elf-addr2line",
        "xtensa-esp32s3-elf-addr2line",
        "riscv32-esp-elf-addr2line",
    ] {
        let status = match find(n) {
            None => "not found".into(),
            Some(p) => {
                let mut args = vec!["--version".into()];
                if n.ends_with("gdb") {
                    args.insert(0, "-nx".into());
                }
                invoke(p, &args, Stdio::null())
                    .map(|v| {
                        clean(
                            v.lines().next().unwrap_or("version unavailable").as_bytes(),
                            120,
                        )
                    })
                    .unwrap_or("present but version probe failed (check shared libraries)".into())
            }
        };
        s += &format!("{n}: {status}\n");
    }
    s += "Presence is not target compatibility. Probe, server and JTAG attachment: NOT TESTED.";
    s
}
#[allow(unused_variables)]
pub fn resolve(c: &Crash, e: &Elf, b: &[u8], r: &mut Report) -> Result<()> {
    let names: &[&str] = if e.arch == "Xtensa" {
        &[
            "xtensa-esp32s3-elf-addr2line",
            "xtensa-esp32-elf-addr2line",
            "xtensa-esp32s2-elf-addr2line",
        ]
    } else {
        &["riscv32-esp-elf-addr2line"]
    };
    let tool = names.iter().find_map(|n| find(n));
    r.sections.push(("UNKNOWN","Log ↔ ELF build match not established. Source locations, if present, refer only to the selected ELF.".into()));
    let eligible = |pc: u32| {
        !c.synthetic
            && e.kind == 2
            && (c.arch == "Unknown" || c.arch == e.arch)
            && e.debug()
            && e.sections
                .iter()
                .any(|x| x.flags & 6 == 6 && pc >= x.addr && pc - x.addr < x.size)
    };
    let pcs: Vec<_> = c
        .frames
        .iter()
        .map(|(p, _)| *p)
        .filter(|p| eligible(*p))
        .collect();
    #[allow(unused_mut)]
    let mut output = String::new();
    if !pcs.is_empty()
        && let Some(t) = tool
    {
        // Pass precisely the validated bytes. No pathname re-open or ELF execution.
        // memfd_create returns a new owned descriptor; convert it exactly once.
        #[cfg(unix)]
        let fd = nix::sys::memfd::memfd_create(
            c"espdoctor-symbols",
            nix::sys::memfd::MemFdCreateFlag::MFD_CLOEXEC,
        )?;
        #[cfg(unix)]
        let mut file = unsafe {
            use std::os::fd::FromRawFd;
            File::from_raw_fd(fd)
        };
        #[cfg(unix)]
        {
            file.write_all(b)?;
            file.rewind()?;
            let mut args = vec![
                "-f".into(),
                "-C".into(),
                "-s".into(),
                "-e".into(),
                "/proc/self/fd/0".into(),
            ];
            args.extend(pcs.iter().map(|p| format!("0x{p:x}")));
            output = invoke(t, &args, file.into()).unwrap_or_default();
        }
    }
    let mut lines = output.lines();
    for (i, (pc, sp)) in c.frames.iter().enumerate() {
        let mut line = format!("Frame {} PC={pc:#010x}", i + 1);
        if let Some(sp) = sp {
            line += &format!(" SP={sp:#010x}");
        }
        if eligible(*pc) {
            let f = lines.next().unwrap_or("??");
            let loc = lines.next().unwrap_or("??:0");
            if let Some((name, num)) = loc.split_whitespace().next().unwrap_or("").rsplit_once(':')
                && num.parse::<u32>().is_ok_and(|n| n > 0)
                && name != "??"
            {
                line += &format!(
                    " {} {}:{num} [local ELF]",
                    clean(f.as_bytes(), 150),
                    clean(name.rsplit('/').next().unwrap_or(name).as_bytes(), 96)
                );
                r.sections.push(("RESOLVED SYMBOL", line));
                continue;
            }
        }
        line += " UNRESOLVED — insufficient debug information or no compatible mapping";
        r.sections.push(("UNKNOWN", line));
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unavailable_tool() {
        assert!(find("espdoctor-nonexistent-tool").is_none());
    }
    #[test]
    fn without_dwarf() {
        let mut report = Report::new(super::super::SOURCE);
        let c = Crash {
            frames: vec![(42, None)],
            arch: "RISC-V",
            synthetic: false,
        };
        let e = Elf {
            arch: "RISC-V",
            entry: 42,
            kind: 2,
            sections: vec![],
            loads: vec![],
        };
        resolve(&c, &e, &[], &mut report).unwrap();
        assert!(
            report
                .sections
                .iter()
                .any(|(_, v)| v.contains("UNRESOLVED"))
        );
    }
}
