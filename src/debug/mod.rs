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
    io::Read,
    path::Path,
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
fn sha256(b: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut input = b.to_vec();
    let bits = (b.len() as u64) * 8;
    input.push(0x80);
    while input.len() % 64 != 56 {
        input.push(0);
    }
    input.extend_from_slice(&bits.to_be_bytes());
    let mut h = [
        0x6a09e667u32,
        0xbb67ae85,
        0x3c6ef372,
        0xa54ff53a,
        0x510e527f,
        0x9b05688c,
        0x1f83d9ab,
        0x5be0cd19,
    ];
    for chunk in input.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(chunk[i * 4..i * 4 + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

fn md5(b: &[u8]) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];
    let mut input = b.to_vec();
    let bits = (b.len() as u64) * 8;
    input.push(0x80);
    while input.len() % 64 != 56 {
        input.push(0);
    }
    input.extend_from_slice(&bits.to_le_bytes());
    let mut a0 = 0x67452301u32;
    let mut b0 = 0xefcdab89u32;
    let mut c0 = 0x98badcfeu32;
    let mut d0 = 0x10325476u32;
    for chunk in input.as_chunks::<64>().0 {
        let mut m = [0u32; 16];
        for i in 0..16 {
            m[i] = u32::from_le_bytes(chunk[i * 4..i * 4 + 4].try_into().unwrap())
        }
        let mut a = a0;
        let mut b = b0;
        let mut c = c0;
        let mut d = d0;
        for i in 0..64 {
            let (f, g) = if i < 16 {
                (d ^ (b & (c ^ d)), i)
            } else if i < 32 {
                ((c ^ (d & (b ^ c))), (5 * i + 1) % 16)
            } else if i < 48 {
                ((b ^ c ^ d), (3 * i + 5) % 16)
            } else {
                ((c ^ (b | !d)), (7 * i) % 16)
            };
            let f = f.wrapping_add(a).wrapping_add(K[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(f.rotate_left(S[i]));
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    [a0, b0, c0, d0]
        .iter()
        .flat_map(|x| x.to_le_bytes())
        .map(|x| format!("{x:02x}"))
        .collect()
}

pub(crate) fn digest(b: &[u8], use_md5: bool) -> Result<String> {
    Ok(if use_md5 { md5(b) } else { sha256(b) })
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
