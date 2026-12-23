//! Small date helpers. A "day" is always a UTC day, counted from 1970-01-01.

use std::time::{SystemTime, UNIX_EPOCH};

pub const DAY_MS: i64 = 86_400_000;

pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

pub fn day_of_ms(ms: i64) -> i64 {
    ms.div_euclid(DAY_MS)
}

/// The newest day whose candle has closed. Today's candle is still moving, so it never counts.
/// The two extra minutes allow for a computer clock that runs fast.
pub fn last_closed_day() -> i64 {
    day_of_ms(now_ms() - 120_000) - 1
}

/// Year, month and day of a day number (Howard Hinnant's calendar method).
pub fn civil(day: i64) -> (i64, i64, i64) {
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let in_era = z.rem_euclid(146_097);
    let year = (in_era - in_era / 1_460 + in_era / 36_524 - in_era / 146_096) / 365;
    let in_year = in_era - (365 * year + year / 4 - year / 100);
    let shifted = (5 * in_year + 2) / 153;
    let d = in_year - (153 * shifted + 2) / 5 + 1;
    let m = if shifted < 10 { shifted + 3 } else { shifted - 9 };
    (year + era * 400 + (m <= 2) as i64, m, d)
}

pub fn year_of(day: i64) -> i64 {
    civil(day).0
}

/// Day number of a calendar date: the reverse of `civil`.
pub fn day_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let in_era = y - era * 400;
    let in_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + in_era * 365 + in_era / 4 - in_era / 100 + in_year - 719_468
}

/// Reads "2026-12-15". None for anything that is not a real date.
pub fn parse_day(text: &str) -> Option<i64> {
    let mut parts = text.trim().splitn(3, '-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    if !(1970..=2200).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let day = day_from_civil(y, m, d);
    (civil(day) == (y, m, d)).then_some(day)
}

/// Monday of the week of `day`. 1970-01-01 was a Thursday.
pub fn week_start(day: i64) -> i64 {
    day - (day + 3).rem_euclid(7)
}

/// First day of the month of `day`.
pub fn month_start(day: i64) -> i64 {
    let (y, m, _) = civil(day);
    day_from_civil(y, m, 1)
}

/// First day of the month after the month of `day`.
pub fn next_month_start(day: i64) -> i64 {
    let (y, m, _) = civil(day);
    if m == 12 { day_from_civil(y + 1, 1, 1) } else { day_from_civil(y, m + 1, 1) }
}

/// "2026-12-15"
pub fn day_label(day: i64) -> String {
    let (y, m, d) = civil(day);
    format!("{y:04}-{m:02}-{d:02}")
}

/// "2026-12-15T04:30:00Z"
pub fn iso_ms(ms: i64) -> String {
    let s = ms.rem_euclid(DAY_MS) / 1000;
    format!("{}T{:02}:{:02}:{:02}Z", day_label(day_of_ms(ms)), s / 3600, s / 60 % 60, s % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_and_labels_agree() {
        assert_eq!(day_label(0), "1970-01-01");
        assert_eq!(day_label(17_395), "2017-08-17");
        assert_eq!(day_label(18_262), "2020-01-01");
        assert_eq!(day_label(18_321), "2020-02-29");
        assert_eq!(day_label(18_322), "2020-03-01");
        assert_eq!(day_label(20_818), "2026-12-31");
        assert_eq!(day_label(20_819), "2027-01-01");
        assert_eq!(year_of(20_818), 2026);
        assert_eq!(day_of_ms(17_395 * DAY_MS), 17_395);
        assert_eq!(day_of_ms(17_395 * DAY_MS - 1), 17_394);
        assert_eq!(iso_ms(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso_ms(17_395 * DAY_MS + 3_723_000), "2017-08-17T01:02:03Z");
    }

    #[test]
    fn dates_read_back_and_weeks_start_on_monday() {
        assert_eq!(day_from_civil(1970, 1, 1), 0);
        assert_eq!(day_from_civil(2020, 1, 1), 18_262);
        assert_eq!(day_from_civil(2024, 1, 1), 19_723);
        assert_eq!(day_from_civil(2020, 2, 29), 18_321);
        for day in [0, 18_262, 18_321, 20_818, 20_819] {
            let (y, m, d) = civil(day);
            assert_eq!(day_from_civil(y, m, d), day);
        }
        assert_eq!(parse_day("2026-12-31"), Some(20_818));
        assert_eq!(parse_day("2026-02-30"), None);
        assert_eq!(parse_day("2026-13-01"), None);
        assert_eq!(parse_day("yesterday"), None);
        // 2026-12-21 is a Monday, 2026-12-27 a Sunday.
        let monday = parse_day("2026-12-21").unwrap();
        assert_eq!(week_start(monday), monday);
        assert_eq!(week_start(monday + 6), monday);
        assert_eq!(week_start(monday + 7), monday + 7);
        assert_eq!(day_label(month_start(20_818)), "2026-12-01");
        assert_eq!(day_label(next_month_start(20_818)), "2027-01-01");
        assert_eq!(day_label(next_month_start(18_321)), "2020-03-01");
    }

    #[test]
    fn every_day_of_a_century_follows_the_last() {
        let mut before = civil(0);
        for day in 1..36_525 {
            let now = civil(day);
            let next_day = now == (before.0, before.1, before.2 + 1);
            let next_month = now == (before.0, before.1 + 1, 1) && before.2 >= 28;
            let next_year = now == (before.0 + 1, 1, 1) && (before.1, before.2) == (12, 31);
            assert!(next_day || next_month || next_year, "{before:?} -> {now:?}");
            before = now;
        }
    }
}
