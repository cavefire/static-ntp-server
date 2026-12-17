/// Prints a line to stdout, prefixed with the current UTC time.
macro_rules! log {
    ($($arg:tt)*) => {
        println!("{} {}", crate::time::format_utc(crate::time::now_ns()), format_args!($($arg)*))
    };
}

/// Prints a line to stderr, prefixed with the current UTC time.
macro_rules! log_err {
    ($($arg:tt)*) => {
        eprintln!("{} {}", crate::time::format_utc(crate::time::now_ns()), format_args!($($arg)*))
    };
}

mod cli;
mod net;
mod ntp;
mod time;
mod upstream;

use std::net::UdpSocket;
use std::thread;

use cli::{die, parse_args, Config};
use net::Net;
use ntp::reply;
use time::now_ns;

fn main() {
    let Config {
        static_time,
        clients,
        upstream,
        port,
    } = parse_args();

    let sock = UdpSocket::bind(("::", port))
        .or_else(|_| UdpSocket::bind(("0.0.0.0", port)))
        .unwrap_or_else(|e| die(&format!("cannot bind UDP port {port}: {e}")));
    log!(
        "sns {} listening on UDP {port}, static clients: [{}], upstream: {upstream}",
        env!("CARGO_PKG_VERSION"),
        clients
            .iter()
            .map(Net::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    );

    thread::spawn(move || upstream::sync_loop(upstream));

    let mut buf = [0u8; 512];
    loop {
        let Ok((n, src)) = sock.recv_from(&mut buf) else {
            continue;
        };
        let req = &buf[..n];
        // Accept client mode (3) and symmetric active mode (1).
        if n < 48 || !matches!(req[0] & 7, 1 | 3) {
            continue;
        }
        let ip = src.ip().to_canonical();
        let resp = if clients.iter().any(|net| net.contains(ip)) {
            log!("{ip} -> static");
            reply(req, static_time, 0, 1, b"LOCL")
        } else if let Some((offset, stratum)) = upstream::synced() {
            log!("{ip} -> upstream");
            reply(req, now_ns() + offset, 0, stratum + 1, b"\0\0\0\0")
        } else {
            log!("{ip} -> not synced yet");
            reply(req, now_ns(), 3, 16, b"INIT")
        };
        let _ = sock.send_to(&resp, src);
    }
}
