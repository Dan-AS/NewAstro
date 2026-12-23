//! Sign changes (ingresses) of a planet around a chart's moment.

use crate::chart::{Chart, Settings};
use crate::ephemeris::NodeType;
use crate::types::{Planet, Rasi};
use crate::varga;

/// One crossing of a sign boundary.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ingress {
    /// Moment of the crossing (UT Julian day).
    pub jd_ut: f64,
    /// Sign the planet was in before the crossing.
    pub from: Rasi,
    /// Sign the planet entered.
    pub to: Rasi,
}

/// The stay of a planet in the sign it occupies at the chart's moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SignStay {
    pub planet: Planet,
    /// Divisional chart the signs are taken from (1 = rasi chart).
    pub varga: u32,
    pub rasi: Rasi,
    /// Last time the planet entered `rasi` before the chart's moment.
    pub entered: Option<Ingress>,
    /// First time it leaves `rasi` after the chart's moment (forwards, or
    /// backwards when retrograde).
    pub left: Option<Ingress>,
}

/// Fastest motion (degrees/day) a planet reaches, with a safety margin.
fn max_speed(p: Planet) -> f64 {
    match p {
        Planet::Moon => 16.0,
        Planet::Mercury => 2.5,
        Planet::Venus => 1.4,
        Planet::Sun => 1.1,
        Planet::Mars => 0.9,
        Planet::Jupiter => 0.3,
        Planet::Saturn => 0.15,
        // True nodes wobble faster than the mean nodes' 0.053°/day.
        Planet::Rahu | Planet::Ketu => 0.3,
        Planet::Uranus => 0.08,
        Planet::Neptune | Planet::Pluto => 0.05,
    }
}

/// When `p` entered and will leave the sign of D-`n` it occupies in `chart`.
/// Searches up to 40 years either way (enough for Pluto in the rasi chart).
pub fn sign_stay(chart: &Chart, p: Planet, n: u32) -> Result<SignStay, String> {
    sign_stay_with_node(chart, p, n, chart.settings.node)
}

/// The last moment before `from` and the first after it (within `limit`
/// days) when `region` changes, sampling every `step` days and bisecting to
/// ~0.01 s: `(entered, left)` as (moment, other region).
#[allow(clippy::type_complexity)]
fn crossings<T: PartialEq + Copy>(
    from: f64,
    step: f64,
    limit: f64,
    region: &dyn Fn(f64) -> Result<T, String>,
) -> Result<(Option<(f64, T)>, Option<(f64, T)>), String> {
    let here = region(from)?;
    let edge = |dir: f64| -> Result<Option<(f64, T)>, String> {
        let mut inside = from;
        let mut t = inside;
        let other = loop {
            t += dir * step;
            if (t - from).abs() > limit {
                return Ok(None);
            }
            let r = region(t)?;
            if r != here {
                break r;
            }
            inside = t;
        };
        let mut outside = t;
        let mut other = other;
        while (outside - inside).abs() > 1e-7 {
            let mid = 0.5 * (inside + outside);
            let r = region(mid)?;
            if r == here {
                inside = mid;
            } else {
                outside = mid;
                other = r;
            }
        }
        Ok(Some((0.5 * (inside + outside), other)))
    };
    Ok((edge(-1.0)?, edge(1.0)?))
}

/// [`sign_stay`] with Rahu/Ketu taken by `node` instead of the chart's setting.
pub fn sign_stay_with_node(chart: &Chart, p: Planet, n: u32, node: NodeType) -> Result<SignStay, String> {
    let s = Settings { node, ..chart.settings };
    let sign_at = |jd: f64| -> Result<Rasi, String> { Ok(varga::varga_rasi(s.planet(jd, p)?.longitude, n)) };
    let rasi = sign_at(chart.jd_ut)?;
    // Small enough steps that a retrograde loop cannot cross a boundary and
    // come back between two samples.
    let step = (30.0 / varga::divisions(n) as f64 / max_speed(p) / 4.0).min(2.0);
    let (entered, left) = crossings(chart.jd_ut, step, 40.0 * 365.25, &sign_at)?;
    Ok(SignStay {
        planet: p,
        varga: n,
        rasi,
        entered: entered.map(|(jd_ut, from)| Ingress { jd_ut, from, to: rasi }),
        left: left.map(|(jd_ut, to)| Ingress { jd_ut, from: rasi, to }),
    })
}

/// The stay of a planet in the nakshatra it occupies at the chart's moment,
/// taken from its longitude in D-`n` (as the Sign Change window's signs).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NakshatraStay {
    /// 0 = Ashwini … 26 = Revati.
    pub nakshatra: usize,
    /// When it entered the nakshatra, and from which.
    pub entered: Option<(f64, usize)>,
    /// When it leaves it, and into which.
    pub left: Option<(f64, usize)>,
}

pub fn nakshatra_stay_with_node(chart: &Chart, p: Planet, n: u32, node: NodeType) -> Result<NakshatraStay, String> {
    // Nakshatras are sidereal, also with tropical signs.
    let s = Settings { node, ..chart.settings };
    let nak_at = |jd: f64| -> Result<usize, String> {
        let lon = s.sidereal_planet(jd, p)?.longitude;
        let r = varga::varga_rasi(lon, n);
        Ok(crate::nakshatra::NakshatraInfo::of(r.0 as f64 * 30.0 + varga::varga_degree(lon, n)).index)
    };
    let nakshatra = nak_at(chart.jd_ut)?;
    let span = 360.0 / 27.0;
    let step = (span / varga::divisions(n) as f64 / max_speed(p) / 4.0).min(2.0);
    let (entered, left) = crossings(chart.jd_ut, step, 40.0 * 365.25, &nak_at)?;
    Ok(NakshatraStay { nakshatra, entered, left })
}

/// Planetary returns: moments when a planet is back at its natal longitude.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Returns {
    pub planet: Planet,
    /// Natal sidereal longitude.
    pub natal: f64,
    /// Moment the search is centred on (UT Julian day).
    pub around: f64,
    /// Last return at or before `around` (after birth), if any.
    pub previous: Option<f64>,
    /// First return after `around`, if within the ephemeris range.
    pub next: Option<f64>,
}

/// First and last JD covered by the bundled `_18` Swiss Ephemeris files (1800–2399).
const EPHE_RANGE: (f64, f64) = (2378496.5, 2597641.5);

/// The returns of `p` to its position in `chart` nearest to `around`, before
/// and after it. A retrograde planet can return up to three times in a row;
/// each crossing counts.
pub fn planet_returns(chart: &Chart, p: Planet, around: f64) -> Result<Returns, String> {
    planet_returns_with_node(chart, p, around, chart.settings.node)
}

/// [`planet_returns`] with Rahu/Ketu taken by `node` instead of the chart's setting.
pub fn planet_returns_with_node(chart: &Chart, p: Planet, around: f64, node: NodeType) -> Result<Returns, String> {
    let s = Settings { node, ..chart.settings };
    let natal = s.planet(chart.jd_ut, p)?.longitude;
    // Signed distance from the natal longitude, in (-180, 180].
    let diff = |jd: f64| -> Result<f64, String> {
        let lon = s.planet(jd, p)?.longitude;
        Ok(-crate::norm360(natal - lon + 180.0) + 180.0)
    };
    let v = max_speed(p);
    // The search never steps further than the planet could move towards the
    // natal degree, so a crossing can only be missed if it is undone within
    // `MIN_STEP` (a station right on the natal degree).
    const MIN_STEP: f64 = 0.25;
    let search = |dir: f64, stop: f64| -> Result<Option<f64>, String> {
        let mut t = around;
        let mut ft = diff(t)?;
        loop {
            let t2 = t + dir * (ft.abs() / v * 0.9).max(MIN_STEP);
            if (t2 - stop) * dir > 0.0 {
                return Ok(None);
            }
            let f2 = diff(t2)?;
            if (ft <= 0.0) != (f2 <= 0.0) && ft.abs() < 90.0 && f2.abs() < 90.0 {
                let (mut a, mut b, fa) = (t, t2, ft);
                while (b - a).abs() > 1e-7 {
                    let mid = 0.5 * (a + b);
                    if (diff(mid)? <= 0.0) == (fa <= 0.0) {
                        a = mid;
                    } else {
                        b = mid;
                    }
                }
                return Ok(Some(0.5 * (a + b)));
            }
            t = t2;
            ft = f2;
        }
    };
    // Earlier returns stop short of the birth itself.
    let earliest = if around > chart.jd_ut { chart.jd_ut + MIN_STEP } else { EPHE_RANGE.0 };
    Ok(Returns { planet: p, natal, around, previous: search(-1.0, earliest)?, next: search(1.0, EPHE_RANGE.1)? })
}
