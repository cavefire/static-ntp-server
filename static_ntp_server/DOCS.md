# Static NTP Server

An NTP server that answers listed clients with a fixed, frozen time and all
other clients with the time of an upstream NTP server.

## Options

| Option            | Meaning                                                                            |
| ----------------- | ---------------------------------------------------------------------------------- |
| `time`            | Fixed time in UTC, `YYYY-MM-DDTHH:MM:SS` (optional trailing `Z`)                   |
| `clients`         | IP addresses or subnets (IPv4 or IPv6, e.g. `10.0.0.0/24`) that get the fixed time |
| `upstream_server` | NTP server whose time all other clients get                                        |
| `port`            | UDP port to listen on (default 123)                                                |

Example:

```yaml
time: '2026-12-13T14:15:20'
clients:
  - 192.168.1.50
  - 10.0.0.0/24
upstream_server: 0.pool.ntp.org
port: 123
```

The add-on uses the host network, so point your clients at the Home Assistant
host's IP address. Nothing else on the host may already listen on UDP port 123.

The server answers client-mode requests (mode 3) and symmetric active requests
(mode 1). Some devices, e.g. Bose speakers, send NTPv1 symmetric active requests.

Most NTP clients (ntpd, chrony) won't jump the clock by a large amount by
default. A client given a time far from its own may need e.g. `ntpd -g`,
`sntp -S` or chrony's `makestep` to accept it.
