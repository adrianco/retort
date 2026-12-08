//! Date parsing for the mixed formats found in the datasets:
//! `2023-09-24`, `2012-05-19 18:30:00` and `29/03/2003` (DD/MM/YYYY).

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

impl Date {
    pub fn new(year: i32, month: u32, day: u32) -> Option<Date> {
        if (1..=12).contains(&month) && day >= 1 && day <= days_in_month(year, month) {
            Some(Date { year, month, day })
        } else {
            None
        }
    }

    /// Parse the date portion of a value; any time component is ignored.
    pub fn parse(raw: &str) -> Option<Date> {
        let token = raw.split_whitespace().next()?;
        let parts: Vec<&str> = token.split(['-', '/']).collect();
        if parts.len() != 3 {
            return None;
        }
        let nums: Vec<i32> = parts
            .iter()
            .map(|p| p.parse::<i32>().ok())
            .collect::<Option<Vec<_>>>()?;
        if token.contains('/') {
            // Brazilian: DD/MM/YYYY
            Date::new(nums[2], nums[1] as u32, nums[0] as u32)
        } else {
            // ISO: YYYY-MM-DD
            Date::new(nums[0], nums[1] as u32, nums[2] as u32)
        }
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

fn is_leap(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(year) => 29,
        2 => 28,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_dataset_formats() {
        let d = Date::new(2023, 9, 24).unwrap();
        assert_eq!(Date::parse("2023-09-24"), Some(d));
        assert_eq!(Date::parse("2023-09-24 20:00:00"), Some(d));
        assert_eq!(Date::parse("24/09/2023"), Some(d));
        assert_eq!(Date::parse("29/03/2003").unwrap().to_string(), "2003-03-29");
    }

    #[test]
    fn rejects_invalid_dates() {
        assert_eq!(Date::parse("2023-02-29"), None);
        assert_eq!(Date::parse("2024-02-29").unwrap().day, 29);
        assert_eq!(Date::parse("not a date"), None);
        assert_eq!(Date::parse(""), None);
    }
}
