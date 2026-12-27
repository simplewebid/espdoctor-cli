# Beta host compatibility

Verified locally: CachyOS Linux x86_64, GNU target. `readelf` on the local ELF identifies `/lib64/ld-linux-x86-64.so.2`, `libc.so.6`, `libgcc_s.so.1` and references through GLIBC_2.39.

A manual GitHub Actions candidate was built on Ubuntu 22.04 x86_64 and passed archive, release-smoke, and CLI relocation checks. Its ELF references GLIBC through 2.34. This validation establishes an older GNU build candidate, not support for every Ubuntu 22.04 or Debian host configuration.

## Windows validation status

Native `x86_64-pc-windows-msvc` linking is verified on the Windows Server 2022 GitHub-hosted runner. The runner executed the native PE console executable, 63 applicable Rust tests passed, offline commands and simulated signal analysis ran successfully, and a portable ZIP was extracted into a Unicode path for relocated execution. COM enumeration was exercised without a physical board; COM communication and device disconnection behavior remain hardware PENDING.

Windows 10/11 desktop compatibility is not established solely by a Windows Server runner. Physical Windows desktop and ESP32 hardware validation remain PENDING.

Only `x86_64-unknown-linux-gnu` is supplied. Static musl remains exploratory: even a successfully linked binary would still use Linux tty/sysfs, termios, permissions and external digest/debug tools. No musl serial behavior or static artifact has been validated. No builds for ARM, Windows or macOS are supplied.
