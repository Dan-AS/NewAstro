//! Secondary progressions, "a day for a year" (Bernadette Brady, *Predictive
//! Astrology*, ch. 3 and appendix 1): the sky N days after birth, at the
//! birth time, is the progressed chart for the native's N-th birthday, and
//! in between the days stretch evenly over the years.
//!
//! The planets are those of the progressed moment. The angles are directed
//! by solar arc in longitude: the progressed MC is the natal MC plus the
//! progressed Sun's distance from the natal Sun, and the ascendant and the
//! house cusps are those of that MC at the birth latitude (as Solar Fire and
//! most programs do by default).

use crate::chart::Body;
use crate::{ephemeris, norm360, wrap180, Chart, Planet};

/// Days in a (tropical) year: one day after birth per year of life.
pub const YEAR_DAYS: f64 = 365.24219;

/// The progressed moment (UT Julian day) for the date `target_jd`.
pub fn progressed_jd(natal_jd: f64, target_jd: f64) -> f64 {
    natal_jd + (target_jd - natal_jd) / YEAR_DAYS
}

/// The date a progressed moment stands for: the inverse of [`progressed_jd`].
pub fn target_jd(natal_jd: f64, progressed_jd: f64) -> f64 {
    natal_jd + (progressed_jd - natal_jd) * YEAR_DAYS
}

/// The secondary progressed chart of `natal` for the date `target_jd` (UT
/// Julian day): its planets at the progressed moment, its angles (and house
/// cusps, by [`Chart::armc`]) by solar arc. Its `birth` holds the progressed
/// moment, at the birth place.
pub fn secondary(natal: &Chart, target_jd: f64) -> Result<Chart, String> {
    let jd = progressed_jd(natal.jd_ut, target_jd);
    let mut p = natal.at_jd_exact(jd)?;
    let sun = |c: &Chart| c.lon(Body::Planet(Planet::Sun));
    let arc = norm360(sun(&p) - sun(natal));
    let b = &natal.birth;
    // The chart's zodiac is the tropical one shifted by the lagna's ayanamsa
    // (none in a tropical chart).
    let (_, asc_now, _, _) = ephemeris::houses_tropical(jd, b.latitude, b.longitude, b'P');
    let shift = wrap180(asc_now - p.lagna);
    let eps = ephemeris::obliquity(jd);
    let mc = norm360(natal.mc + arc + shift);
    let armc = ephemeris::ecliptic_to_ra(mc, 0.0, eps);
    let (_, asc, mc, _) = ephemeris::houses_armc(armc, b.latitude, eps, b'P');
    p.lagna = norm360(asc - shift);
    p.mc = norm360(mc - shift);
    p.armc = Some(armc);
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::western::{houses, HouseSystem};
    use crate::Settings;

    fn blair(settings: Settings) -> Chart {
        let b = crate::fileio::parse_jhd(include_str!("../../../samples/TonyBlair.jhd"), "Tony Blair").unwrap();
        Chart::compute(&b, settings).unwrap()
    }

    /// Tony Blair progressed to 5 December 2026, 11:42:02 UT, as another
    /// program shows it (Lahiri, Placidus)
    #[test]
    fn blair_2026_matches_the_reference() {
        let natal = blair(Settings::default());
        let target = crate::time::julday(2026, 12, 5, 11.0 + 42.0 / 60.0 + 2.0 / 3600.0);
        let p = secondary(&natal, target).unwrap();
        let at = |sign: u32, d: u32, m: u32| sign as f64 * 30.0 + d as f64 + m as f64 / 60.0;
        use Planet::*;
        let want = [
            (Body::Planet(Sun), at(3, 2, 37)),
            (Body::Planet(Moon), at(5, 28, 11)),
            (Body::Planet(Mercury), at(3, 13, 13)),
            (Body::Planet(Venus), at(1, 18, 50)),
            (Body::Planet(Mars), at(2, 29, 38)),
            (Body::Planet(Jupiter), at(1, 22, 41)),
            (Body::Planet(Saturn), at(5, 27, 51)),
            (Body::Planet(Uranus), at(2, 26, 0)),
            (Body::Planet(Neptune), at(5, 27, 57)),
            (Body::Planet(Pluto), at(3, 28, 50)),
            (Body::Planet(Rahu), at(9, 10, 20)),
            (Body::Lagna, at(3, 11, 19)),
        ];
        // Whole minutes there; the angles a little more (JH parity takes
        // the lagna's ayanamsa without nutation, 0.2' here).
        for (b, v) in want {
            let tol = if b == Body::Lagna { 1.5 } else { 1.0 };
            let off = wrap180(p.lon(b) - v).abs() * 60.0;
            assert!(off < tol, "{b:?}: {} vs {v} ({off:.2}')", p.lon(b));
        }
        assert!(wrap180(p.mc - at(11, 13, 18)).abs() * 60.0 < 1.5, "MC {}", p.mc);
        // Placidus cusps of the directed MC: 2, 3, 11 and 12.
        let h = houses(&p, HouseSystem::Placidus);
        for (i, v) in [(1, at(3, 26, 0)), (2, at(4, 15, 20)), (10, at(0, 24, 14)), (11, at(2, 9, 9))] {
            assert!(wrap180(h.cusps[i] - v).abs() * 60.0 < 1.5, "cusp {} {} vs {v}", i + 1, h.cusps[i]);
        }
        assert!(wrap180(h.cusps[0] - p.lagna).abs() < 1e-6 && wrap180(h.cusps[9] - p.mc).abs() < 1e-6);
    }

    /// At birth the progressed chart is the natal one; the solar arc moves
    /// the MC as far as the Sun, in a tropical chart as in a sidereal one.
    #[test]
    fn at_birth_and_solar_arc() {
        for settings in [Settings::default(), Settings { tropical: true, ..Settings::default() }] {
            let natal = blair(settings);
            let p = secondary(&natal, natal.jd_ut).unwrap();
            assert!(wrap180(p.mc - natal.mc).abs() < 1e-6);
            assert!(wrap180(p.lagna - natal.lagna).abs() * 3600.0 < 1.0, "{} vs {}", p.lagna, natal.lagna);
            let p = secondary(&natal, natal.jd_ut + 30.0 * YEAR_DAYS).unwrap();
            let sun = |c: &Chart| c.lon(Body::Planet(Planet::Sun));
            assert!((wrap180(p.mc - natal.mc) - wrap180(sun(&p) - sun(&natal))).abs() < 1e-9);
            assert!((p.jd_ut - natal.jd_ut - 30.0).abs() < 1e-6);
            assert!((target_jd(natal.jd_ut, p.jd_ut) - natal.jd_ut - 30.0 * YEAR_DAYS).abs() < 1e-6);
        }
    }
}
