use super::*;
use json::{J, parse};
use nix::{
    poll::{PollFd, PollFlags, poll},
    pty::openpty,
    sys::termios::{SetArg, cfmakeraw, tcgetattr, tcsetattr},
};
use std::{
    fs::File,
    io::{BufRead, BufReader, Write},
    os::fd::{AsRawFd, FromRawFd},
};
fn j(s: &str) -> J {
    parse(s.as_bytes()).unwrap()
}
fn opts(s: &str) -> Result<Opt> {
    Opt::parse(&s.split_whitespace().map(String::from).collect::<Vec<_>>())
}
const HELLO: &str = r#"{"agent":"ESPDOCTOR","family":"ESP32-S3","firmware_version":"0.5.0","capabilities":["memory_info"]}"#;
const MEMORY: &str = r#"{"heap_total":128,"heap_free":96,"heap_min":64,"heap_largest":32,"psram_free":0,"psram_usable":0,"flash_reported":8388608}"#;
fn pair() -> (File, File) {
    let p = openpty(None, None).unwrap();
    let mut t = tcgetattr(p.slave).unwrap();
    cfmakeraw(&mut t);
    tcsetattr(p.slave, SetArg::TCSANOW, &t).unwrap(); // Two owned descriptors returned by openpty, each converted exactly once.
    unsafe { (File::from_raw_fd(p.master), File::from_raw_fd(p.slave)) }
}
#[test]
fn pty_session_and_export() {
    let (mut master, mut slave) = pair();
    std::thread::scope(|scope| {
        let (done, wait) = std::sync::mpsc::channel();
        scope.spawn(move || {
            let mut read = BufReader::new(master.try_clone().unwrap());
            master
                .write_all(b"ROM boot\r\n{\"event\":\"ESPDOCTOR_AGENT_READY\",\"protocol\":1}\r\n")
                .unwrap();
            let mut prev = 0;
            for (cmd, result) in [("HELLO", HELLO), ("MEMORY_INFO", MEMORY)] {
                let mut line = String::new();
                assert_eq!(
                    poll(
                        &mut [PollFd::new(master.as_raw_fd(), PollFlags::POLLIN)],
                        2000
                    )
                    .unwrap(),
                    1
                );
                read.read_line(&mut line).unwrap();
                let req = j(line.trim());
                req.keys(&["protocol", "request_id", "command", "params"])
                    .unwrap();
                req.field("params").unwrap().keys(&[]).unwrap();
                assert_eq!(req.field("command").unwrap().text().unwrap(), cmd);
                let id = req.field("request_id").unwrap().num().unwrap();
                assert!(id > prev);
                prev = id;
                write!(master, "{{\"protocol\":1,\"request_id\":{id},").unwrap();
                writeln!(master, "\"status\":\"ok\",\"result\":{result}}}").unwrap();
            }
            let _ = wait.recv_timeout(Duration::from_secs(2));
        });
        let r = session(
            &mut slave,
            &opts("memory --port /dev/test").unwrap(),
            Duration::from_secs(2),
        )
        .unwrap();
        done.send(()).unwrap();
        assert!(r.bytes > 0);
        assert!(crate::reports::text::render(&r).contains("heap_free: 96"));
        let export = crate::reports::json::render(&r);
        assert!(
            export.contains("\"protocol\":1")
                && export.contains("\"firmware_version\":\"0.5.0\"")
                && !export.contains("/dev/test")
        );
    });
}
#[test]
fn pty_ordinary_firmware_timeout_never_transmits() {
    let (mut master, mut slave) = pair();
    writeln!(master, "ERROR: SSD1306 not detected at 0x3C").unwrap();
    let e = session(
        &mut slave,
        &opts("info --port /dev/test").unwrap(),
        Duration::from_millis(60),
    )
    .unwrap_err();
    assert!(
        e.to_string()
            .contains("Compatible ESPDOCTOR diagnostic firmware not detected.")
    );
    assert_eq!(
        poll(&mut [PollFd::new(master.as_raw_fd(), PollFlags::POLLIN)], 0).unwrap(),
        0
    );
}
#[test]
fn pty_hangup_and_oversize() {
    let (mut m, mut s) = pair();
    m.write_all(&[b'x'; 1025]).unwrap();
    let mut l = Link::new(&mut s).unwrap();
    assert!(
        l.announcement(Duration::from_secs(1))
            .unwrap_err()
            .to_string()
            .contains("Oversized")
    );
    drop(m);
    assert!(
        Link::new(&mut s)
            .unwrap()
            .announcement(Duration::from_secs(1))
            .is_err()
    );
}
#[test]
fn malformed_frames() {
    for b in [
        b"{}x".as_slice(),
        b"{\"x\":1,\"x\":2}",
        b"-1",
        b"01",
        b"{",
        b"18446744073709551616",
        b"[[[[[[]]]]]]",
        b"\xff",
    ] {
        assert!(parse(b).is_err())
    }
    assert!(parse(&[b'x'; 1025]).is_err());
}
#[test]
fn correlated_envelopes() {
    let good = r#"{"protocol":1,"request_id":7,"status":"ok","result":{}}"#;
    assert!(transport::response(j(good), 7).is_ok());
    for bad in [
        good.replace(":7", ":9"),
        good.replace(":1", ":2"),
        good.replace("{}", "[]"),
        good.replace("\"ok\"", "false"),
    ] {
        assert!(transport::response(j(&bad), 7).is_err())
    }
}
#[test]
fn claimed_identity_and_capabilities() {
    assert!(
        Agent::hello(&j(HELLO))
            .unwrap()
            .require("i2c_scan")
            .is_err()
    );
    for s in [
        HELLO.replace("ESPDOCTOR", "Arduino"),
        HELLO.replace("memory_info", "write_flash"),
        HELLO.replace("memory_info", "memory_info\",\"memory_info"),
        HELLO.replace("ESP32-S3", "ESP8266"),
    ] {
        assert!(Agent::hello(&j(&s)).is_err())
    }
}
#[test]
fn gpio_and_consent_scope() {
    let base = "sensor-test --port /dev/test --family esp32-s3 --sda 8 --scl 9 --sensor mpu6050 --address 0x69";
    assert!(opts(base).is_ok());
    for s in [
        base.replace("--scl 9", "--scl 8"),
        base.replace("--sda 8", "--sda 33"),
        base.replace("esp32-s3", "esp32"),
        base.replace("0x69", "0x50"),
        base.replace("mpu6050", "relay"),
        "info --port /dev/test --allow-reset".into(),
    ] {
        assert!(opts(&s).is_err())
    }
}
#[test]
fn peripheral_evidence() {
    assert!(
        protocol::scan(&j(r#"{"acks":[]}"#))
            .unwrap()
            .contains("inconclusive")
    );
    assert!(
        protocol::scan(&j(r#"{"acks":[60,104]}"#))
            .unwrap()
            .contains("other device")
    );
    assert!(protocol::scan(&j(r#"{"acks":[80]}"#)).is_err());
    let b=opts("sensor-test --port /dev/test --family esp32 --sda 21 --scl 22 --sensor mpu6050 --address 0x68").unwrap().bus.unwrap();
    assert!(
        protocol::sensor(&j(r#"{"address":104,"ack":true,"identity":104}"#), &b)
            .unwrap()
            .contains("not unique")
    );
    assert!(protocol::sensor(&j(r#"{"address":105,"ack":true,"identity":104}"#), &b).is_err());
}
#[test]
fn memory_bounds_and_unknowns() {
    assert!(protocol::memory(&j(MEMORY)).is_ok());
    for s in [
        MEMORY.replace(":96", ":999"),
        MEMORY.replace(":32", ":1000"),
        MEMORY.replace(":64", ":true"),
    ] {
        assert!(protocol::memory(&j(&s)).is_err())
    }
    assert!(
        protocol::memory(&j(&MEMORY.replace(":64", ":null")))
            .unwrap()
            .contains("Unknown")
    );
}

// Exercise the real session state machine, not just the option parser. Observe
// the wire before answering HELLO and again at the circuit approval boundary.
#[test]
fn pty_electrical_command_requires_handshake_and_circuit_consent() {
    for (valid, consent) in [(false, true), (true, false), (true, true)] {
        let (mut master, mut slave) = pair();
        let observer = master.try_clone().unwrap();
        let quiet = |f: &File| {
            assert_eq!(
                poll(&mut [PollFd::new(f.as_raw_fd(), PollFlags::POLLIN)], 0).unwrap(),
                0
            )
        };
        let options = opts("i2c-scan --port /dev/test --family esp32-s3 --sda 8 --scl 9").unwrap();
        std::thread::scope(|scope| {
            let (done, wait) = std::sync::mpsc::channel();
            scope.spawn(move || {
                master.write_all(b"{\"event\":\"ESPDOCTOR_AGENT_READY\",\"protocol\":1}\n").unwrap();
                let mut read=BufReader::new(master.try_clone().unwrap());
                let mut request=|| {let mut line=String::new();assert_eq!(poll(&mut [PollFd::new(read.get_ref().as_raw_fd(),PollFlags::POLLIN)],2000).unwrap(),1); read.read_line(&mut line).unwrap();j(line.trim())};
                let hello=request();assert_eq!(hello.field("command").unwrap().text().unwrap(),"HELLO");quiet(&master);
                let id=hello.field("request_id").unwrap().num().unwrap()+u64::from(!valid);
                writeln!(master,"{{\"protocol\":1,\"request_id\":{id},\"status\":\"ok\",\"result\":{}}}",HELLO.replace("memory_info","i2c_scan")).unwrap();
                if valid && consent {let scan=request();assert_eq!(scan.field("command").unwrap().text().unwrap(),"I2C_SCAN");assert_eq!(scan.field("params").unwrap(),&j(r#"{"sda":8,"scl":9}"#));let id=scan.field("request_id").unwrap().num().unwrap();writeln!(master,"{{\"protocol\":1,\"request_id\":{id},\"status\":\"ok\",\"result\":{{\"acks\":[60]}}}}").unwrap();}
                wait.recv_timeout(Duration::from_secs(4)).unwrap();quiet(&master);
            });
            let mut prompted = false;
            let result =
                session_with_approval(&mut slave, &options, Duration::from_secs(2), |flag, _| {
                    assert!(!flag);
                    quiet(&observer);
                    prompted = true;
                    if consent { Ok(()) } else { err("Denied") }
                });
            done.send(()).unwrap();
            assert_eq!(prompted, valid);
            assert_eq!(result.is_ok(), valid && consent);
            if let Ok(r) = result {
                for text in [
                    crate::reports::text::render(&r),
                    crate::reports::json::render(&r),
                ] {
                    for key in [
                        "HOST OBSERVATION",
                        "USER-REPORTED WIRING",
                        "ACTIVE PERIPHERAL RESPONSE",
                        "firmware_version",
                        "protocol",
                        "0x3C",
                    ] {
                        assert!(text.contains(key));
                    }
                }
            }
        });
    }
}
#[test]
fn pty_cancelled_session() {
    // Isolate the process-wide interrupt flag from parallel unit tests.
    const CHILD: &str = "ESPDOCTOR_CANCEL_TEST_CHILD";
    if std::env::var_os(CHILD).is_none() {
        assert!(
            std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "active::tests::pty_cancelled_session"])
                .env(CHILD, "1")
                .status()
                .unwrap()
                .success()
        );
        return;
    }
    let (m, mut s) = pair();
    let start = std::time::Instant::now();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(30));
            crate::interrupt(0);
        });
        let e = session(
            &mut s,
            &opts("info --port /dev/test").unwrap(),
            Duration::from_secs(6),
        )
        .unwrap_err();
        assert_eq!(e.to_string(), "Cancelled");
    });
    assert!(start.elapsed() < Duration::from_secs(2));
    assert_eq!(
        poll(&mut [PollFd::new(m.as_raw_fd(), PollFlags::POLLIN)], 0).unwrap(),
        0
    );
}
#[test]
fn restricted_gpio_and_clock() {
    for family in ["esp32", "esp32-s3"] {
        for pin in [0, 3, 19, 20, 34, 45, 48] {
            assert!(
                opts(&format!(
                    "gpio-input --port /dev/test --family {family} --pin {pin}"
                ))
                .is_err()
            );
        }
    }
    for tail in ["--hz 1000000", "--repeat 0", "--repeat 6"] {
        assert!(
            opts(&format!(
                "i2c-scan --port /dev/test --family esp32-s3 --sda 8 --scl 9 {tail}"
            ))
            .is_err()
        );
    }
}
