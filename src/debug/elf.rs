//! Bounded ELF32 metadata reader. No relocations, symbol payloads or DWARF decompression.
use super::{Result, clean, err};
#[derive(Debug)]
pub struct Section {
    pub name: String,
    pub addr: u32,
    pub size: u32,
    pub flags: u32,
    pub kind: u32,
}
pub struct Elf {
    pub arch: &'static str,
    pub entry: u32,
    pub kind: u16,
    pub sections: Vec<Section>,
    pub loads: Vec<(u32, u32, u32, u32)>,
}
pub fn slice(b: &[u8], p: usize, n: usize) -> Result<&[u8]> {
    b.get(p..p.checked_add(n).ok_or("Offset overflow")?)
        .ok_or("Truncated metadata".into())
}
pub fn u32le(b: &[u8], p: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(slice(b, p, 4)?.try_into()?))
}
pub fn u16le(b: &[u8], p: usize) -> Result<u16> {
    Ok(u16::from_le_bytes(slice(b, p, 2)?.try_into()?))
}
impl Elf {
    pub fn parse(b: &[u8]) -> Result<Self> {
        if b.get(..7) != Some(b"\x7fELF\x01\x01\x01") || u16le(b, 40)? != 52 || u32le(b, 20)? != 1 {
            return err("Expected little-endian ELF32 v1");
        };
        let arch = match u16le(b, 18)? {
            94 => "Xtensa",
            243 => "RISC-V",
            _ => return err("Unsupported ELF machine"),
        };
        let kind = u16le(b, 16)?;
        if !matches!(kind, 1..=3) {
            return err("Unsupported ELF type");
        };
        let sn = u16le(b, 48)? as usize;
        let pn = u16le(b, 44)? as usize;
        let si = u16le(b, 50)? as usize;
        if sn > 4096
            || pn > 256
            || sn > 0 && (si >= sn || u16le(b, 46)? != 40)
            || pn > 0 && u16le(b, 42)? != 32
        {
            return err("Invalid or unsupported ELF table");
        };
        let sh = slice(b, u32le(b, 32)? as usize, sn * 40)?;
        let ph = slice(b, u32le(b, 28)? as usize, pn * 32)?;
        let mut sections = Vec::new();
        if sn > 0 {
            let s = &sh[si * 40..];
            if u32le(s, 4)? != 3 {
                return err("Missing section name table");
            };
            let names = slice(b, u32le(s, 16)? as usize, u32le(s, 20)? as usize)?;
            for s in sh.as_chunks::<40>().0 {
                let kind = u32le(s, 4)?;
                let size = u32le(s, 20)?;
                let addr = u32le(s, 12)?;
                let flags = u32le(s, 8)?;
                if kind != 8 {
                    slice(b, u32le(s, 16)? as usize, size as usize)?;
                }
                if flags & 2 != 0 {
                    addr.checked_add(size).ok_or("Section address overflow")?;
                }
                let data = names
                    .get(u32le(s, 0)? as usize..)
                    .ok_or("Bad section name offset")?;
                let n = data
                    .iter()
                    .take(4096)
                    .position(|&x| x == 0)
                    .ok_or("Unterminated section name")?;
                sections.push(Section {
                    name: clean(&data[..n], 100),
                    addr,
                    size,
                    flags,
                    kind,
                });
            }
        } else if u32le(b, 32)? != 0 {
            return err("Unsupported extended section counts");
        };
        let mut loads = Vec::new();
        for s in ph.as_chunks::<32>().0 {
            if u32le(s, 0)? != 1 {
                continue;
            }
            let a = u32le(s, 8)?;
            let f = u32le(s, 16)?;
            let m = u32le(s, 20)?;
            if f > m || a.checked_add(m).is_none() {
                return err("Invalid load segment");
            };
            slice(b, u32le(s, 4)? as usize, f as usize)?;
            loads.push((a, f, m, u32le(s, 24)?));
        }
        Ok(Self {
            arch,
            entry: u32le(b, 24)?,
            kind,
            sections,
            loads,
        })
    }
    pub fn debug(&self) -> bool {
        self.sections
            .iter()
            .any(|s| s.name == ".debug_line" && s.size > 0)
    }
    pub fn describe(&self, verbose: bool) -> String {
        let mut s = format!(
            "ELF32 little endian | {} | type {} | entry {:#010x}\n{} sections; symbol table: {}; DWARF line section: {}",
            self.arch,
            match self.kind {
                1 => "REL",
                2 => "EXEC",
                _ => "DYN",
            },
            self.entry,
            self.sections.len(),
            self.sections
                .iter()
                .any(|s| matches!(s.kind, 2 | 11) && s.size > 0),
            self.debug()
        );
        for (a, f, m, _) in &self.loads {
            s += &format!("\nLOAD {a:#010x} file={f} memory={m}");
        }
        if verbose {
            for x in &self.sections {
                s += &format!("\n{} {:#010x} {} bytes", x.name, x.addr, x.size)
            }
        }
        s
    }
}
/// Exact-name lookup only; do not print the string table or unrelated symbols.
pub fn symbol(b: &[u8], query: &str) -> Result<String> {
    if query.is_empty() || query.len() > 160 {
        return err("Expected an exact ELF symbol name (1–160 bytes)");
    };
    let sh = slice(b, u32le(b, 32)? as usize, u16le(b, 48)? as usize * 40)?;
    let entries = sh.as_chunks::<40>().0;
    let mut hits = vec![];
    let mut count = 0;
    for s in entries {
        if !matches!(u32le(s, 4)?, 2 | 11) {
            continue;
        }
        let len = u32le(s, 20)?;
        if u32le(s, 36)? != 16 || len % 16 != 0 {
            return err("Malformed symbol table");
        };
        let link = entries
            .get(u32le(s, 24)? as usize)
            .ok_or("Invalid symbol string table link")?;
        if u32le(link, 4)? != 3 {
            return err("Invalid symbol string table type");
        };
        let names = slice(b, u32le(link, 16)? as usize, u32le(link, 20)? as usize)?;
        let syms = slice(b, u32le(s, 16)? as usize, len as usize)?;
        for x in syms.as_chunks::<16>().0 {
            count += 1;
            if count > 1000000 {
                return err("Symbol lookup exceeds bound");
            };
            let name = names
                .get(u32le(x, 0)? as usize..)
                .ok_or("Bad symbol name offset")?;
            if name.starts_with(query.as_bytes())
                && name.get(query.len()) == Some(&0)
                && hits.len() < 16
            {
                hits.push(format!(
                    "{}: value={:#010x} size={} section_index={}",
                    clean(query.as_bytes(), 160),
                    u32le(x, 4)?,
                    u32le(x, 8)?,
                    u16le(x, 14)?
                ));
            }
        }
    }
    Ok(if hits.is_empty() {
        "Exact symbol not found in available tables".into()
    } else {
        hits.join("\n")
    })
}
