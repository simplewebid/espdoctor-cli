use super::json::{J, parse};
use crate::error::{Result, err};
#[cfg(unix)]
use nix::poll::{PollFd, PollFlags, poll};
#[cfg(unix)]
use std::os::fd::AsRawFd;
use std::{
    io::{Read, Write},
    time::{Duration, Instant},
};

#[cfg(unix)]
pub trait LinkIo: Read + Write + AsRawFd {}
#[cfg(unix)]
impl<T: Read + Write + AsRawFd> LinkIo for T {}
#[cfg(windows)]
pub trait LinkIo: Read + Write {}
#[cfg(windows)]
impl<T: Read + Write> LinkIo for T {}
pub const READY: &str = "ESPDOCTOR_AGENT_READY";
pub struct Link<'a, T: LinkIo> {
    file: &'a mut T,
    buf: Vec<u8>,
    id: u32,
    rx: u64,
}
impl<'a, T: LinkIo> Link<'a, T> {
    pub fn new(file: &'a mut T) -> Result<Self> {
        let mut seed = [0; 4];
        #[cfg(unix)]
        {
            std::fs::File::open("/dev/urandom")?.read_exact(&mut seed)?;
        }
        #[cfg(windows)]
        {
            let now = Instant::now().elapsed().as_nanos();
            seed.copy_from_slice(&(now as u32).to_ne_bytes());
        }
        Ok(Self {
            file,
            buf: vec![],
            rx: 0,
            id: u32::from_ne_bytes(seed) % 2_000_000_000 + 1,
        })
    }
    pub fn received(&self) -> u64 {
        self.rx
    }
    #[cfg(unix)]
    fn wait(&self, flag: PollFlags, t: Instant) -> Result<()> {
        loop {
            if crate::stopped() {
                return err("Cancelled");
            }
            if Instant::now() >= t {
                return err("transport.timeout: Agent response timeout");
            }
            let mut p = [PollFd::new(self.file.as_raw_fd(), flag)];
            match poll(&mut p, 50) {
                Err(nix::errno::Errno::EINTR) | Ok(0) => continue,
                Err(e) => return Err(e.into()),
                _ => (),
            }
            if p[0].revents().is_some_and(|f| f.contains(flag)) {
                return Ok(());
            }
            return err("transport.disconnected: Serial disconnected");
        }
    }
    #[cfg(windows)]
    fn wait(&self, _flag: u8, t: Instant) -> Result<()> {
        if crate::stopped() {
            return err("Cancelled");
        }
        if Instant::now() >= t {
            return err("transport.timeout: Agent response timeout");
        }
        std::thread::sleep(Duration::from_millis(10));
        Ok(())
    }
    fn line(&mut self, t: Instant) -> Result<Vec<u8>> {
        loop {
            if crate::stopped() {
                return err("Cancelled");
            }
            if Instant::now() >= t {
                return err("transport.timeout: Agent response timeout");
            }
            if let Some(n) = self.buf.iter().position(|&c| c == b'\n') {
                if n > 1024 {
                    return err("Oversized response");
                }
                let mut frame: Vec<_> = self.buf.drain(..=n).collect();
                frame.pop();
                return Ok(frame);
            }
            if self.buf.len() > 1024 {
                return err("Oversized response");
            }
            #[cfg(unix)]
            self.wait(PollFlags::POLLIN, t)?;
            #[cfg(windows)]
            self.wait(0, t)?;
            let mut bytes = [0; 256];
            match self.file.read(&mut bytes) {
                Ok(0) => return err("transport.disconnected: Serial disconnected"),
                Ok(n) => {
                    self.rx += n as u64;
                    self.buf.extend_from_slice(&bytes[..n])
                }
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted
                    ) =>
                {
                    continue;
                }
                Err(e) => return Err(e.into()),
            }
        }
    }
    pub fn announcement(&mut self, timeout: Duration) -> Result<()> {
        let t = Instant::now() + timeout;
        loop {
            if let Ok(j) = parse(&self.line(t)?)
                && beacon(&j)
            {
                return Ok(());
            }
        }
    }
    pub fn request(&mut self, cmd: &str, params: &str) -> Result<J> {
        self.id = self.id.checked_add(1).ok_or("Session ID exhausted")?;
        let msg = format!(
            "{{\"protocol\":1,\"request_id\":{},\"command\":\"{cmd}\",\"params\":{params}}}\n",
            self.id
        );
        let t = Instant::now() + Duration::from_secs(3);
        if msg.len() > 385 {
            return err("Request exceeds agent limit");
        }
        let mut bytes = msg.as_bytes();
        while !bytes.is_empty() {
            #[cfg(unix)]
            self.wait(PollFlags::POLLOUT, t)?;
            #[cfg(windows)]
            self.wait(0, t)?;
            match self.file.write(bytes) {
                Ok(0) => return err("transport.disconnected: Serial disconnected"),
                Ok(n) => bytes = &bytes[n..],
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted
                    ) =>
                {
                    continue;
                }
                Err(e) => return Err(e.into()),
            }
        }
        loop {
            let j = parse(&self.line(t)?).map_err(|e| format!("protocol.malformed: {e}"))?;
            if beacon(&j) {
                continue;
            }
            return response(j, self.id);
        }
    }
}
fn beacon(j: &J) -> bool {
    j.keys(&["protocol", "event"]).is_ok()
        && j.field("protocol").and_then(J::num).ok() == Some(1)
        && j.field("event").and_then(J::text).ok() == Some(READY)
}
pub fn response(j: J, id: u32) -> Result<J> {
    if j.field("protocol")?.num()? != 1 || j.field("request_id")?.num()? != u64::from(id) {
        return err("Protocol version or request ID mismatch");
    }
    match j.field("status")?.text()? {
        "ok" => {
            j.keys(&["protocol", "request_id", "status", "result"])?;
            let r = j.field("result")?;
            if !matches!(r, J::Obj(_)) {
                return err("Expected result object");
            }
            Ok(r.clone())
        }
        "error" => {
            j.keys(&["protocol", "request_id", "status", "error"])?;
            j.field("error")?.keys(&["code"])?;
            let code = j.field("error")?.field("code")?.text()?;
            Err(format!(
                "Agent rejected request: {}",
                match code {
                    "duplicate_request" | "bus_timeout" | "invalid_params" | "unknown_command"
                    | "bus_error" | "hello_required" | "invalid_request" => code,
                    _ => "unknown error",
                }
            )
            .into())
        }
        _ => err("Unexpected response status"),
    }
}
