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
