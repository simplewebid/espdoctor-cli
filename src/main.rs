mod active;
mod banner;
mod cli;
mod debug;
mod device;
mod diagnostics;
mod doctor;
mod error;
mod firmware;
mod hardware;
mod menu;
mod monitor;
mod profiles;
mod project;
mod reports;
mod settings;
mod signals;
mod wiring;
use cli::{Action, Options};
use diagnostics::models::{Report, State};
use error::{Result, err};
#[cfg(unix)]
use nix::sys::signal::{self, SaFlags, SigAction, SigHandler, SigSet, Signal};
use std::{
    io::{self, IsTerminal},
    sync::atomic::{AtomicBool, Ordering},
};
static STOP: AtomicBool = AtomicBool::new(false);
#[cfg(unix)]
extern "C" fn interrupt(_: i32) {
    STOP.store(true, Ordering::Relaxed)
}
fn stopped() -> bool {
    STOP.load(Ordering::Relaxed)
}
fn interactive() -> bool {
    io::stdin().is_terminal() && io::stdout().is_terminal()
}
fn confirm(o: &Options) -> Result<()> {
    banner::warn(&format!(
        "Opening {} may reset the board. {}",
        o.port.as_deref().unwrap_or("Unknown"),
        if o.probe {
            "ROM identification enters the bootloader and requests a reset back to firmware."
        } else {
            "Monitoring changes host TTY settings but transmits no serial bytes."
        }
    ));
    if o.consent
        || (interactive() && menu::input("Continue on your own device? Type yes: ")? == "yes")
    {
        Ok(())
    } else {
        err("Not confirmed. No port opened. Scripts require --allow-reset.")
    }
}
fn present(mut r: Report, o: &Options, last: &mut Option<Report>) -> Result<()> {
    r.verbose = o.verbose;
    print!("{}", reports::text::terminal(&r));
    let failed = r.count(State::Fail) > 0;
    *last = Some(r);
    if let Some(path) = &o.report {
        reports::export(last.as_ref().unwrap(), path.as_ref())?
    }
    if failed {
        return err("Diagnostic completed with failed findings");
    }
    Ok(())
}
fn execute(
    o: Options,
    settings: &mut settings::Settings,
    last: &mut Option<Report>,
    selected: Option<&device::Port>,
) -> Result<()> {
    use Action::*;
    match o.action {
        SystemDoctor => return doctor::run(&o.subargs),
        Measurement => return signals::run(&o.subargs[0], &o.subargs[1..], last),
        Simulate if o.subargs.first().is_some_and(|s| s == "signal") => {
            return signals::run("virtual", &o.subargs[1..], last);
        }
        Embedded => return debug::run(&o.subargs[0], &o.subargs[1..], last),
        Firmware if o.subargs.first().is_some_and(|s| s == "inspect") => {
            return debug::run("image", &o.subargs[1..], last);
        }
        Simulate if o.subargs.first().is_some_and(|s| s == "crash") => {
            return debug::run("crash", &o.subargs[1..], last);
        }
        Active => return active::run(&o.subargs, selected, last),
        #[cfg(unix)]
        Simulate => return active::simulator::run(&o.subargs, last),
        #[cfg(windows)]
        Simulate => {
            return err(
                "Simulated device operations are not implemented as Windows hardware simulation in this build",
            );
        }
        Profiles => return profiles::run(&o.subargs),
        Firmware => return firmware::run(&o.subargs),
        Menu if interactive() => return menu::run(settings),
        Boards => {
            hardware::boards::show();
            return Ok(());
        }
        Components => {
            let parts = hardware::components::search(&o.term, &o.category, &o.protocol);
            if parts.is_empty() {
                println!("No matching components.")
            }
            for p in parts {
                println!("{} | {} | {}", p.name, p.group, p.protocol)
            }
            return Ok(());
        }
        Component => {
            hardware::components::get(&o.term)?.show();
            return Ok(());
        }
        Wiring => return present(wiring::run()?, &o, last),
        Doctor if !o.sample => {
            let a = project::analyze(
                o.project.as_deref().ok_or("Missing project")?.as_ref(),
                o.family,
            )?;
            let mut r = if let Some(log) = &o.log {
                diagnostics::engine::file(log.as_ref())?
            } else {
                Report::new("Static project analysis")
            };
            project::correlation::attach(&mut r, &a, &o);
            return present(r, &o, last);
        }
        Project => {
            project::analyze(
                o.project.as_deref().ok_or("Missing project")?.as_ref(),
                o.family,
            )?
            .print();
            return Ok(());
        }
        Gpio => {
            let family = o.family.ok_or("Missing family")?;
            let pin = o.pin.ok_or("Missing pin")?;
            println!(
                "{family:?} GPIO{pin} | output capability: {}\nChip-level guidance only. Verify the module schematic; no hardware accessed.",
                family.check(pin, true)
            );
            return Ok(());
        }
        Analyze => {
            return present(
                diagnostics::engine::file(o.log.as_deref().ok_or("Missing input")?.as_ref())?,
                &o,
                last,
            );
        }
        Menu => {
            banner::show();
            println!("{}", cli::HELP);
            return Ok(());
        }
        Help => {
            println!("{}", cli::HELP);
            return Ok(());
        }
        Version => {
            println!("espdoctor {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        _ => (),
    }
    let ports = device::list()?;
    if let Some(p) = selected
        && !ports.contains(p)
    {
        return err("Selected endpoint changed; select again");
    }
    if o.action == Detect {
        if ports.is_empty() {
            println!("No USB serial endpoints found.")
        }
        for p in ports {
            p.show();
            println!("  MCU: Unknown (not probed)")
        }
        return Ok(());
    }
    let p = o
        .port
        .as_ref()
        .map(|path| device::select(&ports, path))
        .transpose();
    if matches!(o.action, Diagnose | Live | Doctor) {
        let p = p.unwrap_or_default();
        if p.is_some() && (o.sample || o.probe || o.action == Live) {
            confirm(&o)?
        }
        let analysis = o
            .project
            .as_ref()
            .map(|dir| project::analyze(dir.as_ref(), o.family))
            .transpose()?;
        let mut r = diagnostics::run(p, ports.len(), &o);
        if let Some(a) = analysis {
            if o.action == Doctor {
                project::correlation::attach(&mut r, &a, &o);
            }

            r.notes.push("Selected source only; not verified as running firmware. Compare configured pins with physical wiring.".into());
            r.notes
                .extend(a.rows.into_iter().filter(|s| s.contains("Wire.begin")));
        }
        let prompt = o.action == Live && stopped() && interactive() && o.report.is_none();
        let result = present(r, &o, last);
        if prompt {
            STOP.store(false, Ordering::Relaxed);
            let exported = (|| -> Result<()> {
                let path = menu::input("Export session to new .json/.txt (blank skips): ")?;
                if !path.is_empty() {
                    reports::export(last.as_ref().unwrap(), path.as_ref())?
                }
                Ok(())
            })();
            if selected.is_none() {
                STOP.store(true, Ordering::Relaxed)
            }
            exported?;
        }
        return result;
    }
    let p = p?.ok_or("No port selected")?;
    if o.action == Info {
        p.show();
        println!(
            "  esptool: {}",
            if device::esp::tool().is_some() {
                "found on PATH"
            } else {
                "not found on PATH"
            }
        );
        if o.probe {
            confirm(&o)?;
            println!("  MCU: {}", device::esp::identify(p, o.baud)?)
        } else {
            println!("  MCU: Unknown (not probed)")
        }
    } else {
        confirm(&o)?;
        println!("Listening at {} baud; Ctrl+C to stop.", o.baud);
        if let Some(error) = monitor::listen(p, o.baud, monitor::Mode::Monitor, o.duration)?.error {
            return Err(error.into());
        }
    }
    Ok(())
}
fn main() {
    #[cfg(unix)]
    let action = SigAction::new(
        SigHandler::Handler(interrupt),
        SaFlags::empty(),
        SigSet::empty(),
    ); // Handler only updates a lock-free atomic; no allocation or I/O.
    #[cfg(windows)]
    let _ = STOP.swap(false, Ordering::Relaxed);
    let mut settings = settings::Settings::load();
    banner::COLOR.store(settings.color, Ordering::Relaxed);
    #[cfg(unix)]
    let result = unsafe { signal::sigaction(Signal::SIGINT, &action) }
        .map_err(Into::into)
        .and_then(|_| {
            let args = std::env::args_os()
                .skip(1)
                .map(|v| v.into_string().map_err(|_| "Arguments must be valid UTF-8"))
                .collect::<std::result::Result<Vec<_>, _>>()?;
            cli::parse_with(args, &settings)
        })
        .and_then(|o| execute(o, &mut settings, &mut None, None));
    #[cfg(windows)]
    let result = std::env::args_os()
        .skip(1)
        .map(|v| v.into_string().map_err(|_| "Arguments must be valid UTF-8"))
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(Into::into)
        .and_then(|args| cli::parse_with(args, &settings))
        .and_then(|o| execute(o, &mut settings, &mut None, None));
    if stopped() {
        eprintln!("Interrupted.");
        std::process::exit(130)
    }
    if let Err(e) = result {
        eprintln!(
            "{}: {}",
            banner::paint("Error", "31", io::stderr().is_terminal()),
            banner::safe(&e.to_string())
        );
        std::process::exit(1)
    }
}
