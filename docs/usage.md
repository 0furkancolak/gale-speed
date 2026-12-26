# Gale Speed: usage reference

[Back to the README](../README.md) | [Türkçe](usage.tr.md)

## Packages and source

Installation with Homebrew, Scoop or an installer is described in the [README](../README.md#install).

### From an archive

For x86-64 Linux the [Releases](https://github.com/0furkancolak/gale-speed/releases) page also has a `.tar.gz` (built on Ubuntu 22.04, needs glibc 2.35 or newer). The program has to be on both machines.

```sh
tar -xzf gale-speed-*-x86_64-unknown-linux-gnu.tar.gz
sudo install gale-speed-*-x86_64-unknown-linux-gnu/gale-speed /usr/local/bin/
```

You can compare the download with `SHA256SUMS` on the same page. The Mac package is signed and approved by Apple. The Windows package is not signed, so Windows warns when a copy downloaded by hand is opened.

### From source

Built and tried with Rust 1.97 (older versions were not tried). The network code uses the standard library. The other libraries are listed under [Dependencies](#dependencies).

```sh
git clone https://github.com/0furkancolak/gale-speed
cd gale-speed
cargo install --locked --path .
```

This command installs `gale-speed` to `~/.cargo/bin`, which has to be in your `PATH`. To try it without installing, run `cargo build --release` and use `./target/release/gale-speed`.

## Running

Start the server on one machine. The default address is `127.0.0.1`, so access from other machines has to be requested:

```sh
gale-speed server --bind 0.0.0.0
```

Measure from the other machine (`192.168.1.20` is an example address):

```sh
gale-speed client 192.168.1.20                              # TCP, upload and then download
gale-speed client 192.168.1.20 --direction download         # only from server to client
gale-speed client 192.168.1.20 --direction both --parallel 4  # both directions at once, 4 streams each
gale-speed client 192.168.1.20 --omit 2 --json > result.json   # the first 2 seconds do not count
gale-speed client 192.168.1.20 --udp --rate 50M --time 5 --parallel 4
gale-speed client 192.168.1.20 --rate 20M                     # TCP, target of 20 Mbit/s per direction
gale-speed client 192.168.1.20 --bytes 500M --save            # ends after 500 MB, keeps the result
gale-speed ping 192.168.1.20                                  # latency only
gale-speed mtu 192.168.1.20                                   # path MTU
```

A terminal shows the live screen. `q`, `Esc` or `Ctrl-C` stops it. When the test ends, the screen closes and the summary is printed. `--plain` always prints plain lines.

Real output from one machine (loopback) with `--direction both --parallel 2 --plain`, and with UDP:

```text
TCP upload and download at the same time with 127.0.0.1:5393, 2 s, 2 parallel streams
  upload     0.0 -   1.0 s      3.89 GB   31.09 Gbit/s
  download   0.0 -   1.0 s      4.47 GB   35.77 Gbit/s
  upload     1.0 -   2.0 s      4.69 GB   37.59 Gbit/s
  download   1.0 -   2.0 s      4.93 GB   39.43 Gbit/s
  Upload:
    Stream 1: 4.02 GB received in 2.00 s, 16.07 Gbit/s, 12 retransmitted, RTT 0.19 ms
    Stream 2: 4.57 GB received in 2.00 s, 18.26 Gbit/s, 15 retransmitted, RTT 0.17 ms
    Summary: 8.58 GB received in 2.00 s, 34.33 Gbit/s
    Sender's system: 27 retransmitted, RTT 0.18 ms
  Download:
    Stream 1: 5.56 GB received in 2.00 s, 22.25 Gbit/s, 8 retransmitted, RTT 0.15 ms
    Stream 2: 3.84 GB received in 2.00 s, 15.35 Gbit/s, 0 retransmitted, RTT 0.18 ms
    Summary: 9.40 GB received in 2.00 s, 37.60 Gbit/s
    Sender's system: 8 retransmitted, RTT 0.16 ms
  Latency idle:       min 0.03, average 0.03, p95 0.03, variation 0.00 ms (20 samples)
  Latency under load: min 0.02, average 0.04, p95 0.23, variation 0.04 ms (17 samples)
  Average latency added by the load: +0.01 ms
Grade A+: the load adds 0.0 ms of latency
  Video calls   suitable
  Online games  suitable
  4K streaming  suitable
UDP upload with 127.0.0.1:5393, 2 s, target 50.00 Mbit/s, 1200 byte packets
     0.0 -   1.0 s      6.30 MB   50.00 Mbit/s
     1.0 -   2.0 s      6.20 MB   49.99 Mbit/s
  Summary: 50.00 Mbit/s sent, 50.00 Mbit/s received
  Lost 0 of 10416 packets (0.00%)
  Reordered 0, duplicates 0, jitter 0.002 ms
  Latency idle:       min 0.03, average 0.04, p95 0.07, variation 0.01 ms (20 samples)
  Latency under load: min 0.05, average 0.13, p95 0.21, variation 0.06 ms (16 samples)
  Average latency added by the load: +0.09 ms
Assessment: none, because only TCP without --rate and --buffer fills the line
```

| `client` option | Meaning | Default |
| --- | --- | --- |
| `--port` | TCP and UDP port of the server | `5210` |
| `--key-file` | file with the shared key | none |
| `--direction` | `each`: upload, then download, `upload`, `download`, `both`: both directions at the same time | `each` |
| `--time`, `--duration` | measured time of each test, 1 to 300 seconds | `10` |
| `--bytes` | ends once this much data has arrived per direction (`500M`, `2G`), at least `1M` per stream. `--time` is then the upper limit. TCP only | none |
| `--omit` | time before the measurement that carries data but is not counted, 0 to 60 seconds | `0` |
| `--parallel` | streams per direction, 1 to 16 | `1` |
| `--rate` | target rate per direction, 10K to 10G bit/s, a whole number (`1500K` instead of 1.5M, and `K`, `M`, `G` are decimal), divided among the streams | UDP: `10M`, TCP: no limit |
| `--buffer` | TCP socket buffer, 4K to 64M bytes, limits the window | choice of the system |
| `--udp` | measures UDP instead of TCP | off |
| `--payload` | UDP payload size, 64 to 8972 bytes | `1200` |
| `--plain`, `--json` | lines instead of the live screen, or a single JSON document at the end | automatic |
| `--save` | keeps the result for `history` and `compare` | off |

| `server` option | Meaning | Default |
| --- | --- | --- |
| `--bind`, `--port` | address and port to listen on (`0`: a free port is chosen) | `127.0.0.1`, `5210` |
| `--key-file` | only clients that know this key are accepted | none |
| `--max-wait` | longest time a client waits in the queue, 0 to 3600 seconds | `60` |
| `--max-duration` | longest test that can be requested, with the time that is not counted, 1 to 360 seconds | `360` |
| `--discoverable`, `--discovery-port` | answers the questions of `discover` | off, `5211` |

The options of the other commands are in the output of `gale-speed --help`.

The exit code is `0` on success, `1` on a runtime error and `2` for a wrong argument. `Ctrl-C` stops the server. The firewall has to allow the chosen port for both TCP and UDP.

`gale-speed --version` prints the version. The server writes every test to standard error with its UTC time.

With `--json` every test is in the `tests` list: the `upload` and `download` results (for TCP per stream in `streams`), `latency.idle`, `latency.loaded` and `intervals`. If a test fails, the document has an `error` field and the exit code is still `1`.

The `assessment` field of the document contains the grade and the suitability, and `time` contains the UTC time.

For IPv6, start the server with `--bind ::` and give the IPv6 address to the client without square brackets.

### Shared key

A key has at least 16 characters and is read on both sides from a file or from the `GALE_SPEED_KEY` variable. It cannot be given as an argument, because other users can see the command line. The program refuses a file that other users can access.

```sh
(umask 077; openssl rand -hex 32 > gale.key)   # the same file goes on both machines
gale-speed server --bind 0.0.0.0 --key-file gale.key
gale-speed client 192.168.1.20 --key-file gale.key
```

On Windows the program does not check the permissions of the file. Keep the key file in your user folder, or limit the access to yourself:

```powershell
icacls gale.key /inheritance:r /grant:r "${env:USERNAME}:F"
```

### Finding the server

`gale-speed discover` finds a server on the local network that was started with `gale-speed server --bind 0.0.0.0 --discoverable`. Only this command sends a broadcast, and the server answers only with `--discoverable`. The firewall also has to allow UDP port 5211.

### Records

```sh
gale-speed history                 # kept results with their numbers
gale-speed compare                 # the last two results
gale-speed compare 3 old.json      # number or file
gale-speed monitor 192.168.1.20 --csv line.csv --every 600   # a short measurement every 10 minutes
```

No result is kept unless you ask for it. Kept results are in `~/.local/share/gale-speed` (or `$XDG_DATA_HOME`) on Linux, `~/Library/Application Support/gale-speed` on macOS and `%LOCALAPPDATA%\gale-speed` on Windows. `GALE_SPEED_DATA_DIR` changes the place. `monitor` appends every round to the file. It also records a failed round with its reason and goes on.

### Shell completion

```sh
eval "$(gale-speed completions bash)"   # ~/.bashrc, also works with bash 3.2 of macOS
source <(gale-speed completions zsh)    # ~/.zshrc, after compinit
gale-speed completions fish > ~/.config/fish/completions/gale-speed.fish
```

## Assessment

The grade depends on how much the load adds to the average latency (average under load minus average while idle). If both directions were measured, the worse one counts.

| Grade | A+ | A | B | C | D | F |
| --- | --- | --- | --- | --- | --- | --- |
| Added latency | under 5 ms | under 30 ms | under 60 ms | under 200 ms | under 400 ms | 400 ms and more |

| Use | Download | Upload | Average latency under load | Variation of latency |
| --- | --- | --- | --- | --- |
| Video calls | at least 4 Mbit/s | at least 4 Mbit/s | at most 150 ms | at most 30 ms |
| Online games | at least 3 Mbit/s | at least 1 Mbit/s | at most 80 ms | at most 15 ms |
| 4K streaming | at least 25 Mbit/s | - | - | - |

These thresholds are the program's own choice, not an official standard. A value that was not measured is not guessed, the output says "unknown". The assessment uses only tests that fill the line, which means TCP tests without `--rate` and `--buffer`. With fewer than 5 answers under load there is no grade. The result describes only the line between the two measured machines, not your internet connection.

## How it works

1. The client connects over TCP. The server checks the version and sends a random number. The client sends its request (direction, time, number of streams, limits), its own random number and, with a key, its proof. The server checks the limits itself, and accepts the request, puts it in the queue or refuses it with a reason. This control connection stays open until the end of the test.
2. **Idle latency** is calculated before the test from the round trips of 20 small messages sent one after the other over the control connection. Under load the same measurement is repeated every 100 milliseconds. "Variation" is the average difference between two measurements in a row, "p95" is the value that 95 percent of the measurements stay under.
3. In a **TCP test** every stream opens its own connection to the same port of the server and identifies itself with the test key. The receiving side counts from the first byte for the chosen time and reports its result. The speed in the summary is always the measurement of the receiving side. With `--bytes`, the time until the last byte is used. The number of retransmissions and the RTT come from the operating system of the sender.
4. In a **UDP test** every stream has its own port on the client, the server handles all of them on one port. The test starts when the first packet of every stream has reached the server. Every packet contains the test key, a sequence number and the time of sending. At the end the sender reports over the control connection how many packets it sent, so losses at the end are counted too.
5. A packet that arrives with a lower number than expected counts as reordered. Jitter is the smoothed estimate of RFC 3550 and does not need equal clocks on the two machines. With parallel streams, the summary shows the average of the jitter values.
6. **The key** does not travel over the network. Both sides make a proof over the two random numbers and the whole request with HMAC-SHA-256 (RustCrypto `hmac`, `sha2`). The server also proves that it knows the key. A client with a key does not work with a server that asks for none.
7. For the **path MTU**, UDP packets that must not be fragmented are sent, and a binary search finds the largest size that arrives. Every size is tried three times. The measurement goes from the client to the server.

The server runs one test at a time, because separate tests would spoil each other's results. Other clients wait in the order of their arrival and see their place in the queue. At most 16 clients can wait. When the time is over or the queue is full, the answer is "busy". If less than 1 KB moves in one direction for 5 seconds, the test is ended and the place becomes free, so a client that is suspended or sends single bytes cannot hold the server. Slow UDP tests get the time of three packets in addition. In a UDP test that only downloads, the latency messages of the client are watched.

Client and server have to use the same protocol version. Version 0.3.0 moved to protocol 3. When it meets an older version, both sides say that the versions differ.

Layout of the code: `cli` arguments, `settings` limits, `protocol` message formats, `handshake` and `key` proof of the key, `connection` reading and writing with time limits, `tcp` and `udp` data flow, `flow` common state of one direction, `session` common loop of a test on both sides, `latency` latency, `mtu` path MTU, `progress` interim measurements, `display` and `screen` presentation, `assessment` assessment, `report` and `json` output, `storage`, `history` and `monitor` records, `discovery` finding servers, `completions` completion, `server` and `client` the two roles, `platform` differences between operating systems.

### Dependencies

- `hmac`, `sha2`, `getrandom`: proof of the key and random numbers. `ratatui`: live screen. `serde_json`: reading kept results. `socket2`: socket buffers. `rustix` (Linux), `nix` (macOS) and `windows-sys` (Windows): forbidding fragmentation of packets.
- `tcp-info-analogs`: number of retransmissions and RTT. The package is young and rarely used, so the relevant source was read and the version is fixed (`=0.1.0`). It has not passed an independent audit.

## Limits

- **On macOS it was tried only over loopback** (macOS 27.3, Apple M4, see [macOS trial](#macos-trial) below). Not tried there: a real network interface, the `ENOBUFS` behaviour (a full send queue, never seen on loopback), a real broadcast with `discover`, the macOS firewall, the live screen in a Terminal.app window (only in a pseudo terminal), fish completion. The Intel half of the Mac package was only started with Rosetta, never used on a real Intel Mac.
- **Nobody has used it by hand on Windows**, the tests run on a Windows Server 2022 machine of GitHub, over loopback only. The live screen, a real network, a real broadcast with `discover` and the accuracy of the speed were not tried there. The permissions of the `--key-file` are not checked, and there is no completion script for PowerShell. Windows does not count retransmitted packets. If the sender runs Windows, the result says "retransmissions not counted", and `null` in JSON. The Windows firewall may ask for permission for incoming connections to the server.
- macOS gives the RTT in whole milliseconds, so the RTT in the "Sender's system" line is coarse on short lines. The program measures the "Latency" lines itself, and this limit does not affect them.
- On macOS and Windows, while a server listens on `127.0.0.1`, a second one with `--bind 0.0.0.0` can start on the same port without an error. Clients on the same machine then connect to the one on `127.0.0.1`. Opening the same address twice is refused.
- It was not tried with two separate machines, Wi-Fi and NAT. IPv6 was tested only on loopback (`::1`). Addresses bound to an interface, such as `fe80::`, were not tried.
- Accuracy was measured on one machine with Linux network namespaces (see below). `tc netem` was not available in that environment and could not be used.
- There is no encryption. The key only decides who may start a test. Somebody who listens on the line sees the test traffic, the request and the results, and somebody in between can disturb an accepted test. Without a key, everybody who reaches a server on `0.0.0.0` can start tests.
- `discover` uses only IPv4 broadcasts and is limited to the network they reach. On a machine with several interfaces, the broadcast leaves through the one the system chooses. `--address` gives the broadcast address of another network. The answers contain no proof of identity. A server that listens on a single LAN address cannot be found, because the broadcast does not reach that socket.
- The slow start of TCP in the first seconds is part of the measurement. On lines with high latency, a value such as `--omit 2` leaves it out.
- A malicious client that sends data by the rules can hold the only test place of the server for at most 6 minutes (300 seconds of test, 60 seconds that are not counted) and can repeat this. `--max-duration` shortens the time and a key limits the access. The idle limit protects only against clients that hang or behave very slowly.
- A complete interruption of more than 5 seconds is not reported as loss, it ends the test. A UDP client that only sends does not notice this during the test. If a server stops answering without closing the connection, the client ends with an error 10 seconds after the end of the test time.
- Latency is measured over TCP. On a line with losses the time for retransmission is part of the result, and on a busy processor the waiting time of the program itself is added.
- If whatever reads the log of the server hangs, tests do not wait. Log lines that do not fit are dropped.
- The operating system may apply its own upper limit to `--buffer` without a warning (`net.core.rmem_max` and `wmem_max` on Linux, `kern.ipc.maxsockbuf` on macOS).
- The number of retransmissions covers everything until the last write of the sender, not what remains in the queue at the end.
- With small amounts in `--bytes`, the slow start of TCP dominates. The speed and the suitability derived from it look worse than they are. The first piece starts the clock and does not count towards the speed.
- Interim lines show the total of the streams, the values per stream are in the summary.
- A program on the live screen that is ended from outside with `kill` cannot restore the terminal. The `reset` command repairs it.
- `monitor` does not measure while the computer sleeps. `history` deletes no results. Files you do not want can be deleted from the folder.
- Interim lines appear on the client. For uploads they show the data handed to the operating system, so they can differ slightly from the summary. Interim lines of UDP contain only the speed, the loss is in the summary.
- The UDP speed counts only the UDP payload, without IP and UDP headers. The receive buffer is the default of the operating system. At high target rates, loss can come from the receiving machine and not from the network.
- UDP sends only whole packets. At a very low rate and in a short test, the actual speed can therefore stay below the target. If the target is not enough for even one packet in that time, every stream still sends one and the target is exceeded.
- A packet that arrives more than 8192 sequence numbers late counts as lost. The measurement ends when the line has been silent for half a second after the last packet, and packets after that count as lost too.
- In a UDP test, the TCP and UDP traffic of the client has to reach the server from the same IP address.

## Accuracy trial

Results on artificial lines with known limits:

| Line | Expected | Measured |
| --- | --- | --- |
| Limit of 100 Mbit/s (`tc tbf`), TCP | about 95 Mbit/s without the headers | 95.6 upload, 95.3 download |
| Same line, `--direction both --parallel 4` | at most about 95 Mbit/s per direction | 92.2 upload, 91.8 download |
| Same line, UDP 50 Mbit/s | 50 Mbit/s, no loss | 50.0 Mbit/s, no loss |
| Same line, TCP `--rate 20M --parallel 3` | 20 Mbit/s per direction | 19.96 and 19.95 Mbit/s |
| Same line, `--bytes 30M` | about 2.5 s | 2.51 s |
| Delay of 20 ms in each direction | 40 ms round trip | average 40.7 ms idle, 40.5 ms under 5 Mbit/s of UDP |
| One of every 50 UDP packets is dropped | 2% loss | 1.97% and 2.02% (1.99% with 4 parallel streams) |
| 40 ms round trip, `--buffer 32K` | about one buffer per round trip, 6 to 7 Mbit/s | 7.57 Mbit/s |
| Line with an MTU of 1400 behind a router | 1400 bytes | 1400 bytes, the same with ICMP answers blocked |

Delay and loss were made by a small script that holds packets between two TUN devices.

### macOS trial

Done on macOS 27.3, Apple M4, with `127.0.0.1` and `::1` only. The machine was very busy with other work at the time, so no speed is derived from it and only counts were compared. A separate small program between client and server counted the passing bytes and packets itself.

| Trial | Independent count | gale-speed |
| --- | --- | --- |
| TCP `--bytes 200M --parallel 3`, both directions | 200,000,000 bytes (for upload also 57 bytes of introduction) | 200,000,000 bytes |
| TCP for 2 seconds, `lo0` with `netstat -ib` | 0.4 to 0.6% more, with headers and other traffic | the counted payload |
| UDP `--rate 10M`, 2 streams, both directions | 2082 packets per direction | 2082 packets, no loss |
| One of every 50 UDP packets is dropped | 40 packets dropped | 40 lost |
| One of every 100 packets is delayed or repeated | 22 packets | 22 reordered or 22 duplicates |
| `mtu`, interface `lo0` | 16384 bytes | 16384 bytes |

With a relay that holds every second packet for 5 ms, a jitter of 5.9 to 6.1 ms was measured. On a busy machine the holding time itself grows, so this is only a rough comparison. At high UDP targets (1 Gbit/s and more) there was loss because the receiving machine could not keep up. `Ctrl-C`, `SIGTERM`, a server that closes or is suspended in the middle, an occupied port, leaving the live screen with `q`, `Esc` and `Ctrl-C`, the key, `ping`, `monitor`, `history`, `compare`, `discover` on loopback and loading the completion scripts for bash 3.2 and zsh were tried too.

## Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

The tests run only over loopback and with free ports. In the tests the live screen is drawn to a terminal in memory. It was also tried by hand in a real pseudo terminal. The broadcast of `discover` was tried by hand between two network namespaces, and the completion scripts in bash, zsh and fish.

`packaging/package.sh` packs the release program together with its licences under `dist/`. The changes between versions are in [CHANGELOG.md](../CHANGELOG.md), the steps of a release in [YAYIN.md](YAYIN.md) (Turkish). Report security problems as described in [SECURITY.md](../SECURITY.md).
