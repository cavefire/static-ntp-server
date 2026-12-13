use std::net::{IpAddr, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU8, Ordering::Relaxed};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{env, fmt, io, process, thread};

const NTP_UNIX_DELTA: i64 = 2_208_988_800;
const NS: i64 = 1_000_000_000;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Net {
    addr: IpAddr,
    prefix: u8,
}

impl Net {
    fn parse(s: &str) -> Option<Net> {
        let (ip, prefix) = match s.split_once('/') {
            Some((ip, prefix)) => (ip, Some(prefix)),
            None => (s, None),
        };
        let ip: IpAddr = ip.parse().ok()?;
        let max = if ip.is_ipv4() { 32 } else { 128 };
        let prefix = match prefix {
            Some(p) if p.bytes().all(|b| b.is_ascii_digit()) => p.parse().ok()?,
            Some(_) => return None,
            None => max,
        };
        if prefix > max {
            return None;
        }
        let canonical = ip.to_canonical();
        let prefix = match (ip, canonical) {
            (IpAddr::V6(_), IpAddr::V4(_)) if prefix >= 96 => prefix - 96,
            (IpAddr::V6(_), IpAddr::V4(_)) => return Some(Net { addr: ip, prefix }.masked()),
            _ => prefix,
        };
        Some(
            Net {
                addr: canonical,
                prefix,
            }
            .masked(),
        )
    }

    fn bits(ip: IpAddr) -> (u128, u8) {
        match ip {
            IpAddr::V4(v4) => (u32::from(v4) as u128, 32),
            IpAddr::V6(v6) => (u128::from(v6), 128),
        }
    }

    fn mask(&self, width: u8) -> u128 {
        let host = width - self.prefix;
        if host >= 128 {
            0
        } else {
            (!0u128 >> (128 - width)) & !((1u128 << host) - 1)
        }
    }

    fn masked(self) -> Net {
        let (bits, width) = Net::bits(self.addr);
        let net = bits & self.mask(width);
        let addr = match self.addr {
            IpAddr::V4(_) => IpAddr::V4((net as u32).into()),
            IpAddr::V6(_) => IpAddr::V6(net.into()),
        };
        Net { addr, ..self }
    }

    fn contains(&self, ip: IpAddr) -> bool {
        let (net, net_width) = Net::bits(self.addr);
        let (ip, ip_width) = Net::bits(ip);
        net_width == ip_width && ip & self.mask(ip_width) == net
    }
}

impl fmt::Display for Net {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let (_, width) = Net::bits(self.addr);
        if self.prefix == width {
            write!(f, "{}", self.addr)
        } else {
            write!(f, "{}/{}", self.addr, self.prefix)
        }
    }
}

static SYNCED: AtomicBool = AtomicBool::new(false);
static OFFSET_NS: AtomicI64 = AtomicI64::new(0);
static UPSTREAM_STRATUM: AtomicU8 = AtomicU8::new(15);

fn now_ns() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos() as i64
}

fn to_ntp(ns: i64) -> u64 {
    let secs = (ns.div_euclid(NS) + NTP_UNIX_DELTA) as u64 & 0xffff_ffff;
    let frac = ((ns.rem_euclid(NS) as u64) << 32) / NS as u64;
    (secs << 32) | frac
}

fn from_ntp(t: u64) -> i64 {
    let mut secs = (t >> 32) as i64 - NTP_UNIX_DELTA;
    if (t >> 32) < 0x8000_0000 {
        secs += 1 << 32;
    }
    secs * NS + (((t & 0xffff_ffff) * NS as u64) >> 32) as i64
}

fn parse_time(s: &str) -> Option<i64> {
    let (date, time) = s.strip_suffix('Z').unwrap_or(s).split_once('T')?;
    let nums = |s: &str, sep| {
        s.split(sep)
            .map(|x| x.parse().ok())
            .collect::<Option<Vec<i64>>>()
    };
    let (d, t) = (nums(date, '-')?, nums(time, ':')?);
    let ([y, m, day], [h, mi, sec]) = (d[..].try_into().ok()?, t[..].try_into().ok()?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&day) || h > 23 || mi > 59 || sec > 59 {
        return None;
    }
    let y = if m <= 2 { y - 1 } else { y };
    let (era, yoe) = (y.div_euclid(400), y.rem_euclid(400));
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + day - 1;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    Some((days * 86_400 + h * 3600 + mi * 60 + sec) * NS)
}

fn query_upstream(host: &str) -> io::Result<(i64, u8)> {
    let addr = (host, 123)
        .to_socket_addrs()?
        .next()
        .ok_or(io::ErrorKind::NotFound)?;
    let sock = UdpSocket::bind(if addr.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    })?;
    sock.set_read_timeout(Some(Duration::from_secs(2)))?;
    sock.connect(addr)?;

    let mut req = [0u8; 48];
    req[0] = 0x23;
    let t1 = now_ns();
    req[40..48].copy_from_slice(&to_ntp(t1).to_be_bytes());
    sock.send(&req)?;

    let mut buf = [0u8; 48];
    let n = sock.recv(&mut buf)?;
    let t4 = now_ns();
    let ts = |i: usize| u64::from_be_bytes(buf[i..i + 8].try_into().unwrap());
    if n < 48 || buf[0] & 7 != 4 || !(1..=15).contains(&buf[1]) || buf[24..32] != req[40..48] {
        return Err(io::Error::other("invalid reply"));
    }
    let (t2, t3) = (from_ntp(ts(32)), from_ntp(ts(40)));
    Ok((((t2 - t1) + (t3 - t4)) / 2, buf[1]))
}

fn sync_loop(host: String) {
    loop {
        match query_upstream(&host) {
            Ok((offset, stratum)) => {
                if !SYNCED.load(Relaxed) {
                    println!(
                        "synced with {host}: stratum {stratum}, offset {:+.6} s",
                        offset as f64 / 1e9
                    );
                }
                OFFSET_NS.store(offset, Relaxed);
                UPSTREAM_STRATUM.store(stratum, Relaxed);
                SYNCED.store(true, Relaxed);
                thread::sleep(Duration::from_secs(64));
            }
            Err(e) => {
                eprintln!("upstream {host}: {e}");
                thread::sleep(Duration::from_secs(5));
            }
        }
    }
}

fn reply(req: &[u8], time_ns: i64, leap: u8, stratum: u8, refid: &[u8; 4]) -> [u8; 48] {
    let ts = to_ntp(time_ns).to_be_bytes();
    let mut r = [0u8; 48];
    r[0] = leap << 6 | (req[0] & 0x38) | 4;
    r[1] = stratum;
    r[2] = req[2];
    r[3] = -20i8 as u8;
    r[12..16].copy_from_slice(refid);
    r[16..24].copy_from_slice(&ts);
    r[24..32].copy_from_slice(&req[40..48]);
    r[32..40].copy_from_slice(&ts);
    r[40..48].copy_from_slice(&ts);
    r
}

fn die(msg: &str) -> ! {
    eprintln!("error: {msg}\nusage: sns --time YYYY-MM-DDTHH:MM:SS [-c IP]... [--upstream-server HOST] [--port N]");
    process::exit(2);
}

fn main() {
    let mut static_time = None;
    let mut clients: Vec<Net> = Vec::new();
    let mut upstream = "0.pool.ntp.org".to_string();
    let mut port = 123u16;

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut val = || {
            args.next()
                .unwrap_or_else(|| die(&format!("{arg} needs a value")))
        };
        match arg.as_str() {
            "-t" | "--time" => {
                static_time = Some(parse_time(&val()).unwrap_or_else(|| die("invalid --time")))
            }
            "-c" | "--client" => {
                clients.push(Net::parse(&val()).unwrap_or_else(|| die("invalid -c IP or subnet")))
            }
            "-u" | "--upstream-server" => upstream = val(),
            "-p" | "--port" => port = val().parse().unwrap_or_else(|_| die("invalid --port")),
            _ => die(&format!("unknown argument {arg}")),
        }
    }
    let static_time = static_time.unwrap_or_else(|| die("--time is required"));

    let sock = UdpSocket::bind(("::", port))
        .or_else(|_| UdpSocket::bind(("0.0.0.0", port)))
        .unwrap_or_else(|e| die(&format!("cannot bind UDP port {port}: {e}")));
    println!(
        "sns {} listening on UDP {port}, static clients: [{}], upstream: {upstream}",
        env!("CARGO_PKG_VERSION"),
        clients
            .iter()
            .map(Net::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    );

    thread::spawn(move || sync_loop(upstream));

    let mut buf = [0u8; 512];
    loop {
        let Ok((n, src)) = sock.recv_from(&mut buf) else {
            continue;
        };
        let req = &buf[..n];
        if n < 48 || req[0] & 7 != 3 {
            continue;
        }
        let ip = src.ip().to_canonical();
        let resp = if clients.iter().any(|net| net.contains(ip)) {
            println!("{ip} -> static");
            reply(req, static_time, 0, 1, b"LOCL")
        } else if SYNCED.load(Relaxed) {
            println!("{ip} -> upstream");
            let stratum = UPSTREAM_STRATUM.load(Relaxed) + 1;
            reply(
                req,
                now_ns() + OFFSET_NS.load(Relaxed),
                0,
                stratum,
                b"\0\0\0\0",
            )
        } else {
            println!("{ip} -> not synced yet");
            reply(req, now_ns(), 3, 16, b"INIT")
        };
        let _ = sock.send_to(&resp, src);
    }
}
