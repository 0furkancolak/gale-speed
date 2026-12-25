use super::*;

fn parsed(json: &Json) -> serde_json::Value {
    serde_json::from_str(&json.to_string()).unwrap()
}

#[test]
fn nested_values_are_valid_json() {
    let json = Json::Object(vec![
        ("list", Json::List(vec![Json::Integer(u64::MAX), Json::Number(0.125), Json::Null])),
        ("empty", Json::Object(Vec::new())),
        ("flag", Json::Bool(true)),
    ]);
    let expected = serde_json::json!({"list": [u64::MAX, 0.125, null], "empty": {}, "flag": true});
    assert_eq!(parsed(&json), expected);
}

#[test]
fn special_characters_survive() {
    let text = "quote \" backslash \\ newline \n control \u{1} ğüş 🚀";
    assert_eq!(parsed(&Json::text(text)), text);
}

#[test]
fn numbers_json_cannot_express_become_null() {
    assert_eq!(parsed(&Json::Number(f64::NAN)), serde_json::Value::Null);
    assert_eq!(parsed(&Json::Number(f64::INFINITY)), serde_json::Value::Null);
}
