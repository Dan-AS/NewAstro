//! Tithi Pravesha: the annual chart for the moment the birth tithi returns
//! (the Moon-Sun angle equals the natal one) while the Sun is in its natal
//! sign, cast for the birthplace. TP dasas are compressed into that year by
//! mapping dasa years onto Moon-Sun angle (tithis).

use crate::chart::Chart;
use crate::types::{Planet, Rasi};

/// Moon minus Sun, degrees in `[0, 360)`.
fn elongation_at(chart: &Chart, jd: f64) -> Result<(f64, f64), String> {
    let s = chart.settings;
    let sun = s.planet(jd, Planet::Sun)?.longitude;
    let moon = s.planet(jd, Planet::Moon)?.longitude;
    Ok((crate::norm360(moon - sun), sun))
}

/// The moment near `guess` when the Moon-Sun angle equals `target`.
fn solve_elongation(natal: &Chart, target: f64, guess: f64) -> Result<f64, String> {
    let mut t = guess;
    for _ in 0..40 {
        let (e, _) = elongation_at(natal, t)?;
        let off = crate::wrap180(e - target);
        if off.abs() < 1e-9 {
            break;
        }
        // The angle grows ~12.2°/day; Newton steps with that slope converge fast.
        t -= off / 12.19;
    }
    Ok(t)
}

/// Every return of the natal Moon-Sun angle between `from` and `to`.
fn returns_between(natal: &Chart, target: f64, from: f64, to: f64) -> Result<Vec<f64>, String> {
    let mut out = Vec::new();
    let (e0, _) = elongation_at(natal, from)?;
    // First guess: how far the angle still has to go, at the mean rate.
    let mut guess = from + crate::norm360(target - e0) / 12.19;
    while guess < to + 2.0 {
        let t = solve_elongation(natal, target, guess)?;
        if t >= from && t < to && out.last().is_none_or(|&p: &f64| (t - p).abs() > 1.0) {
            out.push(t);
        }
        guess = t + 29.53;
    }
    Ok(out)
}

/// The TP moment (UT Julian day) of `year`: the return of the natal tithi
/// while the Sun is in its natal sign, in the Sun's stay in that sign which
/// begins in `year`. When the angle returns twice in that stay the first one
/// is taken; when it does not return within it, the return nearest to it.
pub fn tp_moment(natal: &Chart, year: i32) -> Result<f64, String> {
    let natal_sun = natal.pos(Planet::Sun).lon;
    let sign = Rasi::of(natal_sun);
    let target = crate::norm360(natal.pos(Planet::Moon).lon - natal_sun);
    // The Sun's entry into the natal sign in `year` (it moves ~0.9856°/day).
    let jan1 = crate::time::julday(year, 1, 1, 0.0);
    let (_, sun_jan1) = elongation_at(natal, jan1)?;
    let mut entry = jan1 + crate::norm360(sign.0 as f64 * 30.0 - sun_jan1) / 0.9856;
    for _ in 0..30 {
        let (_, sun) = elongation_at(natal, entry)?;
        let off = crate::wrap180(sun - sign.0 as f64 * 30.0);
        if off.abs() < 1e-9 {
            break;
        }
        entry -= off / 0.9856;
    }
    let mut exit = entry + 30.0 / 0.9856;
    for _ in 0..30 {
        let (_, sun) = elongation_at(natal, exit)?;
        let off = crate::wrap180(sun - (sign.0 as f64 + 1.0) * 30.0);
        if off.abs() < 1e-9 {
            break;
        }
        exit -= off / 0.9856;
    }
    let inside = returns_between(natal, target, entry, exit)?;
    if let Some(t) = inside.first() {
        return Ok(*t);
    }
    // No return while the Sun is in the sign: the one closest to the stay.
    let near = returns_between(natal, target, entry - 31.0, exit + 31.0)?;
    let mid = 0.5 * (entry + exit);
    near.into_iter()
        .min_by(|a, b| (a - mid).abs().total_cmp(&(b - mid).abs()))
        .ok_or_else(|| "no tithi return found".into())
}

/// TP year running at `jd`: the latest year whose TP is at or before it.
pub fn tp_year_at(natal: &Chart, jd: f64) -> Result<i32, String> {
    let (y, _, _, _) = crate::time::revjul(jd);
    for year in [y, y - 1] {
        if tp_moment(natal, year)? <= jd {
            return Ok(year);
        }
    }
    Ok(y - 1)
}

/// The TP chart of `year`: the natal chart recomputed for the TP moment at
/// the birthplace, in the birth time zone.
pub fn tp_chart(natal: &Chart, year: i32) -> Result<(Chart, f64), String> {
    let jd = tp_moment(natal, year)?;
    Ok((natal.at_jd_exact(jd)?, jd))
}

/// Maps dasa time onto a TP year: dasa years become Moon-Sun angle after the
/// TP moment, so that a dasa's full cycle of `cycle_years` spans the lunar
/// months from this TP to the next (12, or 13 in a year with an extra month).
/// Jagannatha Hora: Vimshottari and Narayana 120 years, Tithi Ashtottari 108,
/// Yogini 36 (`BlairTP2026.txt`, `BlairTP2001.txt`).
pub struct Compression {
    pub tp_jd: f64,
    pub deg_per_year: f64,
    /// Lunar months from this TP to the next.
    pub months: u32,
    /// The TP year's Moon-Sun angles, shared by its dasas of every cycle length.
    year: std::sync::Arc<YearAngles>,
}

/// The Moon-Sun angle around a TP moment, to invert angle ↔ time. Sampling it
/// is what makes a compression costly (some ten thousand ephemeris calls), and
/// it does not depend on the dasa being compressed.
struct YearAngles {
    /// Unwrapped Moon-Sun angle every `SAMPLE_STEP` days from `first_jd`.
    samples: Vec<f64>,
    first_jd: f64,
    /// Unwrapped angle at the TP moment (pinned to the ephemeris).
    start: f64,
    /// Lunar months from this TP to the next.
    months: u32,
}

const SAMPLE_STEP: f64 = 0.25;
const BEFORE_DAYS: f64 = 120.0;
const AFTER_DAYS: f64 = 1100.0;

impl YearAngles {
    fn new(tp_chart: &Chart) -> Result<YearAngles, String> {
        let tp_jd = tp_chart.jd_ut;
        let first_jd = tp_jd - BEFORE_DAYS;
        let n = ((BEFORE_DAYS + AFTER_DAYS) / SAMPLE_STEP) as usize;
        let mut samples = Vec::with_capacity(n);
        let mut prev: f64 = 0.0;
        for i in 0..n {
            let (e, _) = elongation_at(tp_chart, first_jd + i as f64 * SAMPLE_STEP)?;
            let v = if i == 0 { e } else { prev + crate::norm360(e - prev.rem_euclid(360.0)) };
            samples.push(v);
            prev = v;
        }
        // Whole lunar months to the next TP (the angle returns to the same value).
        let (year, _, _, _) = crate::time::revjul(tp_jd);
        let next = tp_moment(tp_chart, year + 1)?;
        let months = ((next - tp_jd) / 29.530589).round().max(1.0) as u32;
        let mut y = YearAngles { samples, first_jd, start: 0.0, months };
        y.start = y.angle_at(tp_jd);
        // Pin the interpolation to the exact angle at the TP moment.
        if let Ok((e, _)) = elongation_at(tp_chart, tp_jd) {
            y.start += crate::wrap180(e - y.start.rem_euclid(360.0));
        }
        Ok(y)
    }

    /// The angles of `tp_chart`'s year; the last few years are kept.
    fn of(tp_chart: &Chart) -> Result<std::sync::Arc<YearAngles>, String> {
        use std::sync::{Arc, Mutex};
        type Key = (u64, crate::Settings);
        static CACHE: Mutex<Vec<(Key, Arc<YearAngles>)>> = Mutex::new(Vec::new());
        let key = (tp_chart.jd_ut.to_bits(), tp_chart.settings);
        let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, y)) = cache.iter().find(|(k, _)| *k == key) {
            return Ok(y.clone());
        }
        let y = Arc::new(YearAngles::new(tp_chart)?);
        cache.push((key, y.clone()));
        if cache.len() > 8 {
            cache.remove(0);
        }
        Ok(y)
    }

    /// Unwrapped Moon-Sun angle at `jd`, by 4-point (cubic) interpolation of
    /// the 6-hourly samples: well under 0.001" from the ephemeris, and fast
    /// (the dasa panel converts many period boundaries every frame).
    fn angle_at(&self, jd: f64) -> f64 {
        let n = self.samples.len();
        let x = ((jd - self.first_jd) / SAMPLE_STEP).clamp(1.0, (n - 3) as f64);
        let i = (x.floor() as usize).clamp(1, n - 3);
        let u = x - i as f64;
        let (p0, p1, p2, p3) = (self.samples[i - 1], self.samples[i], self.samples[i + 1], self.samples[i + 2]);
        // Lagrange cubic through samples i-1 .. i+2 (at -1, 0, 1, 2).
        -p0 * u * (u - 1.0) * (u - 2.0) / 6.0 + p1 * (u + 1.0) * (u - 1.0) * (u - 2.0) / 2.0
            - p2 * (u + 1.0) * u * (u - 2.0) / 2.0
            + p3 * (u + 1.0) * u * (u - 1.0) / 6.0
    }
}

impl Compression {
    pub fn new(tp_chart: &Chart, cycle_years: f64) -> Result<Compression, String> {
        let year = YearAngles::of(tp_chart)?;
        Ok(Compression {
            tp_jd: tp_chart.jd_ut,
            deg_per_year: 360.0 * year.months as f64 / cycle_years,
            months: year.months,
            year,
        })
    }

    /// Calendar moment `years` of dasa time after the TP moment (negative before).
    pub fn at_years(&self, years: f64) -> f64 {
        let y = &*self.year;
        let target = y.start + years * self.deg_per_year;
        let i = y.samples.partition_point(|&v| v < target).clamp(1, y.samples.len() - 1);
        let (a, b) = (y.samples[i - 1], y.samples[i]);
        let rate = (b - a) / SAMPLE_STEP; // local Moon-Sun speed, °/day
        let mut t = y.first_jd + (i - 1) as f64 * SAMPLE_STEP + (target - a) / rate;
        for _ in 0..8 {
            let off = y.angle_at(t) - target;
            t -= off / rate;
            if off.abs() < 1e-10 {
                break;
            }
        }
        t
    }

    /// Dasa years after the TP moment at calendar moment `jd`.
    pub fn years_at(&self, jd: f64) -> f64 {
        (self.year.angle_at(jd) - self.year.start) / self.deg_per_year
    }
}

/// Maps dasa years after an annual chart's moment onto calendar time: by
/// Moon-Sun angle for Tithi Pravesha, by the Sun's motion for Tajaka.
pub trait YearMap: Send + Sync {
    /// The annual chart's moment (dasa year 0).
    fn origin(&self) -> f64;
    /// Calendar moment `years` of dasa time after the origin.
    fn at_years(&self, years: f64) -> f64;
    /// Dasa years after the origin at calendar moment `jd`.
    fn years_at(&self, jd: f64) -> f64;
}

impl YearMap for Compression {
    fn origin(&self) -> f64 {
        self.tp_jd
    }
    fn at_years(&self, years: f64) -> f64 {
        Compression::at_years(self, years)
    }
    fn years_at(&self, jd: f64) -> f64 {
        Compression::years_at(self, jd)
    }
}

/// Days in a tropical year: Jagannatha Hora's unit for a compressed dasa's
/// years (Time ▸ Dasha Compression).
pub const TROPICAL_YEAR: f64 = 365.24219;

/// A straight scaling of dasa time about a moment: `k` calendar days per day
/// of dasa (Time ▸ Dasha Compression: a full cycle in a chosen number of
/// years, as Jagannatha Hora compresses dasas for mundane charts).
pub struct Linear {
    pub origin: f64,
    /// Calendar days per dasa year.
    pub days_per_year: f64,
}

impl YearMap for Linear {
    fn origin(&self) -> f64 {
        self.origin
    }
    fn at_years(&self, years: f64) -> f64 {
        self.origin + years * self.days_per_year
    }
    fn years_at(&self, jd: f64) -> f64 {
        (jd - self.origin) / self.days_per_year
    }
}

/// A dasa computed on an annual chart and compressed into its year.
pub struct Compressed {
    inner: Box<dyn crate::dasa::DasaSystem>,
    comp: std::sync::Arc<dyn YearMap>,
    year_days: f64,
    /// Shown after the dasa's name ("TP", "Varsha").
    tag: &'static str,
}

impl Compressed {
    /// `inner` must have been computed on `tp_chart` (its year length is the
    /// chart's dasa year).
    pub fn new(
        inner: Box<dyn crate::dasa::DasaSystem>,
        tp_chart: &Chart,
        cycle_years: f64,
        year_days: f64,
    ) -> Result<Compressed, String> {
        let comp = std::sync::Arc::new(Compression::new(tp_chart, cycle_years)?);
        Ok(Compressed { inner, comp, year_days, tag: "TP" })
    }

    /// `inner` compressed by `map`; `year_days` is the length of its dasa year.
    pub fn with_map(
        inner: Box<dyn crate::dasa::DasaSystem>,
        map: std::sync::Arc<dyn YearMap>,
        year_days: f64,
        tag: &'static str,
    ) -> Compressed {
        Compressed { inner, comp: map, year_days, tag }
    }

    fn to_calendar(&self, p: &crate::dasa::Period) -> crate::dasa::Period {
        let tp = self.comp.origin();
        crate::dasa::Period {
            path: p.path.clone(),
            start: self.comp.at_years((p.start - tp) / self.year_days),
            end: self.comp.at_years((p.end - tp) / self.year_days),
        }
    }

    /// A compressed period back in dasa time.
    fn to_dasa(&self, p: &crate::dasa::Period) -> crate::dasa::Period {
        let tp = self.comp.origin();
        crate::dasa::Period {
            path: p.path.clone(),
            start: tp + self.comp.years_at(p.start) * self.year_days,
            end: tp + self.comp.years_at(p.end) * self.year_days,
        }
    }
}

impl crate::dasa::DasaSystem for Compressed {
    fn name(&self) -> String {
        if self.tag.is_empty() {
            self.inner.name()
        } else {
            format!("{} ({})", self.inner.name(), self.tag)
        }
    }

    fn mahadasas(&self) -> Vec<crate::dasa::Period> {
        self.inner.mahadasas().iter().map(|p| self.to_calendar(p)).collect()
    }

    fn subdivide(&self, parent: &crate::dasa::Period) -> Vec<crate::dasa::Period> {
        // Back to dasa time, subdivide there, and compress the parts.
        let inner_parent = self.to_dasa(parent);
        let mut parts: Vec<_> = self.inner.subdivide(&inner_parent).iter().map(|p| self.to_calendar(p)).collect();
        // The round trip through dasa time is not exact to the millisecond:
        // make the parts tile the parent exactly, so that no instant of it
        // falls between two of them.
        if let Some(first) = parts.first_mut() {
            first.start = parent.start;
        }
        if let Some(last) = parts.last_mut() {
            last.end = parent.end;
        }
        for i in 1..parts.len() {
            parts[i].start = parts[i - 1].end;
        }
        parts
    }

    fn annotation(&self, period: &crate::dasa::Period) -> Option<String> {
        self.inner.annotation(&self.to_dasa(period))
    }
}

/// The birth moment (UT JD, to the second) that moves an annual chart's D-`n`
/// lagna to the first second of its next sign (`forward`) or of the previous
/// one: Next / Previous Ascendant on a Tithi Pravesha or Varshaphala chart.
/// `annual` makes the annual chart of a natal chart (TP or solar return of
/// the year shown); its moment moves almost one for one with the birth time,
/// so a few secant steps find it.
pub fn annual_lagna_step(
    natal: &Chart,
    n: u32,
    forward: bool,
    annual: &dyn Fn(&Chart) -> Result<Chart, String>,
) -> Result<f64, String> {
    use crate::chart::Body;
    let second = 1.0 / 86400.0;
    let a0 = annual(natal)?;
    let here = a0.varga_rasi(Body::Lagna, n);
    let want = if forward { here.nth(2) } else { here.nth(0) };
    // Half a second into the wanted sign, in annual-chart time.
    let target = a0.varga_lagna_step(n, forward)? + 0.5 * second;
    let (mut t0, mut g0, mut slope) = (natal.jd_ut, a0.jd_ut, 1.0);
    let mut t = t0;
    for _ in 0..20 {
        t = t0 + (target - g0) / slope;
        let g = annual(&natal.at_jd_exact(t)?)?.jd_ut;
        if (g - target).abs() < 0.2 * second {
            break;
        }
        if (t - t0).abs() > 1e-12 {
            slope = (g - g0) / (t - t0);
        }
        (t0, g0) = (t, g);
    }
    // Birth times are whole seconds: round, then step on until the sign is right.
    let mut birth = (t * 86400.0).round() / 86400.0;
    for _ in 0..10 {
        if annual(&natal.at_jd_exact(birth)?)?.varga_rasi(Body::Lagna, n) == want {
            return Ok(birth);
        }
        birth += second;
    }
    Err("Could not find a birth time for that ascendant".into())
}
