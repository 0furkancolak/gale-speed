use super::*;

#[test]
fn search_finds_every_border() {
    for border in [64, 65, 1472, 8972, 65_506, 65_507] {
        let found = largest_fitting(64, 65_507, |payload| Ok(payload <= border));
        assert_eq!(found.unwrap(), border);
    }
}

#[test]
fn search_needs_few_probes() {
    let mut probes = 0;
    largest_fitting(64, 65_507, |payload| {
        probes += 1;
        Ok(payload <= 1472)
    })
    .unwrap();
    assert!(probes <= 16, "{probes}");
}

#[test]
fn headers_depend_on_the_ip_version() {
    assert_eq!(header_length("127.0.0.1:1".parse().unwrap()), 28);
    assert_eq!(header_length("[::ffff:127.0.0.1]:1".parse().unwrap()), 28);
    assert_eq!(header_length("[::1]:1".parse().unwrap()), 48);
}
