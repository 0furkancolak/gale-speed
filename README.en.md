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

**macOS and Linux**, with [Homebrew](https://brew.sh). The Mac package runs on Apple Silicon and Intel:

```sh
brew install 0furkancolak/tap/gale-speed
```

**Windows**, with [Scoop](https://scoop.sh):

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install gale-speed
```

Installers are on [the page of the latest release](https://github.com/0furkancolak/gale-speed/releases/latest): `-setup.exe` for Windows, `.deb` for Debian and Ubuntu. The Windows file is not signed, so Windows warns when it is opened.

Packages of published versions are on the [Releases](https://github.com/0furkancolak/gale-speed/releases) page: a `.zip` for Macs (Apple Silicon and Intel) and for Windows (x86-64), and a `.tar.gz` for x86-64 Linux with glibc 2.35 or newer. The Mac package is signed and approved by Apple. The Windows package is not signed, so Windows warns when a copy downloaded by hand is opened.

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

- **On macOS it was only tried over loopback** (macOS 27.3, Apple M4): TCP and UDP in both directions over `127.0.0.1` and `::1`, with byte, packet and loss counts that matched an independent counter. The machine was very busy, so no speed figures are given. Not tried there: a real network interface, a full send queue (`ENOBUFS`), a real `discover` broadcast, the macOS firewall, the live screen in Terminal.app (only in a pseudo terminal) and fish completions. The Intel half of the Mac package was tried with Rosetta, not on a real Intel Mac.
- **On Windows nobody has used it by hand.** The tests run on a Windows Server 2022 machine of GitHub, over loopback only. The live screen, a real network, a real `discover` broadcast and the accuracy were not tried there. The program does not check who can read the `--key-file` on Windows, so it belongs in your user folder, or its access can be limited with `icacls`. There is no completion script for PowerShell. Windows does not count retransmitted packets, so with a sender on Windows the result says "retransmissions not counted", and `null` in JSON. The Windows firewall may ask before it lets clients reach the server.
- macOS gives the RTT in whole milliseconds, so the "Sender's system" RTT is coarse on short lines.
- On macOS and Windows a second server with `--bind 0.0.0.0` starts without an error on a port where another one listens on `127.0.0.1`. Clients on the same machine then reach the one on `127.0.0.1`.
- Not tried between two separate machines, over Wi-Fi or through NAT. Accuracy was checked on artificial lines with known rate, delay and loss on one Linux machine.
- Nothing is encrypted. The key only decides who may start a test. Without one, everybody who reaches the server can start tests.
- `discover` works in the local IPv4 network only.
- At high UDP rates loss may come from the receiving machine rather than the network.
- The thresholds of the grade are this program's own choice, not a standard.

## Licence

[Apache-2.0](LICENSE). The licences of the libraries inside the program are in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt). Please report security problems as described in [SECURITY.md](SECURITY.md).
