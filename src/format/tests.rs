use super::*;

#[test]
fn picks_the_largest_fitting_unit() {
    assert_eq!(rate(999.0), "999.00 bit/s");
    assert_eq!(rate(1_500_000.0), "1.50 Mbit/s");
    assert_eq!(rate(9_870_000_000.0), "9.87 Gbit/s");
    assert_eq!(size(125_000), "125.00 kB");
}

#[test]
fn stays_on_the_last_unit_for_huge_values() {
    assert_eq!(size(5_000_000_000_000_000), "5000.00 TB");
}

#[test]
fn division_by_zero_is_reported_as_zero() {
    assert_eq!(bits_per_second(10, Duration::ZERO), 0.0);
    assert_eq!(percentage(0, 0), 0.0);
}

#[test]
fn computes_rate_and_percentage() {
    assert_eq!(bits_per_second(1000, Duration::from_secs(2)), 4000.0);
    assert_eq!(percentage(1, 4), 25.0);
}
