use super::*;

#[test]
fn text_is_drawn_side_by_side() {
    let expected = [" █    ███", "██    █ █", " █    █ █", " █    █ █", "███ █ ███"];
    assert_eq!(large("1.0"), expected);
}

#[test]
fn all_rows_have_the_same_width() {
    let rows = large("0123456789.- x");
    assert!(rows.iter().all(|row| row.chars().count() == rows[0].chars().count()));
}
