use super::*;

#[test]
fn every_row_has_the_columns_of_the_header() {
    let complete = Row {
        upload_bps: Some(1e6),
        download_bps: Some(2.4),
        upload_lost_percent: Some(0.5),
        download_lost_percent: Some(0.0),
        idle_ms: Some(1.0),
        loaded_ms: Some(12.3456),
        error: None,
    };
    assert_eq!(complete.to_csv(), "1000000,2,0.500,0.000,1.000,12.346,");
    for row in [complete, Row::default()] {
        let columns = HEADER.split(',').count() - 1;
        assert_eq!(row.to_csv().split(',').count(), columns);
    }
}

#[test]
fn errors_are_quoted() {
    let row = Row { error: Some("a \"b\", c\nd".to_owned()), ..Row::default() };
    assert_eq!(row.to_csv(), ",,,,,,\"a \"\"b\"\", c d\"");
}
