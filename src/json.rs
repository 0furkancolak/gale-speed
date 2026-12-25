//! Writes JSON with its members in a fixed order. Saved results are read with `serde_json`.

use std::fmt::{self, Write};

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Integer(u64),
    Number(f64),
    Text(String),
    List(Vec<Json>),
    Object(Vec<(&'static str, Json)>),
}

impl Json {
    pub fn text(value: impl ToString) -> Self {
        Self::Text(value.to_string())
    }

    /// Three decimals are finer than any of the measurements.
    pub fn rounded(value: f64) -> Self {
        Self::Number((value * 1000.0).round() / 1000.0)
    }
}

impl fmt::Display for Json {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Bool(value) => write!(f, "{value}"),
            Self::Integer(value) => write!(f, "{value}"),
            Self::Number(value) if value.is_finite() => write!(f, "{value}"),
            // JSON has no way to write infinity or "not a number".
            Self::Null | Self::Number(_) => f.write_str("null"),
            Self::Text(value) => write_text(f, value),
            Self::List(items) => write_list(f, items),
            Self::Object(members) => write_object(f, members),
        }
    }
}

fn write_list(f: &mut fmt::Formatter<'_>, items: &[Json]) -> fmt::Result {
    f.write_char('[')?;
    for (position, item) in items.iter().enumerate() {
        write_separator(f, position)?;
        write!(f, "{item}")?;
    }
    f.write_char(']')
}

fn write_object(f: &mut fmt::Formatter<'_>, members: &[(&str, Json)]) -> fmt::Result {
    f.write_char('{')?;
    for (position, (name, value)) in members.iter().enumerate() {
        write_separator(f, position)?;
        write_text(f, name)?;
        write!(f, ":{value}")?;
    }
    f.write_char('}')
}

fn write_separator(f: &mut fmt::Formatter<'_>, position: usize) -> fmt::Result {
    if position == 0 { Ok(()) } else { f.write_char(',') }
}

fn write_text(f: &mut fmt::Formatter<'_>, text: &str) -> fmt::Result {
    f.write_char('"')?;
    for character in text.chars() {
        match character {
            '"' => f.write_str("\\\"")?,
            '\\' => f.write_str("\\\\")?,
            control if control < ' ' => write!(f, "\\u{:04x}", u32::from(control))?,
            other => f.write_char(other)?,
        }
    }
    f.write_char('"')
}
