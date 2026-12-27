use crate::diagnostics::{engine, models::Report};
use crate::{
    device::{Port, serial},
    error::Result,
    stopped,
};
#[cfg(unix)]
use nix::poll::{PollFd, PollFlags, poll};
use std::io::IsTerminal;
#[cfg(unix)]
use std::os::fd::AsRawFd;
use std::{
    io::{self, Read},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
pub struct Sample {
    pub bytes: u64,
    pub report: Report,
    pub error: Option<String>,
}
impl Default for Sample {
    fn default() -> Self {
        Self {
            bytes: 0,
            report: Report::new("Live serial capture"),
            error: None,
        }
    }
}
pub fn clock(ms: u128) -> String {
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        ms / 3600000 % 24,
        ms / 60000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}
mod decode;
#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Monitor,
    Capture,
    Armed,
    Manual,
    Live,
}
fn emit(raw: &[u8], complete: bool, s: &mut Sample, mode: Mode) {
    let q = s.report.quality.get_or_insert_with(Default::default);
    let line = decode::decode(raw, complete, q);
    if line.trim().is_empty() {
        return;
    }
    let before = s.report.findings.len();
    let known = engine::classify(&mut s.report, &line);
    let q = s.report.quality.as_mut().unwrap();
    if known {
        q.recognized += 1
    } else {
        q.unclassified += 1
    }
    {
        println!(
            "[{}] {line}",
            clock(
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis()
            )
        );
    }
    if mode != Mode::Monitor {
        for f in &s.report.findings[before..] {
            if matches!(
                f.status,
                crate::diagnostics::models::State::Warning
                    | crate::diagnostics::models::State::Fail
            ) {
                let (label, color) = f.status.style();
                println!(
                    "[{}] {}\nEvidence: {}\nNext: {}",
                    crate::banner::label(label, color),
                    f.title,
                    f.evidence,
                    f.actions
                );
            }
        }
    }
}
fn feed(buf: &mut Vec<u8>, data: &[u8], s: &mut Sample, mode: Mode) {
    s.bytes += data.len() as u64;
    decode::frame(buf, data, |raw, complete| emit(raw, complete, s, mode))
}
pub fn listen(p: &Port, baud: u32, mode: Mode, seconds: u64) -> Result<Sample> {
    if mode == Mode::Armed && !io::stdin().is_terminal() {
        return Err("--wait-start requires terminal input".into());
    }
    let mut reader = serial::open(p, baud)?;
    eprintln!(
        "READY | {} | {baud} baud, 8N1. If safe, press EN/RST manually now to observe startup.",
        p.path.display()
    );
    if mode == Mode::Manual {
        eprintln!("User-controlled capture. Press Ctrl+C to finish (or Enter in a terminal).")
    };
    if mode == Mode::Armed {
        eprintln!(
            "Collecting pre-countdown bytes now. Press Enter to start timer; Ctrl+C ends session."
        )
    }
    #[cfg(unix)]
    let sample = session(
        &mut reader.file,
        mode,
        matches!(mode, Mode::Capture | Mode::Armed).then(|| Duration::from_secs(seconds)),
        (mode == Mode::Armed || mode == Mode::Manual && io::stdin().is_terminal()).then_some(0),
    );
    #[cfg(windows)]
    let sample = session_windows(
        &mut reader,
        mode,
        matches!(mode, Mode::Capture | Mode::Armed).then(|| Duration::from_secs(seconds)),
        (mode == Mode::Armed || mode == Mode::Manual && io::stdin().is_terminal()).then_some(0),
    );
    sample
}
#[cfg(all(unix, test))]
fn read_stream(file: &mut std::fs::File, mode: Mode, limit: Option<Duration>) -> Result<Sample> {
    session(file, mode, limit, None)
}
#[cfg(unix)]
fn session(
    file: &mut std::fs::File,
    mode: Mode,
    limit: Option<Duration>,
    trigger: Option<i32>,
) -> Result<Sample> {
    let start = Instant::now();
    let mut buf = Vec::with_capacity(engine::LIMIT);
    let mut sample = Sample::default();
    let mut tick = None;
    let mut countdown = (mode != Mode::Armed).then_some(start);
    sample.report.quality = Some(Default::default());
    while !stopped() && countdown.zip(limit).is_none_or(|(t, d)| t.elapsed() < d) {
        let elapsed = countdown.unwrap_or(start).elapsed().as_secs();
        if countdown.is_some()
            && matches!(mode, Mode::Armed | Mode::Capture)
            && io::stderr().is_terminal()
            && tick != Some(elapsed)
        {
            eprint!(
                "\rRX {elapsed}/{}s  {} B  {} lines    ",
                limit.unwrap_or_default().as_secs(),
                sample.bytes,
                sample.report.quality.as_ref().unwrap().valid
            );
            tick = Some(elapsed)
        }
        let waiting = countdown.is_none();
        let mut fds = [
            PollFd::new(file.as_raw_fd(), PollFlags::POLLIN),
            PollFd::new(
                if waiting || mode == Mode::Manual {
                    trigger.unwrap_or(-1)
                } else {
                    -1
                },
                PollFlags::POLLIN,
            ),
        ];
        match poll(&mut fds, 100) {
            Err(nix::errno::Errno::EINTR) | Ok(0) => continue,
            Err(e) => {
                sample.error = Some(e.to_string());
                break;
            }
            _ => (),
        }
        if (waiting || mode == Mode::Manual) && fds[1].revents().is_some_and(|f| !f.is_empty()) {
            let mut key = [0; 64];
            let n = nix::unistd::read(trigger.unwrap(), &mut key)?;
            if n == 0 {
                sample.error = Some("Session control input closed".into());
                break;
            }
            if key[..n].contains(&b'\n') {
                if mode == Mode::Manual {
                    break;
                }
                countdown = Some(Instant::now());
                eprintln!("COUNTDOWN START | {} bytes already collected", sample.bytes);
            }
        }
        let flags = fds[0].revents().unwrap_or(PollFlags::POLLERR);
        if !flags.contains(PollFlags::POLLIN)
            && flags.intersects(PollFlags::POLLERR | PollFlags::POLLHUP | PollFlags::POLLNVAL)
        {
            sample.error = Some("Serial device disconnected or reported an I/O failure".into());
            break;
        }
        if flags.is_empty() {
            continue;
        }
        let mut chunk = [0; 512];
        match file.read(&mut chunk) {
            Ok(0) => {
                sample.error = Some("Serial endpoint disconnected/closed".into());
                break;
            }
            Ok(n) => {
                if countdown.is_none() {
                    sample.report.quality.as_mut().unwrap().pre_bytes += n as u64;
                    eprint!("[pre-countdown] ");
                }
                feed(&mut buf, &chunk[..n], &mut sample, mode)
            }
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ) =>
            {
                continue;
            }
            Err(e) => {
                sample.error = Some(e.to_string());
                break;
            }
        }
    }
    if !buf.is_empty() {
        emit(&buf, false, &mut sample, mode)
    }
    sample.report.elapsed_ms = Some(start.elapsed().as_millis());
    sample.report.bytes = sample.bytes;
    if tick.is_some() {
        eprintln!()
    }
    Ok(sample)
}

#[cfg(windows)]
fn session_windows(
    file: &mut serial::Reader,
    mode: Mode,
    limit: Option<Duration>,
    _trigger: Option<i32>,
) -> Result<Sample> {
    let start = Instant::now();
    let mut buf = Vec::with_capacity(engine::LIMIT);
    let mut sample = Sample::default();
    sample.report.quality = Some(Default::default());
    while !stopped() && limit.zip(Some(start)).is_none_or(|(d, t)| t.elapsed() < d) {
        let mut chunk = [0; 512];
        match file.read(&mut chunk) {
            Ok(0) => {
                sample.error = Some("Serial endpoint disconnected or closed".into());
                break;
            }
            Ok(n) => feed(&mut buf, &chunk[..n], &mut sample, mode),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                ) =>
            {
                continue;
            }
            Err(e) => {
                sample.error = Some(e.to_string());
                break;
            }
        }
    }
    if !buf.is_empty() {
        emit(&buf, false, &mut sample, mode);
    }
    sample.report.elapsed_ms = Some(start.elapsed().as_millis());
    sample.report.bytes = sample.bytes;
    Ok(sample)
}
#[cfg(all(unix, test))]
mod tests {
    use super::*;
    #[test]
    fn synthetic_pty_disconnect() {
        use std::{fs::File, os::fd::FromRawFd};
        let pair = nix::pty::openpty(None, None).unwrap();
        // openpty transfers ownership of two distinct file descriptors.
        let (master, mut slave) = unsafe {
            (
                File::from_raw_fd(pair.master),
                File::from_raw_fd(pair.slave),
            )
        };
        drop(master);
        let sample = read_stream(&mut slave, Mode::Capture, Some(Duration::from_secs(3))).unwrap();
        let error = sample.error.unwrap();
        assert!(error.to_string().contains("disconnected"));
    }
    #[test]
    fn synthetic_malformed_and_fragmented() {
        let mut b = Vec::new();
        let mut s = Sample::default();
        feed(&mut b, &[0xff; 4099], &mut s, Mode::Capture);
        assert_eq!(b.len(), 3);
        feed(&mut b, b"\x1bGuru Medi", &mut s, Mode::Capture);
        feed(&mut b, b"tation Error\r\n", &mut s, Mode::Capture);
        assert!(s.report.findings.iter().any(|f| f.id == "runtime.panic"));
        assert!(!crate::banner::safe("\x1b[2J").contains('\x1b'))
    }
}
#[cfg(test)]
mod time_tests {
    use super::*;
    #[test]
    fn utc_clock_wraps_at_midnight() {
        assert_eq!(clock(86_399_007), "23:59:59.007");
        assert_eq!(clock(86_400_000), "00:00:00.000")
    }
}
#[cfg(all(unix, test))]
mod regression {
    use super::*;
    use std::{fs::File, io::Write, os::fd::FromRawFd};
    fn replay(mode: Mode) -> Report {
        let pair = nix::pty::openpty(None, None).unwrap();
        let (mut master, mut slave) = unsafe {
            (
                File::from_raw_fd(pair.master),
                File::from_raw_fd(pair.slave),
            )
        };
        let mut attrs = nix::sys::termios::tcgetattr(slave.as_raw_fd()).unwrap();
        nix::sys::termios::cfmakeraw(&mut attrs);
        nix::sys::termios::tcsetattr(
            slave.as_raw_fd(),
            nix::sys::termios::SetArg::TCSANOW,
            &attrs,
        )
        .unwrap();
        master
            .write_all(include_bytes!("../../tests/fixtures/esp32s3-no-oled.log"))
            .unwrap();
        let sample = read_stream(&mut slave, mode, Some(Duration::from_millis(120))).unwrap();
        assert!(sample.error.is_none());
        sample.report
    }
    #[test]
    fn same_pty_stream_in_all_three_modes() {
        let capture = replay(Mode::Capture);
        for mode in [Mode::Monitor, Mode::Live] {
            let other = replay(mode);
            assert_eq!(capture.bytes, other.bytes);
            assert_eq!(capture.quality, other.quality);
            assert_eq!(capture.boot_info, other.boot_info);
            assert_eq!(capture.unknown, other.unknown);
            assert_eq!(
                capture
                    .findings
                    .iter()
                    .map(|f| (&f.evidence, f.id))
                    .collect::<Vec<_>>(),
                other
                    .findings
                    .iter()
                    .map(|f| (&f.evidence, f.id))
                    .collect::<Vec<_>>()
            );
        }
        let q = capture.quality.unwrap();
        assert_eq!((q.valid, q.recognized, q.unclassified), (10, 10, 0))
    }
    #[test]
    fn split_utf8_crlf_and_partial() {
        let mut b = vec![];
        let mut s = Sample::default();
        for chunk in [b"temp: \xc2".as_slice(), b"\xb0C\r", b"\npart"] {
            feed(&mut b, chunk, &mut s, Mode::Capture)
        }
        emit(&b, false, &mut s, Mode::Capture);
        let q = s.report.quality.unwrap();
        assert_eq!((q.valid, q.invalid, q.partial, q.controls), (1, 0, 1, 0));
        assert_eq!(
            s.report.unknown,
            vec![("temp: °C".into(), 1), ("part".into(), 1)]
        )
    }
    #[test]
    fn seven_unreadable_bytes_not_text() {
        let raw = b"R~\xffB\x01\xf0\x81";
        let mut s = Sample::default();
        let mut b = vec![];
        feed(&mut b, raw, &mut s, Mode::Capture);
        emit(&b, false, &mut s, Mode::Capture);
        let q = s.report.quality.as_ref().unwrap();
        assert_eq!(s.bytes, 7);
        assert_eq!(q.preview, raw);
        assert!(q.invalid > 0);
        assert_eq!((q.valid, q.controls, q.recognized), (0, 1, 0));
        s.report.verbose = true;
        assert!(crate::reports::text::render(&s.report).contains("Evidence inconclusive"))
    }
    #[test]
    fn live_repeats_do_not_create_new_events() {
        let mut s = Sample::default();
        let mut b = vec![];
        for _ in 0..5 {
            feed(
                &mut b,
                b"ERROR: SSD1306 not detected at 0x3C\r\n",
                &mut s,
                Mode::Live,
            )
        }
        assert_eq!(s.report.findings.len(), 1);
        assert_eq!(s.report.findings[0].count, 5);
        assert_eq!(s.report.quality.unwrap().recognized, 5)
    }
}
#[cfg(all(unix, test))]
mod workflow_tests {
    use super::*;
    use std::{
        fs::File,
        io::Write,
        os::{fd::OwnedFd, unix::net::UnixStream},
    };
    #[test]
    fn armed_preserves_bytes_before_countdown() {
        let (rx, mut writer) = UnixStream::pair().unwrap();
        let mut rx = File::from(OwnedFd::from(rx));
        let (keys, mut key_writer) = UnixStream::pair().unwrap();
        let payload = b"ERROR: SSD1306 not detected at 0x3C\n";
        writer.write_all(payload).unwrap();
        let expected = payload.len() as u64;
        let control = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(150));
            key_writer.write_all(b"\n").unwrap();
        });
        let s = session(
            &mut rx,
            Mode::Armed,
            Some(Duration::from_millis(20)),
            Some(keys.as_raw_fd()),
        )
        .unwrap();
        control.join().unwrap();
        assert_eq!(s.report.quality.as_ref().unwrap().pre_bytes, expected);
        assert_eq!(s.bytes, expected);
        assert_eq!(s.report.findings[0].id, "peripheral.ssd1306");
        assert!(s.error.is_none());
    }
    #[test]
    fn manual_enter_ends_silent_open_session() {
        let (rx, _writer) = UnixStream::pair().unwrap();
        let mut rx = File::from(OwnedFd::from(rx));
        let (keys, mut w) = UnixStream::pair().unwrap();
        w.write_all(b"\n").unwrap();
        let s = session(&mut rx, Mode::Manual, None, Some(keys.as_raw_fd())).unwrap();
        assert_eq!(s.bytes, 0);
        assert_eq!(s.report.quality.unwrap().recognized, 0);
        assert!(s.error.is_none());
    }
}
