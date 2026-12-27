![ESPDOCTOR project banner](assets/banner.svg)

# ESPDOCTOR

![Release status: public beta candidate](https://img.shields.io/badge/release-beta_candidate-237d65) ![Host: Linux x86_64](https://img.shields.io/badge/host-Linux_x86__64-276877)

An offline-first, Rust-powered diagnostic toolkit for ESP32 development, embedded debugging, firmware inspection, and signal analysis. Use the native terminal menu or run individual commands. There is no telemetry, cloud account, or automatic flashing.

## Start without a board

From the source checkout, install as your user:

```sh
cargo install --path . --locked
export PATH="$HOME/.cargo/bin:$PATH"  # Bash or Zsh
espdoctor doctor
espdoctor simulate signal --scenario pwm
```

The screenshot shows the beta binary analyzing its own deterministic PWM recording. The measured quantities describe **that recording**, not a physical pin.

![Actual terminal output with the simulated-signal disclaimer and 30 percent PWM duty](assets/terminal-preview.png)

See [installation](docs/installation.md) for archive verification, Fish setup and post-publication Git installation. Run `espdoctor --help` for the command synopsis.

## What it can tell you

| Input | Tools | Evidence returned |
|---|---|---|
| USB metadata and firmware logs | `detect`, `info`, `diagnose`, `live`, `monitor`, `analyze-log` | Enumerated endpoint, observed boot text, reset messages and grouped findings |
| Project and board description | `project-doctor`, `analyze-project`, `gpio`, `boards`, `components`, `component`, `wiring` | Source intent, pin constraints, reference information and a wiring worksheet |
| Local build artifacts | `crash-analyze`, `backtrace`, `elf-info`, `memory-map`, `firmware inspect`, `partitions inspect`, `build-inspect`, `debug-report` | Image structure, memory layout and candidate symbols from a matching ELF |
| Recorded digital or analog signals | `signal`, `decode`, `power`, `correlate` | Timing, PWM, UART/I²C/SPI events and energy from synchronous voltage/current samples |
| Compatible diagnostic agent | `active`, `profiles` | Self-reported system/memory counters, limited I²C responses and input samples |
| No device | `simulate run`, `simulate crash`, `simulate signal`, `doctor` | Explicitly synthetic scenarios or local host readiness, never a hardware substitute |

**Passive versus active:** `detect` reads host metadata. Serial listeners do not transmit, but opening a port can reset some boards. ROM identification is a separate, consented operation. Active diagnostics require an intentionally installed compatible agent; peripheral operations also require circuit consent. USB serial communication alone cannot establish physical wiring, voltage, continuity or component damage.

## Coverage and limitations

- Board/GPIO guidance targets classic ESP32 and ESP32-S3. The cached agent build is S3 **N8**, not N16R8. Recognizing S2, C3 or C6 in a file is not board support.
- A previously supplied ESP32-S3 passive boot transcript is replay evidence. All new physical acceptance checks, including active diagnostics, are **PENDING**.
- The local host package was tested on CachyOS x86_64. Older glibc, musl, other architectures, Windows and macOS have no verified beta artifact. See [compatibility](docs/compatibility.md).
- Signal analysis cannot recover missing edges or establish instrument accuracy. Saved reports may include sensitive firmware text; review before sharing.

## Architecture and documentation

`src/cli.rs` and `src/menu.rs` dispatch to device/monitor, project/hardware, active-agent, debug and signal modules. Reports separate sources of evidence. The virtual device exercises the agent protocol without a physical port; virtual signals pass through the file importer. Target firmware is separate from the host CLI.

[Command reference](docs/cli-reference.md) · [Agent protocol and consent](docs/active-diagnostics.md) · [Signal analysis](docs/signal-analysis.md) · [Embedded debugging](docs/embedded-debugging.md) · [Physical validation checklist](docs/hardware-validation.md) · [Beta release notes](docs/release-0.9.0-beta.1.md)

## Next steps and participation

Next priorities are independent physical validation, older GNU/Linux baseline testing, and reproducing sanitized bug reports. No additional board or operating-system support is promised. Read [CONTRIBUTING](CONTRIBUTING.md), [SUPPORT](SUPPORT.md) or the [private security reporting policy](SECURITY.md) before sending data.

Maintained by [Afriansyah](https://github.com/simplewebid) · [afriansyah.me](https://afriansyah.me). Licensed under the [MIT License](LICENSE). Dependency notices apply separately.
