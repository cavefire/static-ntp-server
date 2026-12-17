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

/// Formats Unix time in nanoseconds as UTC, e.g. 2026-12-17T10:00:00.123Z.
pub fn format_utc(ns: i64) -> String {
    let (secs, ms) = (ns.div_euclid(NS), ns.rem_euclid(NS) / 1_000_000);
    let (days, sod) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let z = days + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = era * 400 + yoe + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{day:02}T{:02}:{:02}:{:02}.{ms:03}Z",
        sod / 3600,
        sod / 60 % 60,
        sod % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_utc_matches_parse_time() {
        for s in [
            "1969-12-31T23:59:59",
            "1970-01-01T00:00:00",
            "2000-02-29T23:59:59",
            "2026-12-13T14:15:20",
        ] {
            assert_eq!(format_utc(parse_time(s).unwrap()), format!("{s}.000Z"));
        }
    }

    #[test]
    fn format_utc_shows_milliseconds() {
        assert_eq!(format_utc(1_500_000_000), "1970-01-01T00:00:01.500Z");
    }
}
