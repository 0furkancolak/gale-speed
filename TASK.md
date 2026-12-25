# gale-speed

İki makine arası hız ve kayıp ölçer (küçük iperf3).

## Requirements

- Server and client modes.
- TCP throughput in both directions, with interval lines and a summary.
- UDP mode with a target rate, reporting loss, reordering and jitter.
- Validate the handshake, bound the test duration, and let the server survive a misbehaving client.
- Parallel TCP streams, reported one by one and in total.
- Latency while idle and under load: minimum, average, 95th percentile and variation.
- Upload and download at the same time, besides one after the other.
- JSON output, and leaving the first seconds out of the result.
- A stuck or dripping client loses the server's only test slot after a short idle limit.
- IPv6 addresses. A changed protocol gets a new version, and other versions get a clear error.
- Live terminal screen with a large speed value, graphs per direction and latency. Plain lines when the output is not a terminal.
- An assessment at the end: a grade from the latency added by the load and what the line is good for, with the criteria in the README.
- Optional shared key with a reviewed cryptography library. The key comes from a file or the environment, never from an argument.
- Waiting clients learn their place in the queue. The server sets the longest wait and the longest test.
- `discover` finds servers in the local network. Only this command broadcasts, and only a server told to be discoverable answers.
- TCP rate target, socket buffer size, and a test of a fixed amount of data.
- Retransmissions and round trip time from the operating system where it offers them.
- Parallel UDP streams.
- `mtu` measures the path MTU, `ping` only the latency.
- `monitor` repeats short tests and appends them to a CSV file.
- Results are saved only on request; `history` and `compare` read them.
- Shell completions.

## Done

Every check in `CLAUDE.md` passes, the program was run and its output seen, the README is complete, and a pull request to `main` is open with its CI green.
