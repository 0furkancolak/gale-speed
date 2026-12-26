<div align="center">

<img src="assets/logo/logo.svg" width="112" alt="Gale Speed logo">

<h1>Gale Speed</h1>

Measures the network between two of your machines: TCP and UDP throughput, loss, jitter, and how much latency grows under load.

[Website](https://gale-speed.nafru.com/en/) | [Download](https://github.com/0furkancolak/gale-speed/releases/latest) | [Sponsor](https://github.com/sponsors/nafrucom)

English | [Türkçe](README.tr.md) | [Deutsch](README.de.md)

[![Latest release](https://img.shields.io/github/v/release/0furkancolak/gale-speed)](https://github.com/0furkancolak/gale-speed/releases/latest)
[![CI status](https://github.com/0furkancolak/gale-speed/actions/workflows/ci.yml/badge.svg)](https://github.com/0furkancolak/gale-speed/actions/workflows/ci.yml)
[![Licence: Apache-2.0](https://img.shields.io/badge/licence-Apache--2.0-blue)](LICENSE)

</div>

![Terminal output of Gale Speed: a TCP upload and download with one line per second, a summary, and the latency while idle and under load](docs/ekran.png)

## Why

A copy to your server is slow, or calls stutter as soon as somebody uploads a file. An internet speed test measures the line to a server of somebody else, and it does not tell you about the network between your own two machines.

Gale Speed runs on both of them, one as the server and one as the client, like a small iperf3. Besides the speed, it measures how much latency grows while the line is busy, and gives the difference a grade that starts at A+.

## Features

- **TCP in both directions:** speed per second, summary, retransmissions and round trip time.
- **UDP at a chosen rate:** loss, reordering, duplicates and jitter.
- **Latency while idle and under load**, with a grade and a note on video calls, online games and 4K streaming.
- **A live terminal screen**, plain lines when the output is not a terminal, or one JSON document.
- **Records over time:** `monitor` measures at intervals and appends to a CSV file, `history` and `compare` show kept results.
- **Small helpers:** `ping` for latency only, `mtu` for the largest packet of the path, `discover` to find servers on the local network.
- **It stays on your machines.** There is no outside service, and a shared key can limit who may use your server.

## Install

**macOS and Linux**, with [Homebrew](https://brew.sh). The Mac package runs on Apple Silicon and Intel:

```sh
brew install 0furkancolak/tap/gale-speed
```

**Windows**, with [Scoop](https://scoop.sh):

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install gale-speed
```

**Installers and archives** are on the [page of the latest release](https://github.com/0furkancolak/gale-speed/releases/latest):

| System | File |
| --- | --- |
| Windows (x86_64) | `-setup.exe` |
| Debian and Ubuntu (x86_64) | `.deb` |
| Other Linux systems (x86_64, glibc 2.35 or newer) | `.tar.gz` |

The Mac package is signed and approved by Apple. The Windows files are not signed, so Windows warns when you open a copy that you downloaded by hand. `SHA256SUMS` on the same page lets you check a download.

The program has to be installed on both machines, in versions that speak the same protocol.

**From source**, with Rust (built and tried with 1.97):

```sh
git clone https://github.com/0furkancolak/gale-speed
cd gale-speed
cargo install --locked --path .
```

## Quick start

Start the server on the first machine. Without `--bind` it can be reached only from that machine. The firewall has to allow port 5210 for TCP and UDP:

```sh
gale-speed server --bind 0.0.0.0
```

Measure from the second machine, with the address of the first one:

```sh
gale-speed client 192.168.1.20                         # TCP, upload and then download
gale-speed client 192.168.1.20 --udp --rate 50M        # loss and jitter over UDP
gale-speed ping 192.168.1.20                           # latency only
gale-speed client 192.168.1.20 --save                  # keeps the result for later
gale-speed compare                                     # compares the last two kept results
```

`q` closes the live screen. To let only your own clients in, use a key file that exists on both machines:

```sh
(umask 077; openssl rand -hex 32 > gale.key)
gale-speed server --bind 0.0.0.0 --key-file gale.key
gale-speed client 192.168.1.20 --key-file gale.key
```

## Limits

- **Nothing is encrypted.** The key only decides who may start a test. Without a key, everybody who can reach the server can start one.
- **It was not yet tried between two separate machines, over Wi-Fi or through NAT.** The accuracy was checked on artificial lines with known rate, delay and loss on one Linux machine.
- On macOS and Windows it ran over loopback only. On Windows nobody has used it by hand, and the program does not check who can read the key file there. The Intel half of the Mac package was only started with Rosetta, never used on a real Intel Mac.
- The result describes the line between the two machines, not your internet connection.
- The thresholds of the grade are the program's own choice, not a standard.
- At high UDP rates, loss can come from the receiving machine and not from the network.
- The server runs one test at a time. Other clients wait in a queue.
- `discover` works only in the local IPv4 network.

The [full list](docs/usage.md#limits) and the [accuracy trial](docs/usage.md#accuracy-trial) have more details.

## Documentation

- [Usage reference](docs/usage.md): all options, the grades, how the measurement works and how its accuracy was checked
- [CHANGELOG.md](CHANGELOG.md): what changed in each version

## Contributing

Found a bug or missing something? Open an [issue](https://github.com/0furkancolak/gale-speed/issues). For a pull request, run the tests first:

```sh
cargo test
```

Please do not report a security problem in a public issue. [SECURITY.md](SECURITY.md) describes the private way. For anything else, there is the [Nafru contact page](https://nafru.com/en/contact).

## Support

Gale Speed is free, and every feature stays free whether or not you support it. If it is useful to you, you can support the work through [GitHub Sponsors](https://github.com/sponsors/nafrucom).

## Licence

[Apache-2.0](LICENSE). The licences of the libraries inside the program are in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).
