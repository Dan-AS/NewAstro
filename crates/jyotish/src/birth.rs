//! Birth (or event) data: when and where.

use crate::time::DateTime;

#[derive(Clone, Debug, PartialEq)]
pub struct BirthData {
    pub name: String,
    /// Local civil date and time of birth.
    pub datetime: DateTime,
    /// Standard time zone, hours east of UT (e.g. India = 5.5, New York = -5).
    pub tz_hours: f64,
    /// Daylight saving correction in hours (usually 0 or 1).
    pub dst_hours: f64,
    /// Geographic latitude, degrees, north positive.
    pub latitude: f64,
    /// Geographic longitude, degrees, east positive.
    pub longitude: f64,
    /// Altitude in metres.
    pub altitude: f64,
    pub city: String,
    pub country: String,
    /// Atmospheric pressure (hPa) and temperature (°C) for sunrise refraction.
    pub pressure: f64,
    pub temperature: f64,
    /// Rodden rating of the birth time's source, an index into
    /// [`RODDEN_RATINGS`] (0 = none). Kept in `.xml` files, not `.jhd`.
    pub rodden: u8,
    /// None when not given.
    pub gender: Option<Gender>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gender {
    Male,
    Female,
}

impl Gender {
    pub const ALL: [Gender; 2] = [Gender::Male, Gender::Female];

    // i18n: translated where shown.
    pub fn label(self) -> &'static str {
        match self {
            Gender::Male => "Male",
            Gender::Female => "Female",
        }
    }
}

/// Rodden ratings in the order `.xml` files number them (`<RoddenRating>`).
pub const RODDEN_RATINGS: [&str; 8] = ["None", "AA", "A", "B", "C", "DD", "X", "XX"];

// i18n: translated where shown.
/// What each Rodden rating means, in the same order.
pub const RODDEN_MEANINGS: [&str; 8] = [
    "No rating",
    "From a birth certificate or birth record",
    "From memory: the person, family or friends",
    "From a biography or autobiography",
    "Caution: no source, or one of uncertain origin",
    "Dirty data: conflicting sources",
    "Date known, with no time",
    "The date is questionable",
];

/// The rating code for "AA", "dd" etc.
pub fn rodden_code(text: &str) -> Option<u8> {
    let t = text.trim();
    RODDEN_RATINGS.iter().skip(1).position(|r| r.eq_ignore_ascii_case(t)).map(|i| i as u8 + 1)
}

impl Default for BirthData {
    fn default() -> Self {
        BirthData {
            name: String::new(),
            datetime: DateTime { year: 2000, month: 1, day: 1, hour: 12, minute: 0, second: 0.0 },
            tz_hours: 0.0,
            dst_hours: 0.0,
            latitude: 0.0,
            longitude: 0.0,
            altitude: 0.0,
            city: String::new(),
            country: String::new(),
            pressure: 1013.25,
            temperature: 20.0,
            rodden: 0,
            gender: None,
        }
    }
}

impl BirthData {
    /// Total offset of local civil time from UT, hours east.
    pub fn utc_offset(&self) -> f64 {
        self.tz_hours + self.dst_hours
    }

    pub fn jd_ut(&self) -> f64 {
        self.datetime.to_jd_ut(self.utc_offset())
    }

    pub fn place(&self) -> String {
        match (self.city.is_empty(), self.country.is_empty()) {
            (false, false) => format!("{},{}", self.city, self.country),
            (false, true) => self.city.clone(),
            (true, false) => self.country.clone(),
            _ => String::new(),
        }
    }

    /// `55N57'00`
    pub fn fmt_latitude(&self) -> String {
        fmt_geo(self.latitude, 'N', 'S', 2)
    }

    /// `03W12'00`
    pub fn fmt_longitude(&self) -> String {
        fmt_geo(self.longitude, 'E', 'W', 2)
    }
}

fn fmt_geo(v: f64, pos: char, neg: char, width: usize) -> String {
    let (d, m, s) = crate::split_dms(v.abs() + 1e-9);
    let c = if v < 0.0 { neg } else { pos };
    format!("{d:0width$}{c}{m:02}'{s:02}")
}
