# Phase 06 firmware build evidence

Inventory at build: about 25 GiB available on /home. No `pio` on PATH, no `~/.platformio/penv`, no standalone `idf.py`/framework-espidf and no classic `xtensa-esp32-elf-g++` found. Three unrelated Python environments contained no PlatformIO executable. Cached: espressif32 6.4.0, Arduino 2.0.11 with target SDK libraries (not a standalone IDF checkout), GCC 8.4.0 Xtensa S3, RISC-V toolchain, SCons, esptool 4.5.1 and filesystem tools. RISC-V and S3 compilers cannot be substituted for the classic compiler. No dependency was installed or downloaded.

| Target | Result |
|---|---|
| ESP32-S3-DevKitC-1 N8, QIO 80 MHz, no PSRAM | Built with the cached Arduino compiler/link recipes (not PlatformIO Core). Freshly compiled Arduino core, Wire and agent; linked ELF, converted app binary, checked image checksum/hash, built bootloader and partition images. No borrowed project archive, no hardware test. |
| DOIT ESP32 DEVKIT V1, 4 MB | `firmware build --target devkit-v1` stopped at missing PlatformIO Core. The required classic compiler package is also absent. No object, ELF, binary or checksum claimed. |
| S3 N16R8 | Not supported; no profile or artifact. Do not use the N8 image. |

Actual S3 outputs and full build log: `target/firmware/s3-n8/`. `metadata.json` records target, package versions, **bytes and SHA-256 for every output image and ELF**. A copy and a short build transcript are retained in `docs/build-evidence/`. `firmware.bin` is an **application** image, not a whole-board image. `bootloader.bin`, `partitions.bin` and `boot_app0.bin` remain separate. No boot verification or installation is implied.

### Reproduce the alternative N8 build on this checkout

```sh
# Run from the root of the matching source checkout.
mkdir -p target/firmware/s3-n8
# Cached, uninstalled pyserial 3.5 wheel; read it through Python zipimport.
wheel=$(find "$HOME/.cache/pip/http-v2" -name c61ad8ebffc33b4b5e52f9d8f705aeaec693c33443fc3edb68ea767c.body -print -quit)
printf '%s  %s\n' c4451db6ba391ca6ca299fb3ec7bae67a5c55dde170964c7a14ceefec02f2cf0 "$wheel" | sha256sum -c - && \
  PYTHONPATH="$wheel" python3 tools/build-cached-s3.py >target/firmware/s3-n8/build.log 2>&1
cat target/firmware/s3-n8/metadata.json
```

If the local Python interpreter already has pyserial, skip the wheel and run the script directly. A missing wheel is not permission to download. Use the **exit status of the build**, not the existence of old output, to decide success.

### Isolated PlatformIO plan — not executed

After explicit approval, create `.venv-pio` under the checkout using `python3 -m venv .venv-pio`; install trusted pinned Core 6.x from a verified offline wheelhouse (`.venv-pio/bin/python -m pip install --no-index --find-links /path/to/approved/wheels platformio==6.1.18`). First inventory wheels and their dependencies. Use the local venv on PATH for `espdoctor firmware doctor`. For classic builds stage the espressif32 6.4.0 manifest's **toolchain-xtensa-esp32 8.4.0+2021r2-patch5** in a project-local package cache, with the existing platform and framework packages. Request separate approval for any missing downloads. Set `PLATFORMIO_CORE_DIR` to that cache before invoking the sandboxed build. No sudo, global pip, package upgrades or upload target. Re-run `firmware build --target devkit-v1` and record ELF/image sizes, SHA-256 and build log before any physical acceptance work.
