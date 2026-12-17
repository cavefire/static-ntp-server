# sns – static NTP server

An NTP server that hands a fixed, frozen time to selected clients and the real
(upstream) time to everyone else.

## Home Assistant add-on

This repository is a Home Assistant add-on repository. In Home Assistant go to
**Settings -> Add-ons -> Add-on Store -> (Dots in the titlebar) -> Repositories**, add this repository's
URL, then install **Static NTP Server** and set its options (see
[static_ntp_server/DOCS.md](static_ntp_server/DOCS.md)).

## Download

Every [release](https://github.com/cavefire/static-ntp-server/releases) has
ready-built executables:

| File                  | System                                            |
| --------------------- | ------------------------------------------------- |
| `sns-*-linux-amd64`   | Linux, 64-bit Intel/AMD                           |
| `sns-*-linux-x86`     | Linux, 32-bit Intel/AMD                           |
| `sns-*-linux-arm64`   | Linux, 64-bit ARM (Raspberry Pi 3/4/5, 64-bit OS) |
| `sns-*-linux-armv7`   | Linux, 32-bit ARM (Raspberry Pi 2/3/4, 32-bit OS) |
| `sns-*-linux-armv6`   | Linux, Raspberry Pi 1 and Zero                    |
| `sns-*-windows-amd64` | Windows, 64-bit                                   |
| `sns-*-macos-amd64`   | macOS, Intel                                      |
| `sns-*-macos-arm64`   | macOS, Apple silicon                              |

`SHA256SUMS` holds the checksums of all files.

## Build standalone

```bash
cd static_ntp_server && cargo build --release
```

## Run

```bash
sns --time 2026-12-13T14:15:20 -c 192.168.1.50 -c 10.0.0.0/24 --upstream-server 0.pool.ntp.org
```

| Option                  | Meaning                                                                                      |
| ----------------------- | -------------------------------------------------------------------------------------------- |
| `-t, --time`            | Static time, UTC (`YYYY-MM-DDTHH:MM:SS`, optional `Z`)                                       |
| `-c, --client`          | Client IP or subnet (IPv4 or IPv6, e.g. `10.0.0.0/24`) that gets the static time; repeatable |
| `-u, --upstream-server` | Upstream NTP server for all other clients (default `0.pool.ntp.org`)                         |
| `-p, --port`            | UDP port (default 123, which needs root)                                                     |

## Behaviour

- **Static clients** always get exactly the `--time` value (the clock does not
  tick), stratum 1, refid `LOCL`. Every request is logged.
- **All other clients** get the upstream time: the server polls the upstream
  every 64 seconds, measures the offset of the local clock and
  answers with local clock + offset at stratum upstream+1. Until the first
  successful sync, replies carry LI=3 / stratum 16 ("unsynchronized"), so
  clients ignore them.
- **Modes:** client requests (mode 3) get a server reply (mode 4). Symmetric
  active requests (mode 1), as sent by e.g. Bose speakers with NTPv1, get a
  symmetric passive reply (mode 2). The reply keeps the request's version.

Note: ntpd/chrony refuse to step the clock by large amounts by default (panic
threshold). A client given a time far from its own may need e.g.
`ntpd -g`, `ntpdate`, `sntp -S`, or chrony's `makestep` to accept it.
