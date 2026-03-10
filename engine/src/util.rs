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
