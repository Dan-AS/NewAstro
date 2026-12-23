//! Julian day <-> calendar conversions and formatting.

use swisseph_sys as sys;

use crate::lang::tr;

/// A calendar date and time (Gregorian), typically local civil time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DateTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: f64,
}

/// Units for stepping a date-time forwards or backwards.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TimeUnit {
    Second,
    Minute,
    Hour,
    Day,
    Month,
    Year,
}

impl TimeUnit {
    pub const ALL: [TimeUnit; 6] =
        [TimeUnit::Second, TimeUnit::Minute, TimeUnit::Hour, TimeUnit::Day, TimeUnit::Month, TimeUnit::Year];

    // i18n: translated where shown.
    pub fn name(self) -> &'static str {
        match self {
            TimeUnit::Second => "Second",
            TimeUnit::Minute => "Minute",
            TimeUnit::Hour => "Hour",
            TimeUnit::Day => "Day",
            TimeUnit::Month => "Month",
            TimeUnit::Year => "Year",
        }
    }

    pub fn plural(self) -> &'static str {
        match self {
            TimeUnit::Second => "seconds",
            TimeUnit::Minute => "minutes",
            TimeUnit::Hour => "hours",
            TimeUnit::Day => "days",
            TimeUnit::Month => "months",
            TimeUnit::Year => "years",
        }
    }
}

pub const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

/// The `i`th word of a list ("Sun Mon Tue …"), in the language in use. As one
/// text, so that Sunday is not taken for the Sun.
fn word(list: &'static str, i: usize) -> &'static str {
    let count = |text: &str| text.split_whitespace().count();
    let translated = tr(list);
    let words = if count(translated) == count(list) { translated } else { list };
    words.split_whitespace().nth(i).unwrap_or_default()
}

fn weekday_abbr(i: usize) -> &'static str {
    // i18n: seven words, from Sunday to Saturday.
    const DAYS: &str = "Sun Mon Tue Wed Thu Fri Sat";
    word(DAYS, i)
}

fn month_abbr(i: usize) -> &'static str {
    // i18n: twelve words, from January to December.
    const MONTHS: &str = "Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec";
    word(MONTHS, i)
}

impl DateTime {
    pub fn hours(&self) -> f64 {
        self.hour as f64 + self.minute as f64 / 60.0 + self.second / 3600.0
    }

    /// Julian day of this date-time interpreted in a zone `utc_offset` hours east of UT.
    pub fn to_jd_ut(&self, utc_offset: f64) -> f64 {
        julday(self.year, self.month, self.day, self.hours()) - utc_offset / 24.0
    }

    /// Date-time at `jd_ut`, expressed in a zone `utc_offset` hours east of UT.
    /// Seconds are rounded to the nearest whole second.
    pub fn from_jd_ut(jd_ut: f64, utc_offset: f64) -> DateTime {
        let jd = jd_ut + utc_offset / 24.0;
        // Round to whole seconds first so that 59.9999 s does not show as 59.
        let jd = ((jd - 0.5) * 86400.0).round() / 86400.0 + 0.5;
        let (y, m, d, h) = revjul(jd);
        let total = (h * 3600.0).round() as i64;
        DateTime {
            year: y,
            month: m,
            day: d,
            hour: (total / 3600) as u32,
            minute: ((total / 60) % 60) as u32,
            second: (total % 60) as f64,
        }
    }

    /// This local date-time moved by `amount` units (negative = backwards).
    /// Seconds to days are exact steps of time; months and years step the
    /// calendar, keeping the day of the month where possible (31 Jan + 1 month
    /// = 28/29 Feb).
    pub fn shifted(&self, unit: TimeUnit, amount: i64) -> DateTime {
        let seconds = match unit {
            TimeUnit::Second => 1,
            TimeUnit::Minute => 60,
            TimeUnit::Hour => 3600,
            TimeUnit::Day => 86400,
            TimeUnit::Month | TimeUnit::Year => {
                let months = amount * if unit == TimeUnit::Year { 12 } else { 1 };
                let total = self.year as i64 * 12 + (self.month as i64 - 1) + months;
                let year = total.div_euclid(12) as i32;
                let month = (total.rem_euclid(12) + 1) as u32;
                return DateTime { year, month, day: self.day.min(days_in_month(year, month)), ..*self };
            }
        };
        let jd = self.to_jd_ut(0.0) + (amount * seconds) as f64 / 86400.0;
        let mut out = DateTime::from_jd_ut(jd, 0.0);
        // Keep any fraction of a second the original had.
        out.second += self.second - self.second.floor();
        out
    }

    /// Day of week, 0 = Sunday.
    pub fn weekday(&self) -> usize {
        weekday_of_jd(julday(self.year, self.month, self.day, 12.0))
    }

    /// `Wed 06-05-1953`
    pub fn fmt_dmy_weekday(&self) -> String {
        format!("{} {:02}-{:02}-{:04}", weekday_abbr(self.weekday()), self.day, self.month, self.year)
    }

    /// `06:10:00`
    pub fn fmt_hms(&self) -> String {
        format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second.floor() as u32)
    }

    /// `09:11`
    pub fn fmt_hm(&self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
    }

    /// `15 Aug 2026`
    pub fn fmt_date_long(&self) -> String {
        format!("{} {} {}", self.day, month_abbr((self.month - 1) as usize), self.year)
    }

    /// `6 May 1953`
    pub fn fmt_date_title(&self) -> String {
        self.fmt_date_long()
    }
}

/// Number of days in a month of the Gregorian calendar.
pub fn days_in_month(year: i32, month: u32) -> u32 {
    let (ny, nm) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
    (julday(ny, nm, 1, 0.0) - julday(year, month, 1, 0.0)).round() as u32
}

pub fn julday(year: i32, month: u32, day: u32, hours: f64) -> f64 {
    unsafe { sys::swe_julday(year, month as i32, day as i32, hours, sys::SE_GREG_CAL) }
}

pub fn revjul(jd: f64) -> (i32, u32, u32, f64) {
    let (mut y, mut m, mut d, mut h) = (0, 0, 0, 0.0);
    unsafe { sys::swe_revjul(jd, sys::SE_GREG_CAL, &mut y, &mut m, &mut d, &mut h) };
    (y, m as u32, d as u32, h)
}

/// The Gregorian date of a date in the Julian calendar (e.g. 30 December
/// 1740 Julian is 10 January 1741 Gregorian).
pub fn julian_to_gregorian(year: i32, month: u32, day: u32) -> (i32, u32, u32) {
    let jd = unsafe { sys::swe_julday(year, month as i32, day as i32, 12.0, sys::SE_JUL_CAL) };
    let (y, m, d, _) = revjul(jd);
    (y, m, d)
}

/// Day of week of the civil day containing `jd` (a local JD), 0 = Sunday.
pub fn weekday_of_jd(jd: f64) -> usize {
    ((jd + 1.5).floor() as i64).rem_euclid(7) as usize
}

/// Current time as a Julian day (UT).
pub fn now_jd_ut() -> f64 {
    let secs =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0);
    secs / 86400.0 + 2440587.5
}

/// Format an hour offset like `+5:30` / `-6:00` / `0`.
pub fn fmt_offset(hours: f64) -> String {
    if hours == 0.0 {
        return "0".into();
    }
    let sign = if hours < 0.0 { "-" } else { "" };
    let mins = (hours.abs() * 60.0).round() as i64;
    if mins % 60 == 0 {
        format!("{sign}{}", mins / 60)
    } else {
        format!("{sign}{}:{:02}", mins / 60, mins % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shifting() {
        let dt = DateTime { year: 1953, month: 5, day: 6, hour: 6, minute: 10, second: 0.0 };
        let at = |y, mo, d, h, mi, s| DateTime { year: y, month: mo, day: d, hour: h, minute: mi, second: s };
        assert_eq!(dt.shifted(TimeUnit::Second, 10), at(1953, 5, 6, 6, 10, 10.0));
        assert_eq!(dt.shifted(TimeUnit::Minute, -10), at(1953, 5, 6, 6, 0, 0.0));
        assert_eq!(dt.shifted(TimeUnit::Hour, 20), at(1953, 5, 7, 2, 10, 0.0));
        assert_eq!(dt.shifted(TimeUnit::Day, -6), at(1953, 4, 30, 6, 10, 0.0));
        assert_eq!(dt.shifted(TimeUnit::Month, 8), at(1954, 1, 6, 6, 10, 0.0));
        assert_eq!(dt.shifted(TimeUnit::Year, -1), at(1952, 5, 6, 6, 10, 0.0));
        // Calendar steps clamp the day.
        assert_eq!(at(2024, 1, 31, 12, 0, 0.0).shifted(TimeUnit::Month, 1), at(2024, 2, 29, 12, 0, 0.0));
        assert_eq!(at(2024, 2, 29, 12, 0, 0.0).shifted(TimeUnit::Year, 1), at(2025, 2, 28, 12, 0, 0.0));
        assert_eq!(at(2025, 3, 31, 12, 0, 0.0).shifted(TimeUnit::Month, -1), at(2025, 2, 28, 12, 0, 0.0));
        assert_eq!(days_in_month(1900, 2), 28);
        assert_eq!(days_in_month(2000, 2), 29);
    }

    #[test]
    fn roundtrip() {
        let dt = DateTime { year: 1953, month: 5, day: 6, hour: 6, minute: 10, second: 0.0 };
        let jd = dt.to_jd_ut(1.0);
        assert_eq!(DateTime::from_jd_ut(jd, 1.0), dt);
        assert_eq!(dt.weekday(), 3); // Wednesday
        assert_eq!(dt.fmt_dmy_weekday(), "Wed 06-05-1953");
    }
}
