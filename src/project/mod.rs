pub mod correlation;
pub mod gpio;
mod scan;
use crate::{
    banner::safe,
    error::{Result, err},
};
use gpio::Family;
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::{
    fs::{File, OpenOptions},
    io::Read,
    os::{fd::AsRawFd, unix::fs::OpenOptionsExt},
};
#[derive(Default)]
pub struct Analysis {
    pub rows: Vec<String>,
    pub files: usize,
    roles: std::collections::BTreeMap<i32, Vec<&'static str>>,
}
impl Analysis {
    fn row(&mut self, file: &str, n: usize, msg: &str) -> Result<()> {
        if self.rows.len() >= 2048 {
            return err("Project exceeds 2048 observations; select a smaller source directory");
        }
        self.rows.push(format!("{file}:{n}: {msg}"));
        Ok(())
    }
    pub fn print(&self) {
        println!(
            "Static observations | {} files\n{}",
            self.files,
            self.rows.join("\n")
        );
        println!(
            "Verify the active build, module schematic and call paths. These are source observations, not measurements or proof of flashed firmware."
        );
    }
}
const SKIP: &[&str] = &[
    "build",
    "out",
    "dist",
    "target",
    "lib",
    "libs",
    "libraries",
    "vendor",
    "components_external",
    "managed_components",
    "dependencies",
    "libdeps",
    "CMakeFiles",
    "cache",
    "caches",
    "packages",
    "deps",
    "third_party",
    "external",
    "node_modules",
    "__pycache__",
    "cmake-build-debug",
    "cmake-build-release",
];
#[cfg(unix)]
fn open(p: &Path, dir: bool) -> Result<File> {
    #[cfg(unix)]
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(
            nix::libc::O_NOFOLLOW
                | nix::libc::O_NONBLOCK
                | nix::libc::O_NOCTTY
                | if dir { nix::libc::O_DIRECTORY } else { 0 },
        )
        .open(p)?;
    #[cfg(windows)]
    let file = OpenOptions::new().read(true).open(p)?;
    let _ = dir;
    Ok(file)
}
struct Walk {
    #[cfg(windows)]
    root: PathBuf,
    analysis: Analysis,
    entries: usize,
    bytes: usize,
    family: Option<Family>,
}
impl Walk {
    #[cfg(unix)]
    fn visit(&mut self, dir: File, rel: &Path, depth: usize) -> Result<()> {
        if depth > 16 {
            return err("Project depth exceeds 16");
        }
        let fdpath = PathBuf::from(format!("/proc/self/fd/{}", dir.as_raw_fd()));
        #[cfg(unix)]
        let iter = std::fs::read_dir(fdpath)?;
        let mut entries = Vec::new();
        for e in iter {
            self.entries += 1;
            if self.entries > 8192 {
                return err("Project exceeds entry limit");
            }
            entries.push(e?)
        }
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            if crate::stopped() {
                return err("Interrupted");
            }
            let name = e.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.')
                || SKIP.contains(&name.as_ref())
                || name.starts_with("cmake-build-")
            {
                continue;
            }
            let t = e.file_type()?;
            let child = rel.join(name.as_ref());
            if t.is_dir() {
                self.visit(open(&e.path(), true)?, &child, depth + 1)?
            } else if t.is_file()
                && (name == "platformio.ini"
                    || matches!(
                        child.extension().and_then(|s| s.to_str()),
                        Some("ino" | "c" | "h" | "cc" | "cpp" | "cxx" | "hpp" | "hh")
                    ))
            {
                let f = open(&e.path(), false)?;
                if !f.metadata()?.is_file() {
                    return err("Source changed during scan");
                }
                let mut data = Vec::new();
                f.take(262145).read_to_end(&mut data)?;
                self.bytes += data.len();
                if data.len() > 262144 || self.bytes > 8 * 1024 * 1024 {
                    return err("Source size limit exceeded (256 KiB/file, 8 MiB/project)");
                }
                self.analysis.files += 1;
                let path = safe(&child.display().to_string());
                if let Ok(text) = std::str::from_utf8(&data) {
                    if name == "platformio.ini" {
                        scan::ini(&mut self.analysis, &path, text)?
                    } else {
                        scan::source(&mut self.analysis, &path, text, self.family)?
                    }
                } else {
                    self.analysis
                        .row(&path, 1, "Unsupported source encoding; skipped")?
                }
            }
        }
        Ok(())
    }

    #[cfg(windows)]
    fn visit(&mut self, rel: &Path, depth: usize) -> Result<()> {
        if depth > 16 {
            return err("Project depth exceeds 16");
        }
        let mut entries = Vec::new();
        for entry in std::fs::read_dir(self.root.join(rel))? {
            self.entries += 1;
            if self.entries > 8192 {
                return err("Project exceeds entry limit");
            }
            entries.push(entry?);
        }
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            if crate::stopped() {
                return err("Interrupted");
            }
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.')
                || SKIP.contains(&name.as_ref())
                || name.starts_with("cmake-build-")
            {
                continue;
            }
            let type_info = entry.file_type()?;
            let child = rel.join(name.as_ref());
            if type_info.is_dir() {
                self.visit(&child, depth + 1)?;
            } else if type_info.is_file()
                && (name == "platformio.ini"
                    || matches!(
                        child.extension().and_then(|s| s.to_str()),
                        Some("ino" | "c" | "h" | "cc" | "cpp" | "cxx" | "hpp" | "hh")
                    ))
            {
                let mut data = std::fs::read(entry.path())?;
                if data.len() > 262144 || self.bytes + data.len() > 8 * 1024 * 1024 {
                    return err("Source size limit exceeded (256 KiB/file, 8 MiB/project)");
                }
                self.bytes += data.len();
                if data.len() > 262144 {
                    data.truncate(262144);
                }
                self.analysis.files += 1;
                let path = safe(&child.display().to_string());
                if let Ok(text) = std::str::from_utf8(&data) {
                    if name == "platformio.ini" {
                        scan::ini(&mut self.analysis, &path, text)?;
                    } else {
                        scan::source(&mut self.analysis, &path, text, self.family)?;
                    }
                } else {
                    self.analysis
                        .row(&path, 1, "Unsupported source encoding; skipped")?;
                }
            }
        }
        Ok(())
    }
}
pub fn analyze(root: &Path, family: Option<Family>) -> Result<Analysis> {
    let mut w = Walk {
        #[cfg(windows)]
        root: root.to_path_buf(),
        analysis: Analysis::default(),
        entries: 0,
        bytes: 0,
        family,
    };
    #[cfg(unix)]
    w.visit(open(root, true)?, Path::new(""), 0)?;
    #[cfg(windows)]
    w.visit(Path::new(""), 0)?;
    Ok(w.analysis)
}
#[cfg(all(unix, test))]
mod tests {
    use super::*;
    #[test]
    fn limited_arduino_rules() {
        let mut a = Analysis::default();
        scan::source(&mut a,"a.ino","#define PIN_SDA 8\nconstexpr int SDA = PIN_SDA;\nvoid setup() {\nWire.begin(SDA, 9);\nWire.begin(SDA, 9);\npinMode(8, OUTPUT);\nSerial.begin(115200);\n#if EXTERNAL\ndigitalWrite(12,HIGH);\n#endif\npinMode(findPin(), OUTPUT);\n}",Some(Family::S3)).unwrap();
        let s = a.rows.join("\n");
        assert!(s.contains("a.ino:4: Wire.begin I2C SDA = 8"));
        assert_eq!(s.matches("potential overlapping").count(), 1);
        assert!(s.contains("baud 115200"));
        assert!(s.contains("a.ino:9: digitalWrite GPIO output: unresolved"));
        assert!(s.contains("pinMode GPIO: unresolved"))
    }
    #[test]
    fn family_specific() {
        assert!(Family::Esp32.check(34, true).contains("input-only"));
        assert!(!Family::S3.check(34, true).contains("input-only"));
        assert!(Family::S3.check(22, false).contains("Invalid"));
        assert!(!Family::Esp32.check(22, false).contains("Invalid"));
        assert!(Family::S3.check(20, true).contains("USB"))
    }
    #[test]
    fn bounded_tree_skips_dependencies_and_symlinks() {
        use std::{fs, os::unix::fs::symlink};
        let root = std::env::temp_dir().join(format!("espdoctor-src-{}", std::process::id()));
        let dir = root.join("selected");
        fs::create_dir_all(dir.join(".pio")).unwrap();
        fs::write(root.join("outside.cpp"), "Serial.begin(123);").unwrap();
        symlink(root.join("outside.cpp"), dir.join("link.cpp")).unwrap();
        symlink(&root, dir.join("outside")).unwrap();
        fs::write(dir.join(".pio/ignore.cpp"), "Serial.begin(123);").unwrap();
        fs::write(dir.join("platformio.ini"),"[env:dev]\nmonitor_speed = 115200\nframework = arduino\nbuild_flags = SECRET\nextra_scripts = never.py").unwrap();
        let a = analyze(&dir, None).unwrap();
        assert_eq!(a.files, 1);
        assert_eq!(a.rows.len(), 2);
        assert!(a.rows.join(" ").contains("115200"));
        fs::remove_dir_all(root).unwrap()
    }
}
