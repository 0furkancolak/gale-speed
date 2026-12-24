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

## Done

Every check in `CLAUDE.md` passes, the program was run and its output seen, the README is complete, and a pull request to `main` is open with its CI green.
