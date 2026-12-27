# First run — no board needed

From the extracted directory:

```sh
E=./bin/espdoctor
$E --version
$E doctor --verbose
$E simulate run --scenario healthy
$E simulate signal --scenario pwm
$E simulate crash --scenario watchdog
$E component ssd1306
```

Run `$E` in a terminal for the numbered menu; `0` exits. All the examples above run offline. No firmware is included. For a real endpoint `detect` lists metadata only. Do not enable `--probe`, `--sample` or active commands unless authorized and safe. Serial output cannot measure voltage, continuity, wiring or damage. Electrical validation remains PENDING.
