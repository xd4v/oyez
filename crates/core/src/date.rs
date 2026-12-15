//! Dates: today's, for a task's `created:` and its decisions, and how long ago something was.

use std::process::Command;
use std::time::SystemTime;

/// Today as `YYYY-MM-DD`, in local time: asked of the system's `date`, which knows the time zone.
/// If that fails, the UTC date, which is the local one for most of the day.
pub fn today() -> String {
    let local = crate::process::output(Command::new("date").arg("+%Y-%m-%d")).ok().filter(|out| out.status.success());
    if let Some(date) = local.and_then(|out| String::from_utf8(out.stdout).ok()).map(|d| d.trim().to_string())
        && date.len() == 10
    {
        return date;
    }
    utc_today()
}

/// Today as `YYYY-MM-DD` in UTC: no process to ask, so cheap anywhere.
pub fn utc_today() -> String {
    let seconds = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (year, month, day) = civil_from_days((seconds / 86_400) as i64);
    format!("{year:04}-{month:02}-{day:02}")
}

/// How long ago, the way a task row says it: `now`, `4m ago`, `3h ago`, `2d ago`, `3w ago`,
/// `5mo ago`, `2y ago`. Rounded down, so a label never claims more time than passed.
pub fn ago(elapsed: std::time::Duration) -> String {
    let minutes = elapsed.as_secs() / 60;
    let (hours, days) = (minutes / 60, minutes / (60 * 24));
    match () {
        _ if minutes == 0 => "now".to_string(),
        _ if hours == 0 => format!("{minutes}m ago"),
        _ if days == 0 => format!("{hours}h ago"),
        _ if days < 14 => format!("{days}d ago"),
        _ if days < 60 => format!("{}w ago", days / 7),
        _ if days < 365 => format!("{}mo ago", days / 30),
        _ => format!("{}y ago", days / 365),
    }
}

/// How long something has run, the way a pane header says it: `12s`, `4m`, `3h`, `2d`. Rounded
/// down.
pub fn short(elapsed: std::time::Duration) -> String {
    let seconds = elapsed.as_secs();
    match seconds {
        0..60 => format!("{seconds}s"),
        60..3600 => format!("{}m", seconds / 60),
        3600..86_400 => format!("{}h", seconds / 3600),
        _ => format!("{}d", seconds / 86_400),
    }
}

/// How long until `short(elapsed)` next reads differently: its count of seconds, minutes, hours
/// or days ticks. What a label waits for to be drawn again, rather than every second.
pub fn until_short_changes(elapsed: std::time::Duration) -> std::time::Duration {
    let unit: u64 = match elapsed.as_secs() {
        0..60 => 1,
        60..3600 => 60,
        3600..86_400 => 3600,
        _ => 86_400,
    };
    let unit = std::time::Duration::from_secs(unit);
    let into = std::time::Duration::from_nanos((elapsed.as_nanos() % unit.as_nanos()) as u64);
    unit - into
}

/// How long something ran, to the second, the way a finished run says it: `6.2s`, `42s`,
/// `2m 14s`, `1h 02m`. Rounded down.
pub fn clock(elapsed: std::time::Duration) -> String {
    let (millis, seconds) = (elapsed.as_millis(), elapsed.as_secs());
    match seconds {
        0..10 => format!("{}.{}s", millis / 1000, millis % 1000 / 100),
        10..60 => format!("{seconds}s"),
        60..3600 => format!("{}m {:02}s", seconds / 60, seconds % 60),
        _ => format!("{}h {:02}m", seconds / 3600, seconds % 3600 / 60),
    }
}

/// The calendar date of a day counted from 1970-01-01, as `(year, month, day)` (Howard Hinnant's
/// `civil_from_days`).
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_short_count_is_said_again_only_once_it_reads_differently() {
        let secs = Duration::from_secs;
        assert_eq!(until_short_changes(Duration::from_millis(12_400)), Duration::from_millis(600), "12s, then 13s");
        assert_eq!(until_short_changes(secs(59)), secs(1), "59s, then 1m");
        assert_eq!(until_short_changes(secs(61)), secs(59), "1m until 2m");
        assert_eq!(until_short_changes(secs(3599)), secs(1), "59m, then 1h");
        assert_eq!(until_short_changes(secs(3600 + 30)), secs(3570));
        assert_eq!(until_short_changes(secs(86_400 + 5)), secs(86_395), "days");
    }

    #[test]
    fn a_run_s_time_reads_to_the_second() {
        let at = |ms: u64| clock(std::time::Duration::from_millis(ms));
        assert_eq!(at(6_249), "6.2s", "under ten seconds, a tenth");
        assert_eq!(at(400), "0.4s");
        assert_eq!(at(42_900), "42s");
        assert_eq!(at(134_000), "2m 14s");
        assert_eq!(at(60_000), "1m 00s");
        assert_eq!(at(3_725_000), "1h 02m");
    }

    #[test]
    fn ages_read_like_a_person_says_them() {
        let ago = |seconds: u64| ago(std::time::Duration::from_secs(seconds));
        let (minute, hour, day) = (60, 3_600, 86_400);
        assert_eq!(ago(59), "now", "David, 9 December 2026: not `just now`");
        assert_eq!(ago(minute), "1m ago");
        assert_eq!(ago(59 * minute + 59), "59m ago");
        assert_eq!(ago(hour), "1h ago");
        assert_eq!(ago(23 * hour), "23h ago");
        assert_eq!(ago(day), "1d ago");
        assert_eq!(ago(13 * day), "13d ago");
        assert_eq!(ago(14 * day), "2w ago");
        assert_eq!(ago(59 * day), "8w ago");
        assert_eq!(ago(60 * day), "2mo ago");
        assert_eq!(ago(364 * day), "12mo ago");
        assert_eq!(ago(365 * day), "1y ago");
    }

    #[test]
    fn converts_days_to_calendar_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(59), (1970, 3, 1));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
        assert_eq!(civil_from_days(20_424), (2025, 12, 2));
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
    }
}
