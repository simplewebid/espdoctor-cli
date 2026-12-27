pub mod esp;
pub mod serial;
#[cfg(unix)]
use crate::banner::safe;
use crate::error::Result;
#[cfg(unix)]
use std::fs;
use std::path::{Path, PathBuf};
#[derive(Debug, Clone, PartialEq)]
pub struct Port {
    pub path: PathBuf,
    pub origin: PathBuf,
    pub manufacturer: Option<String>,
    pub product: Option<String>,
    pub vid: String,
    pub pid: String,
    pub instance: Option<String>,
}
#[cfg(unix)]
fn attr(dir: &Path, name: &str) -> Option<String> {
    fs::read_to_string(dir.join(name))
        .ok()
        .map(|s| safe(s.trim()))
        .filter(|s| !s.is_empty())
}
#[cfg(unix)]
pub fn list() -> Result<Vec<Port>> {
    use std::fs;
    let mut ports = Vec::new();
    for entry in fs::read_dir("/sys/class/tty")? {
        let e = entry?;
        let Ok(origin) = e.path().join("device").canonicalize() else {
            continue;
        };
        for a in origin
            .ancestors()
            .take_while(|a| a.starts_with("/sys/devices"))
        {
            if !fs::read_link(a.join("subsystem")).is_ok_and(|s| s.ends_with("bus/usb")) {
                continue;
            }
            if let (Some(vid), Some(pid)) = (attr(a, "idVendor"), attr(a, "idProduct")) {
                ports.push(Port {
                    path: Path::new("/dev").join(e.file_name()),
                    manufacturer: attr(a, "manufacturer"),
                    product: attr(a, "product"),
                    instance: attr(a, "devnum"),
                    origin: origin.clone(),
                    vid,
                    pid,
                });
                break;
            }
        }
    }
    ports.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(ports)
}

#[cfg(windows)]
pub fn list() -> Result<Vec<Port>> {
    let mut ports = Vec::new();
    for port in
        serialport::available_ports().map_err(|e| format!("Cannot enumerate COM ports: {e}"))?
    {
        let (manufacturer, product, vid, pid, serial) = match port.port_type {
            serialport::SerialPortType::UsbPort(info) => (
                info.manufacturer,
                info.product,
                format!("{:04X}", info.vid),
                format!("{:04X}", info.pid),
                info.serial_number,
            ),
            _ => (None, None, "Unknown".into(), "Unknown".into(), None),
        };
        ports.push(Port {
            path: PathBuf::from(&port.port_name),
            origin: PathBuf::from(&port.port_name),
            manufacturer,
            product,
            vid,
            pid,
            instance: serial,
        });
    }
    ports.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(ports)
}
pub fn select<'a>(ports: &'a [Port], path: &str) -> Result<&'a Port> {
    ports
        .iter()
        .find(|p| p.path == Path::new(path))
        .ok_or_else(|| {
            "Not an enumerated USB serial endpoint (unplugged or wrong path). Run detect again."
                .into()
        })
}
pub fn verify(p: &Port) -> Result<()> {
    if !list()?.contains(p) {
        return Err("Device changed or disconnected; run detect and select again".into());
    }
    Ok(())
}
impl Port {
    pub fn show(&self) {
        println!(
            "{}\n  USB identity: {}:{}\n  Manufacturer: {}\n  Product: {}\n  Board model: Unknown",
            self.path.display(),
            self.vid,
            self.pid,
            self.manufacturer.as_deref().unwrap_or("Unknown"),
            self.product.as_deref().unwrap_or("Unknown")
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn synthetic_disconnected() {
        assert!(select(&[], "/dev/ttyUSB0").is_err())
    }
}
