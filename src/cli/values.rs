//! Values that follow an option.

use std::str::FromStr;

pub type Arguments = std::vec::IntoIter<String>;

pub fn required(name: &str, value: Option<String>) -> Result<String, String> {
    value.ok_or_else(|| format!("{name} needs a value"))
}

pub fn parse_value<T: FromStr>(name: &str, value: Option<String>) -> Result<T, String> {
    let text = required(name, value)?;
    text.parse().map_err(|_| format!("invalid value {text:?} for {name}"))
}

pub fn parse_within<T: FromStr + PartialOrd + std::fmt::Display>(
    name: &str,
    value: Option<String>,
    limits: std::ops::RangeInclusive<T>,
) -> Result<T, String> {
    let number = parse_value(name, value)?;
    if limits.contains(&number) {
        return Ok(number);
    }
    Err(format!("{name} must be between {} and {}", limits.start(), limits.end()))
}

/// Reads whole numbers with an optional decimal suffix: K, M or G.
pub fn parse_scaled(name: &str, value: Option<String>) -> Result<u64, String> {
    let text = required(name, value)?;
    let (digits, multiplier) = match text.to_ascii_uppercase().chars().last() {
        Some('K') => (&text[..text.len() - 1], 1_000),
        Some('M') => (&text[..text.len() - 1], 1_000_000),
        Some('G') => (&text[..text.len() - 1], 1_000_000_000),
        _ => (text.as_str(), 1),
    };
    digits.parse::<u64>().ok().and_then(|number| number.checked_mul(multiplier)).ok_or_else(|| {
        format!("invalid value {text:?} for {name}: use a whole number with K, M or G, such as 1500K")
    })
}
