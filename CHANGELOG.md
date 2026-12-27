# Changelog

## 0.9.0-beta.2 — cross-platform beta

- Added native Windows x86_64 MSVC implementation and COM-port enumeration.
- Added Windows and Linux candidate packaging with checksums and build provenance.
- Added native Windows runtime and relocation validation.
- Preserved Linux serial, PTY, active diagnostic, and offline behavior.

## 0.9.0-beta.1 — initial public beta candidate

Prepared public documentation, original project artwork, verified terminal capture, community templates and CI candidate workflows. MIT is adopted for ESPDOCTOR with copyright holder Afriansyah. No physical validation or release publication is implied. The earlier 0.9.0 local build is preserved; SemVer orders this prerelease before 0.9.0.

## 0.9.0 — host release engineering

- Added read-only system readiness inventory in text and JSON, reorganized the terminal menu without renumbering existing shortcuts, and added shell completions.
- Added XDG report shortcuts, non-UTF-8 argument handling and regular-file checks for settings. Synthetic signal reports cannot be replayed as passive logs.
- Reduced hot-path allocations and stripped the release binary with thin LTO. Added host benchmarks, isolated installation checks and a host-only Linux archive.
- No agent protocol, firmware image, physical acceptance or project license change.

## 0.8.0

Offline recording import, timing and power analysis, UART/I²C/SPI decoding, virtual signal probe and evidence correlation.
