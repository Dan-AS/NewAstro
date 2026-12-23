//! Bhava bala, the strength of the twelve houses, in virupas. Fitted to
//! another program's tables (18 charts; see docs/VERIFICATION.md). The lord's
//! part is its Shadbala by the method chosen in the settings.

use crate::chart::Chart;
use crate::shadbala::Shadbala;
use crate::types::{Planet, Rasi};

/// Minutes after sunrise and after sunset that count as twilight (3 ghatikas).
/// The tables put the end between 60 and 85 minutes after sunrise, and between
/// 30 and 221 after sunset; the time before either is plain night or day.
const TWILIGHT_MINUTES: f64 = 72.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BhavaBala {
    /// The house's sign, and its cusp's degree in it (the lagna's, in every house).
    pub rasi: Rasi,
    pub degree: f64,
    /// Total Shadbala of the sign's lord.
    pub lord: f64,
    pub dig: f64,
    /// Aspects on the cusp.
    pub drishti: f64,
    /// +60 for Mercury and Jupiter in the house, −60 for the Sun, Mars and Saturn.
    pub planets: f64,
    /// 15 for the signs strong at the time of birth.
    pub day_night: f64,
}

impl BhavaBala {
    pub fn total(&self) -> f64 {
        self.lord + self.dig + self.drishti + self.planets + self.day_night
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Time {
    Day,
    Night,
    Twilight,
}

/// Bhava bala of the houses 1 … 12, given the planets' Shadbala.
pub fn bhava_bala(chart: &Chart, sb: &[Shadbala; 7]) -> [BhavaBala; 12] {
    let time = time_of_birth(chart);
    let degree = chart.lagna.rem_euclid(30.0);
    std::array::from_fn(|h| {
        let rasi = Rasi((chart.lagna_rasi().0 + h as u8) % 12);
        // Six houses at most from the one where the sign has no strength.
        let away = (h as i32 + 1 - strongest_house(rasi, degree)).rem_euclid(12);
        let planets = Planet::SEVEN
            .iter()
            .filter(|&&p| chart.rasi(p) == rasi)
            .map(|p| match p {
                Planet::Mercury | Planet::Jupiter => 60.0,
                Planet::Sun | Planet::Mars | Planet::Saturn => -60.0,
                _ => 0.0,
            })
            .sum();
        BhavaBala {
            rasi,
            degree,
            lord: sb[rasi.lord().idx()].total(),
            dig: 60.0 - 10.0 * away.min(12 - away) as f64,
            drishti: crate::shadbala2::aspects_on(chart, chart.lagna + 30.0 * h as f64, None),
            planets,
            day_night: if strong_time(rasi) == time { 15.0 } else { 0.0 },
        }
    })
}

/// The kendra where a sign is strongest: human signs in the 1st, watery in the
/// 4th, Cancer and Scorpio (insects) in the 7th, quadrupeds in the 10th.
/// Sagittarius and Capricorn change halfway.
fn strongest_house(rasi: Rasi, degree: f64) -> i32 {
    let first_half = degree < 15.0;
    match rasi.0 {
        2 | 5 | 6 | 10 => 1,
        8 if first_half => 1,
        0 | 1 | 4 | 8 => 10,
        9 if first_half => 10,
        3 | 7 => 7,
        _ => 4, // Pisces, second half of Capricorn
    }
}

/// Sirshodaya signs are strong by day, prishtodaya by night, and Pisces
/// (ubhayodaya) at twilight.
fn strong_time(rasi: Rasi) -> Time {
    match rasi.0 {
        2 | 4 | 5 | 6 | 7 | 10 => Time::Day,
        11 => Time::Twilight,
        _ => Time::Night,
    }
}

fn time_of_birth(chart: &Chart) -> Time {
    let just_after =
        |t: Option<f64>| t.is_some_and(|t| (0.0..=TWILIGHT_MINUTES).contains(&((chart.jd_ut - t) * 1440.0)));
    if just_after(chart.sunrise) || just_after(chart.sunset) {
        Time::Twilight
    } else if chart.is_day_birth() {
        Time::Day
    } else {
        Time::Night
    }
}
