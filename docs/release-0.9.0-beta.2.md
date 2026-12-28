# ESPDOCTOR v0.9.0-beta.2 — Cross-Platform Beta

Offline-first ESP32 diagnostics for Linux x86_64 GNU and Windows x86_64 MSVC. Both archives identify source commit `652a0ad5f9cff4321b7d7a2718b107445133bd46` and include binary hashes and build provenance. Firmware is separate. This is a prerelease, not a stable release.

- [Linux CI](https://github.com/simplewebid/espdoctor-cli/actions/runs/52170568282) passed. The attached Linux archive is the local CachyOS build, not an Ubuntu-built binary.
- [Windows Server 2022 CI](https://github.com/simplewebid/espdoctor-cli/actions/runs/52170568255) passed, including native MSVC linking, ZIP extraction and relocated runtime checks. The attached ZIP is from this run.
- [Dependency and license review](https://github.com/simplewebid/espdoctor-cli/actions/runs/52239031463) passed on the release commit.

Download the archive for your OS and `SHA256SUMS`; compare the corresponding archive digest before extracting. Run `bin/espdoctor --version` and `bin/espdoctor doctor` on Linux, or `bin\espdoctor.exe --version` and `bin\espdoctor.exe doctor` on Windows. No board is needed. To try an offline fixture use `simulate signal --scenario pwm`. Checksums are not signatures.

Physical ESP32 validation, Windows 10/11 desktop validation and physical COM communication are PENDING. Do not infer electrical wiring, voltage, continuity or component damage from USB serial data. Licensed under MIT.
