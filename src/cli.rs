use crate::error::{Result, err};
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Menu,
    SystemDoctor,
    Measurement,
    Embedded,
    Active,
    Firmware,
    Simulate,
    Profiles,
    Detect,
    Info,
    Diagnose,
    Monitor,
    Analyze,
    Live,
    Project,
    Gpio,
    Boards,
    Components,
    Component,
    Wiring,
    Doctor,
    Help,
    Version,
}
#[derive(Clone, Debug)]
pub struct Options {
    pub action: Action,
    pub subargs: Vec<String>,
    pub port: Option<String>,
    pub baud: u32,
    pub probe: bool,
    pub sample: bool,
    pub consent: bool,
    pub duration: u64,
    pub log: Option<String>,
    pub manual: bool,
    pub wait: bool,
    pub term: String,
    pub category: String,
    pub protocol: String,
    pub board: Option<String>,
    pub verbose: bool,
    pub project: Option<String>,
    pub family: Option<crate::project::gpio::Family>,
    pub pin: Option<i32>,
    pub report: Option<String>,
}
pub const HELP: &str = "ESPDOCTOR — offline Linux device diagnostics\n\nespdoctor                         Interactive menu (TTY only)\nespdoctor doctor [--verbose] [--json]   Local readiness; no port opened\nespdoctor detect                  List USB serial endpoints; never opens them\nespdoctor info --port PATH [--probe]\nespdoctor diagnose [--port PATH] [--sample] [--probe]\nespdoctor monitor --port PATH\nespdoctor analyze-log PATH [--report PATH.txt|PATH.json]\nespdoctor live --port PATH [--baud RATE] [--report PATH]\nespdoctor analyze-project DIR [--family FAMILY]\nespdoctor gpio PIN --family FAMILY\nespdoctor diagnose --port PATH --sample [--project DIR]\n--verbose         Detailed diagnose, live or analyze-log output\nespdoctor boards | components [--search TEXT] [--category GROUP] [--protocol PROTO]\nespdoctor component NAME | wiring\nespdoctor project-doctor DIR [--family FAMILY | --board NAME] [--log FILE | --sample --port PATH] [--report FILE]\ndiagnose --sample: add --wait-start (Enter starts timer) or --manual (Ctrl+C ends session)\nespdoctor simulate list | simulate run --scenario NAME [--operation OP] [--report PATH]\nespdoctor profiles [COMPONENT]\nespdoctor active connect|info|memory|monitor|i2c-scan|sensor-test|gpio-input --port PATH (see docs/active-diagnostics.md)\nespdoctor firmware list|doctor|build|instructions (build/instructions require --target TARGET)\nEmbedded debugging: crash-analyze FILE | backtrace --log FILE --elf ELF | elf-info ELF [--verbose]\nespdoctor memory-map --elf ELF | --map MAP; firmware inspect BIN; partitions inspect FILE\nespdoctor build-inspect DIR | debug doctor|targets|plan --target TARGET\nespdoctor debug-report --log FILE --elf ELF [--firmware BIN] [--partitions FILE] [--source FILE]\nespdoctor simulate crash --scenario null-pointer|watchdog|stack-overflow|brownout\nespdoctor signal inspect|import PATH [--export NEW.json (import only)]\nespdoctor signal analyze|waveform PATH --channel NAME (waveform: [--width N] [--ascii])\nespdoctor decode uart PATH --channel NAME --baud RATE\nespdoctor decode i2c PATH --sda SDA --scl SCL\nespdoctor decode spi PATH --sck CLK --mosi OUT --miso IN --cs CS --mode 0..3 --order msb|lsb\nespdoctor power analyze PATH [--below-v V] [--above-v V]\nespdoctor simulate signal --list | --scenario NAME [--export FILE]\nespdoctor probe doctor|list|capabilities [--adapter NAME]\nespdoctor correlate --project DIR --log FILE --signal FILE [--component ID] [--protocol i2c|uart|spi|power] with corresponding decoder or power flags\nespdoctor --help | --version\n\n--duration SEC    3, 10, 30 or 60 (--sample only)\n--report PATH     Export supported reports as .txt or .json; never overwrite\n\n--probe           Identify MCU via esptool v5; resets the board\n--sample          Listen during diagnose (default 10 seconds)\n--baud RATE       Serial baud (default 115200); offline UART decode requires explicit baud\n--allow-reset     Explicit consent for this invocation, including in scripts\nSelect only a USB serial port you own. No automatic port selection.";
#[cfg(test)]
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Options> {
    parse_with(args, &crate::settings::Settings::default())
}
pub fn parse_with(
    args: impl IntoIterator<Item = String>,
    defaults: &crate::settings::Settings,
) -> Result<Options> {
    use Action::*;
    let mut a = args.into_iter();
    let command = a.next();
    let action = match command.as_deref() {
        Some("signal" | "decode" | "power" | "probe" | "correlate") => Measurement,
        Some(
            "crash-analyze" | "backtrace" | "elf-info" | "memory-map" | "partitions"
            | "build-inspect" | "debug" | "debug-report",
        ) => Embedded,
        None => Menu,
        Some("active") => Active,
        Some("simulate") => Simulate,
        Some("profiles") => Profiles,
        Some("firmware") => Firmware,
        Some("analyze-log") => Analyze,
        Some("live") => Live,
        Some("analyze-project") => Project,
        Some("boards") => Boards,
        Some("components") => Components,
        Some("component") => Component,
        Some("wiring") => Wiring,
        Some("project-doctor") => Doctor,
        Some("doctor") => SystemDoctor,
        Some("gpio") => Gpio,
        Some("detect") => Detect,
        Some("info") => Info,
        Some("diagnose") => Diagnose,
        Some("monitor") => Monitor,
        Some("--help" | "-h") => Help,
        Some("--version" | "-V") => Version,
        _ => return err("Unknown command. Use --help."),
    };
    let mut o = Options {
        action,
        subargs: vec![],
        manual: false,
        wait: false,
        category: String::new(),
        protocol: String::new(),
        board: None,
        term: if action == Component {
            a.next().ok_or("Expected component name")?
        } else {
            String::new()
        },
        port: None,
        baud: defaults.baud,
        duration: defaults.duration,
        log: if action == Analyze {
            Some(a.next().ok_or("Expected log file path")?)
        } else {
            None
        },
        verbose: false,
        project: if matches!(action, Project | Doctor) {
            Some(a.next().ok_or("Expected project directory")?)
        } else {
            None
        },
        family: None,
        pin: if action == Gpio {
            Some(a.next().ok_or("Expected GPIO number")?.parse()?)
        } else {
            None
        },
        report: None,
        probe: false,
        sample: false,
        consent: false,
    };
    if matches!(
        action,
        SystemDoctor | Measurement | Embedded | Active | Firmware | Simulate | Profiles
    ) {
        o.subargs = a.collect();
        if matches!(action, Embedded | Measurement) {
            o.subargs.insert(0, command.unwrap());
        }
        return Ok(o);
    }
    let mut baud = false;
    let mut timed = false;
    while let Some(s) = a.next() {
        match s.as_str() {
            "--search" if action == Components && o.term.is_empty() => {
                o.term = a.next().ok_or("Missing search text")?
            }
            "--category" if action == Components && o.category.is_empty() => {
                o.category = a.next().ok_or("Missing category")?
            }
            "--protocol" if action == Components && o.protocol.is_empty() => {
                o.protocol = a.next().ok_or("Missing protocol")?
            }
            "--board" if action == Doctor && o.board.is_none() => {
                o.board = Some(a.next().ok_or("Expected board name")?)
            }
            "--log" if action == Doctor && o.log.is_none() => {
                o.log = Some(a.next().ok_or("Expected log path")?)
            }
            "--manual" if matches!(action, Diagnose | Doctor) && !o.manual => o.manual = true,
            "--wait-start" if matches!(action, Diagnose | Doctor) && !o.wait => o.wait = true,
            "--family"
                if matches!(action, Project | Gpio | Diagnose | Doctor) && o.family.is_none() =>
            {
                o.family = Some(crate::project::gpio::Family::parse(
                    &a.next().ok_or("Missing family")?,
                )?)
            }
            "--project" if action == Diagnose && o.project.is_none() => {
                o.project = Some(a.next().ok_or("Expected project directory")?)
            }
            "--verbose" if matches!(action, Live | Diagnose | Analyze | Doctor) && !o.verbose => {
                o.verbose = true
            }
            "--report"
                if matches!(action, Analyze | Diagnose | Live | Doctor) && o.report.is_none() =>
            {
                o.report = Some(a.next().ok_or("Expected output path")?)
            }
            "--duration" if matches!(action, Diagnose | Doctor) && !timed => {
                o.duration = crate::settings::duration(&a.next().ok_or("Expected duration")?)?;
                timed = true
            }
            "--port"
                if matches!(action, Info | Diagnose | Monitor | Live | Doctor)
                    && o.port.is_none() =>
            {
                #[cfg(unix)]
                let port = a
                    .next()
                    .filter(|p| p.starts_with("/dev/"))
                    .ok_or("Expected an absolute /dev/ path")?;
                #[cfg(windows)]
                let port = a
                    .next()
                    .filter(|p| {
                        let upper = p.to_ascii_uppercase();
                        upper
                            .strip_prefix("COM")
                            .and_then(|n| n.parse::<u32>().ok())
                            .is_some_and(|n| n >= 1)
                    })
                    .ok_or("Expected a COM port such as COM3 or COM10")?;
                o.port = Some(port)
            }
            "--baud" if !baud => {
                o.baud = a.next().ok_or("Missing baud rate")?.parse()?;
                if o.baud == 0 {
                    return err("Baud must be positive");
                }
                baud = true
            }
            "--probe" if matches!(action, Info | Diagnose) && !o.probe => o.probe = true,
            "--sample" if matches!(action, Diagnose | Doctor) && !o.sample => o.sample = true,
            "--allow-reset" if !o.consent => o.consent = true,
            _ => return err("Invalid or duplicate option. Use --help."),
        }
    }
    if (o.manual || o.wait) && !o.sample || o.manual && (o.wait || timed) {
        return err("Capture options require --sample; choose timed, --wait-start or --manual");
    }
    if action == Doctor && (o.log.is_some() && o.sample || o.port.is_some() && !o.sample) {
        return err("Use either --log FILE or --sample --port PATH");
    }
    if let Some(name) = &o.board {
        let f = crate::hardware::boards::profile(name)?.family;
        if o.family.is_some_and(|v| v != f) {
            return err("Board profile and requested family disagree");
        }
        o.family = Some(f)
    }
    if timed && !o.sample {
        return err("--duration requires --sample");
    }
    if action == Gpio && o.family.is_none() {
        return err("GPIO inspector requires --family");
    }
    if action == Diagnose && o.family.is_some() && o.project.is_none() {
        return err("--family requires --project in diagnostics");
    }
    let active = o.probe || o.sample || matches!(action, Monitor | Live);
    if !active && (baud || o.consent) {
        return err("Baud and reset consent apply only to active operations");
    };
    if (active || action == Info) && o.port.is_none() {
        return err("Select your device with --port PATH after running detect");
    };
    Ok(o)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn p(s: &str) -> Result<Options> {
        parse(s.split_whitespace().map(String::from))
    }
    #[test]
    fn synthetic_cli() {
        #[cfg(unix)]
        let monitor = p("monitor --port /dev/ttyUSB0 --baud 9600").unwrap().baud;
        #[cfg(windows)]
        let monitor = p("monitor --port COM10 --baud 9600").unwrap().baud;
        assert_eq!(monitor, 9600);
        for s in [
            "monitor",
            "detect --allow-reset",
            "diagnose --sample",
            #[cfg(unix)]
            "info --port /dev/x --baud 0",
            #[cfg(windows)]
            "info --port /dev/x --baud 0",
            "erase",
            "detect --port /dev/x",
        ] {
            assert!(p(s).is_err(), "{s}")
        }
    }
}
