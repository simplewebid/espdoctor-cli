mod json;
mod options;
mod protocol;
#[cfg(unix)]
pub mod simulator;
mod transport;
use crate::{
    device::{self, Port},
    diagnostics::models::Report,
    error::{Result, err},
    menu::input,
};
use options::Opt;
use protocol::Agent;
use std::time::{Duration, Instant};
#[cfg(unix)]
use std::{
    io::{Read, Write},
    os::fd::AsRawFd,
};
use transport::{Link, LinkIo};
fn approval(flag: bool, prompt: &str) -> Result<()> {
    eprintln!("{prompt}");
    if flag || crate::interactive() && input("Type yes to confirm: ")? == "yes" {
        Ok(())
    } else {
        err("Not confirmed; operation cancelled")
    }
}
pub fn run(args: &[String], selected: Option<&Port>, last: &mut Option<Report>) -> Result<()> {
    let o = Opt::parse(args)?;
    let ports = device::list()?;
    let p = device::select(&ports, &o.port)?;
    if selected.is_some_and(|s| s != p) {
        return err("Selected endpoint changed");
    }
    approval(
        o.consent,
        &format!(
            "Active request on {}. Confirm this is your device with the ESPDOCTOR agent. Opening may reset it; after announcement the host will transmit HELLO.",
            o.port
        ),
    )?;
    let mut tty = device::serial::open_agent(p)?;
    eprintln!("CONNECTED (compatibility unknown)");
    let result = session(&mut tty, &o, Duration::from_secs(6));
    drop(tty);
    eprintln!("DISCONNECTED");
    let mut r = result?;
    if let Some(bus) = &o.bus
        && let Some(id) = bus.sensor.as_deref()
    {
        crate::profiles::context(
            &mut r,
            id,
            &bus.family,
            o.project.as_deref(),
            o.log.as_deref(),
        )?;
    }
    print!("{}", crate::reports::text::terminal(&r));
    *last = Some(r);
    if let Some(path) = o.report {
        crate::reports::export(last.as_ref().unwrap(), path.as_ref())?
    }
    Ok(())
}
#[cfg(windows)]
fn session(file: &mut crate::device::serial::Reader, o: &Opt, timeout: Duration) -> Result<Report> {
    session_with_approval(file, o, timeout, approval)
}
#[cfg(windows)]
fn session_with_approval(
    file: &mut crate::device::serial::Reader,
    o: &Opt,
    timeout: Duration,
    confirm_circuit: impl FnOnce(bool, &str) -> Result<()>,
) -> Result<Report> {
    session_platform(file, o, timeout, confirm_circuit)
}
#[cfg(unix)]
fn session(file: &mut (impl Read + Write + AsRawFd), o: &Opt, timeout: Duration) -> Result<Report> {
    session_with_approval(file, o, timeout, approval)
}
#[cfg(unix)]
fn session_with_approval(
    file: &mut (impl Read + Write + AsRawFd),
    o: &Opt,
    timeout: Duration,
    confirm_circuit: impl FnOnce(bool, &str) -> Result<()>,
) -> Result<Report> {
    session_platform(file, o, timeout, confirm_circuit)
}
fn session_platform<T: LinkIo>(
    file: &mut T,
    o: &Opt,
    timeout: Duration,
    confirm_circuit: impl FnOnce(bool, &str) -> Result<()>,
) -> Result<Report> {
    let mut link = Link::new(file)?;
    let agent = (|| -> Result<Agent> {
        link.announcement(timeout)?;
        Agent::hello(&link.request("HELLO", "{}")?)
    })();
    if crate::stopped() {
        return err("Cancelled");
    }
    let mut agent=agent.map_err(|e|format!( "UNSUPPORTED FIRMWARE: Compatible ESPDOCTOR diagnostic firmware not detected. Use passive mode or firmware instructions. Detail: {e}"))?;
    if agent.caps.iter().any(|v| v == "capabilities") {
        let body = link.request("CAPABILITIES", "{}")?;
        body.keys(&["capabilities"])?;
        let caps = Agent::capabilities(&body)?;
        if !agent.caps.iter().all(|v| caps.contains(v)) {
            return err("Inconsistent capability negotiation");
        };
        agent.caps = caps;
    }
    if o.port != "/dev/virtual" {
        eprintln!("COMPATIBLE AGENT | {} {}", agent.family, agent.version);
    }
    let mut r = Report::new("Active diagnostic session");
    r.port = Some(o.port.clone());
    r.active_version = Some(agent.version.clone());
    r.baud = Some(115200);
    r.sections.push((
        "HOST OBSERVATION",
        "Matched v1 HELLO reply to fresh request ID.".into(),
    ));
    r.sections.push((
        "FIRMWARE-REPORTED IDENTITY",
        format!(
            "protocol: 1\nfirmware_version: {}\nfamily: {}\ncapabilities: {}",
            agent.version,
            agent.family,
            agent.caps.join(", ")
        ),
    ));
    match o.op.as_str() {
        "connect" => (),
        "info" => {
            agent.require("system_info")?;
            r.sections.push((
                "FIRMWARE-REPORTED SYSTEM",
                protocol::system(&link.request("SYSTEM_INFO", "{}")?, &agent.family)?,
            ))
        }
        "memory" => {
            agent.require("memory_info")?;
            r.sections.push((
                "FIRMWARE-REPORTED MEMORY (bytes)",
                protocol::memory(&link.request("MEMORY_INFO", "{}")?)?,
            ))
        }
        "gpio-input" => {
            agent.require("gpio_input")?;
            let (family, pin) = o.gpio.as_ref().ok_or("Missing GPIO selection")?;
            if family != &agent.family {
                return err("Selected family does not match agent");
            };
            confirm_circuit(
                o.circuit,
                &format!(
                    "Confirm GPIO{pin} on {family} is exposed, electrically safe, isolated from actuators, and suitable as a floating input (no pulls)."
                ),
            )?;
            let j = link.request("GPIO_INPUT", &format!("{{\"pin\":{pin}}}"))?;
            j.keys(&["pin", "last", "elapsed_ms", "samples", "transitions"])?;
            let n = |k: &str| j.field(k)?.num();
            let last = n("last")?;
            let dt = n("elapsed_ms")?;
            let transitions = n("transitions")?;
            if n("pin")? != u64::from(*pin)
                || last > 1
                || n("samples")? != 21
                || transitions > 20
                || !(100..=2500).contains(&dt)
            {
                return err("Invalid GPIO observation");
            };
            r.sections.push((
                "USER-REPORTED WIRING",
                format!("{family} GPIO{pin}, input only"),
            ));
            r.sections.push(("GPIO INPUT RESPONSE",format!("Last logic state {last}; {transitions} observed transitions in {dt} ms (21 samples). Edges between samples can be missed. Not voltage or continuity.")));
        }
        "monitor" => monitor(&agent, &mut link, &mut r, o.interval)?,
        _ => {
            let bus = o.bus.as_ref().ok_or("Missing wiring configuration")?;
            let scan = o.op == "i2c-scan";
            agent.require(if scan { "i2c_scan" } else { "sensor_test" })?;
            if agent.family != bus.family {
                return err("Selected family does not match agent");
            }
            let wiring = format!(
                "{} SDA={} SCL={} {}",
                bus.family,
                bus.sda,
                bus.scl,
                if scan {
                    "scan 0x3C/3D/68/69".into()
                } else {
                    format!(
                        "{} address 0x{:02X}",
                        bus.sensor.as_deref().unwrap(),
                        bus.address.unwrap()
                    )
                }
            );
            if o.hz.is_some() {
                agent.require("i2c_clock")?;
            }
            let wiring = format!(
                "{wiring}; {} Hz, {} observation(s)",
                o.hz.unwrap_or(100000),
                o.repeat
            );
            confirm_circuit(
                o.circuit,
                &format!(
                    "Active electrical communication: {wiring}. Confirm exact board routing, compatible pull-ups/levels, isolation from actuators, and intended responding devices."
                ),
            )?;
            r.profile = bus.sensor.clone();
            r.sections.push(("USER-REPORTED WIRING", wiring));
            let mut params = bus.params();
            if let Some(hz) = o.hz {
                params.pop();
                params.push_str(&format!(",\"hz\":{hz}}}"));
            }
            for i in 1..=o.repeat {
                let j = link.request(if scan { "I2C_SCAN" } else { "SENSOR_TEST" }, &params)?;
                let observed = if scan {
                    protocol::scan(&j)?
                } else {
                    protocol::sensor(&j, bus)?
                };
                r.sections.push((
                    "ACTIVE PERIPHERAL RESPONSE (via agent)",
                    format!("Observation {i}/{}: {observed}", o.repeat),
                ));
            }
            if let Some(id) = &r.profile {
                let part = crate::hardware::components::get(id)?;
                r.sections.push(("INTERPRETATION",format!("{}: an ACK is not identification. Possible causes of a missing response: disconnected component, address selection, pin mapping or supply. Next: {} Physical cause not established.",part.name,part.check)));
            }
        }
    }
    r.sections.push(("LIMITATIONS","Self-reported identity is not authentication or board identification. No voltage, wiring integrity, full memory or actuator test.".into()));
    r.bytes = link.received();
    Ok(r)
}
fn monitor<T: LinkIo>(
    agent: &Agent,
    link: &mut Link<'_, T>,
    r: &mut Report,
    interval: u64,
) -> Result<()> {
    agent.require("system_info")?;
    agent.require("memory_info")?;
    let mut prev = None;
    let mut count = 0;
    let mut latest = String::new();
    while !crate::stopped() {
        let sample = (|| -> Result<_> {
            let sys = link.request("SYSTEM_INFO", "{}")?;
            protocol::system(&sys, &agent.family)?;
            let mem = link.request("MEMORY_INFO", "{}")?;
            protocol::memory(&mem)?;
            Ok((sys, mem))
        })();
        let (sys, mem) = match sample {
            Ok(pair) => pair,
            Err(_) if crate::stopped() => break,
            Err(e) => {
                r.sections
                    .push(("COMMUNICATION STATUS", format!("Sampling stopped: {e}")));
                break;
            }
        };
        let n = |j: &json::J, k: &str| j.field(k).ok().and_then(|v| v.num().ok());
        let show = |n: Option<u64>| n.map_or("Unknown".into(), |v| v.to_string());
        let now = n(&sys, "uptime_ms");
        let free = n(&mem, "heap_free");
        let trend = match (prev, now, free) {
            (Some((t, f)), Some(t2), Some(f2)) if t2 >= t => format!(
                "heap delta {} bytes; no uptime decrease observed",
                i128::from(f2) - i128::from(f)
            ),
            (Some((t, _)), Some(t2), _) if t2 < t => {
                "uptime decreased; possible reset, new baseline".into()
            }
            _ => "no comparable sample".into(),
        };
        latest = format!(
            "reply OK | uptime {} ms | heap free {} | minimum {} | PSRAM free {} | reset reason {} | {trend}",
            show(now),
            show(free),
            show(n(&mem, "heap_min")),
            show(n(&mem, "psram_free")),
            show(n(&sys, "reset_reason"))
        );
        println!("{latest}");
        prev = now.zip(free);
        count += 1;
        let start = Instant::now();
        while !crate::stopped() && start.elapsed() < Duration::from_secs(interval) {
            std::thread::sleep(Duration::from_millis(100))
        }
    }
    r.sections.push((
        "FIRMWARE-REPORTED RUNTIME",
        format!("Completed samples: {count}. Last sample: {latest}"),
    ));
    Ok(())
}

#[cfg(test)]
#[cfg(unix)]
mod tests;
