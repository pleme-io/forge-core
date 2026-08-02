//! Tiny human-duration parser.
//!
//! Accepts strings like `"30s"`, `"5h"`, `"30d"`, `"1w"`, `"6mo"`, `"1y"`.
//! Returns seconds. Companion [`humanize`] renders seconds back to the
//! largest evenly-dividing unit (so `30d` round-trips to `1mo`, since
//! `MONTH = 30 * DAY` in this parser; months are not calendar-accurate).
//!
//! Calendar accuracy isn't a goal — these are coarse policy durations
//! (TTLs, retention windows, baseline windows), not financial date math.
//! If we ever need that, swap in `chrono::Duration` plus a calendar lib;
//! the function signatures here stay the same.

use anyhow::{Result, anyhow};

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;
const WEEK: u64 = 7 * DAY;
/// 30 days. Calendar months are not modeled.
const MONTH: u64 = 30 * DAY;
/// 365 days. Leap years are not modeled.
const YEAR: u64 = 365 * DAY;

/// Parse a human-duration string into seconds.
///
/// Accepted units: `s`, `m`, `h`, `d`, `w`, `mo`, `y` (plus longer
/// synonyms: `sec`, `min`, `hr`, `day`, `wk`, `mon`, `yr` and their
/// plurals).
///
/// # Errors
/// - empty string
/// - missing numeric prefix or missing unit suffix
/// - unknown unit
/// - numeric overflow on multiplication
pub fn parse_seconds(s: &str) -> Result<u64> {
    let s = s.trim();
    if s.is_empty() {
        return Err(anyhow!("empty duration"));
    }
    let split_at = s
        .find(|c: char| !c.is_ascii_digit())
        .ok_or_else(|| anyhow!("missing unit on duration `{s}`"))?;
    let (num_part, unit_part) = s.split_at(split_at);
    let n: u64 = num_part
        .parse()
        .map_err(|e| anyhow!("bad number in duration `{s}`: {e}"))?;
    let mult: u64 = match unit_part {
        "s" | "sec" | "secs" | "seconds" => 1,
        "m" | "min" | "mins" => MINUTE,
        "h" | "hr" | "hrs" | "hours" => HOUR,
        "d" | "day" | "days" => DAY,
        "w" | "wk" | "weeks" => WEEK,
        "mo" | "mon" | "months" => MONTH,
        "y" | "yr" | "years" => YEAR,
        other => return Err(anyhow!("unknown duration unit `{other}` in `{s}`")),
    };
    n.checked_mul(mult)
        .ok_or_else(|| anyhow!("duration overflow on `{s}`"))
}

/// Render seconds back into the largest evenly-dividing canonical unit.
///
/// Examples:
/// - `humanize(30)` → `"30s"`
/// - `humanize(60)` → `"1m"`
/// - `humanize(86400)` → `"1d"`
/// - `humanize(30 * 86400)` → `"1mo"`  (30 days fits as 1 month here)
/// - `humanize(365 * 86400)` → `"1y"`
#[must_use]
pub fn humanize(secs: u64) -> String {
    if secs >= YEAR && secs % YEAR == 0 {
        return format!("{}y", secs / YEAR);
    }
    if secs >= MONTH && secs % MONTH == 0 {
        return format!("{}mo", secs / MONTH);
    }
    if secs >= WEEK && secs % WEEK == 0 {
        return format!("{}w", secs / WEEK);
    }
    if secs >= DAY && secs % DAY == 0 {
        return format!("{}d", secs / DAY);
    }
    if secs >= HOUR && secs % HOUR == 0 {
        return format!("{}h", secs / HOUR);
    }
    if secs >= MINUTE && secs % MINUTE == 0 {
        return format!("{}m", secs / MINUTE);
    }
    format!("{secs}s")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_units() {
        assert_eq!(parse_seconds("30s").unwrap(), 30);
        assert_eq!(parse_seconds("5m").unwrap(), 300);
        assert_eq!(parse_seconds("4h").unwrap(), 4 * HOUR);
        assert_eq!(parse_seconds("30d").unwrap(), 30 * DAY);
        assert_eq!(parse_seconds("1w").unwrap(), WEEK);
        assert_eq!(parse_seconds("6mo").unwrap(), 6 * MONTH);
        assert_eq!(parse_seconds("1y").unwrap(), YEAR);
    }

    #[test]
    fn parses_longer_synonyms() {
        assert_eq!(parse_seconds("30seconds").unwrap(), 30);
        assert_eq!(parse_seconds("5mins").unwrap(), 300);
        assert_eq!(parse_seconds("4hours").unwrap(), 4 * HOUR);
        assert_eq!(parse_seconds("30days").unwrap(), 30 * DAY);
        assert_eq!(parse_seconds("1weeks").unwrap(), WEEK);
        assert_eq!(parse_seconds("6months").unwrap(), 6 * MONTH);
        assert_eq!(parse_seconds("1years").unwrap(), YEAR);
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_seconds("").is_err());
        assert!(parse_seconds("abc").is_err());
        assert!(parse_seconds("30xyz").is_err());
        assert!(parse_seconds("d30").is_err());
    }

    #[test]
    fn humanize_canonicalizes_strict() {
        for s in ["30s", "5m", "4h", "1w", "1mo", "1y"] {
            let secs = parse_seconds(s).unwrap();
            assert_eq!(humanize(secs), s);
        }
    }

    #[test]
    fn humanize_collapses_to_largest_evenly_dividing_unit() {
        assert_eq!(humanize(parse_seconds("30d").unwrap()), "1mo");
        assert_eq!(humanize(parse_seconds("7d").unwrap()), "1w");
        assert_eq!(humanize(parse_seconds("60s").unwrap()), "1m");
    }

    #[test]
    fn humanize_roundtrips_in_seconds() {
        for s in ["30s", "5m", "4h", "30d", "1w", "1mo", "1y", "100s", "73m"] {
            let secs = parse_seconds(s).unwrap();
            let rendered = humanize(secs);
            let reparsed = parse_seconds(&rendered).unwrap();
            assert_eq!(reparsed, secs, "{s} → {rendered} → {reparsed}s");
        }
    }
}
