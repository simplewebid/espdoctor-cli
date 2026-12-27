//! Private PTY pair: no user-supplied path, physical discovery, or fallback.
use super::{
    json::{J, parse},
    options::{Bus, Opt},
    protocol::CAPS,
    session_with_approval,
};
use crate::{
    diagnostics::models::Report,
    error::{Result, err},
};
use nix::{
    pty::openpty,
    sys::termios::{SetArg, cfmakeraw, tcgetattr, tcsetattr},
};
use std::{
    fs::File,
    io::{Read, Write},
    os::fd::FromRawFd,
    time::Duration,
};
pub const MARK: &str = "SIMULATED DEVICE — NOT A PHYSICAL HARDWARE MEASUREMENT";
const SCENARIOS: &[(&str, &str)] = &[
    ("healthy", "info"),
    ("i2c-missing", "sensor-test"),
    ("sensor-mismatch", "sensor-test"),
    ("low-memory", "memory"),
    ("unsupported-command", "sensor-test"),
    ("noisy-serial", "info"),
    ("disconnection", "info"),
    ("timeout", "info"),
];
const SYS: &str = r#"{"family":"ESP32-S3","sdk":"synthetic","cores":2,"revision":1,"cpu_mhz":240,"uptime_ms":12345,"reset_reason":1}"#;
struct Device<'a> {
    scenario: &'a str,
    last: u64,
    greeted: bool,
}
impl Device<'_> {
    fn caps(&self, extended: bool) -> String {
        let names = CAPS
            .iter()
            .filter(|&&v| {
                (extended || !matches!(v, "gpio_input" | "i2c_clock"))
                    && !(self.scenario == "unsupported-command" && v == "sensor_test")
            })
            .map(|v| format!("\"{v}\""))
            .collect::<Vec<_>>();
        format!("[{}]", names.join(","))
    }
    fn reply(&mut self, j: &J) -> Result<String> {
        j.keys(&["protocol", "request_id", "command", "params"])?;
        let id = j.field("request_id")?.num()?;
        if j.field("protocol")?.num()? != 1 || !(1..=u64::from(u32::MAX)).contains(&id) {
            return err("invalid_request");
        };
        let cmd = j.field("command")?.text()?;
        let p = j.field("params")?;
        if id == self.last || (cmd != "HELLO" && id < self.last) {
            return err("duplicate_request");
        };
        if cmd != "HELLO" && !self.greeted {
            return err("hello_required");
        };
        self.last = id;
        if !matches!(cmd, "I2C_SCAN" | "SENSOR_TEST" | "GPIO_INPUT") {
            p.keys(&[])?;
        }
        let value = match cmd {
            "HELLO" => {
                self.greeted = true;
                format!(
                    r#"{{"agent":"ESPDOCTOR","family":"ESP32-S3","firmware_version":"0.6.0","capabilities":{}}}"#,
                    self.caps(false)
                )
            }
            "CAPABILITIES" => format!(r#"{{"capabilities":{}}}"#, self.caps(true)),
            "PING" => r#"{"pong":true}"#.into(),
            "SYSTEM_INFO" => SYS.into(),
            "MEMORY_INFO" => {
                let free = if self.scenario == "low-memory" {
                    256
                } else {
                    65536
                };
                format!(
                    r#"{{"heap_total":131072,"heap_free":{free},"heap_min":128,"heap_largest":{},"psram_free":0,"psram_usable":0,"flash_reported":8388608}}"#,
                    free / 2
                )
            }
            "GPIO_INPUT" => {
                p.keys(&["pin"])?;
                let pin = u8::try_from(p.field("pin")?.num()?)?;
                if !Bus::pin("ESP32-S3", pin) {
                    return err("invalid_params");
                };
                format!(r#"{{"pin":{pin},"last":1,"elapsed_ms":100,"samples":21,"transitions":2}}"#)
            }
            "I2C_SCAN" | "SENSOR_TEST" => {
                let mut keys = vec!["sda", "scl"];
                if let Ok(hz) = p.field("hz") {
                    keys.push("hz");
                    if !matches!(hz.num()?, 100000 | 400000) {
                        return err("invalid_params");
                    }
                }
                let test = cmd == "SENSOR_TEST";
                if test {
                    keys.extend(["sensor", "address"])
                }
                p.keys(&keys)?;
                if !Bus::pins(
                    "ESP32-S3",
                    p.field("sda")?.num()?.try_into()?,
                    p.field("scl")?.num()?.try_into()?,
                ) {
                    return err("invalid_params");
                };
                let missing = self.scenario == "i2c-missing";
                if !test {
                    format!(r#"{{"acks":[{}]}}"#, if missing { "104" } else { "60,104" })
                } else {
                    if self.scenario == "unsupported-command" {
                        return err("unknown_command");
                    };
                    let a = p.field("address")?.num()?;
                    let sensor = p.field("sensor")?.text()?;
                    if !matches!((sensor, a), ("ssd1306", 60 | 61) | ("mpu6050", 104 | 105)) {
                        return err("invalid_params");
                    };
                    let ack = a == 104 || a == 60 && !missing;
                    let identity = if ack && sensor == "mpu6050" {
                        if self.scenario == "sensor-mismatch" {
                            "112"
                        } else {
                            "104"
                        }
                    } else {
                        "null"
                    };
                    format!(r#"{{"address":{a},"ack":{ack},"identity":{identity}}}"#)
                }
            }
            _ => return err("unknown_command"),
        };
        Ok(format!(
            r#"{{"protocol":1,"request_id":{id},"status":"ok","result":{value}}}"#
        ))
    }
}
fn serve(mut f: File, scenario: &str) -> std::io::Result<()> {
    if scenario == "noisy-serial" {
        f.write_all(b"ROM boot\n{not-json}\n\xff\xfe\n")?;
    }
    f.write_all(b"{\"event\":\"ESPDOCTOR_AGENT_READY\",\"protocol\":1}\n")?;
    let mut d = Device {
        scenario,
        last: 0,
        greeted: false,
    };
    let mut line = Vec::new();
    let mut buf = [0; 128];
    let mut discard = false;
    loop {
        let n = match f.read(&mut buf) {
            Ok(n) => n,
            Err(e) if e.raw_os_error() == Some(nix::libc::EIO) => return Ok(()),
            Err(e) => return Err(e),
        };
        if n == 0 {
            return Ok(());
        };
        for &b in &buf[..n] {
            if b != b'\n' {
                if line.len() < 384 {
                    line.push(b)
                } else {
                    discard = true
                }
                continue;
            }
            let parsed = parse(&line);
            let id = parsed
                .as_ref()
                .ok()
                .and_then(|j| j.field("request_id").ok()?.num().ok())
                .unwrap_or(0);
            let cmd = parsed
                .as_ref()
                .ok()
                .and_then(|j| j.field("command").ok()?.text().ok());
            if !matches!(cmd, Some("HELLO" | "CAPABILITIES")) {
                if scenario == "disconnection" {
                    return Ok(());
                }
                if scenario == "timeout" {
                    line.clear();
                    discard = false;
                    continue;
                }
            }
            let reply=(if discard{err("invalid_request")}else{parsed.and_then(|j|d.reply(&j))}).unwrap_or_else(|e|{let code=match e.to_string().as_str(){"duplicate_request"=>"duplicate_request","hello_required"=>"hello_required","unknown_command"=>"unknown_command",_=>"invalid_params"};format!(r#"{{"protocol":1,"request_id":{id},"status":"error","error":{{"code":"{code}"}}}}"#)});
            line.clear();
            discard = false;
            if scenario == "noisy-serial" {
                let (a, b) = reply.split_at(reply.len() / 2);
                f.write_all(a.as_bytes())?;
                std::thread::sleep(Duration::from_millis(5));
                writeln!(f, "{b}")?
            } else {
                writeln!(f, "{reply}")?
            }
        }
    }
}
fn exchange(name: &str, o: &Opt) -> Result<Report> {
    let pair = openpty(None, None)?;
    // openpty transfers ownership of these two distinct fds to the caller.
    let (master, mut slave) = unsafe {
        (
            File::from_raw_fd(pair.master),
            File::from_raw_fd(pair.slave),
        )
    };
    let mut t = tcgetattr(pair.slave)?;
    cfmakeraw(&mut t);
    tcsetattr(pair.slave, SetArg::TCSANOW, &t)?;
    std::thread::scope(|scope| {
        let worker = scope.spawn(move || serve(master, name));
        let result = session_with_approval(&mut slave, o, Duration::from_secs(2), |_, _| Ok(()));
        drop(slave);
        worker.join().map_err(|_| "Simulator worker stopped")??;
        let mut r = result?;
        r.scenario = Some(name.into());
        r.port = None;
        for (source, _) in &mut r.sections {
            if *source == "USER-REPORTED WIRING" {
                *source = "SYNTHETIC FIXTURE WIRING";
            }
        }
        r.sections.insert(0, ("PROVENANCE", MARK.into()));
        Ok(r)
    })
}
pub fn run(args: &[String], last: &mut Option<Report>) -> Result<()> {
    println!("{MARK}");
    if args == ["list"] {
        for (s, op) in SCENARIOS {
            println!("{s}: {op}")
        }
        return Ok(());
    }
    let [run, flag, name, rest @ ..] = args else {
        return err("simulate run --scenario NAME [--operation OP] [--report FILE]");
    };
    if run != "run" || flag != "--scenario" {
        return err("Expected run --scenario NAME");
    };
    let (_, default) = SCENARIOS
        .iter()
        .find(|(s, _)| s == name)
        .ok_or("Unknown scenario")?;
    let (op, rest) = match rest {
        [f, v, r @ ..] if f == "--operation" => (v.as_str(), r),
        _ => (*default, rest),
    };
    if !matches!(
        op,
        "connect" | "info" | "memory" | "sensor-test" | "i2c-scan" | "gpio-input"
    ) {
        return err("Unsupported simulation operation");
    }
    let mut argv = vec![op.into(), "--port".into(), "/dev/virtual".into()];
    if matches!(op, "sensor-test" | "i2c-scan" | "gpio-input") {
        argv.extend(["--family".into(), "esp32-s3".into()]);
        if op == "gpio-input" {
            argv.extend(["--pin".into(), "8".into()])
        } else {
            argv.extend(["--sda".into(), "8".into(), "--scl".into(), "9".into()]);
            if op == "sensor-test" {
                let (s, a) = if name == "sensor-mismatch" {
                    ("mpu6050", "0x68")
                } else {
                    ("ssd1306", "0x3c")
                };
                argv.extend(["--sensor".into(), s.into(), "--address".into(), a.into()]);
            }
        }
    }
    if !rest
        .chunks(2)
        .all(|p| p.len() == 2 && matches!(p[0].as_str(), "--report" | "--hz" | "--repeat"))
    {
        return err("Unexpected simulation option; physical port selection is not supported");
    };
    argv.extend_from_slice(rest);
    let o = Opt::parse(&argv)?;
    let r = exchange(name, &o).map_err(|e| format!("{MARK}: {name}: {e}"))?;
    print!("{}", crate::reports::text::terminal(&r));
    if let Some(path) = o.report {
        crate::reports::export(&r, path.as_ref())?;
    }
    *last = Some(r);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeated_id_rejected_before_operation() {
        let mut d = Device {
            scenario: "healthy",
            last: 10,
            greeted: true,
        };
        let j =
            parse(br#"{"protocol":1,"request_id":10,"command":"GPIO_INPUT","params":{"pin":8}}"#)
                .unwrap();
        assert_eq!(d.reply(&j).unwrap_err().to_string(), "duplicate_request");
    }
}
