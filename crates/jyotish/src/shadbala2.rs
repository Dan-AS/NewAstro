//! Shadbala, method 2 ([`Settings::shadbala_method2`](crate::Settings)): a
//! reading of BPHS fitted to another program's tables (18 charts; see
//! docs/VERIFICATION.md). Sthana bala and the tribhaga, abda, vara and hora
//! balas are method 1's; the rest is computed here.

use crate::chart::Chart;
use crate::ephemeris;
use crate::shadbala::{arc, masa_or_abda_lord, normal_drishti, Shadbala};
use crate::types::Planet;

/// Turns method 1's values into method 2's.
pub(crate) fn apply(chart: &Chart, out: &mut [Shadbala; 7]) {
    let lon = |p: Planet| chart.pos(p).lon;
    // Tropical longitudes: the chart's own are already so with tropical signs.
    let sayana = |p: Planet| if chart.settings.tropical { lon(p) } else { lon(p) + chart.ayanamsa };
    let elongation = arc(lon(Planet::Moon), lon(Planet::Sun));
    let mercury_benefic = mercury_benefic(chart);
    let from_midnight = degrees_from_midnight(chart);
    let masa = masa_or_abda_lord(chart, 30, MASA_SHIFT);

    for (i, &p) in Planet::SEVEN.iter().enumerate() {
        let b = &mut out[i];
        b.method2 = true;

        // Dig bala from the real MC and IC, and the lagna and descendant.
        let zero = match p {
            Planet::Jupiter | Planet::Mercury => chart.lagna + 180.0,
            Planet::Sun | Planet::Mars => chart.mc + 180.0,
            Planet::Saturn => chart.lagna,
            _ => chart.mc,
        };
        b.dig = arc(lon(p), zero) / 3.0;

        // Nata-unnata by the time from midnight (method 1's without a sunrise).
        if let Some(d) = from_midnight {
            b.nathonnatha = match p {
                Planet::Mercury => 60.0,
                Planet::Sun | Planet::Jupiter | Planet::Venus => d / 3.0,
                _ => (180.0 - d) / 3.0,
            };
        }

        // Paksha: the Moon always as a benefic, and not doubled.
        let benefic = match p {
            Planet::Moon | Planet::Jupiter | Planet::Venus => true,
            Planet::Mercury => mercury_benefic,
            _ => false,
        };
        b.paksha = if benefic { elongation / 3.0 } else { 60.0 - elongation / 3.0 };
        b.masa = if masa == p { 30.0 } else { 0.0 };

        // Ayana: declination = 24° × sin(tropical longitude); the Sun's not doubled.
        let decl = 24.0 * sayana(p).to_radians().sin();
        let decl = match p {
            Planet::Moon | Planet::Saturn => -decl,
            Planet::Mercury => decl.abs(),
            _ => decl,
        };
        b.ayana = (24.0 + decl) / 48.0 * 60.0;

        // Chesta: the Sun's is its ayana, the Moon's its paksha bala.
        b.chesta = match p {
            Planet::Sun => b.ayana,
            Planet::Moon => b.paksha,
            // Out of the ephemeris' range: method 1's value stays.
            _ => synodic_path(chart, p).map_or(b.chesta, |f| 60.0 * f),
        };
        // Ishta phala still takes the Sun's chesta kendra (sayana + 90°).
        b.chesta_phala = if p == Planet::Sun { arc(sayana(p) + 90.0, 0.0) / 3.0 } else { b.chesta };

        b.naisargika = match p {
            Planet::Sun => 60.0,
            Planet::Moon => 51.42,
            Planet::Venus => 42.84,
            Planet::Jupiter => 34.26,
            Planet::Mercury => 25.74,
            Planet::Mars => 17.16,
            _ => 8.58,
        };

        b.drik = aspects_on(chart, lon(p), Some(p));
        b.yuddha = 0.0;
    }

    // Yuddha within 1°: the difference of the totals, to the more northerly
    // planet. Part of kala bala and the total only with the setting.
    let warriors = [Planet::Mars, Planet::Mercury, Planet::Jupiter, Planet::Venus, Planet::Saturn];
    for (i, &a) in warriors.iter().enumerate() {
        for &w in &warriors[i + 1..] {
            if arc(lon(a), lon(w)) < 1.0 {
                let diff = (out[a.idx()].total() - out[w.idx()].total()).abs();
                let (won, lost) = if chart.pos(a).lat >= chart.pos(w).lat { (a, w) } else { (w, a) };
                out[won.idx()].yuddha += diff;
                out[lost.idx()].yuddha -= diff;
            }
        }
    }
    // Only now, so that each war compares the totals from before any war.
    for b in out.iter_mut() {
        b.yuddha2 = chart.settings.shadbala2_yuddha;
    }
}

/// The aspects of the seven planets but `except` on a point of the zodiac: a
/// quarter of each, but the whole of Mercury's and Jupiter's; the waning Moon
/// as a malefic.
pub(crate) fn aspects_on(chart: &Chart, point: f64, except: Option<Planet>) -> f64 {
    let mercury = if mercury_benefic(chart) { 1.0 } else { -1.0 };
    let moon = if moon_waning(chart) { -0.25 } else { 0.25 };
    Planet::SEVEN
        .iter()
        .filter(|&&a| Some(a) != except)
        .map(|&a| {
            let weight = match a {
                Planet::Jupiter => 1.0,
                Planet::Mercury => mercury,
                Planet::Venus => 0.25,
                Planet::Moon => moon,
                _ => -0.25,
            };
            weight * drishti(a, point - chart.pos(a).lon)
        })
        .sum()
}

/// Days the month count starts after method 1's.
const MASA_SHIFT: i64 = 7;

fn moon_waning(chart: &Chart) -> bool {
    (chart.pos(Planet::Moon).lon - chart.pos(Planet::Sun).lon).rem_euclid(360.0) >= 180.0
}

/// Mercury is a malefic with any malefic in its sign, the nodes included but
/// not the Moon, even waning.
fn mercury_benefic(chart: &Chart) -> bool {
    let r = chart.rasi(Planet::Mercury);
    !Planet::GRAHAS
        .iter()
        .any(|&q| chart.rasi(q) == r && !matches!(q, Planet::Mercury | Planet::Moon | Planet::Jupiter | Planet::Venus))
}

/// Time from midnight in degrees (15° an hour), 0…180. Noon is halfway from
/// sunrise to sunset, and midnight half a sidereal day before it.
fn degrees_from_midnight(chart: &Chart) -> Option<f64> {
    let noon = (chart.sunrise? + chart.sunset?) / 2.0;
    let midnight = noon - 0.5 / 1.002_737_91;
    Some(arc((chart.jd_ut - midnight).rem_euclid(1.0) * 360.0, 0.0))
}

/// Aspect strength on a point `d` degrees ahead, with the special aspects of
/// Mars, Jupiter and Saturn as BPHS ch. 26 gives them.
fn drishti(aspecting: Planet, d: f64) -> f64 {
    let d = d.rem_euclid(360.0);
    let (sign, x) = ((d / 30.0) as u32, d % 30.0);
    match (aspecting, sign) {
        (Planet::Saturn, 1) => 2.0 * x,
        (Planet::Saturn, 2) => 60.0 - x / 2.0,
        (Planet::Saturn, 8) => 30.0 + x,
        (Planet::Saturn, 9) => 60.0 - 2.0 * x,
        (Planet::Mars, 2) => 15.0 + 1.5 * x,
        (Planet::Mars, 3 | 7) => 60.0 - x,
        (Planet::Mars, 6) => 60.0,
        (Planet::Jupiter, 3 | 7) => 45.0 + x / 2.0,
        (Planet::Jupiter, 4 | 8) => 60.0 - x,
        _ => normal_drishti(d),
    }
}

/// How far `p` (Mars … Saturn) has travelled along the zodiac from its
/// conjunction with the Sun (0; the superior one of Mercury and Venus) to its
/// opposition or inferior conjunction (1), or has left to travel on the way
/// back. The path is measured as moved: direct up to the station, then
/// retrograde, so it stands still with the planet.
fn synodic_path(chart: &Chart, p: Planet) -> Option<f64> {
    let s = &chart.settings;
    ephemeris::set_jh_parity(s.jh_parity);
    let at = |jd: f64, q: Planet| ephemeris::planet(jd, q, s.ayanamsa, s.node).ok();
    let signed = |x: f64| (x + 180.0).rem_euclid(360.0) - 180.0;
    let elongation = |jd: f64| Some(signed(at(jd, p)?.longitude - at(jd, Planet::Sun)?.longitude));
    let bisect = |f: &dyn Fn(f64) -> Option<f64>, mut a: f64, mut b: f64| {
        let start = f(a)? < 0.0;
        for _ in 0..30 {
            let m = (a + b) / 2.0;
            if (f(m)? < 0.0) == start {
                a = m
            } else {
                b = m
            }
        }
        Some((a + b) / 2.0)
    };

    // The nearest conjunction or opposition before (dir -1) or after (1)
    // birth: its time, longitude and whether it is the retrograde one.
    let step = if p == Planet::Mercury { 2.0 } else { 5.0 };
    let turn = |dir: f64| {
        let (mut t0, mut e0) = (chart.jd_ut, elongation(chart.jd_ut)?);
        // Mars' synodic period, the longest, is at most about 811 days.
        for _ in 0..(900.0 / step) as usize {
            let t1 = t0 + dir * step;
            let e1 = elongation(t1)?;
            if (e0 < 0.0) != (e1 < 0.0) {
                let opposition = e0.abs() > 90.0;
                let t = bisect(&|t| elongation(t).map(|e| if opposition { signed(e + 180.0) } else { e }), t0, t1)?;
                let q = at(t, p)?;
                return Some((t, q.longitude, q.speed < 0.0));
            }
            (t0, e0) = (t1, e1);
        }
        None
    };
    let (before, after) = (turn(-1.0)?, turn(1.0)?);
    if before.2 == after.2 {
        return None;
    }
    let station = at(bisect(&|t| at(t, p).map(|q| q.speed), before.0, after.0)?, p)?.longitude;

    // On the way back the same path is run in reverse, so measure it forward
    // from the conjunction in both cases.
    let outward = !before.2;
    let (conjunction, opposition) = if outward { (before.1, after.1) } else { (after.1, before.1) };
    let dir = if outward { 1.0 } else { -1.0 };
    let direct = |to: f64| {
        let x = (dir * (to - conjunction)).rem_euclid(360.0);
        // A hair before the conjunction is 0, not a full circle.
        if x > 359.9 {
            0.0
        } else {
            x
        }
    };
    let to_station = direct(station);
    let total = to_station + signed(opposition - station).abs();
    let now = at(chart.jd_ut, p)?;
    let run = if now.speed >= 0.0 { direct(now.longitude) } else { to_station + signed(now.longitude - station).abs() };
    Some((run / total).clamp(0.0, 1.0))
}
