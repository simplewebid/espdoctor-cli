# Beta host compatibility

Verified locally: CachyOS Linux x86_64, GNU target. `readelf` on the local ELF identifies `/lib64/ld-linux-x86-64.so.2`, `libc.so.6`, `libgcc_s.so.1` and references through GLIBC_2.39. This is a requirement of this binary, not proof that all hosts with that glibc are supported.

The manual build workflow targets Ubuntu 22.04 x86_64 as an older GNU baseline. Record its actual symbol ceiling, dynamic dependencies and smoke-test results before distributing that artifact; do not attach it as the verified CachyOS build. No usable local container daemon or second GNU sysroot was available. Only `x86_64-unknown-linux-gnu` was installed. Static musl remains exploratory: even a successfully linked binary would still use Linux tty/sysfs, termios, permissions and external digest/debug tools. No musl serial behavior or static artifact has been validated. No builds for ARM, Windows or macOS are supplied.
