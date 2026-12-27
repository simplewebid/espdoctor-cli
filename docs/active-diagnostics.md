# Active diagnostics

Leave the existing application in place for Smart Diagnostic, Live and offline log analysis. They do not need the agent. Use active mode only with your own deliberately installed agent. An ordinary application need not understand JSON: without the v1 readiness announcement the host sends **zero serial payload bytes**. Opening a USB serial device may nevertheless reset the board.

1. Run `espdoctor detect` with the board unplugged, then plugged in. Set `PORT` to the exact enumerated UART bridge, close other serial clients, and verify the physical endpoint. Do not infer the board model from USB descriptors.
2. For an installed agent, choose one command below. Each operation acquires and releases its own descriptor. `CONNECTED` means open, not identified. `COMPATIBLE AGENT` means the self-reported HELLO passed validation. Neither label authenticates the device. Between operations the menu is disconnected.

```sh
espdoctor active connect --port "$PORT"
espdoctor active info --port "$PORT" --report system.json
espdoctor active memory --port "$PORT" --report memory.txt
espdoctor active monitor --port "$PORT" --interval 5
```

At the active prompt, type `yes` only after checking the endpoint and reset risk. For a deliberately unattended run `--confirm-agent` supplies that same confirmation; passive `--allow-reset` does not. Monitor polls system and memory data (interval 2–3600 seconds, default 5); Ctrl+C stops sampling. A decreasing uptime is consistent with a reset, not proof of its cause. Heap counts are allocator observations, not a RAM test. Zero usable PSRAM does not identify a module.

## Before communicating with peripherals

Verify the exact board schematic, pin exposure, attached devices, ground, logic levels and pull-ups. Disconnect actuators. The pin allowlist is a software limit, not a wiring recommendation. Set SDA and SCL to **different, verified GPIO numbers**, never header position numbers. For ESP32 the set is 21, 22, 25, 26, 27, 32, 33; for ESP32-S3 it is 4 through 18. The selected family must match HELLO. Examples below assume you have set `FAMILY` (`esp32` or `esp32-s3`), `SDA` and `SCL` from the actual circuit:

```sh
espdoctor active i2c-scan --port "$PORT" --family "$FAMILY" --sda "$SDA" --scl "$SCL"
espdoctor active sensor-test --port "$PORT" --family "$FAMILY" --sda "$SDA" --scl "$SCL" --sensor ssd1306 --address 0x3c
espdoctor active sensor-test --port "$PORT" --family "$FAMILY" --sda "$SDA" --scl "$SCL" --sensor mpu6050 --address 0x68
```

The host requests **separate circuit consent** after HELLO and capability/family checks. Without a terminal, both `--confirm-agent` and `--confirm-circuit` are necessary for these operations. Scan probes only 0x3C, 0x3D, 0x68 and 0x69. SSD1306 tests only address ACK (0x3C/0x3D); MPU6050 tests ACK and reads WHO_AM_I (0x75) at 0x68/0x69. Another device can ACK or return the same byte. No ACK does not diagnose damage; do not broaden the scan to compensate.

Reports use an unused `.txt` or `.json` destination or the menu's last successful report. Host-observed traffic, agent identity/counters, user-supplied wiring and peripheral replies via the agent have distinct labels. On handshake failure, check the intended UART, agent and permissions; return to passive mode rather than trying arbitrary commands.

### v0.6 extensions

`--repeat 1..5` explicitly requests that many separate observations, not retries; stop at the first transport or protocol error. Default: one observation at 100000 Hz. Explicit `--hz 100000` or `--hz 400000` requires `i2c_clock`; confirm all components, pull-ups and routing support the selected clock. Individual Wire operations use a 30 ms timeout. A successful scan separates ACKs and NACKs only for the four allowed addresses. Wire's classified address failure is not proof of an electrically observed NACK; short reads and other unclassified failures are bus errors. `sensor-test` accepts optional `--project DIR` and `--log FILE` for user-supplied historical context. Never assume the supplied project/log is from the same board. These options are not available in simulation.

`espdoctor active gpio-input --port "$PORT" --family "$FAMILY" --pin "$PIN"` requires `gpio_input`, the same pin allowlist, family match and independent circuit confirmation. It selects plain INPUT (no internal pull), observes 21 samples separated by 5 ms delays, and leaves the pin as input. Actual elapsed time and sampled transitions are returned. Short pulses may be missed; a floating input is not a reference state. No analog, continuity or voltage measurement. Never attach a pin of uncertain routing or electrical compatibility.
