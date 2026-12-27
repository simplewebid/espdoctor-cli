# Future physical acceptance — all tests PENDING

No physical device was available in Phase 06. Simulator transcripts, checksum validation and ELF linking do not meet any physical acceptance criterion.

## Entry conditions (both boards)

Use a spare board you own with a matching printed module/PCB revision, its schematic, a known USB data cable and UART bridge, an isolated bench fixture, an appropriate meter and optionally a compatible logic analyzer. Obtain the exact peripheral breakout documentation. Keep actuators and unrelated loads disconnected. Independently verify supply, ground, logic levels, pin routing, address straps and pull-ups; do not use a GPIO as a power supply. Power off before changing connections. A pin allowlist is not a schematic.

Preserve the authorized original project/image, partition layout, bootloader settings and a tested recovery procedure **before** replacing any firmware. Stop if recovery or authorization is uncertain. Do not extract protected firmware, change security settings or install on a production board. Installation is manual and outside ESPDOCTOR. Record board markings, actual bridge, agent build hash, date and test witness. Save each report to a new destination. Restore the original via the authorized procedure at the end.

| Target / entry gate | Status |
|---|---|
| DOIT ESP32 DEVKIT V1, 4 MB; `devkit-v1`, classic compiler and linked artifact required first | PENDING |
| ESP32-S3-DevKitC-1 **N8**, 8 MB, no PSRAM; `s3-n8`, UART bridge rather than native USB CDC | PENDING |
| N16R8 or unknown module | Unsupported; do not substitute an N8 image |

Set `E=./target/release/espdoctor`; derive `PORT` from `$E detect` before/after connection. Set `FAMILY` to `esp32` or `esp32-s3` and `SDA`, `SCL`, `PIN` from the verified circuit, never from this test plan. Repeat the following for **each** supported target:

| Test | Commands / procedure | Acceptance (otherwise record failure or inconclusive) | Status |
|---|---|---|---|
| Passive regression, existing original application | `$E live --port "$PORT"`; `$E diagnose --port "$PORT" --sample --wait-start` | Receive expected known logs without an agent command; count pre-countdown data if emitted. Silence is inconclusive. | PENDING |
| Ordinary firmware gate | With owner's consent, `$E active connect --port "$PORT"`; observe UART TX independently | No host payload without announcement; timeout, not a simulated replacement. Opening may reset. | PENDING |
| Agent compatibility and counters | After manual setup: `$E active connect --port "$PORT"`, then `active info`, `active memory`, `active monitor` with same `--port` | Matching family, agent/protocol and supported operations; plausible self-reported counters, clean Ctrl+C. Not an accuracy or stress test. | PENDING |
| Circuit denial | Begin scan below, decline second confirmation | No I2C traffic on analyzer; descriptor released. | PENDING |
| SSD1306 | Commands below; repeat absent-device check after powering off and safely removing only that peripheral | A configured present module ACKs; absent address has no ACK on a bus with no other listener there. No panel functionality claim. | PENDING |
| MPU6050 | Test each physically configured AD0 address, power off before changing straps | ACK and WHO_AM_I 0x68 consistent with selected part; unexpected byte recorded as mismatch, not damage. No acceleration/calibration claim. | PENDING |
| Repeated scan / timing | Compare analyzer observations at 100 kHz; use 400 kHz **only** if fixture supports it | Only four allowed addresses; requested count, STOP/release and no extra commands. A bus error is not an ACK. | PENDING |
| GPIO input | `active gpio-input` below; use independently safe stable low/high fixture inputs separately | Last sample agrees with known stable input, no output drive or pulls; counts bounded. Fast pulses may be missed. | PENDING |
| Transport loss | Disconnect USB during a read-only monitor session; repeat Ctrl+C while waiting | Prompt stop, no automatic fallback/retry; distinguish communication status from device health. | PENDING |
| Reference-only profiles | `$E profiles bme280` (repeat for bmp280, ds18b20, dht11, dht22); attempt selection in `active sensor-test` | Active profile refused before opening port. No physical reads promised; SPI unavailable. | PENDING |
| Restore | Use original authorized recovery procedure, then repeat passive baseline | Original expected behavior restored; record exceptions, do not claim success by inference. | PENDING |

```sh
$E active i2c-scan --port "$PORT" --family "$FAMILY" --sda "$SDA" --scl "$SCL" --hz 100000 --repeat 2
$E active sensor-test --port "$PORT" --family "$FAMILY" --sda "$SDA" --scl "$SCL" --sensor ssd1306 --address "$OLED_ADDR" --report oled.json
$E active sensor-test --port "$PORT" --family "$FAMILY" --sda "$SDA" --scl "$SCL" --sensor mpu6050 --address "$IMU_ADDR" --report imu.json
$E active gpio-input --port "$PORT" --family "$FAMILY" --pin "$PIN" --report input.txt
```

Set OLED_ADDR and IMU_ADDR from the actual address straps. For a missing response first verify endpoint, address, supply and reported connections; stop before replacing a part. Archive observations separately from causes and simulation reports.

## Phase 08 — physical acceptance (not performed)

The release CLI exercises files only. No physical instrument, board or probe was activated. These gates require separate authorization, identified equipment, verified input ratings and a reviewer-approved fixture. Record reference accuracy, sample rate, timestamp precision and channel mapping before comparing results. A virtual trace cannot close any row.

| Check | Acceptance evidence required | Status |
|---|---|---|
| Input safety and loading | Verify voltage domain, isolation/grounding, protected input-only configuration and loading against the identified equipment specifications. | PENDING |
| Digital timing | Compare known PWM period, duty and pulse widths against an independent reference within a predeclared timing tolerance; document missed-edge limits. | PENDING |
| UART, I²C and SPI | Compare mapped events, directions and bytes against a reference capture, including framing errors, NACK and incomplete transfers. No invented bytes. | PENDING |
| Voltage and current | Compare synchronized readings, integrated energy and excursion duration against a calibrated reference within declared uncertainty. | PENDING |
| Companion capture | Verify timestamp drift, overflow indication, bounded capture termination and absence of output drive; design only in this release. | PENDING |

## Beta board matrix — future independent checks

For **each** row record exact board/module, USB path type, firmware identity, consent and independent instrument/reference. Separate physical measurement, firmware report, host observation and synthetic fixture. The supplied S3 ROM transcript (power-on reset, firmware reporting absent SSD1306 at 0x3C) remains a single historical passive observation, not acceptance for any module variant.

| Board under consideration | Detect / serial permissions / passive logs | ROM identification / live logs / disconnect recovery | Agent handshake / I²C replies / SSD1306 / MPU6050 / GPIO input |
|---|---|---|---|
| ESP32 DevKit V1 | PENDING | PENDING | PENDING — matching classic build required |
| ESP32-S2 | PENDING | PENDING | PENDING — no approved target profile |
| ESP32-S3, verified N8 | PENDING | PENDING | PENDING — compiled artifact, not bench tested |
| ESP32-S3 N16R8 | PENDING | PENDING | PENDING — do not substitute N8 firmware |
| ESP32-C3 | PENDING | PENDING | PENDING — no approved target profile |
| ESP32-C6 | PENDING | PENDING | PENDING — no approved target profile |

For unsupported profiles stop before active testing. For approved fixtures follow the per-test criteria above; record unexplained results as inconclusive, not damaged hardware.
