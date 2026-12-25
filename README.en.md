<img src="assets/logo/logo.svg" width="128" alt="gale-speed logo: a striped windsock stretched by the wind">

# gale-speed

[Türkçe](README.md) (the full documentation)

A small command line program that measures the network between two of your own machines, like a small iperf3. One runs the server, the other the client.

- TCP throughput in both directions, one after the other or at the same time, with retransmissions and RTT as counted by the operating system
- UDP loss, reordering, duplicates and jitter at a chosen rate
- Latency while the line is idle and while it is loaded, and a grade for the difference
- A live terminal screen, plain lines or JSON
- Optional shared key, a queue on the server, server discovery, path MTU, periodic measurements to CSV, saved results and their comparison

## Install

Packages of published versions are on the [Releases](https://github.com/0furkancolak/gale-speed/releases) page: a `.zip` for Macs with Apple Silicon and a `.tar.gz` for x86-64 Linux with glibc 2.35 or newer. If Apple has not checked the Mac package, macOS blocks the program at first; you can allow it in System Settings → Privacy & Security.

From source, tried with Rust 1.97:

```sh
git clone https://github.com/0furkancolak/gale-speed
cd gale-speed
cargo install --locked --path .
```

## Examples

The server listens on `127.0.0.1` unless told otherwise, and uses port 5210 for both TCP and UDP.

```sh
gale-speed server --bind 0.0.0.0                        # on the first machine

gale-speed client 192.168.1.20                          # TCP, upload and then download
gale-speed client 192.168.1.20 --direction both --parallel 4
gale-speed client 192.168.1.20 --udp --rate 50M --time 5
gale-speed client 192.168.1.20 --json --save > result.json
gale-speed ping 192.168.1.20                            # latency only
gale-speed mtu 192.168.1.20                             # path MTU
gale-speed monitor 192.168.1.20 --csv line.csv --every 600
gale-speed compare                                      # the last two saved results
```

`--key-file FILE` on both sides lets only clients with the same key in. `gale-speed --help` lists all options.

## Limits

- **Never run on macOS yet.** It is developed and tested on Linux; for macOS only the compiler's checks were run.
- Not tried between two separate machines, over Wi-Fi or through NAT. Accuracy was checked on artificial lines with known rate, delay and loss on one Linux machine.
- Nothing is encrypted. The key only decides who may start a test. Without one, everybody who reaches the server can start tests.
- `discover` works in the local IPv4 network only.
- At high UDP rates loss may come from the receiving machine rather than the network.
- The thresholds of the grade are this program's own choice, not a standard.

## Licence

[MIT](LICENSE). The licences of the libraries inside the program are in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt). Please report security problems as described in [SECURITY.md](SECURITY.md).
