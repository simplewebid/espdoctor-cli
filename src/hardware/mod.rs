pub mod boards;
pub mod components;
pub const REV: &str = "0.4.0-1";
#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::gpio::Family;
    #[test]
    fn database_records() {
        let mut names = std::collections::HashSet::new();
        for p in components::PARTS {
            assert!(names.insert(p.name));
            for field in [
                p.name,
                p.group,
                p.protocol,
                p.address,
                p.electrical,
                p.check,
                p.pattern,
                p.reference,
            ] {
                assert!(!field.is_empty())
            }
            assert_eq!(components::get(p.alias).unwrap().name, p.name)
        }
        assert_eq!(names.len(), 19);
        assert_eq!(boards::CHIPS.len(), 5);
        assert_eq!(boards::PROFILES.len(), 2);
        assert!(
            components::get("GPS")
                .unwrap()
                .electrical
                .contains("Unknown")
        );
        assert!(boards::profile("N16R8").is_err())
    }
    #[test]
    fn filters_and_family_boundaries() {
        assert_eq!(components::search("oled", "display", "i2c").len(), 2);
        assert!(components::get("unlisted").is_err());
        assert!(Family::S2.check(46, true).contains("input-only"));
        assert!(Family::C3.check(30, false).contains("Invalid"));
        assert!(!Family::C6.check(30, false).contains("Invalid"));
    }
}
