//! The program runs on Jakarta time (WIB, UTC+7, no daylight saving).

use jiff::ZonedDateTime;
use jiff::tz::{TimeZone, offset};

pub const ZONE_NAME: &str = "Asia/Jakarta";

pub fn wib() -> TimeZone {
    TimeZone::fixed(offset(7))
}

pub fn now() -> ZonedDateTime {
    jiff::Timestamp::now().to_zoned_datetime(wib())
}

/// Today as `yyyy-MM-dd`.
pub fn today() -> String {
    now().strftime("%Y-%m-%d").to_string()
}

/// `yyyy-MM-dd`, `days` before today.
pub fn days_ago(days: i64) -> String {
    let date = now().date();
    date.checked_sub(jiff::Span::new().days(days))
        .unwrap_or(date)
        .strftime("%Y-%m-%d")
        .to_string()
}
