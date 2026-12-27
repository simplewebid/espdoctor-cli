# Optional ESPDOCTOR agent 0.6.0

This application replaces the board's running application; it is **not** a plugin for arbitrary firmware. Passive diagnostics need no installation. The project is pinned to Arduino under `espressif32@6.4.0`.

| Build target | PlatformIO board | Required hardware |
|---|---|---|
| `devkit-v1` | `esp32doit-devkit-v1` | DOIT ESP32 DEVKIT V1, 4 MB flash |
| `s3-n8` | `esp32-s3-devkitc-1` | ESP32-S3-DevKitC-1 **N8**, 8 MB flash, no PSRAM |

There is no N16R8 or generic S3 build. Independently check the module marking, flash configuration, PCB revision and schematic. Use the **UART bridge** connector: this profile does not enable USB CDC on boot. In the cached S3 framework `Serial` uses UART0, TX=GPIO43 and RX=GPIO44. Native USB enumeration alone is not the agent UART.

From the checkout, using the built CLI:

```sh
espdoctor firmware list
espdoctor firmware doctor
espdoctor firmware instructions --target s3-n8
espdoctor firmware build --target s3-n8
# For the classic board instead:
espdoctor firmware build --target devkit-v1
```

The build requires trusted local PlatformIO Core (`pio`), pinned platform and complete cached packages, `bwrap` with network namespace support, and `sha256sum`. The build uses an isolated network and no host serial devices. A successful build prints the SHA-256 of `.pio/build/<target>/firmware.bin` in this project. `doctor` lists prerequisites; it does not establish that a target links. A compiled object is not an installable application.

**Manual installation only:** use a matching spare board you own, disconnected from the circuit. Have the authorized original project/image and a known recovery procedure for this exact board **before** replacing anything. If markings, security state, partition layout, bootloader or restoration steps are uncertain, stop. In a separately authorized manual installation, use the verified target's complete PlatformIO build and its generated layout with the board vendor's normal installation procedure. Do not guess offsets, flash the application binary as a whole-board image, or change security settings. ESPDOCTOR has no upload action. After installation close the external installer, identify the UART bridge again, and start with `active connect`, not a peripheral test.

At startup the agent only opens serial. A permitted peripheral request initializes Wire at 100 kHz with a 30 ms transaction timeout; the agent calls `Wire.end()` after use. A bus error is not reported as a healthy device. See `../../docs/protocol-v1.md` and `../../docs/active-diagnostics.md`.

For the v0.6 N8 cached-SDK build, image files, sizes, SHA-256 checksums, and separate classic-target blocker, see `../../docs/firmware-builds.md`. Physical acceptance remains PENDING. No N16R8 profile or SPI command is supplied.
