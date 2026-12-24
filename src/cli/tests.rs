use super::*;

fn parse_line(line: &str) -> Result<Command, String> {
    parse(line.split_whitespace().map(OsString::from))
}

fn parse_client_line(line: &str) -> ClientOptions {
    match parse_line(line) {
        Ok(Command::Client(options)) => options,
        other => panic!("expected client options, got {other:?}"),
    }
}

#[test]
fn server_listens_on_loopback_by_default() {
    let expected = ServerOptions { bind: Ipv4Addr::LOCALHOST.into(), port: DEFAULT_PORT };
    assert_eq!(parse_line("server"), Ok(Command::Server(expected)));
}

#[test]
fn server_accepts_an_address_and_a_port() {
    let expected = ServerOptions { bind: "::1".parse().unwrap(), port: 0 };
    assert_eq!(parse_line("server --bind ::1 --port 0"), Ok(Command::Server(expected)));
}

#[test]
fn client_defaults_to_tcp_in_one_direction_after_the_other() {
    let options = parse_client_line("client example");
    assert_eq!(options.host, "example");
    assert_eq!(options.transport, Transport::Tcp);
    assert_eq!(options.duration_secs, DEFAULT_DURATION_SECS);
    assert_eq!((options.omit_secs, options.parallel), (0, 1));
    assert_eq!(options.output, OutputFormat::Text);
    assert_eq!(
        options.direction.tests(),
        [Traffic::OneWay(Direction::Upload), Traffic::OneWay(Direction::Download)]
    );
}

#[test]
fn client_reads_udp_options() {
    let options =
        parse_client_line("client --udp --rate 20m --payload 500 --duration 3 --direction download host");
    let expected = Transport::Udp(UdpSettings { rate_bps: 20_000_000, payload_bytes: 500 });
    assert_eq!(options.transport, expected);
    assert_eq!(options.duration_secs, 3);
    assert_eq!(options.direction, DirectionChoice::Download);
}

#[test]
fn client_reads_load_and_output_options() {
    let options = parse_client_line("client host --parallel 4 --omit 2 --json --direction both");
    assert_eq!((options.parallel, options.omit_secs), (4, 2));
    assert_eq!(options.output, OutputFormat::Json);
    assert_eq!(options.direction.tests(), [Traffic::BothWays]);
}

#[test]
fn help_wins_over_everything_else() {
    assert_eq!(parse_line("client --help"), Ok(Command::Help));
}

#[test]
fn broken_command_lines_are_refused() {
    for line in [
        "",
        "bogus",
        "server --bind nowhere",
        "server --port 70000",
        "server extra",
        "client",
        "client host other",
        "client host --port",
        "client host --port 0",
        "client host --bogus",
        "client host --duration 0",
        "client host --duration 301",
        "client host --duration -5",
        "client host --direction sideways",
        "client host --rate 1M",
        "client host --parallel 0",
        "client host --parallel 17",
        "client host --parallel 2 --udp",
        "client host --omit 61",
        "client host --omit -1",
        "client host --json yes",
        "client host --payload 100",
        "client host --udp --rate 1",
        "client host --udp --rate K",
        "client host --udp --rate 1.5M",
        "client host --udp --rate 1é",
        "client host --udp --rate 99999999999999999999G",
        "client host --udp --rate 18446744073709551615G",
        "client host --udp --payload 9000",
    ] {
        assert!(parse_line(line).is_err(), "accepted {line:?}");
    }
}

#[test]
fn version_is_a_command_of_its_own() {
    assert_eq!(parse_line("--version"), Ok(Command::Version));
    assert_eq!(parse_line("-V"), Ok(Command::Version));
}

#[test]
fn fractional_rate_is_refused_with_a_usable_example() {
    let message = parse_line("client host --udp --rate 1.5M").unwrap_err();
    assert!(message.contains("whole number") && message.contains("1500K"), "{message}");
    assert!(parse_line("client host --udp --rate 1500K").is_ok());
}
