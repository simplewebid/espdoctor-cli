use crate::{banner, cli, device, error::Result, execute, stopped};
use std::io::{self, Write};
pub fn input(prompt: &str) -> Result<String> {
    print!("{}", banner::label(prompt, "36"));
    io::stdout().flush()?;
    #[cfg(unix)]
    loop {
        if stopped() {
            return Err("Interrupted".into());
        }
        #[cfg(unix)]
        use nix::poll::{PollFd, PollFlags, poll};
        #[cfg(unix)]
        match poll(&mut [PollFd::new(0, PollFlags::POLLIN)], 100) {
            Ok(0) | Err(nix::errno::Errno::EINTR) => continue,
            Ok(_) => break,
            Err(e) => return Err(e.into()),
        }
    }
    #[cfg(windows)]
    if stopped() {
        return Err("Interrupted".into());
    }
    let mut s = String::new();
    if io::stdin().read_line(&mut s)? == 0 {
        return Err("End of input".into());
    }
    if s.len() > 4096
        || s.trim_end_matches(['\n', '\r'])
            .chars()
            .any(char::is_control)
    {
        return Err("Input contains control characters or exceeds 4096 bytes".into());
    }
    Ok(s.trim().into())
}
use crate::{diagnostics::models::Report, reports, settings::Settings};
fn forget_missing(current: &mut Option<device::Port>, ports: &[device::Port]) -> bool {
    if current.as_ref().is_some_and(|r| !ports.contains(r)) {
        *current = None;
        true
    } else {
        false
    }
}
fn choose(remembered: &mut Option<device::Port>) -> Result<Option<device::Port>> {
    let ports = device::list()?;
    if forget_missing(remembered, &ports) {
        banner::warn("Previous endpoint disconnected or changed; selection cleared.")
    }
    if ports.is_empty() {
        println!("No USB serial endpoints.");
        return Ok(None);
    }
    for (i, p) in ports.iter().enumerate() {
        println!(
            "[{}] {} - {}{}",
            i + 1,
            p.path.display(),
            p.product.as_deref().unwrap_or("Unknown"),
            if remembered.as_ref() == Some(p) {
                " (current)"
            } else {
                ""
            }
        )
    }
    println!("[0] Back");
    let v = input("Device number or /dev/path (Enter keeps current): ")?;
    if v == "0" {
        return Ok(None);
    }
    let p = if v.is_empty() {
        remembered.as_ref().ok_or("No current selection")?
    } else if let Ok(n) = v.parse::<usize>() {
        ports
            .get(n.checked_sub(1).ok_or("Invalid number")?)
            .ok_or("No such device number")?
    } else {
        device::select(&ports, &v)?
    };
    let p = p.clone();
    *remembered = Some(p.clone());
    Ok(Some(p))
}
fn configure(settings: &mut Settings) -> Result<()> {
    println!(
        "baud={} duration={} color={}",
        settings.baud,
        settings.duration,
        if settings.color { "auto" } else { "off" }
    );
    let k = input("Setting: baud / duration / color (blank returns): ")?;
    if k.is_empty() {
        return Ok(());
    }
    let mut new = settings.clone();
    new.set(&k, &input("Value: ")?)?;
    new.save()?;
    banner::COLOR.store(new.color, std::sync::atomic::Ordering::Relaxed);
    *settings = new;
    println!("Settings saved.");
    Ok(())
}
pub fn run(settings: &mut Settings) -> Result<()> {
    banner::show();
    let mut current: Option<device::Port> = None;
    let mut last: Option<Report> = None;
    while !stopped() {
        println!();
        println!(
            "Selected endpoint: {}",
            current.as_ref().map_or("none".into(), |p| banner::safe(
                &p.path.display().to_string()
            ))
        );
        for (group, items) in [
            (
                "DEVICE DIAGNOSTICS",
                &[
                    (1, "Detect Devices"),
                    (2, "Device Information"),
                    (3, "Smart Diagnostic"),
                    (4, "Live Diagnostic"),
                    (5, "Serial Monitor"),
                ][..],
            ),
            (
                "PROJECT & HARDWARE",
                &[
                    (11, "Project Diagnostic"),
                    (6, "Source Code Analyzer"),
                    (7, "GPIO Inspector"),
                    (8, "Board Database"),
                    (9, "Component Inspector"),
                    (10, "Wiring Assistant"),
                ],
            ),
            (
                "EMBEDDED DEBUGGING",
                &[(27, "Crash and artifact inspectors")],
            ),
            ("SIGNAL ANALYSIS", &[(28, "Signal, logic and power tools")]),
            (
                "ACTIVE DIAGNOSTICS",
                &[
                    (17, "Agent Diagnostics"),
                    (18, "System Information"),
                    (19, "Memory Inspector"),
                    (20, "I2C Inspector"),
                    (21, "Sensor Inspector"),
                    (23, "GPIO Input Inspector"),
                    (22, "Runtime Health Monitor"),
                    (24, "Component Test Profiles"),
                    (16, "Diagnostic Firmware Setup"),
                ],
            ),
            (
                "UTILITIES",
                &[
                    (26, "Virtual Device Simulator"),
                    (25, "Simulation Scenarios"),
                    (12, "Analyze Saved Logs"),
                    (13, "Diagnostic Reports"),
                    (29, "System Doctor"),
                    (14, "Settings"),
                    (15, "Help"),
                    (0, "Exit"),
                ],
            ),
        ] {
            println!("\n{}", banner::label(group, "36"));
            for (number, name) in items {
                println!("  {}  {name}", banner::label(&format!("{number:02}"), "90"));
            }
        }
        let choice = input("espdoctor > ")?
            .parse::<u8>()
            .map(|n| n.to_string())
            .unwrap_or_default();
        if choice == "0" {
            break;
        }
        let result = (|| -> Result<()> {
            let mut args: Vec<String> = Vec::new();
            let mut selected = None;
            match choice.as_str() {
                "1" => args.push("detect".into()),
                "2" | "3" | "4" | "5" => {
                    let Some(p) = choose(&mut current)? else {
                        return Ok(());
                    };
                    args.extend([
                        match choice.as_str() {
                            "2" => "info",
                            "3" => "diagnose",
                            "4" => "live",
                            _ => "monitor",
                        }
                        .into(),
                        "--port".into(),
                        p.path.display().to_string(),
                    ]);
                    selected = Some(p);
                    if choice == "2" && input("Request ROM probe? [y/N] ")? == "y" {
                        args.push("--probe".into())
                    }
                    if choice == "3" {
                        println!(
                            "Capture default: {} s at {} baud",
                            settings.duration, settings.baud
                        );
                        if input("Sample logs? [Y/n] ")? != "n" {
                            args.push("--sample".into());
                            match input(
                                "Start: Enter=now, w=wait for Enter after READY, m=until Ctrl+C: ",
                            )?
                            .as_str()
                            {
                                "" => (),
                                "w" => args.push("--wait-start".into()),
                                "m" => args.push("--manual".into()),
                                _ => return Err("Unknown capture choice".into()),
                            }
                        }
                    }
                }
                "6" => {
                    let path = input("Project directory (blank returns): ")?;
                    if path.is_empty() {
                        return Ok(());
                    }
                    args.extend(["analyze-project".into(), path]);
                    let family = input("Family (esp32/esp32-s3, blank skips checks): ")?;
                    if !family.is_empty() {
                        args.extend(["--family".into(), family])
                    }
                }
                "7" => {
                    let pin = input("GPIO number (blank returns): ")?;
                    if pin.is_empty() {
                        return Ok(());
                    }
                    args.extend([
                        "gpio".into(),
                        pin,
                        "--family".into(),
                        input("Family (esp32/esp32-s3): ")?,
                    ])
                }
                "8" => args.push("boards".into()),
                "9" => {
                    let term = input("Component name/alias (blank lists all): ")?;
                    if term.is_empty() {
                        args.push("components".into())
                    } else {
                        args.extend(["component".into(), term])
                    }
                }
                "10" => args.push("wiring".into()),
                "11" => {
                    let dir = input("Project directory (blank returns): ")?;
                    if dir.is_empty() {
                        return Ok(());
                    }
                    args.extend(["project-doctor".into(), dir]);
                    let family = input("MCU family (blank unknown): ")?;
                    if !family.is_empty() {
                        args.extend(["--family".into(), family])
                    }
                    let log = input("Saved log (blank for source only): ")?;
                    if !log.is_empty() {
                        args.extend(["--log".into(), log])
                    }
                }
                "12" => {
                    let path = input("Saved text log (blank returns): ")?;
                    if path.is_empty() {
                        return Ok(());
                    }
                    args.extend(["analyze-log".into(), path])
                }
                "13" => {
                    let Some(r) = &last else {
                        println!("Run Smart Diagnostic or Analyze Saved Logs first.");
                        return Ok(());
                    };
                    print!("{}", reports::text::terminal(r));
                    let path =
                        input("New report path (@/NAME.json for XDG reports; blank returns): ")?;
                    if !path.is_empty() {
                        let path = if let Some(name) = path.strip_prefix("@/") {
                            if name.is_empty()
                                || !matches!(
                                    std::path::Path::new(name)
                                        .components()
                                        .collect::<Vec<_>>()
                                        .as_slice(),
                                    [std::path::Component::Normal(_)]
                                )
                            {
                                return Err("Use @/NAME.txt or @/NAME.json".into());
                            }
                            let dir = crate::doctor::report_dir()
                                .ok_or("No XDG report directory; enter an explicit path")?;
                            std::fs::create_dir_all(&dir)?;
                            dir.join(name)
                        } else {
                            std::path::PathBuf::from(path)
                        };
                        reports::export(r, &path)?;
                        println!("Report saved.")
                    }
                    return Ok(());
                }
                "14" => return configure(settings),
                "15" => args.push("--help".into()),
                "16" => {
                    let op = input("Firmware: list / doctor / instructions / build: ")?;
                    args.extend(["firmware".into(), op.clone()]);
                    if matches!(op.as_str(), "instructions" | "build") {
                        args.extend(["--target".into(), input("Target (devkit-v1 / s3-n8): ")?]);
                    }
                }
                "24" => {
                    args.push("profiles".into());
                    let id = input("Component (blank lists profiles): ")?;
                    if !id.is_empty() {
                        args.push(id)
                    }
                }
                "29" => args.push("doctor".into()),
                "25" => args.extend(["simulate".into(), "list".into()]),
                "28" => {
                    let tools = [
                        ("Import Signal Recording", "signal import"),
                        ("Signal Timing Analyzer", "signal analyze"),
                        ("Terminal Waveform", "signal waveform"),
                        ("UART Decoder", "decode uart"),
                        ("I2C Decoder", "decode i2c"),
                        ("SPI Decoder", "decode spi"),
                        ("Power Recording Analyzer", "power analyze"),
                        ("Virtual Diagnostic Probe", "simulate signal"),
                        ("External Probe Readiness", "probe doctor"),
                        ("Diagnostic Correlation", "correlate"),
                    ];
                    for (i, (label, _)) in tools.iter().enumerate() {
                        println!("{} {label}", i + 1);
                    }
                    let n = input("Tool (0 back): ")?.parse::<usize>()?;
                    if n == 0 {
                        return Ok(());
                    }
                    let (_, cmd) = tools.get(n - 1).ok_or("Unknown tool")?;
                    args.extend(cmd.split_whitespace().map(String::from));
                    if n <= 7 {
                        args.push(input("Recording path: ")?);
                    }
                    let fields: &[&str] = match n {
                        2 | 3 => &["--channel"],
                        4 => &["--channel", "--baud"],
                        5 => &["--sda", "--scl"],
                        6 => &["--sck", "--mosi", "--miso", "--cs", "--mode", "--order"],
                        8 => &["--scenario"],
                        10 => &[
                            "--project",
                            "--log",
                            "--signal",
                            "--component",
                            "--sda",
                            "--scl",
                        ],
                        _ => &[],
                    };
                    for flag in fields {
                        args.extend([flag.to_string(), input(&format!("{flag}: "))?]);
                    }
                }
                "27" => {
                    let op = input(
                        "1 Crash log | 2 Backtrace | 3 ELF | 4 Memory map | 5 Firmware image | 6 Partitions | 7 Build artifacts | 8 Debugger readiness | 9 Unified report | 0 Back: ",
                    )?;
                    let words = match op.as_str() {
                        "0" | "" => return Ok(()),
                        "1" => "crash-analyze",
                        "2" => "backtrace",
                        "3" => "elf-info",
                        "4" => "memory-map",
                        "5" => "firmware inspect",
                        "6" => "partitions inspect",
                        "7" => "build-inspect",
                        "8" => "debug doctor",
                        "9" => "debug-report",
                        _ => return Err("Unknown tool".into()),
                    };
                    args.extend(words.split_whitespace().map(String::from));
                    match op.as_str() {
                        "2" | "9" => {
                            args.extend([
                                "--log".into(),
                                input("Crash log: ")?,
                                "--elf".into(),
                                input("Matching ELF: ")?,
                            ]);
                            if op == "9" {
                                args.extend(["--firmware".into(), input("Application image: ")?]);
                            }
                        }
                        "4" => args.extend(["--elf".into(), input("ELF file: ")?]),
                        "8" => (),
                        _ => args.push(input("Local input path: ")?),
                    }
                }
                "26" => args.extend([
                    "simulate".into(),
                    "run".into(),
                    "--scenario".into(),
                    input("Scenario name: ")?,
                ]),
                "23" | "17" | "18" | "19" | "20" | "21" | "22" => {
                    let Some(p) = choose(&mut current)? else {
                        return Ok(());
                    };
                    let op = match choice.as_str() {
                        "23" => "gpio-input",
                        "17" => "connect",
                        "18" => "info",
                        "19" => "memory",
                        "20" => "i2c-scan",
                        "21" => "sensor-test",
                        _ => "monitor",
                    };
                    args.extend([
                        "active".into(),
                        op.into(),
                        "--port".into(),
                        p.path.display().to_string(),
                    ]);
                    selected = Some(p);
                    if op == "gpio-input" {
                        args.extend([
                            "--family".into(),
                            input("Exact family: ")?,
                            "--pin".into(),
                            input("Input GPIO: ")?,
                        ]);
                    }
                    if matches!(op, "i2c-scan" | "sensor-test") {
                        for (key, prompt) in [
                            ("--family", "Exact family (esp32/esp32-s3): "),
                            ("--sda", "Wired SDA GPIO: "),
                            ("--scl", "Wired SCL GPIO: "),
                        ] {
                            args.extend([key.into(), input(prompt)?]);
                        }
                        if op == "sensor-test" {
                            args.extend([
                                "--sensor".into(),
                                input("Sensor (ssd1306/mpu6050): ")?,
                                "--address".into(),
                                input("Configured address (0xNN): ")?,
                            ]);
                        }
                    }
                }
                _ => return Err("Choose a listed number".into()),
            };
            execute(
                cli::parse_with(args, settings)?,
                settings,
                &mut last,
                selected.as_ref(),
            )
        })();
        if let Err(e) = result {
            banner::warn(&banner::safe(&e.to_string()))
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn remembered_endpoint_replacement_requires_selection() {
        let p = device::Port {
            path: "/dev/ttyACM0".into(),
            origin: "/fixture".into(),
            manufacturer: None,
            product: None,
            vid: "abcd".into(),
            pid: "0123".into(),
            instance: Some("1".into()),
        };
        let mut current = Some(p.clone());
        assert!(!forget_missing(&mut current, std::slice::from_ref(&p)));
        let mut replacement = p;
        replacement.instance = Some("2".into());
        assert!(forget_missing(&mut current, &[replacement]));
        assert!(current.is_none())
    }
}
