# Command reference

Use `espdoctor --help` for argument syntax; no arguments opens the menu only with a terminal. Non-interactive output contains no ANSI styling. Set `NO_COLOR=1` to disable styling in a terminal. Ctrl+C interrupts a session (exit 130); a failed command or diagnostic can return 1 even when it produced a useful report.

| Area | Commands and behavior |
|---|---|
| Readiness | `doctor [--verbose] [--json]`: local inventory. READY means available **for the indicated check**, OPTIONAL is absent but not essential, MISSING means not available for the corresponding feature, INCOMPATIBLE indicates a mismatch, NOT TESTED means there was no applicable observation. JSON schema 1 has a `checks` array of `name`, `status`, `detail`. Missing hardware does not fail the inventory command. |
| Device | `detect`, `info`, `diagnose`, `live`, `monitor`, `analyze-log`; live access is separate from offline analysis. |
| Project & hardware | `project-doctor`, `analyze-project`, `gpio`, `boards`, `components`, `component`, `wiring`. Source intent and host observations are not physical verification. |
| Active | `active`, `profiles`, `firmware list/doctor/build/instructions`; see [consent and prerequisites](active-diagnostics.md). |
| Embedded debugging | `crash-analyze`, `backtrace`, `elf-info`, `memory-map`, `partitions inspect`, `firmware inspect`, `build-inspect`, `debug`, `debug-report`; see [debugging](embedded-debugging.md). |
| Recordings | `signal`, `decode`, `power`, `correlate`, `probe`; see [signal walkthrough](signal-analysis.md). `probe doctor` is adapter inventory, **not** `info --probe`. |
| Simulation | `simulate list`, `simulate run --scenario healthy`, `simulate crash --scenario watchdog`, `simulate signal --scenario voltage-drop`. Synthetic evidence is labeled. |

To troubleshoot: use `doctor --verbose` to distinguish missing dependencies from missing endpoints. Run `detect` again after a disconnect; do not guess a port or grant blanket permissions. For parse errors check the declared input format, units, bounds and channel mapping. For output errors choose a new writable `.txt` or `.json` path. Saved reports may contain sensitive evidence: inspect before sharing.

## Operation lookup

Arguments in capitals are values supplied by the operator, not inferred pins or endpoints. Hardware syntax is documented, **not** evidence that those operations have been bench tested.

| Task | Invocation (after `espdoctor`) |
|---|---|
| List / inspect endpoint | `detect`; `info --port PATH` (explicit `--probe` is not passive) |
| Smart / live / monitor | `diagnose --port PATH`; `live --port PATH --baud RATE`; `monitor --port PATH --baud RATE` |
| Saved log / report | `analyze-log FILE --report NEW.json`; menu 13 exports the last report |
| Source / project | `analyze-project DIR --family esp32-s3`; `project-doctor DIR --log FILE` |
| Board / component / GPIO / wiring | `boards`; `components --search OLED`; `component ssd1306`; `gpio 8 --family esp32-s3`; `wiring` (interactive) |
| Crash / symbols / ELF | `crash-analyze FILE`; `backtrace --log FILE --elf ELF`; `elf-info ELF --verbose` |
| Memory / image / partitions | `memory-map --elf ELF`; `firmware inspect BIN`; `partitions inspect FILE` |
| Signal / PWM / waveform | `signal inspect FILE`; `signal analyze FILE --channel D0`; `signal waveform FILE --channel D0 --ascii` |
| UART / I²C / SPI | `decode uart FILE --channel TX --baud RATE`; `decode i2c FILE --sda SDA --scl SCL`; `decode spi FILE --sck CLK --mosi OUT --miso IN --cs CS --mode 0 --order msb` |
| Recorded power | `power analyze FILE --below-v 3` |
| Agent / system / memory / health | `active connect --port PATH`; `active info --port PATH`; `active memory --port PATH`; `active monitor --port PATH --interval 5` |
| Circuit operations | `active i2c-scan --port PATH --family FAMILY --sda SDA --scl SCL`; `active sensor-test` with the same mapping plus `--sensor ID --address ADDR`; `active gpio-input --port PATH --family FAMILY --pin PIN` |
| Simulators | `simulate list`; `simulate run --scenario healthy`; `simulate signal --list`; `simulate crash --scenario watchdog` |
| Environment / settings | `doctor --json`; menu 14 edits settings (no `settings` subcommand) |
