// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! One `Client.txt` line → timestamp + raw message.
//!
//! Lines look like (PoE 2 4.x client, verified on a real log):
//!
//! ```text
//! 2026/06/11 02:10:28 ***** LOG FILE OPENING *****
//! 2026/06/11 02:10:28 326031 a1e2d2be [INFO Client 12384] [HTTP2] Using backend: cURL
//! 2026/06/21 14:08:14 7569968 3ef23347 [INFO Client 18752] @From Some_Player: hi
//! 2026/06/21 14:09:02 7617311 3ef23347 [INFO Client 18752] : Trade accepted.
//! ```
//!
//! i.e. `date time`, a millisecond tick counter, a hex source id, `[LEVEL Client PID]`
//! and the message. Lines that do not have the bracketed header (session banners)
//! keep everything after the timestamp as the message.

use crate::time::LogTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogLine<'a> {
    pub time: LogTime,
    /// `INFO`, `WARN`, `DEBUG`, `CRIT`, … (`None` for banner lines).
    pub level: Option<&'a str>,
    /// Game client process id: changes with every game start.
    pub pid: Option<u32>,
    /// Everything after the `[LEVEL Client PID] ` header.
    pub message: &'a str,
}

/// Splits a line (without its line break). `None` when it has no leading timestamp.
pub fn parse_line(line: &str) -> Option<LogLine<'_>> {
    let line = line.strip_suffix('\r').unwrap_or(line);
    let time = LogTime::parse(line.get(..19)?)?;
    let rest = line.get(19..)?.trim_start_matches(' ');
    // `<ticks> <hex> [LEVEL Client PID] message`
    if let Some(open) = rest.find(" [")
        && rest[..open].split(' ').count() == 2
        && rest[..open].bytes().all(|b| b.is_ascii_hexdigit() || b == b' ')
        && let Some(close) = rest[open..].find(']')
    {
        let header = &rest[open + 2..open + close];
        let mut parts = header.split(' ');
        let level = parts.next().filter(|l| !l.is_empty());
        let pid = parts.nth(1).and_then(|p| p.parse().ok());
        let message = rest[open + close + 1..]
            .strip_prefix(' ')
            .unwrap_or(&rest[open + close + 1..]);
        return Some(LogLine {
            time,
            level,
            pid,
            message,
        });
    }
    Some(LogLine {
        time,
        level: None,
        pid: None,
        message: rest,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_regular_lines() {
        let l = parse_line("2026/06/21 14:08:14 7569968 3ef23347 [INFO Client 18752] @From Buyer_One: hi: there\r")
            .unwrap();
        assert_eq!(l.time.to_string(), "2026/06/21 14:08:14");
        assert_eq!(l.level, Some("INFO"));
        assert_eq!(l.pid, Some(18752));
        assert_eq!(l.message, "@From Buyer_One: hi: there");

        let l = parse_line("2026/06/21 14:09:02 7617311 3ef23347 [INFO Client 18752] : Trade accepted.").unwrap();
        assert_eq!(l.message, ": Trade accepted.");
        let l = parse_line("2026/06/11 02:10:28 326031 84b5703a [WARN Client 12384] [JOB] x [y]").unwrap();
        assert_eq!((l.level, l.message), (Some("WARN"), "[JOB] x [y]"));
    }

    #[test]
    fn banner_and_garbage() {
        let l = parse_line("2026/06/11 02:10:28 ***** LOG FILE OPENING *****").unwrap();
        assert_eq!((l.level, l.message), (None, "***** LOG FILE OPENING *****"));
        assert!(parse_line("").is_none());
        assert!(parse_line("not a log line at all, no").is_none());
        // Multi-byte text right where the timestamp should end must not panic.
        assert!(parse_line("2026/06/11 02:10:2Ж x").is_none());
    }
}
