use std::fmt;
use std::net::IpAddr;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Net {
    addr: IpAddr,
    prefix: u8,
}

impl Net {
    pub fn parse(s: &str) -> Option<Net> {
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

    pub fn contains(&self, ip: IpAddr) -> bool {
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
