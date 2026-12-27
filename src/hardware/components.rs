use crate::error::Result;
pub struct Part {
    pub name: &'static str,
    pub alias: &'static str,
    pub group: &'static str,
    pub protocol: &'static str,
    pub pins: &'static str,
    pub address: &'static str,
    pub electrical: &'static str,
    pub pattern: &'static str,
    pub symptom: &'static str,
    pub check: &'static str,
    pub reference: &'static str,
}
macro_rules! part {
    ($n:expr,$a:expr,$g:expr,$p:expr,$pins:expr,$addr:expr,$e:expr,$pat:expr,$s:expr,$c:expr,$r:expr) => {
        Part {
            name: $n,
            alias: $a,
            group: $g,
            protocol: $p,
            pins: $pins,
            address: $addr,
            electrical: $e,
            pattern: $pat,
            symptom: $s,
            check: $c,
            reference: $r,
        }
    };
}
const VAR: &str =
    "Unknown for the actual module; ratings, pull-ups and connector order vary by manufacturer.";
const NA: &str = "Not an I2C addressed device";
pub const PARTS: &[Part] = &[
    part!(
        "SSD1306 OLED",
        "SSD1306",
        "Display",
        "I2C/SPI",
        "SDA SCL",
        "0x3C/0x3D (I2C)",
        "SSD1306 IC logic VDD 1.65–3.3 V; not a breakout VIN rating.",
        "Adafruit_SSD1306",
        "SSD1306 not detected",
        "If intentionally absent, no repair indicated. Check selected interface and address.",
        "Solomon Systech SSD1306 datasheet; Adafruit SSD1306 OLED guide"
    ),
    part!(
        "SH1106 OLED",
        "SH1106",
        "Display",
        "I2C/SPI",
        "SDA SCL",
        "0x3C/0x3D (I2C)",
        VAR,
        "Adafruit_SH1106G",
        "Display initialization failed",
        "Verify controller type and board interface selection.",
        "Adafruit I2C Addresses and Troublesome Chips; SH1106 controller datasheet"
    ),
    part!(
        "LCD 1602 with I2C adapter",
        "LCD1602",
        "Display",
        "I2C",
        "SDA SCL",
        "Unknown; depends on expander and straps",
        VAR,
        "LiquidCrystal_I2C",
        "Adapter did not acknowledge",
        "Identify backpack IC, address straps and LCD mapping.",
        "NXP PCF8574/PCF8574A datasheet (only for backpacks using this IC)"
    ),
    part!(
        "DHT11",
        "DHT-11",
        "Sensor",
        "DHT single data",
        "DATA",
        NA,
        VAR,
        "DHT11",
        "DHT read failed",
        "Check sensor type, pull-up rail and read interval.",
        "Adafruit DHT11, DHT22 and AM2302 Sensors guide"
    ),
    part!(
        "DHT22",
        "AM2302",
        "Sensor",
        "DHT single data",
        "DATA",
        NA,
        VAR,
        "DHT22",
        "DHT read failed",
        "Verify DHT22 library selection and data timing.",
        "Adafruit DHT11, DHT22 and AM2302 Sensors guide"
    ),
    part!(
        "MPU6050",
        "MPU-6050",
        "Sensor",
        "I2C",
        "SDA SCL",
        "0x68/0x69 (AD0)",
        "Adafruit MPU6050 breakout includes a regulator and level shifting; do not assume clones do.",
        "Adafruit_MPU6050",
        "MPU6050 initialization failed",
        "Check AD0 and the selected bus.",
        "Adafruit MPU6050 6-DoF Accelerometer and Gyro: Pinouts"
    ),
    part!(
        "HC-SR04",
        "HCSR04",
        "Sensor",
        "Pulse timing",
        "TRIG ECHO",
        NA,
        "Classic HC-SR04 Echo can be 5 V; do not connect it directly to a 3.3 V GPIO.",
        "NewPing",
        "Ultrasonic measurement timeout",
        "Check exact variant, echo level compatibility and configured timeout.",
        "Adafruit Ultrasonic Sonar Distance Sensors: Pinouts"
    ),
    part!(
        "BME280",
        "BME-280",
        "Sensor",
        "I2C/SPI",
        "SDA SCL",
        "0x76/0x77",
        VAR,
        "Adafruit_BME280",
        "Sensor initialization failed",
        "Verify chip ID, interface straps and selected driver.",
        "Bosch BME280 datasheet BST-BME280-DS002"
    ),
    part!(
        "BMP280",
        "BMP-280",
        "Sensor",
        "I2C/SPI",
        "SDA SCL",
        "0x76/0x77",
        VAR,
        "Adafruit_BMP280",
        "Sensor initialization failed",
        "Verify chip identity rather than inferring it from an address.",
        "Bosch BMP280 datasheet BST-BMP280-DS001"
    ),
    part!(
        "DS18B20",
        "DS-18B20",
        "Sensor",
        "1-Wire",
        "DQ",
        NA,
        VAR,
        "DallasTemperature",
        "No devices on bus",
        "Verify pull-up and external versus parasite power configuration.",
        "Analog Devices DS18B20 datasheet Rev 6"
    ),
    part!(
        "L298N",
        "L298",
        "Actuator",
        "GPIO/PWM",
        "IN1 IN2 ENA",
        NA,
        "Separate motor and logic rails; jumper functions depend on the carrier.",
        "digitalWrite",
        "Motor driver error",
        "Check enable and direction configuration with load power disconnected.",
        "STMicroelectronics L298 dual full-bridge driver datasheet"
    ),
    part!(
        "TB6612FNG",
        "TB6612",
        "Actuator",
        "GPIO/PWM",
        "AIN1 AIN2 PWMA STBY",
        NA,
        "Motor supply VM and logic supply VCC are distinct on the IC.",
        "digitalWrite",
        "Motor driver error",
        "Check standby and enable configuration before energizing loads.",
        "Toshiba TB6612FNG datasheet, control logic"
    ),
    part!(
        "SG90",
        "SG-90",
        "Actuator",
        "Servo pulse",
        "SIGNAL",
        NA,
        VAR,
        "Servo",
        "Servo error",
        "Check pulse configuration and exact servo supply rating; GPIO is not a power source.",
        "TowerPro SG90 Digital product specification (genuine variant only)"
    ),
    part!(
        "MG90S",
        "MG-90S",
        "Actuator",
        "Servo pulse",
        "SIGNAL",
        NA,
        VAR,
        "Servo",
        "Servo error",
        "Check mechanical load and documented supply separately; do not command motion here.",
        "TowerPro MG90S product specification (genuine variant only)"
    ),
    part!(
        "Relay modules",
        "Relay",
        "Actuator",
        "Module dependent",
        "IN",
        NA,
        VAR,
        "digitalWrite",
        "Relay error",
        "Identify input polarity, isolation and supply; do not experiment with energized contacts.",
        "Exact module schematic required; e.g. Seeed Grove Relay guide (not universal)"
    ),
    part!(
        "NRF24L01+",
        "NRF24L01",
        "Communication",
        "SPI",
        "SCK MOSI MISO CSN CE",
        NA,
        VAR,
        "RF24",
        "NRF24L01 initialization failed",
        "Check SPI pins, CE and chip select; distinguish carrier from bare radio.",
        "Nordic nRF24L01+ Product Specification, data and control interface"
    ),
    part!(
        "UART GPS",
        "GPS",
        "Communication",
        "UART",
        "MODULE_TX MODULE_RX",
        NA,
        VAR,
        "HardwareSerial",
        "No serial sentences",
        "Check baud, direction and logic levels for this receiver.",
        "Adafruit Ultimate GPS: Pinouts (example only)"
    ),
    part!(
        "Voltage regulator modules",
        "Regulator",
        "Power",
        "Power only",
        "",
        NA,
        VAR,
        "None",
        "No firmware-specific signature",
        "Do not assign power terminals to GPIOs. Identify the regulator and exact module.",
        "Exact module schematic required; no universal regulator ratings"
    ),
    part!(
        "LM2596 buck converter",
        "LM2596",
        "Power",
        "Power only",
        "",
        NA,
        "TI LM2596 is a step-down IC; carrier output setting, thermal and current limits are unknown.",
        "None",
        "No firmware-specific signature",
        "Confirm variant and output setting independently before attaching a load.",
        "Texas Instruments LM2596 datasheet Rev G"
    ),
];
pub fn get(s: &str) -> Result<&'static Part> {
    PARTS
        .iter()
        .find(|p| p.name.eq_ignore_ascii_case(s) || p.alias.eq_ignore_ascii_case(s))
        .ok_or("Unknown component; use components --search TEXT".into())
}
pub fn search(s: &str, g: &str, proto: &str) -> Vec<&'static Part> {
    let contains = |a: &str, b: &str| {
        b.is_empty()
            || a.as_bytes()
                .windows(b.len())
                .any(|w| w.eq_ignore_ascii_case(b.as_bytes()))
    };
    PARTS
        .iter()
        .filter(|p| {
            (contains(p.name, s) || contains(p.alias, s))
                && contains(p.group, g)
                && contains(p.protocol, proto)
        })
        .collect()
}
impl Part {
    pub fn show(&self) {
        println!(
            "{} ({}) | {} | DB {}\nProtocol: {}\nDigital signals (I2C variant where applicable; motor channel A): {}\nAddress: {}\nElectrical: {}\nExample symptom: {}\nPossible causes: configuration or connection; physical cause unknown.\nVerify: {}\nSource pattern (not proof): {}\nReference: {}\nConfirm power and return connections from the exact module schematic.",
            self.name,
            self.alias,
            self.group,
            super::REV,
            self.protocol,
            self.pins,
            self.address,
            self.electrical,
            self.symptom,
            self.check,
            self.pattern,
            self.reference
        )
    }
}
