use super::*;
use crate::settings::{Direction, TcpSettings, Traffic, Transport, UdpSettings};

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
    let expected =
        ServerOptions { bind: Ipv4Addr::LOCALHOST.into(), port: DEFAULT_PORT, ..ServerOptions::default() };
    assert_eq!(parse_line("server"), Ok(Command::Server(expected)));
}

#[test]
fn server_accepts_an_address_and_a_port() {
    let expected = ServerOptions { bind: "::1".parse().unwrap(), port: 0, ..ServerOptions::default() };
    assert_eq!(parse_line("server --bind ::1 --port 0"), Ok(Command::Server(expected)));
}

#[test]
fn server_reads_its_limits_and_the_key_file() {
    let line = "server --max-wait 0 --max-duration 30 --key-file /etc/key";
    let expected = ServerOptions {
        max_wait: Duration::ZERO,
        max_duration: Duration::from_secs(30),
        key_file: Some("/etc/key".into()),
        ..ServerOptions::default()
    };
    assert_eq!(parse_line(line), Ok(Command::Server(expected)));
}

#[test]
fn client_defaults_to_tcp_in_one_direction_after_the_other() {
    let options = parse_client_line("client example");
    assert_eq!(options.target.host, "example");
    assert_eq!(options.plan.transport, Transport::Tcp(TcpSettings::default()));
    assert_eq!(options.plan.duration_secs, DEFAULT_DURATION_SECS);
    assert_eq!((options.plan.omit_secs, options.plan.parallel), (0, 1));
    assert_eq!(options.output, OutputFormat::Automatic);
    assert_eq!(
        options.plan.direction.tests(),
        [Traffic::OneWay(Direction::Upload), Traffic::OneWay(Direction::Download)]
    );
}

#[test]
fn client_reads_udp_options() {
    let options =
        parse_client_line("client --udp --rate 20m --payload 500 --duration 3 --direction download host");
    let expected = Transport::Udp(UdpSettings { rate_bps: 20_000_000, payload_bytes: 500 });
    assert_eq!(options.plan.transport, expected);
    assert_eq!(options.plan.duration_secs, 3);
    assert_eq!(options.plan.direction, DirectionChoice::Download);
}

#[test]
fn client_reads_load_and_output_options() {
    let options = parse_client_line("client host --parallel 4 --omit 2 --json --direction both");
    assert_eq!((options.plan.parallel, options.plan.omit_secs), (4, 2));
    assert_eq!(options.output, OutputFormat::Json);
    assert_eq!(options.plan.direction.tests(), [Traffic::BothWays]);
}

#[test]
fn lines_can_be_forced() {
    assert_eq!(parse_client_line("client host --plain").output, OutputFormat::Lines);
}

#[test]
fn client_reads_tcp_options() {
    let options = parse_client_line("client host --rate 5M --buffer 64K --bytes 2G --parallel 2");
    let tcp = TcpSettings {
        rate_bps: Some(5_000_000),
        buffer_bytes: Some(64_000),
        amount_bytes: Some(2_000_000_000),
    };
    assert_eq!(options.plan.transport, Transport::Tcp(tcp));
    assert_eq!(options.plan.duration_secs, 300, "a fixed amount gets all the time it needs");
    assert_eq!(parse_client_line("client host --bytes 1M --time 5").plan.duration_secs, 5);
    assert_eq!(parse_client_line("client host --udp --parallel 2").plan.parallel, 2);
}

#[test]
fn the_buffer_sizes_named_in_the_help_are_accepted() {
    for line in ["client host --buffer 4K", "client host --buffer 64M"] {
        assert!(parse_line(line).is_ok(), "{line}");
    }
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
        "server --max-wait 3601",
        "server --max-duration 0",
        "server --max-duration 361",
        "server --key-file",
        "client host --key secret",
        "client",
        "client host other",
        "client host --port",
        "client host --port 0",
        "client host --bogus",
        "client host --duration 0",
        "client host --duration 301",
        "client host --duration -5",
        "client host --direction sideways",
        "client host --rate 1",
        "client host --bytes 0",
        "client host --bytes 10M --udp",
        "client host --bytes 10M --omit 1",
        "client host --buffer 1K",
        "client host --buffer 1G",
        "client host --buffer 64K --udp",
        "client host --parallel 0",
        "client host --parallel 17",
        "client host --parallel 17 --udp",
        "client host --omit 61",
        "client host --omit -1",
        "client host --json yes",
        "client host --payload 100",
        "ping",
        "ping host --count 0",
        "ping host --interval 5",
        "ping host --count 3000 --interval 1000",
        "ping host --udp",
        "mtu",
        "mtu host --time 5",
        "server --discovery-port 5000",
        "discover host",
        "discover --address nowhere",
        "discover --timeout 0",
        "discover --discovery-port 0",
        "completions",
        "completions tcsh",
        "completions bash zsh",
        "monitor host",
        "monitor --csv file",
        "monitor host --csv file --every 0",
        "monitor host --csv file --count 0",
        "monitor host --csv file --json",
        "history host",
        "history --limit 0",
        "compare 1",
        "compare 1 2 3",
        "compare --all",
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

#[test]
fn checks_read_their_options() {
    let Ok(Command::Ping(options)) = parse_line("ping host --count 7 --interval 150 --port 9") else {
        panic!("not understood");
    };
    assert_eq!((options.count, options.interval), (7, Duration::from_millis(150)));
    assert_eq!((options.target.port, options.duration_secs()), (9, 2));
    let target = Target { host: "host".to_owned(), port: DEFAULT_PORT, key_file: Some("k".into()) };
    assert_eq!(parse_line("mtu host --key-file k"), Ok(Command::PathMtu(target)));
}

#[test]
fn record_commands_read_their_options() {
    let Ok(Command::Monitor(options)) = parse_line("monitor host --csv f --every 60 --count 2 --udp") else {
        panic!("not understood");
    };
    assert_eq!((options.every, options.count), (Duration::from_secs(60), Some(2)));
    assert_eq!((options.csv, options.plan.duration_secs), (PathBuf::from("f"), 3));
    assert_eq!(parse_line("history"), Ok(Command::History(HistoryOptions { limit: 20 })));
    assert_eq!(parse_line("compare"), Ok(Command::Compare(Comparison::LastTwo)));
    let chosen = Comparison::Chosen("1".to_owned(), "b.json".to_owned());
    assert_eq!(parse_line("compare 1 b.json"), Ok(Command::Compare(chosen)));
    assert_eq!(parse_client_line("client host").storage, Storage::Discard);
    assert_eq!(parse_client_line("client host --save").storage, Storage::Save);
}

#[test]
fn a_server_is_only_discoverable_on_request() {
    let port_of = |line: &str| match parse_line(line) {
        Ok(Command::Server(options)) => options.discovery_port,
        other => panic!("expected server options, got {other:?}"),
    };
    assert_eq!(port_of("server"), None);
    assert_eq!(port_of("server --discoverable"), Some(DEFAULT_DISCOVERY_PORT));
    assert_eq!(port_of("server --discovery-port 0 --discoverable"), Some(0));
}
