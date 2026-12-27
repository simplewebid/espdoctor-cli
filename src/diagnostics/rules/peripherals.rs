use crate::diagnostics::models::{Finding, State};
pub fn match_line(s: &str) -> Option<Finding> {
    let msg = s.strip_prefix("error:").unwrap_or(s).trim();
    if msg.starts_with("ssd1306 not detected at ")
        && msg.split_whitespace().last().is_some_and(|a| {
            a.len() == 4 && a.starts_with("0x") && a[2..].bytes().all(|b| b.is_ascii_hexdigit())
        })
    {
        return Some(Finding::log(
            "peripheral.ssd1306",
            "Peripheral",
            State::Warning,
            "SSD1306 OLED: peripheral not detected",
            "OLED not connected; incorrect wiring; missing power; incorrect I2C address; incorrect GPIO configuration; hardware malfunction (not confirmed).",
            "If no OLED is attached, this is expected; no repair is indicated. Otherwise check connection and power first, then configured address and GPIOs.",
        ));
    }
    let specific = match msg.trim_end_matches('.') {
        "ssd1306 init failed" | "ssd1306 initialization failed" => Some((
            "display.ssd1306.init",
            "SSD1306 initialization failed",
            "If intentionally absent this is expected; otherwise check controller and interface selection.",
        )),
        "i2c device not detected" => Some((
            "bus.i2c.absent",
            "I2C device not detected",
            "Check the intended address and bus. The component is unknown.",
        )),
        "mpu6050 init failed" | "mpu6050 initialization failed" => Some((
            "sensor.mpu6050",
            "MPU6050 initialization failed",
            "Check selected I2C bus, address and AD0 setting.",
        )),
        "dht read failed" | "dht sensor read failed" => Some((
            "sensor.dht",
            "DHT read failed",
            "Check sensor presence, configured pin, timing and library selection. Exact DHT model unknown.",
        )),
        "ultrasonic measurement timeout" => Some((
            "sensor.ultrasonic",
            "Ultrasonic measurement timed out",
            "Check timeout, signal roles and exact module logic levels.",
        )),
        "spi peripheral communication failure" => Some((
            "bus.spi",
            "SPI communication failure",
            "Verify selected bus and chip-select assignment; peripheral unknown.",
        )),
        "nrf24l01 initialization failed" | "nrf24l01+ initialization failed" => Some((
            "radio.nrf24",
            "NRF24L01 initialization failed",
            "Verify radio variant, SPI, CE and chip-select configuration.",
        )),
        "motor driver error" | "actuator error" => Some((
            "actuator.error",
            "Actuator or driver error reported",
            "Identify the driver and configuration; keep load power disconnected during inspection.",
        )),
        _ => None,
    };
    if let Some((id, title, action)) = specific {
        return Some(Finding::log(
            id,
            "Peripheral",
            State::Warning,
            title,
            "Absent peripheral, configuration or communication issue; physical cause not confirmed.",
            action,
        ));
    }
    for (tag, id, title) in [
        ("i2c", "bus.i2c", "I2C communication error reported"),
        ("spi", "bus.spi", "SPI communication error reported"),
        (
            "sensor",
            "peripheral.sensor",
            "Sensor initialization failure reported",
        ),
        (
            "serial",
            "bus.serial",
            "Serial communication error reported",
        ),
        ("uart", "bus.serial", "Serial communication error reported"),
    ] {
        let signatures = if tag == "sensor" {
            &[
                "initialization failed",
                "init failed",
                "failed to initialize",
            ][..]
        } else {
            &[
                "communication error",
                "transaction failed",
                "transfer failed",
                "communication failed",
                "timeout",
                "nack",
                "bus error",
                "read failed",
                "write failed",
            ][..]
        };
        let Some(detail) = msg
            .strip_prefix(tag)
            .and_then(|rest| rest.strip_prefix([' ', ':']))
        else {
            continue;
        };
        if signatures.iter().any(|sig| {
            detail
                .trim_start()
                .strip_prefix(sig)
                .is_some_and(|tail| tail.is_empty() || tail.starts_with([':', ' ', '.']))
        }) {
            return Some(Finding::log(
                id,
                "Peripheral",
                State::Warning,
                title,
                "Connection, configuration or peer response; physical cause not confirmed.",
                "Confirm that the peripheral is expected and present, then check power and bus configuration.",
            ));
        }
    }
    None
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_component_evidence_only() {
        for (line, id) in [
            ("dht read failed", "sensor.dht"),
            ("error: mpu6050 initialization failed", "sensor.mpu6050"),
            ("i2c device not detected", "bus.i2c.absent"),
            ("motor driver error", "actuator.error"),
            ("nrf24l01 initialization failed", "radio.nrf24"),
            ("ultrasonic measurement timeout", "sensor.ultrasonic"),
            ("spi peripheral communication failure", "bus.spi"),
        ] {
            assert_eq!(match_line(line).unwrap().id, id)
        }
        assert!(match_line("test string: dht read failed").is_none());
        assert!(match_line("device missing").is_none());
    }
}
