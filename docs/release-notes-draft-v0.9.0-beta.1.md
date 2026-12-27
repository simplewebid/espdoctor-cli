# ESPDOCTOR v0.9.0-beta.1 - Draft Release Notes

## Status

This is an initial public beta for preview and validation. It is not a stable release. No GitHub Release or public release archive is published until maintainer approval.

## Implemented features

- Native Rust terminal CLI and grouped interactive menu
- Linux USB serial detection and passive monitoring
- Smart diagnostics for recognized firmware messages
- Project, board, component, GPIO, and wiring inspection
- Opt-in compatible-agent active diagnostics
- Virtual PTY device simulation
- Offline crash, ELF, firmware, image, partition, build, and debugger-readiness inspection
- Digital signal analysis, PWM, UART/I2C/SPI decoding, voltage/current, power, and energy analysis
- Text and JSON reports, XDG settings, shell completions, and offline operation

## Installation

After a maintainer-approved GitHub Release exists, verify the matching checksum manifest and extract the archive:

```sh
sha256sum -c SHA256SUMS
tar -xzf espdoctor-0.9.0-beta.1-linux-x86_64.tar.gz
cd espdoctor-0.9.0-beta.1-linux-x86_64
./bin/espdoctor --version
./bin/espdoctor --help
install -m 755 bin/espdoctor "$HOME/.local/bin/espdoctor"
```

Source installation:

```sh
git clone https://github.com/simplewebid/espdoctor-cli.git
cd espdoctor-cli
cargo install --path . --locked
```

## Platform support

Verified for this beta:

- Linux x86_64 GNU
- Ubuntu 22.04 GitHub Actions runner: candidate built and smoke tested; GLIBC references through GLIBC_2.34
- CachyOS build environment: candidate smoke tested locally; GLIBC references through GLIBC_2.39

Not verified: Windows, macOS, ARM, musl, Debian hosts outside runner validation, and distributions or GLIBC environments outside the validated hosts.

## Candidate checksums

Local CachyOS candidate:

```text
713012 bytes
6bf656c9e2ec01d101650e946f172603bc6d37c9abe5155333726ca19b175482  espdoctor-0.9.0-beta.1-linux-x86_64.tar.gz
```

Remote Ubuntu 22.04 candidate:

```text
713042 bytes
585411aac62f213a5ebdb6995c598bd05655eea7e23ef6e9232c5a47bbc87a8f  espdoctor-0.9.0-beta.1-linux-x86_64.tar.gz
```

## Security validation

- RustSec audit using cargo-audit 0.23.0: zero vulnerabilities and zero warnings
- cargo fmt, cargo check, strict cargo clippy, and cargo test passed locally
- GitHub Actions CI and dependency review must be observed for the exact source commit
- SHA-256 manifests and archive allowlist/negative tests are required

## Known limitations

- USB serial evidence does not establish electrical wiring or hardware condition
- Active diagnostics require compatible firmware and explicit consent
- Hardware validation remains PENDING
- A cached ESP32-S3 N8 firmware build is not bench validated
- Synthetic measurements are not physical measurements
- Saved reports may contain sensitive firmware text and must be reviewed before sharing

## Bug reporting

Use the GitHub issue templates for software defects or hardware-validation reports. Do not include credentials, private firmware, complete live reports, or sensitive device identifiers. Security concerns should use the repository private vulnerability reporting channel.

## License

ESPDOCTOR is licensed under MIT. Copyright 2026 Afriansyah.
