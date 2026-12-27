# Offline embedded debugging (host 0.7.0)

Select only your own local inputs. No command here builds, flashes, opens a port, attaches GDB or launches a server. The existing N8 artifacts belong to the 0.6 agent. The following walkthrough needs no ESP32. Pick an unused destination for each report.

```sh
# Run from the root of the matching source checkout.
cargo build --release --locked
E=./target/release/espdoctor
D=target/firmware/s3-n8
L=tests/fixtures/crashes/xtensa.log
$E crash-analyze "$L"
$E backtrace --log "$L" --elf "$D/firmware.elf"
$E elf-info "$D/firmware.elf" --verbose
$E elf-info "$D/firmware.elf" --symbol _Z5setupv
$E memory-map --elf "$D/firmware.elf"
$E memory-map --map tests/fixtures/crashes/example.map
$E firmware inspect "$D/firmware.bin"
$E partitions inspect "$D/partitions.bin" --flash-size 8388608
$E build-inspect "$D"
$E debug doctor
$E debug targets
$E debug plan --target s3-n8
$E debug-report --log "$L" --elf "$D/firmware.elf" --firmware "$D/firmware.bin" --partitions "$D/partitions.bin" --source firmware/espdoctor-agent/src/main.cpp --report offline-debug.json
for scenario in null-pointer watchdog stack-overflow brownout; do
  $E simulate crash --scenario "$scenario"
done
```

**Interpretation:** the bundled log is synthetic. The walkthrough deliberately gives unresolved frames, even where fixture PCs happen to fall inside real code. For a real log, substitute the original text and the exact ELF from that build. An ELF alone cannot establish a crash/build match. Reports label observations, local artifacts, candidate symbol resolutions, documented meanings, hypotheses and uncertainty separately. Text/JSON use the existing private, no-overwrite exporter. Source input records a digest, not source content. Review any saved log excerpts before sharing them.

**Crash scope:** printable UTF-8 ESP-IDF text; target tokens for ESP32, S2, S3, C3 and C6. Matches Guru banners, Xtensa LoadProhibited, StoreProhibited, InstrFetchProhibited and IllegalInstruction, RISC-V named access faults and illegal instruction, and selected stack, heap, watchdog, allocation, assertion, abort and brownout messages. Exact wording and incomplete logs affect recognition. Architecture-specific explanations are withheld if incompatible or unknown. Reset banners are reported as evidence, not proof of a boot loop. Extracts explicit PC:SP pairs, or PC/MEPC when no pairs exist. Does not unwind arbitrary stack dumps, decode core dumps, or reconstruct missing frames. Max 64 frames; bounded excerpts, not a copy of the entire input.

**Symbols and tools:** only the PC is offered to architecture-appropriate GNU addr2line. Needs executable ELF sections and DWARF line data. Local file names are reduced to basenames. Fixed system/PlatformIO package locations are checked; custom tool locations may be reported missing. Tools run with cleared environment and bounded time, memory and output. GDB is used only for a version probe with initialization disabled. A host GDB binary is not evidence of target support. Actual adapter, target configuration, USB routing, permissions and attachment are PENDING on physical hardware.

References: Espressif ESP-IDF Programming Guide, [Xtensa fatal errors](https://docs.espressif.com/projects/esp-idf/en/v4.4/esp32s3/api-guides/fatal-errors.html), [RISC-V fatal errors](https://docs.espressif.com/projects/esp-idf/en/stable/esp32c3/api-guides/fatal-errors.html), [ESP32-S3 JTAG debugging](https://docs.espressif.com/projects/esp-idf/en/stable/esp32s3/api-guides/jtag-debugging/index.html). Tool command details: GNU Binutils Manual, addr2line. References are for readers; the CLI does not fetch them.
