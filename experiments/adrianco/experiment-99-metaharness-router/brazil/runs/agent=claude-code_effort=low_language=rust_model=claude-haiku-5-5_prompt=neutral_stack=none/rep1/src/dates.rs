//! Date parsing for the formats used across the datasets:
//! - `2023-09-24` (ISO date)
//! - `2012-05-19 18:30:00` (ISO date with time)
//! - `29/03/2003` (Brazilian DD/MM/YYYY)

use std::fmt;

/// A calendar date. Field order gives chronological ordering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

impl Date {
    /// Builds a date, returning `None` if the month or day is out of range.
    pub fn new(year: i32, month: u32, day: u32) -> Option<Date> {
        if !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
            return None;
        }
        Some(Date { year, month, day })
    }

    /// Parses any of the supported formats. Surrounding whitespace is ignored.
    pub fn parse(input: &str) -> Option<Date> {
        let s = input.trim();
        if s.contains('/') {
            let mut parts = s.split('/');
            let day = parts.next()?.trim().parse().ok()?;
            let month = parts.next()?.trim().parse().ok()?;
            let year = parts.next()?.trim().parse().ok()?;
            if parts.next().is_some() {
                return None;
            }
            return Date::new(year, month, day);
        }
        let date_part = s.split([' ', 'T']).next()?;
        let mut parts = date_part.split('-');
        let year = parts.next()?.parse().ok()?;
        let month = parts.next()?.parse().ok()?;
        let day = parts.next()?.parse().ok()?;
        if parts.next().is_some() {
            return None;
        }
        Date::new(year, month, day)
    }

    /// Days since a fixed epoch (proleptic Gregorian); differences are calendar-day counts.
    pub fn day_number(self) -> i64 {
        let y = i64::from(self.year) - 1;
        let mut days = y * 365 + y / 4 - y / 100 + y / 400;
        for month in 1..self.month {
            days += i64::from(days_in_month(self.year, month));
        }
        days + i64::from(self.day)
    }

    /// ISO 8601 representation, `YYYY-MM-DD`.
    pub fn to_iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_iso())
    }
}

fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_iso_date() {
        assert_eq!(Date::parse("2023-09-24"), Date::new(2023, 9, 24));
    }

    #[test]
    fn parses_iso_datetime() {
        assert_eq!(Date::parse("2012-05-19 18:30:00"), Date::new(2012, 5, 19));
    }

    #[test]
    fn parses_brazilian_format() {
        assert_eq!(Date::parse("29/03/2003"), Date::new(2003, 3, 29));
    }

    #[test]
    fn rejects_invalid_dates() {
        assert_eq!(Date::parse("2023-02-29"), None);
        assert_eq!(Date::parse("31/04/2010"), None);
        assert_eq!(Date::parse("not a date"), None);
    }

    #[test]
    fn day_number_counts_calendar_days() {
        let a = Date::new(2019, 12, 31).unwrap();
        let b = Date::new(2020, 1, 1).unwrap();
        assert_eq!(b.day_number() - a.day_number(), 1);
        let c = Date::new(2020, 3, 1).unwrap();
        let d = Date::new(2020, 2, 28).unwrap();
        assert_eq!(c.day_number() - d.day_number(), 2);
    }

    #[test]
    fn leap_day_is_valid_in_leap_years() {
        assert!(Date::parse("2024-02-29").is_some());
        assert!(Date::parse("1900-02-29").is_none());
    }
}
