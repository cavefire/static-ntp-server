use std::io;
use std::net::{ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU8, Ordering::Relaxed};
use std::thread;
use std::time::Duration;

use crate::ntp::{from_ntp, to_ntp};
use crate::time::now_ns;

static SYNCED: AtomicBool = AtomicBool::new(false);
static OFFSET_NS: AtomicI64 = AtomicI64::new(0);
static UPSTREAM_STRATUM: AtomicU8 = AtomicU8::new(15);

pub fn synced() -> Option<(i64, u8)> {
    SYNCED
        .load(Relaxed)
        .then(|| (OFFSET_NS.load(Relaxed), UPSTREAM_STRATUM.load(Relaxed)))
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

pub fn sync_loop(host: String) {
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
