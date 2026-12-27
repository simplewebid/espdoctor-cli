//! Frame raw bytes before decoding. Carry unfinished UTF-8 across reads and size boundaries.
use crate::diagnostics::models::Quality;
pub const LIMIT: usize = 1024;
pub fn frame(buf: &mut Vec<u8>, data: &[u8], mut emit: impl FnMut(&[u8], bool)) {
    for &b in data {
        if b == b'\n' {
            emit(buf.strip_suffix(b"\r").unwrap_or(buf), true);
            buf.clear()
        } else {
            buf.push(b);
            if buf.len() == LIMIT {
                let mut cut = buf.len();
                for n in 1..=3 {
                    let tail = &buf[buf.len() - n..];
                    if tail[0] >= 0xc2
                        && std::str::from_utf8(tail)
                            .is_err_and(|e| e.valid_up_to() == 0 && e.error_len().is_none())
                    {
                        cut -= n;
                        break;
                    }
                }
                emit(&buf[..cut], false);
                buf.drain(..cut);
            }
        }
    }
}
pub fn decode(raw: &[u8], complete: bool, q: &mut Quality) -> String {
    let mut errors = 0;
    let mut rest = raw;
    while let Err(e) = std::str::from_utf8(rest) {
        errors += 1;
        let Some(len) = e.error_len() else { break };
        rest = &rest[e.valid_up_to() + len..]
    }
    let controls = raw
        .iter()
        .filter(|&&b| b.is_ascii_control() && b != b'\t')
        .count() as u64;
    let text = String::from_utf8_lossy(raw);
    let unsafe_char = |c: char| {
        (c.is_control() && c != '\t') || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
    };
    let bad = errors > 0 || text.chars().any(unsafe_char);
    q.invalid += errors;
    q.controls += controls;
    if !complete {
        q.partial += 1
    } else if !bad && !text.trim().is_empty() {
        q.valid += 1
    }
    if bad {
        q.preview.extend(raw.iter().take(32 - q.preview.len()));
    }
    text.chars()
        .map(|c| if unsafe_char(c) { '�' } else { c })
        .collect()
}
