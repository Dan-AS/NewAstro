//! Tajaka (Varshaphala) annual charts, chapters 27-30: the solar return
//! chart, muntha, sahams, and compressing dasas into the year by the Sun's
//! motion. Checked against Jagannatha Hora (`Varshaphala_Blair2026.txt`).

use std::sync::{Arc, Mutex};

use crate::chart::Chart;
use crate::nakshatra::NakshatraInfo;
use crate::norm360;
use crate::tp::YearMap;
use crate::types::{Planet, Rasi};

fn sun_at(chart: &Chart, jd: f64) -> Result<f64, String> {
    let s = chart.settings;
    Ok(s.planet(jd, Planet::Sun)?.longitude)
}

/// Completed years at the annual chart of `year` (the year it begins in).
pub fn completed_years(natal: &Chart, year: i32) -> i32 {
    year - natal.birth.datetime.year
}

/// The moment (UT Julian day) the Sun returns to its natal longitude in `year`.
pub fn annual_moment(natal: &Chart, year: i32) -> Result<f64, String> {
    let target = natal.pos(Planet::Sun).lon;
    let mut t = natal.jd_ut + completed_years(natal, year) as f64 * 365.256363;
    for _ in 0..30 {
        let off = crate::wrap180(sun_at(natal, t)? - target);
        if off.abs() < 1e-10 {
            break;
        }
        t -= off / 0.9856;
    }
    Ok(t)
}

/// Year whose annual chart is running at `jd`.
pub fn year_at(natal: &Chart, jd: f64) -> Result<i32, String> {
    let (y, _, _, _) = crate::time::revjul(jd);
    for year in [y, y - 1] {
        if annual_moment(natal, year)? <= jd {
            return Ok(year);
        }
    }
    Ok(y - 1)
}

/// The annual chart of `year`, cast for the birthplace in the birth time zone.
pub fn annual_chart(natal: &Chart, year: i32) -> Result<(Chart, f64), String> {
    let jd = annual_moment(natal, year)?;
    Ok((natal.at_jd_exact(jd)?, jd))
}

/// Muntha (28.1): the natal lagna moved on one sign per completed year.
pub fn muntha(natal: &Chart, year: i32) -> f64 {
    norm360(natal.lagna + 30.0 * completed_years(natal, year) as f64)
}

/// A point in a saham formula.
#[derive(Clone, Copy)]
enum T {
    P(Planet),
    Lagna,
    /// The n-th house: the lagna's degree n-1 signs on.
    House(i32),
    /// Lord of the n-th house.
    Lord(i32),
    /// An earlier saham (by index).
    Saham(usize),
    /// 15° Cancer.
    Cancer15,
}

/// `A - B + C`, reversed to `B - A + C` at night unless `same` (Table 74).
struct Formula {
    name: &'static str,
    meaning: &'static str,
    abc: [T; 3],
    same: bool,
}

const fn f(name: &'static str, meaning: &'static str, a: T, b: T, c: T, same: bool) -> Formula {
    Formula { name, meaning, abc: [a, b, c], same }
}

use Planet::*;
const PUNYA: usize = 0;
const SASTRA: usize = 17;

// i18n: the second text of each row, translated where shown.
/// The 36 sahams of Table 74 (Samartha and Karyasiddhi have special rules).
const FORMULAS: [Formula; 36] = [
    f("Punya", "Fortune, good deeds", T::P(Moon), T::P(Sun), T::Lagna, false),
    f("Vidya", "Learning", T::P(Sun), T::P(Moon), T::Lagna, false),
    f("Yasas", "Fame", T::P(Jupiter), T::Saham(PUNYA), T::Lagna, false),
    f("Mitra", "Friend", T::P(Jupiter), T::Saham(PUNYA), T::P(Venus), false),
    f("Mahatmya", "Greatness", T::Saham(PUNYA), T::P(Mars), T::Lagna, false),
    f("Asha", "Hopes, desires", T::P(Saturn), T::P(Mars), T::Lagna, false),
    f("Samartha", "Enterprise", T::P(Mars), T::Lord(1), T::Lagna, false),
    f("Bhratru", "Brother", T::P(Jupiter), T::P(Saturn), T::Lagna, true),
    f("Gaurava", "Respect", T::P(Jupiter), T::P(Moon), T::P(Sun), false),
    f("Pitru", "Father", T::P(Saturn), T::P(Sun), T::Lagna, false),
    f("Rajya", "Kingdom", T::P(Saturn), T::P(Sun), T::Lagna, false),
    f("Matru", "Mother", T::P(Moon), T::P(Venus), T::Lagna, false),
    f("Putra", "Children", T::P(Jupiter), T::P(Moon), T::Lagna, false),
    f("Jeeva", "Life", T::P(Saturn), T::P(Jupiter), T::Lagna, false),
    f("Karma", "Activities (profession)", T::P(Mars), T::P(Mercury), T::Lagna, false),
    // Not reversed at night (Jagannatha Hora).
    f("Roga", "Diseases", T::Lagna, T::P(Moon), T::Lagna, true),
    f("Kali", "Misfortune", T::P(Jupiter), T::P(Mars), T::Lagna, false),
    f("Sastra", "Sciences", T::P(Jupiter), T::P(Saturn), T::P(Mercury), false),
    f("Bandhu", "Relatives", T::P(Mercury), T::P(Moon), T::Lagna, false),
    f("Mrityu", "Death", T::House(8), T::P(Moon), T::Lagna, true),
    f("Paradesa", "Foreign countries", T::House(9), T::Lord(9), T::Lagna, true),
    f("Artha", "Wealth", T::House(2), T::Lord(2), T::Lagna, true),
    f("Paradara", "Adultery", T::P(Venus), T::P(Sun), T::Lagna, false),
    f("Vanik", "Trade", T::P(Moon), T::P(Mercury), T::Lagna, false),
    f("Karyasiddhi", "Fructification of projects", T::P(Saturn), T::P(Sun), T::Lagna, false),
    f("Vivaha", "Marriage", T::P(Venus), T::P(Saturn), T::Lagna, false),
    f("Santapa", "Sadness", T::P(Saturn), T::P(Moon), T::House(6), false),
    f("Sraddha", "Dedication", T::P(Venus), T::P(Mars), T::Lagna, false),
    f("Preeti", "Love, affection", T::Saham(SASTRA), T::Saham(PUNYA), T::Lagna, false),
    f("Jadya", "Sluggishness", T::P(Mars), T::P(Saturn), T::P(Mercury), false),
    f("Vyapara", "Business", T::P(Mars), T::P(Saturn), T::Lagna, true),
    f("Satru", "Enemies", T::P(Mars), T::P(Saturn), T::Lagna, false),
    f("Jalapatana", "Crossing ocean", T::Cancer15, T::P(Saturn), T::Lagna, false),
    f("Bandhana", "Imprisonment", T::Saham(PUNYA), T::P(Saturn), T::Lagna, false),
    f("Apamrityu", "Untimely death (bad death)", T::House(8), T::P(Mars), T::Lagna, false),
    f("Labha", "Gains", T::House(11), T::Lord(11), T::Lagna, true),
];

#[derive(Clone, Debug)]
pub struct Saham {
    pub name: &'static str,
    pub meaning: &'static str,
    pub longitude: f64,
}

/// `a - b + c`, plus 30° when `lagna` is not met going zodiacally from `b`
/// to `a`. The book tests `c`; Jagannatha Hora tests the lagna, which is
/// `c` in most formulas but not in Mitra, Gaurava, Sastra and Jadya.
fn saham_value(a: f64, b: f64, c: f64, lagna: f64) -> f64 {
    let v = norm360(a - b + c);
    if norm360(lagna - b) <= norm360(a - b) {
        v
    } else {
        norm360(v + 30.0)
    }
}

/// The 36 sahams of a chart (28.8; day or night by the chart's moment).
pub fn sahams(chart: &Chart) -> Vec<Saham> {
    let day = chart.is_day_birth();
    let lagna = chart.lagna;
    let lagna_rasi = Rasi::of(lagna);
    let mut out: Vec<Saham> = Vec::with_capacity(FORMULAS.len());
    for (i, fm) in FORMULAS.iter().enumerate() {
        let mut abc = fm.abc;
        let mut same = fm.same;
        // Samartha: Jupiter - Mars + Lagna when Mars owns the lagna.
        if fm.name == "Samartha" && lagna_rasi.lord() == Mars {
            abc = [T::P(Jupiter), T::P(Mars), T::Lagna];
        }
        // Karyasiddhi: Saturn - Sun + lord of the Sun's sign by day,
        // Saturn - Moon + lord of the Moon's sign by night.
        if i == 24 {
            let luminary = if day { Sun } else { Moon };
            abc = [T::P(Saturn), T::P(luminary), T::P(chart.rasi(luminary).lord())];
            same = true;
        }
        let value = |t: T| match t {
            T::P(p) => chart.pos(p).lon,
            T::Lagna => lagna,
            T::House(n) => norm360(lagna + 30.0 * (n - 1) as f64),
            T::Lord(n) => chart.pos(lagna_rasi.nth(n).lord()).lon,
            T::Saham(k) => out[k].longitude,
            T::Cancer15 => 105.0,
        };
        let (mut a, mut b) = (value(abc[0]), value(abc[1]));
        if !day && !same {
            std::mem::swap(&mut a, &mut b);
        }
        let longitude = saham_value(a, b, value(abc[2]), lagna);
        out.push(Saham { name: fm.name, meaning: fm.meaning, longitude });
    }
    out
}

/// Maps dasa years onto the Sun's motion after an annual chart (30.4-30.5):
/// a cycle of `cycle_years` takes the Sun once round the zodiac.
pub struct SunCompression {
    origin: f64,
    deg_per_year: f64,
    /// Unwrapped Sun longitude every `STEP` days from `first_jd`.
    samples: Vec<f64>,
    first_jd: f64,
}

const STEP: f64 = 0.5;
const BEFORE: f64 = 400.0;
const AFTER: f64 = 900.0;

impl SunCompression {
    fn new(chart: &Chart, cycle_years: f64) -> Result<SunCompression, String> {
        let first_jd = chart.jd_ut - BEFORE;
        let n = ((BEFORE + AFTER) / STEP) as usize;
        let mut samples = Vec::with_capacity(n);
        let mut prev: f64 = 0.0;
        for i in 0..n {
            let s = sun_at(chart, first_jd + i as f64 * STEP)?;
            let v = if i == 0 { s } else { prev + norm360(s - prev.rem_euclid(360.0)) };
            samples.push(v);
            prev = v;
        }
        let mut c = SunCompression { origin: chart.jd_ut, deg_per_year: 360.0 / cycle_years, samples, first_jd };
        // Make the samples continue the exact longitude at the origin.
        let at = c.sun_unwrapped(chart.jd_ut);
        let exact = sun_at(chart, chart.jd_ut)?;
        let shift = crate::wrap180(exact - at.rem_euclid(360.0));
        c.samples.iter_mut().for_each(|v| *v += shift);
        Ok(c)
    }

    /// Cubic interpolation of the samples.
    fn sun_unwrapped(&self, jd: f64) -> f64 {
        let n = self.samples.len();
        let x = (jd - self.first_jd) / STEP;
        let i = (x.floor() as isize).clamp(1, n as isize - 3) as usize;
        let u = x - i as f64;
        let (p0, p1, p2, p3) = (self.samples[i - 1], self.samples[i], self.samples[i + 1], self.samples[i + 2]);
        -p0 * u * (u - 1.0) * (u - 2.0) / 6.0 + p1 * (u + 1.0) * (u - 1.0) * (u - 2.0) / 2.0
            - p2 * (u + 1.0) * u * (u - 2.0) / 2.0
            + p3 * (u + 1.0) * u * (u - 1.0) / 6.0
    }
}

impl YearMap for SunCompression {
    fn origin(&self) -> f64 {
        self.origin
    }

    fn at_years(&self, years: f64) -> f64 {
        let target = self.sun_unwrapped(self.origin) + years * self.deg_per_year;
        let i = self.samples.partition_point(|&v| v < target).clamp(1, self.samples.len() - 1);
        let (a, b) = (self.samples[i - 1], self.samples[i]);
        let rate = (b - a) / STEP;
        let mut t = self.first_jd + (i - 1) as f64 * STEP + (target - a) / rate;
        for _ in 0..8 {
            let off = self.sun_unwrapped(t) - target;
            t -= off / rate;
            if off.abs() < 1e-11 {
                break;
            }
        }
        t
    }

    fn years_at(&self, jd: f64) -> f64 {
        (self.sun_unwrapped(jd) - self.sun_unwrapped(self.origin)) / self.deg_per_year
    }
}

/// The Sun compression of an annual chart (cached: sampling takes a while).
pub fn sun_compression(chart: &Chart, cycle_years: f64) -> Result<Arc<SunCompression>, String> {
    type Key = (u64, u64, crate::Settings);
    static CACHE: Mutex<Vec<(Key, Arc<SunCompression>)>> = Mutex::new(Vec::new());
    let key = (chart.jd_ut.to_bits(), cycle_years.to_bits(), chart.settings);
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, c)) = cache.iter().find(|(k, _)| *k == key) {
        return Ok(c.clone());
    }
    let c = Arc::new(SunCompression::new(chart, cycle_years)?);
    cache.push((key, c.clone()));
    if cache.len() > 8 {
        cache.remove(0);
    }
    Ok(c)
}

/// Mudda dasa (30.4): Vimshottari from the natal Moon's star moved on one
/// star per completed year, with the natal balance, starting at the annual
/// chart (to be compressed by the Sun: 120 years a year).
pub fn mudda(natal: &Chart, annual: &Chart, year: i32) -> crate::dasa::vimshottari::Vimshottari {
    let years = completed_years(natal, year).rem_euclid(9) as usize;
    crate::dasa::vimshottari::Vimshottari::from_longitude(
        natal.nak_lon(crate::chart::Body::Planet(Planet::Moon)),
        annual.jd_ut,
        annual.settings.dasa_year_days,
        years,
    )
}

/// Nakshatra of a longitude, for the sahams table.
pub fn nakshatra_name(lon: f64) -> &'static str {
    NakshatraInfo::of(lon).name()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Example 121's three sahams (night chart): the +30° rule.
    #[test]
    fn example_121() {
        let lagna = 280.0 + 50.0 / 60.0;
        let artha = saham_value(310.0 + 50.0 / 60.0, 19.0 + 10.0 / 60.0, lagna, lagna);
        assert!((artha - (212.0 + 30.0 / 60.0)).abs() < 1e-9);
        // Night: Lagna Lord - Mars + Lagna.
        let samartha = saham_value(19.0 + 10.0 / 60.0, 354.0 + 58.0 / 60.0, lagna, lagna);
        assert!((samartha - (335.0 + 2.0 / 60.0)).abs() < 1e-9);
        let vanik = saham_value(311.0 + 28.0 / 60.0, 345.0 + 14.0 / 60.0, lagna, lagna);
        assert!((vanik - (247.0 + 4.0 / 60.0)).abs() < 1e-9);
    }
}
