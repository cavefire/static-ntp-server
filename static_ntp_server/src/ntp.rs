use crate::time::NS;

const NTP_UNIX_DELTA: i64 = 2_208_988_800;

pub fn to_ntp(ns: i64) -> u64 {
    let secs = (ns.div_euclid(NS) + NTP_UNIX_DELTA) as u64 & 0xffff_ffff;
    let frac = ((ns.rem_euclid(NS) as u64) << 32) / NS as u64;
    (secs << 32) | frac
}

pub fn from_ntp(t: u64) -> i64 {
    let mut secs = (t >> 32) as i64 - NTP_UNIX_DELTA;
    if (t >> 32) < 0x8000_0000 {
        secs += 1 << 32;
    }
    secs * NS + (((t & 0xffff_ffff) * NS as u64) >> 32) as i64
}

pub fn reply(req: &[u8], time_ns: i64, leap: u8, stratum: u8, refid: &[u8; 4]) -> [u8; 48] {
    let ts = to_ntp(time_ns).to_be_bytes();
    // RFC 5905: symmetric active (1) gets symmetric passive (2), client (3) gets server (4).
    let mode = if req[0] & 7 == 1 { 2 } else { 4 };
    let mut r = [0u8; 48];
    r[0] = leap << 6 | (req[0] & 0x38) | mode;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn request(byte0: u8) -> [u8; 48] {
        let mut req = [0u8; 48];
        req[0] = byte0;
        req[40..48].copy_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
        req
    }

    #[test]
    fn symmetric_active_v1_gets_symmetric_passive() {
        let req = request(0x09); // LI 0, VN 1, mode 1
        let r = reply(&req, 0, 0, 1, b"LOCL");
        assert_eq!((r[0] >> 3) & 7, 1);
        assert_eq!(r[0] & 7, 2);
        assert_eq!(r[24..32], req[40..48]);
    }

    #[test]
    fn client_v4_gets_server() {
        let req = request(0x23); // LI 0, VN 4, mode 3
        let r = reply(&req, 0, 0, 1, b"LOCL");
        assert_eq!(r[0], 0x24);
        assert_eq!(r[24..32], req[40..48]);
    }

    #[test]
    fn leap_bits_keep_mode() {
        let r = reply(&request(0x09), 0, 3, 16, b"INIT");
        assert_eq!(r[0], 3 << 6 | 1 << 3 | 2);
    }
}
