//! Large digits made of blocks.

#[cfg(test)]
mod tests;

pub const HEIGHT: usize = 5;

/// Characters without a glyph, such as spaces, stay empty.
const EMPTY: [&str; HEIGHT] = ["   "; HEIGHT];
const GLYPHS: [(char, [&str; HEIGHT]); 12] = [
    ('0', ["███", "█ █", "█ █", "█ █", "███"]),
    ('1', [" █ ", "██ ", " █ ", " █ ", "███"]),
    ('2', ["███", "  █", "███", "█  ", "███"]),
    ('3', ["███", "  █", "███", "  █", "███"]),
    ('4', ["█ █", "█ █", "███", "  █", "  █"]),
    ('5', ["███", "█  ", "███", "  █", "███"]),
    ('6', ["███", "█  ", "███", "█ █", "███"]),
    ('7', ["███", "  █", "  █", "  █", "  █"]),
    ('8', ["███", "█ █", "███", "█ █", "███"]),
    ('9', ["███", "█ █", "███", "  █", "███"]),
    ('.', [" ", " ", " ", " ", "█"]),
    ('-', ["   ", "   ", "███", "   ", "   "]),
];

pub fn large(text: &str) -> [String; HEIGHT] {
    std::array::from_fn(|row| {
        let columns: Vec<&str> = text.chars().map(|character| glyph(character)[row]).collect();
        columns.join(" ")
    })
}

fn glyph(character: char) -> [&'static str; HEIGHT] {
    GLYPHS.iter().find(|(known, _)| *known == character).map_or(EMPTY, |(_, glyph)| *glyph)
}
