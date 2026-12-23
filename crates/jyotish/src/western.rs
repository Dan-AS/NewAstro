//! Western-style charts: house systems and aspects between points.
//!
//! Positions follow the chart's own zodiac (sidereal or tropical, as in the
//! settings), so a Western wheel shows the same longitudes as the rest of the
//! app; only the house division and the aspects are Western.

use crate::chart::{Body, Chart};
use crate::{ephemeris, norm360, wrap180, Planet};

/// House division of a Western wheel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum HouseSystem {
    #[default]
    Placidus,
    Koch,
    Porphyry,
    Regiomontanus,
    Campanus,
    Equal,
    WholeSign,
}

impl HouseSystem {
    pub const ALL: [HouseSystem; 7] = [
        HouseSystem::Placidus,
        HouseSystem::Koch,
        HouseSystem::Porphyry,
        HouseSystem::Regiomontanus,
        HouseSystem::Campanus,
        HouseSystem::Equal,
        HouseSystem::WholeSign,
    ];

    // i18n: translated where shown.
    pub fn name(self) -> &'static str {
        match self {
            HouseSystem::Placidus => "Placidus",
            HouseSystem::Koch => "Koch",
            HouseSystem::Porphyry => "Porphyry",
            HouseSystem::Regiomontanus => "Regiomontanus",
            HouseSystem::Campanus => "Campanus",
            HouseSystem::Equal => "Equal",
            HouseSystem::WholeSign => "Whole sign",
        }
    }

    /// Key for saved preferences.
    pub fn key(self) -> &'static str {
        match self {
            HouseSystem::Placidus => "P",
            HouseSystem::Koch => "K",
            HouseSystem::Porphyry => "O",
            HouseSystem::Regiomontanus => "R",
            HouseSystem::Campanus => "C",
            HouseSystem::Equal => "E",
            HouseSystem::WholeSign => "W",
        }
    }

    pub fn from_key(s: &str) -> Option<HouseSystem> {
        HouseSystem::ALL.into_iter().find(|h| h.key() == s)
    }
}

/// House cusps of a chart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Houses {
    /// Longitudes of cusps 1–12 in the chart's zodiac; cusp 1 is the lagna.
    pub cusps: [f64; 12],
    /// The system actually used: Porphyry where Placidus or Koch cannot be
    /// computed (polar latitudes).
    pub system: HouseSystem,
}

/// House cusps of `chart` in `system`, in the chart's zodiac.
///
/// The quadrant systems come from Swiss Ephemeris in the tropical zodiac and
/// are shifted by the chart's own ascendant offset, so cusp 1 is exactly the
/// lagna (and the 10th the MC) however the ayanamsa was applied. Equal and
/// whole-sign houses are counted from the lagna in the chart's zodiac, so
/// whole signs are sidereal signs in a sidereal chart.
pub fn houses(chart: &Chart, system: HouseSystem) -> Houses {
    let b = &chart.birth;
    houses_at(chart.jd_ut, b.latitude, b.longitude, chart.armc, chart.lagna, system)
}

/// [`houses`] for a moment and place with the lagna's longitude, in the
/// chart's zodiac; `armc` as in [`Chart::armc`].
pub fn houses_at(jd_ut: f64, lat: f64, lon: f64, armc: Option<f64>, lagna: f64, system: HouseSystem) -> Houses {
    match system {
        HouseSystem::Equal => Houses { cusps: std::array::from_fn(|i| norm360(lagna + 30.0 * i as f64)), system },
        HouseSystem::WholeSign => {
            let first = (lagna / 30.0).floor() * 30.0;
            Houses { cusps: std::array::from_fn(|i| norm360(first + 30.0 * i as f64)), system }
        }
        _ => {
            let hsys = system.key().as_bytes()[0];
            let (cusps, asc, _mc, ok) = match armc {
                // Directed angles (a progressed chart): the cusps of that MC.
                Some(armc) => ephemeris::houses_armc(armc, lat, ephemeris::obliquity(jd_ut), hsys),
                None => ephemeris::houses_tropical(jd_ut, lat, lon, hsys),
            };
            let shift = wrap180(asc - lagna);
            Houses {
                cusps: std::array::from_fn(|i| norm360(cusps[i] - shift)),
                system: if ok { system } else { HouseSystem::Porphyry },
            }
        }
    }
}

impl Houses {
    /// House (1–12) holding longitude `lon`.
    pub fn house_of(&self, lon: f64) -> usize {
        for i in 0..12 {
            let (a, b) = (self.cusps[i], self.cusps[(i + 1) % 12]);
            let span = norm360(b - a);
            if norm360(lon - a) < span {
                return i + 1;
            }
        }
        1
    }
}

/// Bhava chalit houses: each house's cusp (from a Western house system) is
/// its middle (bhava madhya), and a house begins halfway from the previous
/// cusp (bhava sandhi), as in Jagannatha Hora's bhava tables.
#[derive(Clone, Copy, Debug)]
pub struct Chalit {
    /// The middles of houses 1–12; the 1st is the lagna.
    pub cusps: [f64; 12],
    /// Where houses 1–12 begin.
    pub starts: [f64; 12],
    /// The system actually used (see [`Houses::system`]).
    pub system: HouseSystem,
}

pub fn chalit(chart: &Chart, system: HouseSystem) -> Chalit {
    let h = houses(chart, system);
    let starts = std::array::from_fn(|i| {
        let prev = h.cusps[(i + 11) % 12];
        norm360(prev + norm360(h.cusps[i] - prev) / 2.0)
    });
    Chalit { cusps: h.cusps, starts, system: h.system }
}

impl Chalit {
    /// The house (1–12) holding longitude `lon`.
    pub fn house_of(&self, lon: f64) -> usize {
        Houses { cusps: self.starts, system: self.system }.house_of(lon)
    }
}

/// The Swiss Ephemeris file the asteroids come from.
pub const ASTEROID_FILE: &str = "seas_18.se1";

/// Asteroids (and Chiron) a Western wheel can show. Their positions come
/// from Swiss Ephemeris' `seas_18.se1`, which covers 1800–2400 AD only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Asteroid {
    Chiron,
    Ceres,
    Pallas,
    Juno,
    Vesta,
}

impl Asteroid {
    pub const ALL: [Asteroid; 5] =
        [Asteroid::Chiron, Asteroid::Ceres, Asteroid::Pallas, Asteroid::Juno, Asteroid::Vesta];

    // i18n: translated where shown.
    pub fn name(self) -> &'static str {
        match self {
            Asteroid::Chiron => "Chiron",
            Asteroid::Ceres => "Ceres",
            Asteroid::Pallas => "Pallas",
            Asteroid::Juno => "Juno",
            Asteroid::Vesta => "Vesta",
        }
    }

    fn swe(self) -> i32 {
        use swisseph_sys as sys;
        match self {
            Asteroid::Chiron => sys::SE_CHIRON,
            Asteroid::Ceres => sys::SE_CERES,
            Asteroid::Pallas => sys::SE_PALLAS,
            Asteroid::Juno => sys::SE_JUNO,
            Asteroid::Vesta => sys::SE_VESTA,
        }
    }
}

/// A point that takes part in Western aspects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Point {
    Planet(Planet),
    Asteroid(Asteroid),
    /// Rahu by the node type not chosen in the settings: drawn on the wheel
    /// only ("NN", as on the Vedic charts), never in aspects.
    OtherNode,
    Asc,
    Mc,
    /// Descendant (opposite the ascendant), when chosen under Points.
    Dsc,
    /// Imum Coeli (opposite the MC), when chosen under Points.
    Ic,
    /// The Part of Fortune, when chosen under Points ([`part_of_fortune`]).
    Fortune,
}

impl Point {
    /// The points of the aspect grid without asteroids, in the usual Western
    /// order (the north node only: the south node is always opposite it).
    pub const ALL: [Point; 13] = [
        Point::Planet(Planet::Sun),
        Point::Planet(Planet::Moon),
        Point::Planet(Planet::Mercury),
        Point::Planet(Planet::Venus),
        Point::Planet(Planet::Mars),
        Point::Planet(Planet::Jupiter),
        Point::Planet(Planet::Saturn),
        Point::Planet(Planet::Uranus),
        Point::Planet(Planet::Neptune),
        Point::Planet(Planet::Pluto),
        Point::Planet(Planet::Rahu),
        Point::Asc,
        Point::Mc,
    ];

    // i18n: translated where shown.
    pub fn name(self) -> &'static str {
        match self {
            Point::Planet(Planet::Rahu) => "North Node",
            Point::Planet(Planet::Ketu) => "South Node",
            Point::Planet(p) => p.name(),
            Point::Asteroid(a) => a.name(),
            Point::OtherNode => "North Node (other method)",
            Point::Asc => "Ascendant",
            Point::Mc => "Midheaven",
            Point::Dsc => "Descendant",
            Point::Ic => "Imum Coeli",
            Point::Fortune => "Part of Fortune",
        }
    }

    /// One of the four angles.
    pub fn is_angle(self) -> bool {
        matches!(self, Point::Asc | Point::Mc | Point::Dsc | Point::Ic)
    }
}

/// A point's apparent motion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Direct,
    Retrograde,
    Stationary,
}

impl Motion {
    /// "R", "S" or nothing.
    pub fn mark(self) -> &'static str {
        match self {
            Motion::Direct => "",
            Motion::Retrograde => "R",
            Motion::Stationary => "S",
        }
    }
}

/// Which asteroids to show, one flag each in [`Asteroid::ALL`] order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Extras {
    pub shown: [bool; 5],
    /// The other node method's north node on the wheel (no aspects).
    pub other_node: bool,
    /// The descendant and the IC as points (with aspects).
    pub dsc: bool,
    pub ic: bool,
    /// The Part of Fortune as a point (with aspects).
    pub fortune: bool,
}

impl Default for Extras {
    /// Chiron only.
    fn default() -> Self {
        Extras { shown: [true, false, false, false, false], other_node: false, dsc: false, ic: false, fortune: false }
    }
}

impl Extras {
    pub const ALL: Extras = Extras { shown: [true; 5], other_node: false, dsc: true, ic: true, fortune: true };

    pub fn shows(&self, a: Asteroid) -> bool {
        self.shown[a as usize]
    }

    pub fn set(&mut self, a: Asteroid) -> &mut bool {
        &mut self.shown[a as usize]
    }
}

/// The Part of Fortune (Pars Fortunae): the ascendant plus the Moon's
/// distance from the Sun by day, and the Sun's from the Moon by night (the
/// Sun below the horizon, in houses 1–6), as in the tradition (Ptolemy,
/// Valens) and most programs' day/night option.
pub fn part_of_fortune(chart: &Chart) -> f64 {
    let (sun, moon) = (chart.lon(Body::Planet(Planet::Sun)), chart.lon(Body::Planet(Planet::Moon)));
    let day = norm360(sun - chart.lagna) >= 180.0;
    norm360(if day { chart.lagna + moon - sun } else { chart.lagna + sun - moon })
}

/// A chart with the asteroids it shows: the positions of its Western points.
pub struct Sky<'a> {
    pub chart: &'a Chart,
    /// Longitude and daily motion of each asteroid shown (None when not
    /// shown, or outside the asteroid file's years).
    asteroids: [Option<(f64, f64)>; 5],
    /// The points of the aspect grid, in order.
    pub points: Vec<Point>,
    /// The other node method's north node, when shown: longitude and motion.
    other_node: Option<(f64, f64)>,
}

impl<'a> Sky<'a> {
    pub fn new(chart: &'a Chart, extras: Extras) -> Sky<'a> {
        let asteroids = Asteroid::ALL.map(|a| {
            if !extras.shows(a) {
                return None;
            }
            let pos = ephemeris::body(chart.jd_ut, a.swe(), chart.settings.ayanamsa).ok()?;
            Some((norm360(pos.longitude + chart.planet_shift), pos.speed))
        });
        let mut points: Vec<Point> = Point::ALL.to_vec();
        // After Pluto, before the node.
        let at = points.iter().position(|&p| p == Point::Planet(Planet::Rahu)).unwrap_or(points.len());
        for (k, a) in Asteroid::ALL.into_iter().enumerate().rev() {
            if asteroids[k].is_some() {
                points.insert(at, Point::Asteroid(a));
            }
        }
        // The Part of Fortune after the node, before the angles.
        if extras.fortune {
            let at = points.iter().position(|&p| p == Point::Asc).unwrap_or(points.len());
            points.insert(at, Point::Fortune);
        }
        points.extend(extras.dsc.then_some(Point::Dsc));
        points.extend(extras.ic.then_some(Point::Ic));
        let other_node = extras.other_node.then(|| {
            let s = chart.settings;
            let pos = crate::Settings { node: s.node.other(), ..s }.planet(chart.jd_ut, Planet::Rahu).ok()?;
            Some((pos.longitude, pos.speed))
        });
        Sky { chart, asteroids, points, other_node: other_node.flatten() }
    }

    /// Whether the other node method's north node is drawn.
    pub fn has_other_node(&self) -> bool {
        self.other_node.is_some()
    }

    /// Asteroids asked for but not available on this date.
    pub fn missing(&self, extras: Extras) -> Vec<Asteroid> {
        Asteroid::ALL
            .into_iter()
            .enumerate()
            .filter(|&(k, a)| extras.shows(a) && self.asteroids[k].is_none())
            .map(|(_, a)| a)
            .collect()
    }

    /// Longitude in the chart's zodiac.
    pub fn lon(&self, p: Point) -> f64 {
        match p {
            Point::Planet(q) => self.chart.lon(Body::Planet(q)),
            Point::Asteroid(a) => self.asteroids[a as usize].map_or(f64::NAN, |x| x.0),
            Point::OtherNode => self.other_node.map_or(f64::NAN, |x| x.0),
            Point::Asc => self.chart.lagna,
            Point::Mc => self.chart.mc,
            Point::Dsc => norm360(self.chart.lagna + 180.0),
            Point::Ic => norm360(self.chart.mc + 180.0),
            Point::Fortune => part_of_fortune(self.chart),
        }
    }

    /// Daily motion in longitude (the angles are taken as fixed).
    pub fn speed(&self, p: Point) -> f64 {
        match p {
            Point::Planet(q) => self.chart.pos(q).speed,
            Point::Asteroid(a) => self.asteroids[a as usize].map_or(0.0, |x| x.1),
            Point::OtherNode => self.other_node.map_or(0.0, |x| x.1),
            // The Part of Fortune moves with the ascendant: taken as fixed.
            Point::Asc | Point::Mc | Point::Dsc | Point::Ic | Point::Fortune => 0.0,
        }
    }

    /// Retrograde, or stationary: moving at under 5% of its average daily
    /// motion (the nodes and the angles are neither).
    pub fn motion(&self, p: Point) -> Motion {
        let mean = match p {
            Point::Planet(Planet::Mercury | Planet::Venus) => 0.9856,
            Point::Planet(Planet::Mars) => 0.524,
            Point::Planet(Planet::Jupiter) => 0.0831,
            Point::Planet(Planet::Saturn) => 0.0335,
            Point::Planet(Planet::Uranus) => 0.0117,
            Point::Planet(Planet::Neptune) => 0.006,
            Point::Planet(Planet::Pluto) => 0.004,
            Point::Asteroid(Asteroid::Chiron) => 0.02,
            Point::Asteroid(_) => 0.22,
            // The luminaries never stop; the nodes and angles are not marked.
            _ => return Motion::Direct,
        };
        let v = self.speed(p);
        if v.abs() < 0.05 * mean {
            Motion::Stationary
        } else if v < 0.0 {
            Motion::Retrograde
        } else {
            Motion::Direct
        }
    }

    pub fn retrograde(&self, p: Point) -> bool {
        match p {
            Point::Planet(q) => !q.is_node() && self.chart.pos(q).retrograde(),
            Point::Asteroid(_) => self.speed(p) < 0.0,
            Point::OtherNode | Point::Asc | Point::Mc | Point::Dsc | Point::Ic | Point::Fortune => false,
        }
    }
}

/// Aspects drawn in a Western chart: the five major (Ptolemaic) ones and the
/// usual minor ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Aspect {
    Conjunction,
    Opposition,
    Trine,
    Square,
    Sextile,
    Quincunx,
    Sesquisquare,
    Semisquare,
    Semisextile,
}

impl Aspect {
    pub const ALL: [Aspect; 9] = [
        Aspect::Conjunction,
        Aspect::Opposition,
        Aspect::Trine,
        Aspect::Square,
        Aspect::Sextile,
        Aspect::Quincunx,
        Aspect::Sesquisquare,
        Aspect::Semisquare,
        Aspect::Semisextile,
    ];

    pub fn angle(self) -> f64 {
        match self {
            Aspect::Conjunction => 0.0,
            Aspect::Opposition => 180.0,
            Aspect::Trine => 120.0,
            Aspect::Square => 90.0,
            Aspect::Sextile => 60.0,
            Aspect::Quincunx => 150.0,
            Aspect::Sesquisquare => 135.0,
            Aspect::Semisquare => 45.0,
            Aspect::Semisextile => 30.0,
        }
    }

    // i18n: translated where shown.
    pub fn name(self) -> &'static str {
        match self {
            Aspect::Conjunction => "Conjunction",
            Aspect::Opposition => "Opposition",
            Aspect::Trine => "Trine",
            Aspect::Square => "Square",
            Aspect::Sextile => "Sextile",
            Aspect::Quincunx => "Quincunx",
            Aspect::Sesquisquare => "Sesquisquare",
            Aspect::Semisquare => "Semisquare",
            Aspect::Semisextile => "Semisextile",
        }
    }

    pub fn is_major(self) -> bool {
        matches!(self, Aspect::Conjunction | Aspect::Opposition | Aspect::Trine | Aspect::Square | Aspect::Sextile)
    }

    /// Maximum orb (degrees) between two points of one chart.
    ///
    /// Major aspects take wider orbs when the Sun or Moon is involved and
    /// narrower ones for the node and the angles; minor aspects stay narrow.
    /// Asteroids take major aspects only, within 3°.
    pub fn orb(self, a: Point, b: Point) -> f64 {
        let base: f64 = match self {
            Aspect::Conjunction | Aspect::Opposition => 10.0,
            Aspect::Trine | Aspect::Square => 8.0,
            Aspect::Sextile => 6.0,
            Aspect::Quincunx => 3.0,
            Aspect::Sesquisquare | Aspect::Semisquare | Aspect::Semisextile => 2.0,
        };
        let luminary = |p: Point| matches!(p, Point::Planet(Planet::Sun | Planet::Moon));
        let minor_point = |p: Point| matches!(p, Point::Planet(Planet::Rahu) | Point::Fortune) || p.is_angle();
        let asteroid = |p: Point| matches!(p, Point::Asteroid(_));
        if asteroid(a) || asteroid(b) {
            // Asteroids: major aspects only, within 3°.
            if self.is_major() {
                3.0
            } else {
                0.0
            }
        } else if !self.is_major() {
            base
        } else if luminary(a) || luminary(b) {
            base + 2.0
        } else if minor_point(a) && minor_point(b) {
            base - 4.0
        } else if minor_point(a) || minor_point(b) {
            base - 2.0
        } else {
            base
        }
    }
}

/// An aspect found between two points.
#[derive(Clone, Copy, Debug)]
pub struct Found {
    pub a: Point,
    pub b: Point,
    pub aspect: Aspect,
    /// Distance from the exact aspect, degrees.
    pub orb: f64,
    /// Whether the orb is closing.
    pub applying: bool,
}

/// The closest aspect between point `a` of `sa` and point `b` of `sb` within
/// its orb (times `orb_scale`). In a bi-wheel the inner chart (`sa`) is taken
/// as fixed, so applying refers to the outer chart's motion.
pub fn aspect_between(sa: &Sky, a: Point, sb: &Sky, b: Point, orb_scale: f64, fixed_a: bool) -> Option<Found> {
    let (la, lb) = (sa.lon(a), sb.lon(b));
    if la.is_nan() || lb.is_nan() {
        return None;
    }
    let sep = wrap180(lb - la).abs();
    let (aspect, orb) = Aspect::ALL
        .into_iter()
        .map(|asp| (asp, (sep - asp.angle()).abs()))
        .filter(|&(asp, d)| {
            let max = asp.orb(a, b) * orb_scale;
            max > 0.0 && d <= max
        })
        .min_by(|x, y| x.1.total_cmp(&y.1))?;
    let va = if fixed_a { 0.0 } else { sa.speed(a) };
    let dt = 1.0 / 1440.0;
    let later = wrap180(lb + sb.speed(b) * dt - (la + va * dt)).abs();
    let applying = (later - aspect.angle()).abs() < orb;
    Some(Found { a, b, aspect, orb, applying })
}

/// All aspects between the points of one chart (each pair once).
pub fn natal_aspects(sky: &Sky) -> Vec<Found> {
    let mut out = Vec::new();
    for (i, &a) in sky.points.iter().enumerate() {
        for &b in &sky.points[i + 1..] {
            // The angles are fixed to one another.
            if a.is_angle() && b.is_angle() {
                continue;
            }
            if let Some(f) = aspect_between(sky, a, sky, b, 1.0, false) {
                out.push(f);
            }
        }
    }
    out
}

/// Orbs between two charts are half the natal ones, as usual for transits
/// and synastry.
pub const BI_WHEEL_ORB_SCALE: f64 = 0.5;

/// Aspects from each point of `outer` to each point of `inner`.
pub fn cross_aspects(inner: &Sky, outer: &Sky) -> Vec<Found> {
    let mut out = Vec::new();
    for &a in &inner.points {
        for &b in &outer.points {
            if let Some(f) = aspect_between(inner, a, outer, b, BI_WHEEL_ORB_SCALE, true) {
                out.push(f);
            }
        }
    }
    out
}

/// Orb of the aspects a progressed chart makes to the natal one: about 1°
/// (Brady, *Predictive Astrology*, ch. 3).
pub const PROGRESSION_ORB: f64 = 1.0;

/// Aspects from each point of a progressed chart to each natal point, within
/// [`PROGRESSION_ORB`] (of the aspects the natal orbs allow).
pub fn progressed_aspects(natal: &Sky, progressed: &Sky) -> Vec<Found> {
    let mut out = Vec::new();
    for &a in &natal.points {
        for &b in &progressed.points {
            if let Some(f) = aspect_between(natal, a, progressed, b, 1.0, true).filter(|f| f.orb <= PROGRESSION_ORB) {
                out.push(f);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BirthData, Settings};

    fn blair(settings: Settings) -> Chart {
        let b = crate::fileio::parse_jhd(include_str!("../../../samples/TonyBlair.jhd"), "Tony Blair").unwrap();
        Chart::compute(&b, settings).unwrap()
    }

    /// Blair was born by day (the Sun in the 12th): Ascendant 4°52' Gemini
    /// plus Moon 11°31' Aquarius minus Sun 15°22' Taurus is 1°01' Pisces.
    /// With the Sun below the horizon the Sun and Moon swap.
    #[test]
    fn part_of_fortune_by_day_and_night() {
        let mut chart = blair(Settings { tropical: true, ..Settings::default() });
        let (sun, moon) = (chart.lon(Body::Planet(Planet::Sun)), chart.lon(Body::Planet(Planet::Moon)));
        let pf = part_of_fortune(&chart);
        assert!((pf - norm360(chart.lagna + moon - sun)).abs() < 1e-9);
        assert!((pf - (330.0 + 1.0)).abs() < 0.1, "{pf}");
        // The ascendant moved so that the Sun is in the 3rd house.
        chart.lagna = norm360(sun - 70.0);
        assert!((part_of_fortune(&chart) - norm360(chart.lagna + sun - moon)).abs() < 1e-9);
        let sky = Sky::new(&chart, Extras { fortune: true, ..Extras::default() });
        let at = sky.points.iter().position(|&p| p == Point::Fortune).unwrap();
        assert_eq!(sky.points[at + 1], Point::Asc);
        assert_eq!(sky.lon(Point::Fortune), part_of_fortune(&chart));
        assert!(!Sky::new(&chart, Extras::default()).points.contains(&Point::Fortune));
    }

    #[test]
    fn quadrant_cusps_start_at_the_lagna() {
        let chart = blair(Settings::default());
        for system in HouseSystem::ALL {
            let h = houses(&chart, system);
            if !matches!(system, HouseSystem::WholeSign) {
                assert!(wrap180(h.cusps[0] - chart.lagna).abs() < 1e-6, "{system:?}");
            }
            if matches!(system, HouseSystem::Placidus | HouseSystem::Koch | HouseSystem::Porphyry) {
                assert!(wrap180(h.cusps[9] - chart.mc).abs() < 1e-6, "{system:?} MC");
            }
            // Opposite cusps are 180° apart.
            for i in 0..6 {
                assert!((wrap180(h.cusps[i + 6] - h.cusps[i]).abs() - 180.0).abs() < 1e-6, "{system:?}");
            }
        }
        let w = houses(&chart, HouseSystem::WholeSign);
        assert_eq!(w.cusps[0], (chart.lagna / 30.0).floor() * 30.0);
    }

    #[test]
    fn placidus_matches_the_tropical_cusps() {
        // Tropical Placidus cusps of the Blair chart (Swiss Ephemeris).
        let trop = blair(Settings { tropical: true, ..Settings::default() });
        let h = houses(&trop, HouseSystem::Placidus);
        let (cusps, asc, ..) = ephemeris::houses_tropical(trop.jd_ut, trop.birth.latitude, trop.birth.longitude, b'P');
        assert!(wrap180(asc - trop.lagna).abs() < 0.01);
        for (i, (got, want)) in h.cusps.iter().zip(cusps).enumerate() {
            assert!(wrap180(got - want).abs() < 0.01, "cusp {}", i + 1);
        }
    }

    #[test]
    fn polar_latitudes_fall_back_to_porphyry() {
        let b = BirthData { latitude: 78.2, longitude: 15.6, ..Default::default() };
        let chart = Chart::compute(&b, Settings::default()).unwrap();
        assert_eq!(houses(&chart, HouseSystem::Placidus).system, HouseSystem::Porphyry);
        assert_eq!(houses(&chart, HouseSystem::Regiomontanus).system, HouseSystem::Regiomontanus);
    }

    #[test]
    fn aspects_and_orbs() {
        let chart = blair(Settings::default());
        let sky = Sky::new(&chart, Extras::ALL);
        // 13 + 5 asteroids + Part of Fortune + Ds + Ic.
        assert_eq!(sky.points.len(), 21);
        let found = natal_aspects(&sky);
        for f in &found {
            assert!(f.orb <= f.aspect.orb(f.a, f.b) + 1e-9);
            let sep = wrap180(sky.lon(f.b) - sky.lon(f.a)).abs();
            assert!((sep - f.aspect.angle()).abs() - f.orb < 1e-9);
        }
        assert!(!found.is_empty());
        // Every chart aspects itself by conjunction, exactly.
        let self_aspects = cross_aspects(&sky, &sky);
        for &p in &sky.points {
            assert!(self_aspects
                .iter()
                .any(|f| f.a == p && f.b == p && f.aspect == Aspect::Conjunction && f.orb < 1e-9));
        }
    }
}

#[cfg(test)]
mod sample_check {
    use super::*;
    use crate::Settings;

    /// Lahiri Placidus cusps of the Blair chart, as drawn in the Western
    /// sample, to the minute.
    #[test]
    fn blair_placidus_lahiri() {
        let b = crate::fileio::parse_jhd(include_str!("../../../samples/TonyBlair.jhd"), "Tony Blair").unwrap();
        let chart = Chart::compute(&b, Settings::default()).unwrap();
        let h = houses(&chart, HouseSystem::Placidus);
        // (sign index, degrees, minutes) for cusps 1–6.
        let want = [(1, 11, 39), (2, 1, 46), (2, 16, 58), (3, 2, 51), (3, 24, 16), (5, 3, 6)];
        for (i, (s, d, m)) in want.into_iter().enumerate() {
            let lon = (s * 30 + d) as f64 + m as f64 / 60.0;
            let got = h.cusps[i];
            assert!(wrap180(got - lon).abs() < 1.5 / 60.0, "cusp {}: {got} vs {lon}", i + 1);
        }
    }
}

#[cfg(test)]
mod asteroid_tests {
    use super::*;
    use crate::{BirthData, Settings};

    #[test]
    fn chiron_matches_the_sample() {
        // Chiron 27°47' Sagittarius (Lahiri).
        let b = crate::fileio::parse_jhd(include_str!("../../../samples/TonyBlair.jhd"), "Tony Blair").unwrap();
        let chart = Chart::compute(&b, Settings::default()).unwrap();
        let sky = Sky::new(&chart, Extras::default());
        assert!(sky.points.contains(&Point::Asteroid(Asteroid::Chiron)));
        assert!(!sky.points.contains(&Point::Asteroid(Asteroid::Ceres)));
        let want = 8.0 * 30.0 + 27.0 + 47.0 / 60.0;
        assert!(wrap180(sky.lon(Point::Asteroid(Asteroid::Chiron)) - want).abs() < 1.0 / 60.0);
        // Tropical: the same shift as the planets.
        let trop = Chart::compute(&b, Settings { tropical: true, ..Settings::default() }).unwrap();
        let tsky = Sky::new(&trop, Extras::default());
        let shift = |s: &Sky, p: Point| wrap180(s.lon(p) - sky.lon(p));
        let sun = Point::Planet(Planet::Sun);
        let chiron = Point::Asteroid(Asteroid::Chiron);
        assert!((shift(&tsky, chiron) - shift(&tsky, sun)).abs() < 1e-6);
    }

    #[test]
    fn no_asteroids_outside_the_file_years() {
        let mut b = BirthData::default();
        b.datetime.year = 1740;
        let chart = Chart::compute(&b, Settings::default()).unwrap();
        let extras = Extras::ALL;
        let sky = Sky::new(&chart, extras);
        assert!(sky.points.iter().all(|p| !matches!(p, Point::Asteroid(_))));
        assert_eq!(sky.missing(extras).len(), 5);
    }
}

#[cfg(test)]
mod other_node_tests {
    use super::*;
    use crate::Settings;

    #[test]
    fn other_node_is_drawn_but_never_aspected() {
        let b = crate::fileio::parse_jhd(include_str!("../../../samples/TonyBlair.jhd"), "Tony Blair").unwrap();
        let chart = Chart::compute(&b, Settings::default()).unwrap();
        let sky = Sky::new(&chart, Extras { other_node: true, ..Extras::default() });
        assert!(sky.has_other_node());
        assert!(!sky.points.contains(&Point::OtherNode));
        assert!(natal_aspects(&sky).iter().all(|f| f.a != Point::OtherNode && f.b != Point::OtherNode));
        // Mean and true nodes differ by under 2°.
        let d = wrap180(sky.lon(Point::OtherNode) - sky.lon(Point::Planet(Planet::Rahu))).abs();
        assert!(d > 0.0 && d < 2.0, "{d}");
        assert!(!Sky::new(&chart, Extras::default()).has_other_node());
    }
}

#[cfg(test)]
mod motion_tests {
    use super::*;
    use crate::Settings;

    #[test]
    fn retrograde_and_stationary() {
        let b = crate::fileio::parse_jhd(include_str!("../../../samples/TonyBlair.jhd"), "Tony Blair").unwrap();
        let chart = Chart::compute(&b, Settings::default()).unwrap();
        let sky = Sky::new(&chart, Extras::default());
        // Saturn and Neptune are retrograde in the sample wheel; Chiron too.
        for p in [Point::Planet(Planet::Saturn), Point::Planet(Planet::Neptune), Point::Asteroid(Asteroid::Chiron)] {
            assert_eq!(sky.motion(p), Motion::Retrograde, "{p:?}");
        }
        assert_eq!(sky.motion(Point::Planet(Planet::Sun)), Motion::Direct);
        assert_eq!(sky.motion(Point::Planet(Planet::Rahu)), Motion::Direct);
        // Mercury stationed (turned retrograde) on 1 Apr 2024 at about 22:14 UT.
        let datetime = crate::time::DateTime { year: 2024, month: 4, day: 1, hour: 22, minute: 15, second: 0.0 };
        let b = crate::BirthData { datetime, ..Default::default() };
        let c = Chart::compute(&b, Settings::default()).unwrap();
        let s = Sky::new(&c, Extras::default());
        assert_eq!(s.motion(Point::Planet(Planet::Mercury)), Motion::Stationary);
    }
}

#[cfg(test)]
mod angle_point_tests {
    use super::*;
    use crate::Settings;

    #[test]
    fn descendant_and_ic_are_opposite_points_with_aspects() {
        let b = crate::fileio::parse_jhd(include_str!("../../../samples/TonyBlair.jhd"), "Tony Blair").unwrap();
        let chart = Chart::compute(&b, Settings::default()).unwrap();
        assert!(!Sky::new(&chart, Extras::default()).points.contains(&Point::Dsc));
        let sky = Sky::new(&chart, Extras { dsc: true, ic: true, ..Extras::default() });
        assert_eq!(&sky.points[sky.points.len() - 4..], &[Point::Asc, Point::Mc, Point::Dsc, Point::Ic]);
        assert!((wrap180(sky.lon(Point::Dsc) - chart.lagna).abs() - 180.0).abs() < 1e-9);
        assert!((wrap180(sky.lon(Point::Ic) - chart.mc).abs() - 180.0).abs() < 1e-9);
        let found = natal_aspects(&sky);
        // No aspects among the angles; a conjunction with the ascendant is an
        // opposition to the descendant.
        assert!(found.iter().all(|f| !(f.a.is_angle() && f.b.is_angle())));
        for f in found.iter().filter(|f| f.b == Point::Asc && f.aspect == Aspect::Conjunction) {
            assert!(found.iter().any(|g| g.a == f.a && g.b == Point::Dsc && g.aspect == Aspect::Opposition));
        }
        assert!(found.iter().any(|f| f.b == Point::Dsc || f.b == Point::Ic));
    }
}
