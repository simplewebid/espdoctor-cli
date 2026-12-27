use super::{Port, verify};
use crate::error::Result;
use nix::{
    fcntl::{FlockArg, OFlag, flock},
    libc,
    sys::termios::*,
};
use std::{
    fs::{File, OpenOptions},
    os::{fd::AsRawFd, unix::fs::OpenOptionsExt},
};
pub struct Reader {
    pub file: File,
    original: Termios,
}
impl Drop for Reader {
    fn drop(&mut self) {
        let _ = tcsetattr(self.file.as_raw_fd(), SetArg::TCSANOW, &self.original);
    }
}
pub fn open(p: &Port, baud: u32) -> Result<Reader> {
    configured(p, baud, false)
}
/// Only the explicitly consented agent session may open a writable descriptor.
pub fn open_agent(p: &Port) -> Result<Reader> {
    configured(p, 115200, true)
}
fn configured(p: &Port, baud: u32, writable: bool) -> Result<Reader> {
    use BaudRate::*;
    let rate = match baud {
        1200 => B1200,
        2400 => B2400,
        4800 => B4800,
        9600 => B9600,
        19200 => B19200,
        38400 => B38400,
        57600 => B57600,
        115200 => B115200,
        230400 => B230400,
        460800 => B460800,
        921600 => B921600,
        _ => return Err("Unsupported monitor baud; see README".into()),
    };
    verify(p)?;
    let file = OpenOptions::new()
        .read(true)
        .write(writable)
        .custom_flags((OFlag::O_NOCTTY | OFlag::O_NONBLOCK | OFlag::O_NOFOLLOW).bits())
        .open(&p.path).map_err(|e|format!("Cannot open selected endpoint ({e}); run detect and check device access permissions"))?;
    let fd = file.as_raw_fd();
    flock(fd, FlockArg::LockExclusiveNonblock)
        .map_err(|e| format!("Cannot lock port ({e}); close other serial clients"))?;
    // TIOCEXCL blocks subsequent unprivileged opens. It cannot evict earlier clients.
    if unsafe { libc::ioctl(fd, libc::TIOCEXCL) } < 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    let original = tcgetattr(fd)?;
    let mut raw = original.clone();
    cfmakeraw(&mut raw);
    raw.control_flags
        .remove(ControlFlags::CSTOPB | ControlFlags::CRTSCTS);
    raw.control_flags
        .insert(ControlFlags::CREAD | ControlFlags::CLOCAL);
    cfsetspeed(&mut raw, rate)?;
    tcsetattr(fd, SetArg::TCSANOW, &raw)?;
    Ok(Reader { file, original })
}
