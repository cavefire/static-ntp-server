use std::{env, process};

use crate::net::Net;
use crate::time::parse_time;

pub struct Config {
    pub static_time: i64,
    pub clients: Vec<Net>,
    pub upstream: String,
    pub port: u16,
}

pub fn die(msg: &str) -> ! {
    eprintln!("error: {msg}\nusage: sns --time YYYY-MM-DDTHH:MM:SS [-c IP]... [--upstream-server HOST] [--port N]");
    process::exit(2);
}

pub fn parse_args() -> Config {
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

    Config {
        static_time: static_time.unwrap_or_else(|| die("--time is required")),
        clients,
        upstream,
        port,
    }
}
