# ESPDOCTOR serial protocol v1

UART, 115200 8N1, one ASCII JSON object per LF-terminated line (CRLF accepted). No binary framing or unbounded log capture. Send compact JSON: names and values are case-sensitive, text uses printable ASCII without escapes, numbers are nonnegative integers. Duplicate keys, extra fields, malformed types and oversized frames are not extensions. Agent request buffer: 384 bytes before LF including optional CR; host response limit: 1024 bytes before LF. Only one outstanding request. No retransmission of electrical operations.

After host consent and open, listen for up to six seconds. The agent announces about once per second, including between responses:

```json
{"protocol":1,"event":"ESPDOCTOR_AGENT_READY"}
```

Ignore unrelated bounded startup lines before readiness. Only then send HELLO. The host starts from a fresh random ID seed and increments the unsigned request ID on each request. Example exchange (ID illustrative):

```json
{"protocol":1,"request_id":781,"command":"HELLO","params":{}}
{"protocol":1,"request_id":781,"status":"ok","result":{"agent":"ESPDOCTOR","firmware_version":"0.5.0","family":"ESP32-S3","capabilities":["system_info","memory_info","i2c_scan","sensor_test","ping","capabilities"]}}
```

The host requires the same ID and protocol, `ESPDOCTOR`, numeric three-part firmware version, a supported family (`ESP32` or `ESP32-S3`), and a list of unique known capabilities. An operation may only use capabilities advertised here. IDs correlate messages; they are not credentials. Firmware's HELLO latch is not authorization or a physical circuit interlock. Consent is enforced by the host CLI, not against arbitrary serial clients.

| Command | Params | Successful result fields |
|---|---|---|
| HELLO | `{}` | agent, firmware_version, family, capabilities |
| PING | `{}` | pong: true |
| CAPABILITIES | `{}` | capabilities (array of lowercase names) |
| SYSTEM_INFO | `{}` | family, sdk, revision, cores, cpu_mhz, uptime_ms, reset_reason |
| MEMORY_INFO | `{}` | heap_total, heap_free, heap_min, heap_largest, flash_reported, psram_usable, psram_free (bytes) |
| I2C_SCAN | sda, scl | acks: array of distinct 7-bit addresses in the four-address allowlist |
| SENSOR_TEST | sda, scl, sensor, address | address, ack (boolean), identity (byte for an acknowledged MPU6050 register read; otherwise null) |

Apart from HELLO, capability names are lowercase command names. System and memory counters may be `null` (unknown); memory free/min/largest values must be internally consistent. `flash_reported` is the API's size, not a flash test. I2C params are GPIO integers and, for a test, a lowercase sensor name plus numeric address. See `active-diagnostics.md` for exact host and agent limits. Monitor is a host operation using SYSTEM_INFO and MEMORY_INFO, not a firmware command.

```json
{"protocol":1,"request_id":782,"status":"error","error":{"code":"bus_error"}}
```

Other agent errors: `invalid_request`, `invalid_params`, `hello_required`, `unknown_command`. A malformed request may receive ID 0 when no usable ID is known. After sending, the host skips valid beacons but rejects malformed replies, wrong ID/version, unknown status or invalid result fields. Each request has one three-second write/read deadline. On failure stop; do not infer device health from timeout, cancellation or disconnect.

### Backward-compatible v0.6 negotiation

HELLO still advertises legacy capability names. When `capabilities` is advertised the v0.6 host next sends `CAPABILITIES {}`: its exact result object contains one `capabilities` array. It must include every HELLO capability and may add `gpio_input` and `i2c_clock`. Duplicate/unknown names and reduced sets are rejected. Legacy agents need not implement either extension. The host does not probe an unsupported command. The agent requires strictly increasing IDs after HELLO; a new HELLO with a different ID starts a new correlation sequence. Repeated or stale IDs within a sequence return `duplicate_request` without touching pins. This is not authentication or replay protection across restarts. Never resend after a lost reply.

With `i2c_clock`, I2C_SCAN and SENSOR_TEST accept optional integer `hz` (100000 or 400000). Omission preserves the old request schema and rate. Repetition is a host loop of 1–5 observations, each with a new ID. Wire timeout at address phase is `bus_timeout`; other communication/short-read failures are `bus_error`, not successful NACKs. Host serial timeout and endpoint loss are distinguished as `transport.timeout` and `transport.disconnected`. Mismatched IDs, versions, schemas or malformed frames end the operation without subsequent commands.

`GPIO_INPUT {"pin":8}` is illustrative, not a wiring recommendation. Result schema: `{"pin":8,"last":1,"elapsed_ms":101,"samples":21,"transitions":2}`. Pin must match, last is 0/1, transitions 0–20, accepted elapsed time 100–2500 ms. No pull configuration, pin sweep, output drive, or waveform generation.

Active JSON keeps its v1 evidence array and version fields, adding `synthetic`, `scenario`, and `component_profile`. Simulation uses `mode: simulation`, `synthetic: true` and explicit warning text; it uses the real host transport without recording a physical port. The host does not automatically retry electrical operations or turn simulated observations into physical findings.
