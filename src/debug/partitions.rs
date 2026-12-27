use super::{Result, clean, digest, elf::u32le, err, hex};
struct Row {
    label: String,
    ty: u8,
    sub: String,
    start: u32,
    size: u32,
    flags: String,
}
fn num(s: &str) -> Result<u32> {
    let s = s.trim();
    let (x, m) = if let Some(x) = s.strip_suffix(['K', 'k']) {
        (x, 1024)
    } else if let Some(x) = s.strip_suffix(['M', 'm']) {
        (x, 1048576)
    } else {
        (s, 1)
    };
    let v = if let Some(v) = x.strip_prefix("0x") {
        u32::from_str_radix(v, 16)?
    } else {
        x.parse()?
    };
    v.checked_mul(m).ok_or("Partition number overflow".into())
}
pub fn inspect(b: &[u8], capacity: Option<u32>) -> Result<String> {
    let mut rows = vec![];
    let mut md = "not present";
    if b.starts_with(&[0xaa, 0x50]) {
        if b.len() > 4096 || !b.len().is_multiple_of(32) {
            return err("Invalid binary partition table length");
        };
        let mut ended = false;
        for (i, x) in b.as_chunks::<32>().0.iter().enumerate() {
            if x.iter().all(|v| *v == 255) {
                ended = true;
                continue;
            }
            if ended {
                return err("Unexpected partition after terminator");
            };
            if x[..2] == [235, 235] && x[2..16].iter().all(|v| *v == 255) {
                if digest(&b[..32 * i], true)? != hex(&x[16..]) {
                    return err("Invalid partition table MD5");
                };
                md = "valid";
                ended = true;
                continue;
            }
            if x[..2] != [170, 80] {
                return err("Unsupported partition entry magic");
            };
            rows.push(Row {
                label: clean(&x[12..28], 16),
                ty: x[2],
                sub: format!("{:#04x}", x[3]),
                start: u32le(x, 4)?,
                size: u32le(x, 8)?,
                flags: format!("{:#x}", u32le(x, 28)?),
            });
        }
    } else {
        for l in std::str::from_utf8(b)?.lines() {
            let l = l.split('#').next().unwrap().trim();
            if l.is_empty() {
                continue;
            }
            let c = l.split(',').map(str::trim).collect::<Vec<_>>();
            if !(5..=6).contains(&c.len()) || rows.len() >= 95 || c[0].len() > 16 || c[2].len() > 32
            {
                return err("Unsupported partition CSV row");
            };
            if c[3].is_empty() {
                return err("Implicit offsets unsupported; supply explicit offsets");
            };
            let ty = match c[1] {
                "app" => 0,
                "data" => 1,
                s => u8::try_from(num(s)?)?,
            };
            rows.push(Row {
                label: clean(c[0].as_bytes(), 16),
                ty,
                sub: clean(c[2].as_bytes(), 32),
                start: num(c[3])?,
                size: num(c[4])?,
                flags: clean(c.get(5).unwrap_or(&"").as_bytes(), 40),
            });
        }
    }
    if rows.is_empty() {
        return err("Empty partition table");
    };
    let mut s = format!("Table MD5: {md}\nLABEL TYPE SUBTYPE OFFSET SIZE FLAGS");
    for (i, r) in rows.iter().enumerate() {
        let end = r
            .start
            .checked_add(r.size)
            .ok_or("Partition range overflow")?;
        s += &format!(
            "\n{} {} {} {:#010x} {:#010x} {}",
            r.label, r.ty, r.sub, r.start, r.size, r.flags
        );
        if r.start % if r.ty == 0 { 65536 } else { 4096 } != 0 || r.size == 0 {
            s += " WARNING alignment/size"
        }
        if capacity.is_some_and(|cap| end > cap) {
            s += " WARNING outside supplied capacity"
        }
        for other in &rows[..i] {
            if r.label == other.label {
                s += " WARNING duplicate label"
            }
            if r.start < other.start + other.size && other.start < end {
                s += " WARNING overlap"
            }
        }
    }
    Ok(s)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overlap() {
        let t = inspect(b"x,data,nvs,0x9000,8K\nx,data,nvs,0xa000,8K", Some(40960)).unwrap();
        for k in ["overlap", "duplicate", "capacity"] {
            assert!(t.contains(k))
        }
    }
}
