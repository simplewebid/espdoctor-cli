use crate::error::{Result, err};
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::{env, fs, io::Write, path::PathBuf};
#[derive(Clone, Debug)]
pub struct Settings {
    pub baud: u32,
    pub duration: u64,
    pub color: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            baud: 115200,
            duration: 10,
            color: true,
        }
    }
}
pub fn duration(s: &str) -> Result<u64> {
    let n = s.parse()?;
    if matches!(n, 3 | 10 | 30 | 60) {
        Ok(n)
    } else {
        err("Duration must be 3, 10, 30 or 60 seconds")
    }
}
impl Settings {
    pub(crate) fn path() -> Result<PathBuf> {
        let root = env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| {
                env::var_os("HOME")
                    .map(|v| PathBuf::from(v).join(".config"))
                    .filter(|p| p.is_absolute())
            })
            .ok_or("No user configuration directory")?;
        Ok(root.join("espdoctor/settings.conf"))
    }
    pub fn set(&mut self, k: &str, v: &str) -> Result<()> {
        match k {
            "baud" => {
                let n = v.parse()?;
                if !matches!(
                    n,
                    1200 | 2400
                        | 4800
                        | 9600
                        | 19200
                        | 38400
                        | 57600
                        | 115200
                        | 230400
                        | 460800
                        | 921600
                ) {
                    return err("Unsupported monitor baud");
                }
                self.baud = n
            }
            "duration" => self.duration = duration(v)?,
            "color" => {
                self.color = match v {
                    "auto" => true,
                    "off" => false,
                    _ => return err("Color must be auto or off"),
                }
            }
            _ => return err("Unknown setting"),
        };
        Ok(())
    }
    pub fn load() -> Self {
        let read = || -> Result<Self> {
            use std::io::Read;
            let mut s = Self::default();
            let path = Self::path()?;
            match fs::symlink_metadata(&path) {
                Ok(m) if !m.is_file() => return err("Settings path is not a regular file"),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(s),
                Err(e) => return Err(e.into()),
                _ => (),
            }
            #[cfg(unix)]
            let f = match fs::OpenOptions::new()
                .read(true)
                .custom_flags(nix::libc::O_NOCTTY | nix::libc::O_NOFOLLOW | nix::libc::O_NONBLOCK)
                .open(path)
            {
                Ok(f) => f,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(s),
                Err(e) => return Err(e.into()),
            };
            #[cfg(windows)]
            let f = match fs::OpenOptions::new().read(true).open(path) {
                Ok(f) => f,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(s),
                Err(e) => return Err(e.into()),
            };
            if !f.metadata()?.is_file() {
                return err("Expected regular settings.conf");
            }
            let mut text = String::new();
            f.take(4097).read_to_string(&mut text)?;
            if text.len() > 4096 {
                return err("Settings too large");
            }
            for l in text.lines() {
                let (k, v) = l.split_once('=').ok_or("Invalid settings line")?;
                s.set(k, v)?
            }
            Ok(s)
        };
        read().unwrap_or_else(|e| {
            eprintln!("Settings ignored ({e}); using safe defaults.");
            Self::default()
        })
    }
    pub fn save(&self) -> Result<()> {
        let path = Self::path()?;
        fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        #[cfg(unix)]
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)?;
        #[cfg(windows)]
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        let result = (|| -> Result<()> {
            writeln!(
                f,
                "baud={}\nduration={}\ncolor={}",
                self.baud,
                self.duration,
                if self.color { "auto" } else { "off" }
            )?;
            f.sync_all()?;
            fs::rename(&tmp, path)?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_values_leave_safe_defaults() {
        let mut s = Settings::default();
        assert!(s.set("duration", "600").is_err());
        assert!(s.set("baud", "0").is_err());
        assert!(s.set("color", "always").is_err());
        assert_eq!(s.duration, 10);
        assert_eq!(s.baud, 115200);
        assert!(s.color);
        s.set("duration", "60").unwrap();
        assert_eq!(s.duration, 60)
    }
}
