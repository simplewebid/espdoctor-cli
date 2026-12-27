use super::{
    analysis, decode,
    import::{self, Rec},
    virtual_probe,
};
fn rec(s: &str) -> Rec {
    import::parse(s.as_bytes()).unwrap()
}
const PWM: &str = include_str!("../../tests/fixtures/signals/pwm.csv");
const POWER: &str = include_str!("../../tests/fixtures/signals/power.csv");
const UART: &str = include_str!("../../tests/fixtures/signals/uart.json");
const I2C: &str = include_str!("../../tests/fixtures/signals/i2c.csv");
#[test]
fn digital_layouts() {
    let r = rec("time_ns,channel,state\n0,A,1\n1,B,X\n1,A,0");
    assert_eq!(r.digital("B").unwrap(), [-1, -1]);
    assert!(r.digital("missing").is_err());
    let r = rec("time_ms,D0,D1\n0,0,1\n0.001,1,X");
    assert_eq!(r.rate(), Some(1e6));
}
#[test]
fn malformed_time() {
    for t in ["NaN", "-1", "0.0000000001", "18446744073709551616", "1e3"] {
        assert!(import::parse(format!("time_s,D0\n{t},1").as_bytes()).is_err())
    }
    for s in [
        "time_s,D0\n1,0\n0,1",
        "time_ns,D0\n0,1\n0,1",
        "time_s,channel,state\n0,A,1\n0,A,0",
    ] {
        assert!(import::parse(s.as_bytes()).is_err())
    }
}
#[test]
fn invalid_analog() {
    for v in ["NaN", "-inf", "1e400", "", "1e35"] {
        assert!(import::parse(format!("time_us,voltage_v\n0,{v}").as_bytes()).is_err())
    }
}
#[test]
fn bounds() {
    assert!(import::parse(&vec![32; import::LIMIT as usize + 1]).is_err());
    assert!(
        import::parse(
            format!(
                "time_ns,D0\n{}",
                (0..65537).map(|t| format!("{t},0\n")).collect::<String>()
            )
            .as_bytes()
        )
        .is_err()
    )
}
#[test]
fn invalid_channels() {
    for s in [
        "time_s,D0,D0\n0,1,1",
        "time_s,D0,D1\n0,1",
        "time_ps,A\n0,1",
        "time_us,1A\n0,1",
        "time_s,current_a,TX\n0,1,1",
    ] {
        assert!(import::parse(s.as_bytes()).is_err())
    }
}
#[test]
fn pwm_cycle_math() {
    let s = analysis::timing(&rec(PWM), "D0").unwrap();
    for v in [
        "frequency 100000.000 Hz",
        "duty 30.00%",
        "complete_cycles=2",
        "high width mean 3000.00",
        "low width mean 7000.00",
        "incomplete pulses=2",
    ] {
        assert!(s.contains(v), "{s}")
    }
}
#[test]
fn constant() {
    let s = analysis::timing(&rec("time_s,A\n0,1\n1,1"), "A").unwrap();
    assert!(s.contains("no complete") && s.contains("incomplete pulses=1"))
}
#[test]
fn unknown_breaks_cycle() {
    let s = analysis::timing(&rec("time_ms,A\n0,0\n1,1\n2,X\n3,0\n4,1"), "A").unwrap();
    assert!(s.contains("complete_cycles=0") && s.contains("unknown states=true"))
}
#[test]
fn waveform_collision() {
    let s = analysis::wave(&rec(PWM), "D0", 4, true).unwrap();
    assert!(s.lines().last().unwrap().starts_with("D0 *"));
}
#[test]
fn waveform_unknown() {
    let s = analysis::wave(&rec("time_us,A,B\n0,X,1\n1,X,0"), "A,B", 4, true).unwrap();
    assert!(s.contains("A ????\nB ---|"))
}
#[test]
fn uart_byte() {
    let s = decode::uart(&rec(UART), "TX", 1000, true).unwrap();
    assert!(s.contains("1000000 ns  byte 0x5A printable Z"));
}
#[test]
fn uart_bad_stop() {
    let s = decode::uart(&rec(&UART.replace("10,TX,1", "10,TX,0")), "TX", 1000, true).unwrap();
    assert!(s.contains("framing error") && s.contains("0 valid bytes"));
}
#[test]
fn uart_truncated() {
    let s = decode::uart(
        &rec(&UART.replace("11,TX,1", "10.1,TX,1")),
        "TX",
        1000,
        true,
    )
    .unwrap();
    assert!(s.contains("incomplete frame"));
}
#[test]
fn unknown_precision() {
    let d = rec(&UART.replace("resolution_ns=1000", "resolution_ns=unknown"));
    assert!(decode::uart(&d, "TX", 1000, true).is_err());
    assert!(decode::uart(&rec("time_ms,TX\n0,1\n1,0\n2,1"), "TX", 1000, true).is_err());
}
#[test]
fn i2c_repeated_start() {
    let s = decode::i2c(&rec(I2C), "SDA", "SCL", false).unwrap();
    for v in [
        " START",
        "repeated START",
        "address 0x3C W ACK",
        "address 0x3C R NACK",
        " STOP",
    ] {
        assert!(s.contains(v), "{s}")
    }
}
#[test]
fn spi_modes() {
    for (m, s) in [
        include_str!("../../tests/fixtures/signals/spi0.csv"),
        include_str!("../../tests/fixtures/signals/spi1.csv"),
        include_str!("../../tests/fixtures/signals/spi2.csv"),
        include_str!("../../tests/fixtures/signals/spi3.csv"),
    ]
    .iter()
    .enumerate()
    {
        for (lsb, pair) in [
            (false, "MOSI 0x96 MISO 0x69"),
            (true, "MOSI 0x69 MISO 0x96"),
        ] {
            let s = decode::spi(&rec(s), ["SCK", "A", "B", "CS"], m as u8, lsb, true).unwrap();
            assert!(s.contains(pair), "{s}");
        }
    }
}
#[test]
fn spi_partial() {
    let s = include_str!("../../tests/fixtures/signals/spi0.csv")
        .lines()
        .take(12)
        .collect::<Vec<_>>()
        .join("\n");
    let s = decode::spi(&rec(&s), ["SCK", "A", "B", "CS"], 0, false, true).unwrap();
    assert!(s.contains("3 pending bits") && !s.contains("MOSI 0x"));
}
#[test]
fn threshold_and_energy() {
    let s = analysis::power(&rec(POWER), Some(3.), Some(3.)).unwrap();
    for v in [
        "average 3.333333 W; energy 10.000000 J",
        "below 3 V: 1 excursion(s), 2.500000000 s",
        "above 3 V: 1 excursion(s), 0.500000000 s",
    ] {
        assert!(s.contains(v), "{s}")
    }
}
#[test]
fn no_current_no_power() {
    let s = analysis::power(&rec("time_ns,voltage_v\n0,3.3"), None, None).unwrap();
    assert!(s.contains("Power unavailable") && !s.contains("energy"));
}
#[test]
fn simulations_roundtrip() {
    for s in virtual_probe::CASES.split_whitespace() {
        let b = virtual_probe::generate(s).unwrap();
        assert_eq!(b, virtual_probe::generate(s).unwrap());
        assert!(rec(&b).synthetic());
    }
}

#[test]
fn partial_address_before_restart() {
    let r = rec("time_us,D,C\n0,1,1\n1,0,1\n2,0,0\n3,1,0\n4,1,1\n5,0,1");
    let events = decode::i2c(&r, "D", "C", false).unwrap();
    assert!(events.contains("incomplete byte before repeated START"));
    assert!(!events.contains("address 0x"));
}
#[test]
fn simultaneous_edges_are_not_bits() {
    let r = rec("time_us,D,C\n0,1,1\n1,0,1\n2,0,0\n3,1,1");
    assert!(
        decode::i2c(&r, "D", "C", true)
            .unwrap()
            .contains("simultaneous data/clock")
    );
    let r = rec("time_us,C,O,I,S\n0,0,0,0,1\n1,0,0,0,0\n2,1,1,0,0");
    assert!(
        decode::spi(&r, ["C", "O", "I", "S"], 0, false, true)
            .unwrap()
            .contains("indeterminate sampling edge")
    );
}
