![ESPDOCTOR project banner](assets/banner.svg)

# ESPDOCTOR

![Release status](https://img.shields.io/badge/release-public_beta_pending-237d65) ![Platform](https://img.shields.io/badge/platform-Linux_x86__64-276877) ![License](https://img.shields.io/badge/license-MIT-blue)

ESPDOCTOR is an offline-first, native Rust terminal toolkit for ESP32 diagnostics, embedded debugging, firmware inspection, project wiring analysis, and recorded or synthetic signal analysis. It has no telemetry, cloud account, automatic flashing, or automatic firmware reset.

## Supported operating systems

- **Linux x86_64 GNU:** verified locally on CachyOS and in an Ubuntu 22.04 Actions runner.
- **Windows x86_64 MSVC:** native linking and Windows Server 2022 CI runtime validation have passed. Windows 10/11 desktop compatibility, physical COM-port communication, and physical ESP32 validation remain PENDING.
- **macOS, ARM, musl, and static Linux:** outside the current support scope.

USB serial evidence does not establish electrical wiring, voltage, continuity, component damage, or physical fault.

## Download

Public GitHub Release downloads are not available yet. Until a release is approved, use the verified source checkout or build artifacts from GitHub Actions validation runs.

The planned distribution formats are:

- Windows: `espdoctor-0.9.0-beta.1-windows-x86_64.zip`
- Linux: `espdoctor-0.9.0-beta.1-linux-x86_64.tar.gz`

Do not treat an Actions artifact as an unsigned or signed public release download.

## Windows installation

After a maintainer-approved Windows ZIP exists:

1. Download the ZIP package.
2. Extract it in an ordinary user-owned directory, preferably a path containing no sensitive information.
3. Open PowerShell or Windows Terminal in the extracted folder.
4. Verify the executable:

```powershell
.\espdoctor.exe --version
.\espdoctor.exe --help
```

Run ESPDOCTOR directly:

```powershell
.\espdoctor.exe
.\espdoctor.exe detect
.\espdoctor.exe doctor
```

The interactive menu is opened when ESPDOCTOR is run in a terminal with no command arguments. Windows COM ports can be selected with commands that accept `--port`, for example `--port COM10`. A downloaded executable may trigger an unsigned application warning because no signing certificate is claimed. Do not disable Windows security protections; verify the ZIP checksum and provenance instead.

## Linux installation

From a source checkout:

```sh
cargo install --path . --locked
espdoctor --version
espdoctor --help
espdoctor doctor
```

For a release archive after publication:

```sh
sha256sum -c SHA256SUMS
tar -xzf espdoctor-0.9.0-beta.1-linux-x86_64.tar.gz
cd espdoctor-0.9.0-beta.1-linux-x86_64
./bin/espdoctor --version
./bin/espdoctor --help
mkdir -p "$HOME/.local/bin"
install -m 755 bin/espdoctor "$HOME/.local/bin/espdoctor"
```

Serial device access may require your Linux distribution's standard dialout/tty group membership. ESPDOCTOR does not require sudo for normal use.

## Source installation

Prerequisites: a compatible Rust toolchain and Cargo. Linux additionally uses the standard Linux tty/sysfs and terminal environment. Windows builds use the MSVC toolchain for `x86_64-pc-windows-msvc`.

```sh
git clone https://github.com/simplewebid/espdoctor-cli.git
cd espdoctor-cli
cargo install --path . --locked
```

Verify:

```sh
espdoctor --version
espdoctor --help
espdoctor doctor
```

## Running ESPDOCTOR

```text
espdoctor                         Interactive menu
espdoctor doctor [--json]         Local readiness inventory
espdoctor detect                  Enumerate serial endpoints
espdoctor analyze-log FILE        Analyze an offline log
espdoctor analyze-project DIR     Analyze project source statically
espdoctor firmware inspect FILE   Inspect a firmware image
espdoctor simulate signal --scenario pwm
espdoctor simulate run --scenario healthy
```

Run `espdoctor --help` for the complete command synopsis.

## Quick start

No hardware is needed:

```sh
espdoctor doctor
espdoctor simulate signal --scenario pwm
espdoctor simulate run --scenario healthy
```

For a connected device, first identify the endpoint:

```sh
espdoctor detect
espdoctor diagnose --port /dev/ttyACM0
```

On Windows, replace `/dev/ttyACM0` with the enumerated port, such as `COM10`. Active agent operations require explicit consent and compatible firmware.

## Screenshot

The screenshot below is a deterministic PWM recording simulation. It is not a physical voltage or pin measurement.

![ESPDOCTOR simulated PWM terminal output](assets/terminal-preview.png)

## Main features

- Serial endpoint detection and passive monitoring
- Evidence-based startup log diagnostics
- Board, GPIO, wiring, and project source analysis
- ELF, crash, memory, partition, firmware, and build-artifact inspection
- Opt-in agent protocol diagnostics
- UART, I2C, SPI, PWM, voltage/current, power, and energy analysis
- Virtual PTY devices and private synthetic signal scenarios
- Text/JSON reports with explicit evidence provenance
- Shell completions for Bash, Fish, and Zsh

## CLI command reference

See [CLI reference](docs/cli-reference.md), [active diagnostic consent](docs/active-diagnostics.md), [signal analysis](docs/signal-analysis.md), [embedded debugging](docs/embedded-debugging.md), and [hardware validation](docs/hardware-validation.md).

## Hardware requirements

- An ESP32 project only for device workflows
- USB data cable for serial enumeration
- Compatible firmware for active diagnostics
- Independent wiring, voltage, continuity, and component measurements when physical evidence is needed

No board is required for local readiness checks or simulations. Opening a serial port may reset some boards; passive monitoring does not transmit application commands.

## Troubleshooting

- **No serial device:** reconnect the USB cable and confirm it supports data; rerun `detect`.
- **Port access denied:** close competing serial monitors and use the platform's normal serial permissions. On Windows, close other applications using the COM port.
- **Board disconnected:** rerun detection and select the current endpoint.
- **Unsigned Windows executable warning:** verify the package checksum and provenance; ESPDOCTOR is not digitally signed in this phase.
- **Linux binary does not start:** inspect `GLIBC` requirements and use the source build or matching distribution artifact.
- **Invalid settings:** ESPDOCTOR falls back to safe defaults and prints a warning.

## Security and privacy

ESPDOCTOR is offline-first and does not collect telemetry. Saved reports may contain firmware text or local project observations. Review reports before sharing. Security concerns should use [SECURITY.md](SECURITY.md) and the repository's private vulnerability reporting channel.

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) and [SUPPORT.md](SUPPORT.md). Use synthetic fixtures or private PTYs for validation. Do not attach private firmware, credentials, live reports, or device identifiers to issues.

## License

ESPDOCTOR is licensed under the [MIT License](LICENSE). Copyright 2026 Afriansyah. Third-party notices are listed in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
