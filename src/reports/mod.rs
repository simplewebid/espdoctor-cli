pub mod json;
pub mod text;
use crate::{
    diagnostics::models::Report,
    error::{Result, err},
};
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::{fs::OpenOptions, io::Write, path::Path};
pub fn export(r: &Report, path: &Path) -> Result<()> {
    let data = match path.extension().and_then(|x| x.to_str()) {
        Some("json") => json::render(r),
        Some("txt") => text::render(r),
        _ => return err("Choose a .txt or .json destination"),
    };
    #[cfg(unix)]
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    #[cfg(windows)]
    let mut f = OpenOptions::new().write(true).create_new(true).open(path)?;
    f.write_all(data.as_bytes())?;
    f.sync_all()?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn serialization_keeps_evidence_and_source() {
        let mut r = Report::new("Synthetic");
        crate::diagnostics::engine::observe(&mut r, "ERROR: \"custom\" \\ test");
        let j = json::render(&r);
        assert!(j.contains(r#""evidence":"ERROR: \"custom\" \\ test"#));
        assert!(j.contains("\"schema_version\":1"));
        let t = text::render(&r);
        assert!(t.contains("Main observed issue: Application reported an error"));
        assert!(t.contains("Source: Firmware log"))
    }
}
