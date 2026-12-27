# Beta host compatibility

Verified locally: CachyOS Linux x86_64, GNU target. `readelf` on the local ELF identifies `/lib64/ld-linux-x86-64.so.2`, `libc.so.6`, `libgcc_s.so.1` and references through GLIBC_2.39.

A manual GitHub Actions candidate was built on Ubuntu 22.04 x86_64 and passed archive, release-smoke, and CLI relocation checks. Its ELF references GLIBC through 2.34. This validation establishes an older GNU build candidate, not support for every Ubuntu 22.04 or Debian host configuration.

## Windows validation status

A native `x86_64-pc-windows-msvc` target has passed local Rust target, all-target, and strict Clippy checks. Native linking, Windows Server CI runtime execution, Windows 10/11 desktop compatibility, COM communication, and ESP32 hardware validation are not established until they are observed on the appropriate Windows runner or device.

Only `x86_64-unknown-linux-gnu` is supplied. Static musl remains exploratory: even a successfully linked binary would still use Linux tty/sysfs, termios, permissions and external digest/debug tools. No musl serial behavior or static artifact has been validated. No builds for ARM, Windows or macOS are supplied.
