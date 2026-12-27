use super::{Result, elf::Elf, err};
use std::collections::BTreeMap;
fn union(mut ranges: Vec<(u32, u32)>) -> u64 {
    ranges.sort_unstable();
    let (mut end, mut total) = (0, 0u64);
    for (a, b) in ranges {
        total += u64::from(b.saturating_sub(end.max(a)));
        end = end.max(b);
    }
    total
}
fn class(n: &str) -> &'static str {
    if n.contains("dummy") {
        "linker reservation (not payload)"
    } else if n.starts_with(".iram") {
        "IRAM"
    } else if n.starts_with(".dram") {
        "DRAM"
    } else if n.starts_with(".flash.") {
        "flash-backed"
    } else if n.starts_with(".ext_ram") || n.starts_with(".extram") {
        "external RAM (linker name)"
    } else if n.starts_with(".rtc") {
        "RTC"
    } else if n.starts_with(".text") {
        "code"
    } else if n.starts_with(".rodata") {
        "read-only data"
    } else if n.starts_with(".data") {
        "initialized data"
    } else if n.starts_with(".bss") {
        "uninitialized data"
    } else {
        "unknown"
    }
}
fn summary(rows: Vec<(&str, u32, u32)>) -> Result<String> {
    let mut groups = BTreeMap::new();
    let mut all = vec![];
    for (n, a, len) in rows {
        let end = a.checked_add(len).ok_or("Section overflow")?;
        groups
            .entry(class(n))
            .or_insert_with(Vec::new)
            .push((a, end));
        all.push((a, end));
    }
    let mut s = format!(
        "Distinct section VMA bytes: {} (includes reservations)",
        union(all)
    );
    for (k, v) in groups {
        s += &format!("\n{k}: {} bytes", union(v));
    }
    s += "\nCategories are separate VMA views, not additive across aliases. No runtime heap, capacity or utilization inferred.";
    Ok(s)
}
pub fn elf(e: &Elf) -> Result<String> {
    let mut s = summary(
        e.sections
            .iter()
            .filter(|x| x.flags & 2 != 0 && x.size != 0)
            .map(|x| (x.name.as_str(), x.addr, x.size))
            .collect(),
    )?;
    for (label, filter) in [
        ("executable", 0),
        ("read-only data", 1),
        ("initialized writable data", 2),
        ("uninitialized/NOBITS", 3),
    ] {
        let ranges = e
            .sections
            .iter()
            .filter(|x| {
                x.flags & 2 != 0
                    && !x.name.contains("dummy")
                    && match filter {
                        0 => x.flags & 4 != 0,
                        1 => x.flags & 5 == 0 && x.kind != 8,
                        2 => x.flags & 5 == 1 && x.kind != 8,
                        _ => x.kind == 8,
                    }
            })
            .map(|x| (x.addr, x.addr + x.size))
            .collect();
        s += &format!("\nSection role {label}: {} bytes", union(ranges));
    }
    s += &format!(
        "\nPT_LOAD VMA union: {} bytes (separate view)",
        union(e.loads.iter().map(|(a, _, m, _)| (*a, a + m)).collect())
    );
    Ok(s)
}
pub fn map(b: &[u8]) -> Result<String> {
    let s = std::str::from_utf8(b)?;
    let mut rows = vec![];
    let (_, body) = s
        .split_once("Linker script and memory map")
        .ok_or("Unsupported map (expected GNU ld output section table)")?;
    for l in body.lines().filter(|l| l.starts_with('.')) {
        let mut t = l.split_whitespace();
        let n = t.next().unwrap();
        let (Some(a), Some(z)) = (t.next(), t.next()) else {
            continue;
        };
        let parse = |v: &str| u32::from_str_radix(v.strip_prefix("0x").unwrap_or(""), 16);
        if let (Ok(a), Ok(z)) = (parse(a), parse(z))
            && z > 0
            && !n.starts_with(".debug")
            && !n.starts_with(".comment")
        {
            rows.push((n, a, z));
        }
        if rows.len() > 4096 {
            return err("Map exceeds section bound");
        }
    }
    if rows.is_empty() {
        return err("No supported output section rows");
    };
    summary(rows)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overlapping_ranges() {
        assert_eq!(union(vec![(8, 16), (0, 10), (4, 6)]), 16);
    }
    #[test]
    fn malformed_elf() {
        for n in 0..128 {
            assert!(Elf::parse(&vec![0; n]).is_err());
        }
    }
}
