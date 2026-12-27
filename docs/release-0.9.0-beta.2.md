# ESPDOCTOR v0.9.0-beta.2 — Cross-Platform Beta

Beta.2 adds native Windows MSVC linking and COM-port enumeration coverage, with Linux and Windows validation pending final release rebuild. Windows 10/11 desktop testing, physical COM-port communication, and physical ESP32 validation remain PENDING.

**Pre-release candidate, prepared locally.** ESPDOCTOR is a native offline Rust CLI for ESP32 host diagnostics, passive log analysis, embedded artifacts and recorded signals. It keeps local observations, firmware claims, synthetic fixtures and physical evidence distinct. This beta changes distribution and documentation, not the agent protocol or its electrical capabilities.

Start with `espdoctor doctor`, `espdoctor simulate run --scenario healthy` or `espdoctor simulate signal --scenario pwm`. Install from the matching checkout with `cargo install --path . --locked`, or verify the archive and copy `bin/espdoctor` into a user bin directory. See [installation](installation.md).

Local acceptance: 103 Rust regression tests; 22 synthetic scenarios, including intentionally failing agent transactions; private PTY and relocated install/package smoke checks. The packaged local build was tested on CachyOS x86_64; its glibc references extend through GLIBC_2.39. Older GNU/Linux builds are CI candidates, not verified release assets. Open the matching checksum manifest alongside the archive. No GitHub Actions result or signature is claimed.

No hardware was connected. Physical acceptance is **PENDING**, including every active test. A previously supplied passive S3 transcript does not validate an N8 or N16R8 board, peripheral, power rail or wiring. Firmware images are not bundled. ESPDOCTOR is licensed under MIT; copyright is held by Afriansyah in 2026. See [contribution guide](../CONTRIBUTING.md).
