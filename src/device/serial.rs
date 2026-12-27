use super::{Port, verify};
use crate::error::Result;

#[cfg(unix)]
use nix::{
    fcntl::{FlockArg, OFlag, flock},
    libc,
    sys::termios::*,
};
#[cfg(unix)]
use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    os::{fd::AsRawFd, unix::fs::OpenOptionsExt},
};

#[cfg(unix)]
pub struct Reader {
    pub file: File,
    original: Termios,
}
#[cfg(unix)]
impl AsRawFd for Reader {
    fn as_raw_fd(&self) -> std::os::fd::RawFd {
        self.file.as_raw_fd()
    }
}
#[cfg(unix)]
impl Drop for Reader {
    fn drop(&mut self) {
        let _ = tcsetattr(self.file.as_raw_fd(), SetArg::TCSANOW, &self.original);
    }
}
#[cfg(unix)]
impl Read for Reader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.file.read(buf)
    }
}
#[cfg(unix)]
impl Write for Reader {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.file.write(buf)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.file.flush()
    }
}

#[cfg(unix)]
pub fn open(p: &Port, baud: u32) -> Result<Reader> {
    configured(p, baud, false)
}
#[cfg(unix)]
pub fn open_agent(p: &Port) -> Result<Reader> {
    configured(p, 115200, true)
}
#[cfg(unix)]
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
        .open(&p.path)
        .map_err(|e| format!("Cannot open selected endpoint ({e}); run detect and check device access permissions"))?;
    let fd = file.as_raw_fd();
    flock(fd, FlockArg::LockExclusiveNonblock)
        .map_err(|e| format!("Cannot lock port ({e}); close other serial clients"))?;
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

#[cfg(windows)]
use std::io::{Read, Write};

#[cfg(windows)]
pub struct Reader {
    port: Box<dyn serialport::SerialPort>,
}

#[cfg(windows)]
impl Read for Reader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.port.read(buf)
    }
}

#[cfg(windows)]
impl Write for Reader {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.port.write(buf)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.port.flush()
    }
}

#[cfg(windows)]
pub fn open(p: &Port, baud: u32) -> Result<Reader> {
    configured(p, baud)
}

#[cfg(windows)]
pub fn open_agent(p: &Port) -> Result<Reader> {
    configured(p, 115200)
}

#[cfg(windows)]
fn configured(p: &Port, baud: u32) -> Result<Reader> {
    verify(p)?;
    if !matches!(
        baud,
        1200 | 2400 | 4800 | 9600 | 19200 | 38400 | 57600 | 115200 | 230400 | 460800 | 921600
    ) {
        return Err("Unsupported monitor baud; see README".into());
    }
    let mut port = serialport::new(p.path.to_string_lossy(), baud)
        .timeout(std::time::Duration::from_millis(100))
        .open()
        .map_err(|e| format!("Cannot open selected COM port ({e}); close other serial clients and check device access"))?;
    port.set_data_bits(serialport::DataBits::Eight)
        .map_err(|e| format!("Cannot configure COM data bits: {e}"))?;
    port.set_stop_bits(serialport::StopBits::One)
        .map_err(|e| format!("Cannot configure COM stop bits: {e}"))?;
    port.set_parity(serialport::Parity::None)
        .map_err(|e| format!("Cannot configure COM parity: {e}"))?;
    port.set_flow_control(serialport::FlowControl::None)
        .map_err(|e| format!("Cannot configure COM flow control: {e}"))?;
    Ok(Reader { port })
}
