use super::{
    Result, clean, digest,
    elf::{slice, u16le, u32le},
    err,
};
pub fn inspect(b: &[u8]) -> Result<String> {
    let h = slice(b, 0, 24)?;
    if h[0] != 0xe9 || !(1..=16).contains(&h[1]) || h[23] > 1 {
        return err("Unsupported ESP image header");
    };
    let chip = u16le(h, 12)?;
    let family = match chip {
        0 => "ESP32",
        2 => "ESP32-S2",
        5 => "ESP32-C3",
        9 => "ESP32-S3",
        13 => "ESP32-C6",
        _ => return err("Unsupported chip ID"),
    };
    let mut s = format!(
        "Magic E9; chip {family} (ID {chip}); entry {:#010x}; segments {}",
        u32le(h, 4)?,
        h[1]
    );
    let (mut p, mut sum) = (24, 0xef);
    for i in 0..h[1] {
        let a = u32le(b, p)?;
        let n = u32le(b, p + 4)?;
        if a.checked_add(n).is_none() || n % 4 != 0 {
            return err("Invalid segment range/length");
        };
        p += 8;
        let seg = slice(b, p, n as usize)?;
        p += seg.len();
        for &v in seg {
            sum ^= v;
        }
        s += &format!("\nSegment {}: address {a:#010x}, {} bytes", i + 1, n);
        if i == 0 && seg.starts_with(&0xabcd5432u32.to_le_bytes()) {
            let d = slice(seg, 0, 256)?;
            s += &format!(
                "\nApplication descriptor version: {} (build metadata, not agent protocol version)",
                clean(&d[16..48], 32)
            );
        }
    }
    let pos = p | 15;
    if *b.get(pos).ok_or("Missing aligned checksum")? != sum {
        return err("INVALID segment XOR checksum");
    };
    s += &format!("\nSegment checksum: valid ({sum:#04x})");
    p = pos + 1;
    if h[23] == 1 {
        let hash = digest(&b[..p], false)?;
        if hash != super::hex(slice(b, p, 32)?) {
            return err("INVALID embedded SHA-256");
        };
        p += 32;
        s += "; embedded SHA-256: valid"
    } else {
        s += "; embedded SHA-256: absent"
    }
    if p != b.len() {
        return err("Unexpected trailing data (signed/combined images not supported)");
    };
    s += ". Integrity is not authenticity.";
    Ok(s)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn synthetic_image() {
        let mut b = vec![0; 48];
        b[0] = 233;
        b[1] = 1;
        b[28] = 4;
        b[47] = 239;
        assert!(inspect(&b).is_ok());
        b[47] = 0;
        assert!(inspect(&b).is_err());
        b[28] = 255;
        assert!(inspect(&b).is_err());
        assert!(inspect(&b[..24]).is_err());
    }
}
