use std::time::{SystemTime, UNIX_EPOCH};

pub const NS: i64 = 1_000_000_000;

pub fn now_ns() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos() as i64
}

pub fn parse_time(s: &str) -> Option<i64> {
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
