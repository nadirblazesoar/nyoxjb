// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! The log's timestamps are local wall-clock time without a zone
//! (`2026/06/11 02:10:28`). [`LogTime`] keeps them as seconds on a naive calendar
//! (as if the wall clock were UTC), which is all that is needed to order events,
//! measure gaps and group by day; [`LogTime::now_local`] gives "now" on the same
//! scale.

use serde::{Deserialize, Serialize};

/// Seconds since 1970-01-01 00:00:00 of the local wall clock (naive, no zone).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct LogTime(pub i64);

/// Calendar parts of a [`LogTime`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parts {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

impl LogTime {
    pub const DAY: i64 = 86_400;

    pub fn from_parts(year: i32, month: u32, day: u32, hour: u32, minute: u32, second: u32) -> Option<Self> {
        if !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) || hour > 23 || minute > 59 {
            return None;
        }
        if second > 60 {
            return None;
        }
        let days = days_from_civil(year, month, day);
        Some(Self(
            days * Self::DAY + i64::from(hour) * 3600 + i64::from(minute) * 60 + i64::from(second),
        ))
    }

    /// Parses `YYYY/MM/DD HH:MM:SS` (the first 19 bytes of a log line).
    pub fn parse(s: &str) -> Option<Self> {
        let b = s.as_bytes();
        if b.len() < 19 || b[4] != b'/' || b[7] != b'/' || b[10] != b' ' || b[13] != b':' || b[16] != b':' {
            return None;
        }
        let num = |r: std::ops::Range<usize>| -> Option<u32> {
            let mut v = 0u32;
            for &c in &b[r] {
                if !c.is_ascii_digit() {
                    return None;
                }
                v = v * 10 + u32::from(c - b'0');
            }
            Some(v)
        };
        Self::from_parts(
            num(0..4)? as i32,
            num(5..7)?,
            num(8..10)?,
            num(11..13)?,
            num(14..16)?,
            num(17..19)?,
        )
    }

    pub fn parts(self) -> Parts {
        let days = self.0.div_euclid(Self::DAY);
        let secs = self.0.rem_euclid(Self::DAY) as u32;
        let (year, month, day) = civil_from_days(days);
        Parts {
            year,
            month,
            day,
            hour: secs / 3600,
            minute: secs / 60 % 60,
            second: secs % 60,
        }
    }

    /// Day number (for "same day" comparisons).
    pub fn day(self) -> i64 {
        self.0.div_euclid(Self::DAY)
    }

    /// A UTC instant (Unix seconds) on the local wall clock, with the current UTC
    /// offset (rounded to 15 minutes; a daylight-saving change in between is ignored).
    pub fn from_unix_utc(secs: i64) -> Self {
        let utc_now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        let offset = Self::now_local().0 - utc_now;
        let offset = (offset as f64 / 900.0).round() as i64 * 900;
        Self(secs + offset)
    }

    /// The local wall clock now, on the same scale as the log.
    pub fn now_local() -> Self {
        local_now().unwrap_or_else(|| {
            let secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs() as i64);
            Self(secs)
        })
    }
}

impl std::fmt::Display for LogTime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let p = self.parts();
        write!(
            f,
            "{:04}/{:02}/{:02} {:02}:{:02}:{:02}",
            p.year, p.month, p.day, p.hour, p.minute, p.second
        )
    }
}

#[cfg(windows)]
fn local_now() -> Option<LogTime> {
    // SAFETY: GetLocalTime only writes the returned struct.
    let st = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    LogTime::from_parts(
        i32::from(st.wYear),
        u32::from(st.wMonth),
        u32::from(st.wDay),
        u32::from(st.wHour),
        u32::from(st.wMinute),
        u32::from(st.wSecond),
    )
}

#[cfg(not(windows))]
fn local_now() -> Option<LogTime> {
    None
}

fn is_leap(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if is_leap(y) => 29,
        _ => 28,
    }
}

/// Howard Hinnant's `days_from_civil`.
fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = i64::from(y) - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(m);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    ((y + i64::from(m <= 2)) as i32, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_round_trips() {
        let t = LogTime::parse("2026/06/11 02:10:28 rest").unwrap();
        assert_eq!(t.to_string(), "2026/06/11 02:10:28");
        let p = t.parts();
        assert_eq!(
            (p.year, p.month, p.day, p.hour, p.minute, p.second),
            (2026, 6, 11, 2, 10, 28)
        );
        assert_eq!(LogTime::parse("1970/01/01 00:00:00"), Some(LogTime(0)));
        assert_eq!(
            LogTime::parse("2024/02/29 23:59:59").unwrap().parts().day,
            29,
            "leap day"
        );
    }

    #[test]
    fn rejects_garbage() {
        for s in [
            "",
            "2026-06-11 02:10:28",
            "2026/13/11 02:10:28",
            "2025/02/29 00:00:00",
            "2026/06/11 2:10:28",
        ] {
            assert_eq!(LogTime::parse(s), None, "{s}");
        }
    }

    #[test]
    fn day_boundaries() {
        let a = LogTime::parse("2026/12/31 23:59:59").unwrap();
        let b = LogTime::parse("2027/01/01 00:00:00").unwrap();
        assert_eq!(b.0 - a.0, 1);
        assert_eq!(b.day() - a.day(), 1);
        assert!(LogTime::now_local().0 > LogTime::parse("2024/01/01 00:00:00").unwrap().0);
    }
}
