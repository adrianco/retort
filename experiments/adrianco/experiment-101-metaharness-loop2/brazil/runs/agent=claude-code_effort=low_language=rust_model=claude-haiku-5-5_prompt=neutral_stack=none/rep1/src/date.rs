//! Calendar date parsing for the three date formats used by the datasets:
//! ISO dates (`2023-09-24`), ISO timestamps (`2012-05-19 18:30:00`) and
//! Brazilian dates (`29/03/2003`).

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    year: i32,
    month: u32,
    day: u32,
}

impl Date {
    /// Builds a validated date, rejecting impossible calendar days.
    pub fn new(year: i32, month: u32, day: u32) -> Option<Date> {
        if !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
            return None;
        }
        Some(Date { year, month, day })
    }

    /// Parses any supported format; returns `None` for anything else.
    pub fn parse(raw: &str) -> Option<Date> {
        let head = raw
            .trim()
            .split(|c: char| c.is_whitespace() || c == 'T')
            .next()?;
        if head.contains('-') {
            let parts: Vec<&str> = head.split('-').collect();
            if parts.len() != 3 {
                return None;
            }
            Date::new(
                parts[0].parse().ok()?,
                parts[1].parse().ok()?,
                parts[2].parse().ok()?,
            )
        } else if head.contains('/') {
            let parts: Vec<&str> = head.split('/').collect();
            if parts.len() != 3 {
                return None;
            }
            Date::new(
                parts[2].parse().ok()?,
                parts[1].parse().ok()?,
                parts[0].parse().ok()?,
            )
        } else {
            None
        }
    }

    pub fn year(&self) -> i32 {
        self.year
    }

    /// Days since 0000-03-01 (proleptic Gregorian); differences give day gaps.
    pub fn day_number(&self) -> i64 {
        let y = self.year as i64 - i64::from(self.month <= 2);
        let era = if y >= 0 { y } else { y - 399 } / 400;
        let year_of_era = y - era * 400;
        let m = self.month as i64;
        let day_of_year = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + self.day as i64 - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        era * 146_097 + day_of_era
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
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
    fn given_iso_date_when_parsed_then_fields_match() {
        assert_eq!(Date::parse("2023-09-24").unwrap().to_string(), "2023-09-24");
    }

    #[test]
    fn given_iso_timestamp_when_parsed_then_time_is_ignored() {
        assert_eq!(
            Date::parse("2012-05-19 18:30:00").unwrap().to_string(),
            "2012-05-19"
        );
    }

    #[test]
    fn given_brazilian_date_when_parsed_then_day_first_is_respected() {
        assert_eq!(Date::parse("29/03/2003").unwrap().to_string(), "2003-03-29");
    }

    #[test]
    fn given_impossible_or_garbage_dates_then_none_is_returned() {
        assert_eq!(Date::parse("2023-02-30"), None);
        assert_eq!(Date::parse("31/04/2010"), None);
        assert_eq!(Date::parse("not a date"), None);
        assert_eq!(Date::parse(""), None);
    }

    #[test]
    fn given_leap_day_then_only_leap_years_accept_it() {
        assert!(Date::parse("2024-02-29").is_some());
        assert!(Date::parse("2023-02-29").is_none());
    }

    #[test]
    fn given_two_dates_then_day_number_gap_is_exact() {
        let a = Date::parse("2019-12-31").unwrap();
        let b = Date::parse("2020-01-02").unwrap();
        assert_eq!(b.day_number() - a.day_number(), 2);
    }

    #[test]
    fn given_two_dates_then_ordering_is_chronological() {
        assert!(Date::parse("2019-12-31").unwrap() < Date::parse("01/01/2020").unwrap());
    }
}
