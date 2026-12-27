# Analyze a recording without a board

Run from the repository root after `cargo build --release --locked`. All fixtures below are authored examples, not physical measurements.

```sh
E=./target/release/espdoctor
F=tests/fixtures/signals
OUT=$(mktemp -d)
$E simulate signal --list
$E simulate signal --scenario pwm --export "$OUT/pwm.json"
$E signal inspect "$OUT/pwm.json"
$E signal import "$F/pwm.csv" --export "$OUT/imported.json"
$E signal analyze "$F/pwm.csv" --channel D0
$E signal waveform "$F/pwm.csv" --channel D0 --width 30 --ascii
$E decode uart "$F/uart.json" --channel TX --baud 1000
$E decode i2c "$F/i2c.csv" --sda SDA --scl SCL
$E decode spi "$F/spi3.csv" --sck SCK --mosi A --miso B --cs CS --mode 3 --order msb
$E power analyze "$F/power.csv" --below-v 3 --report "$OUT/power.json"
$E correlate --project "$F/project" --log tests/fixtures/esp32s3-no-oled.log --signal "$F/i2c.csv" --sda SDA --scl SCL --component ssd1306
$E probe doctor
```

`--export` writes a recording; `--report` writes findings, not a replayable recording. Both require unused paths. Decoders withhold data bytes by default, but still report metadata such as I²C addresses and ACK/NACK. `--show-payload` includes bytes in the terminal **and** in any saved report. Recording exports contain the underlying signal regardless of that flag.

PWM frequency uses complete rise-to-rise periods; duty is total high time divided by total period across those cycles. Unknown states break continuity. In the PWM fixture, a complete cycle is 10 µs with 3 µs high: 100 kHz, 30% duty. Waveforms summarize time bins (4–200 columns); `*` means multiple changes, not a count or a known pulse width.

Power analysis integrates timestamped sample values by trapezoids; with both channels it integrates the **sample products** in watts. Threshold duration assumes linear voltage between samples. In the fixture, powers of 4, 4 and 2 W at 0, 1 and 3 s give 10 J; the voltage is below 3 V for 2.5 s. The recording cannot establish what happened between samples.

Correlation keeps static configuration, log findings, supplied wiring context and recording observations separate. It does not align clocks or infer that the selected files came from one device. I²C is the default; `--protocol uart|spi|power` uses the same mappings or thresholds as the corresponding analyzer. Consult [formats and limits](recording-formats.md), [decoder assumptions](protocol-decoding.md), [adapter readiness](external-probe.md) and the [physical validation checklist](hardware-validation.md).