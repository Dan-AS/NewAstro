//! Dasa systems (part 2 of the book).

pub mod ashtottari;
pub mod chara;
pub mod conditional;
pub mod jaimini;
pub mod kalachakra;
pub mod narayana;
pub mod patyayini;
pub mod rasi_dasas;
pub mod vimshottari;
pub mod yogini;

use crate::chart::{Body, Chart};
use crate::types::{Planet, Rasi};

/// The star a nakshatra dasa starts from, counted from the starting body's
/// own (janma) star (Narasimha Rao, *Vedic Astrology: An Integrated Approach*, 16.4:
/// the lord of the 4th, 5th or 8th star from the Moon's may start the first
/// dasa).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Star {
    /// The body's own star.
    #[default]
    Janma,
    /// The 4th star.
    Kshema,
    /// The 5th star.
    Utpanna,
    /// The 8th star.
    Adhana,
}

impl Star {
    pub const ALL: [Star; 4] = [Star::Janma, Star::Kshema, Star::Utpanna, Star::Adhana];

    /// Stars moved on from the janma star (the 4th star is 3 on).
    pub fn offset(self) -> usize {
        match self {
            Star::Janma => 0,
            Star::Kshema => 3,
            Star::Utpanna => 4,
            Star::Adhana => 7,
        }
    }

    // i18n: translated where shown.
    pub fn name(self) -> &'static str {
        match self {
            Star::Janma => "Janma (its own star)",
            Star::Kshema => "Kshema (4th star)",
            Star::Utpanna => "Utpanna (5th star)",
            Star::Adhana => "Adhana (8th star)",
        }
    }
}

/// Where a nakshatra dasa starts: the star of `body` in D-`varga`, or the
/// Kshema, Utpanna or Adhana star from it. The default is the Moon's own
/// star in the rasi chart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NakStart {
    pub body: Body,
    pub varga: u32,
    pub star: Star,
}

impl Default for NakStart {
    fn default() -> Self {
        NakStart { body: Body::Planet(Planet::Moon), varga: 1, star: Star::Janma }
    }
}

impl NakStart {
    pub fn is_default(&self) -> bool {
        *self == NakStart::default()
    }

    /// The (sidereal) longitude the dasa is counted from: the body's in
    /// D-`varga`, moved on by whole stars, so that the part of the star
    /// already crossed stays the body's own.
    pub fn longitude(&self, chart: &Chart) -> f64 {
        let lon = chart.nak_varga_lon(self.body, self.varga.max(1));
        crate::norm360(lon + self.star.offset() as f64 * 360.0 / 27.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DasaLord {
    Planet(Planet),
    Rasi(Rasi),
    /// The lagna (Patyayini dasa).
    Lagna,
}

impl DasaLord {
    pub fn label(self) -> &'static str {
        match self {
            DasaLord::Planet(p) => p.abbr(),
            DasaLord::Rasi(r) => r.short(),
            DasaLord::Lagna => "As",
        }
    }
}

/// Where a list of mahadasas may stop: `min_years` after `birth_jd` and no
/// sooner than 120 years past today, so that charts of people born long ago
/// keep running into new cycles.
pub fn horizon(birth_jd: f64, min_years: f64, year_days: f64) -> f64 {
    (birth_jd + min_years * year_days).max(crate::time::now_jd_ut() + 120.0 * year_days)
}

/// Mahadasas in a repeating order from `first_start`: at least `count` of
/// them, and on until [`horizon`]. `lord(i)` gives the i-th lord and years.
pub(crate) fn repeating(
    first_start: f64,
    year_days: f64,
    count: usize,
    lord: impl Fn(usize) -> (DasaLord, f64),
) -> Vec<Period> {
    let until = horizon(first_start, 0.0, year_days);
    let mut out = Vec::with_capacity(count);
    let mut t = first_start;
    for i in 0.. {
        if i >= count && t >= until {
            break;
        }
        let (l, years) = lord(i);
        let end = t + years * year_days;
        out.push(Period { path: vec![l], start: t, end });
        t = end;
    }
    out
}

/// One period at some level (MD, AD, PD…). Times are Julian days (UT).
#[derive(Clone, Debug, PartialEq)]
pub struct Period {
    /// Lords from the mahadasa down to this period.
    pub path: Vec<DasaLord>,
    pub start: f64,
    pub end: f64,
}

impl Period {
    pub fn lord(&self) -> DasaLord {
        *self.path.last().expect("period path is never empty")
    }

    pub fn level(&self) -> usize {
        self.path.len()
    }

    /// `Me-Ra`, `Sag-Tau`
    pub fn label(&self) -> String {
        self.path.iter().map(|l| l.label()).collect::<Vec<_>>().join("-")
    }

    pub fn contains(&self, jd: f64) -> bool {
        jd >= self.start && jd < self.end
    }
}

pub const LEVEL_NAMES: [&str; 6] = ["Mahadasa", "Antardasa", "Pratyantardasa", "Sookshma", "Prana", "Deha"];

/// A dasa system: a list of mahadasas plus a rule to subdivide any period.
pub trait DasaSystem {
    fn name(&self) -> String;
    fn mahadasas(&self) -> Vec<Period>;
    fn subdivide(&self, parent: &Period) -> Vec<Period>;

    /// Extra text shown after a period's lords, e.g. Yogini dasa's yogini names.
    fn annotation(&self, _period: &Period) -> Option<String> {
        None
    }

    /// All periods at `level` (1 = mahadasas) overlapping `[from, to)`.
    fn periods_at_level(&self, level: usize, from: f64, to: f64) -> Vec<Period> {
        fn walk(sys: &(impl DasaSystem + ?Sized), p: Period, level: usize, from: f64, to: f64, out: &mut Vec<Period>) {
            if p.end <= from || p.start >= to {
                return;
            }
            if p.level() >= level {
                out.push(p);
                return;
            }
            for c in sys.subdivide(&p) {
                walk(sys, c, level, from, to, out);
            }
        }
        let mut out = Vec::new();
        for md in self.mahadasas() {
            walk(self, md, level.max(1), from, to, &mut out);
        }
        out
    }

    /// The chain of periods (MD, AD, …, down to `depth`) running at `jd`.
    fn running(&self, jd: f64, depth: usize) -> Vec<Period> {
        let mut chain = Vec::new();
        let mut current = self.mahadasas();
        while chain.len() < depth {
            let Some(p) = current.into_iter().find(|p| p.contains(jd)) else { break };
            current = self.subdivide(&p);
            chain.push(p);
        }
        chain
    }
}

#[cfg(test)]
mod tests {
    use super::conditional::{Conditional, ConditionalDasa};
    use super::{ashtottari::Ashtottari, vimshottari::Vimshottari, yogini::Yogini, *};

    fn blair() -> Chart {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/TonyBlair.jhd");
        Chart::compute(&crate::fileio::load(&path).unwrap(), crate::Settings::default()).unwrap()
    }

    /// The default start is the Moon's own star: the dasas come out as before.
    #[test]
    fn default_start_is_the_moon() {
        let c = blair();
        let s = NakStart::default();
        assert!((s.longitude(&c) - c.nak_lon(Body::Planet(Planet::Moon))).abs() < 1e-9);
        assert_eq!(Vimshottari::from_start(&c, &s).mahadasas(), Vimshottari::from_moon(&c, 0).mahadasas());
        assert_eq!(Ashtottari::from_start(&c, &s).mahadasas(), Ashtottari::from_moon(&c).mahadasas());
        assert_eq!(Yogini::from_start(&c, &s).mahadasas(), Yogini::from_moon(&c).mahadasas());
        for k in Conditional::ALL {
            assert_eq!(ConditionalDasa::from_start(&c, k, &s).mahadasas(), ConditionalDasa::new(&c, k).mahadasas());
        }
    }

    /// Kshema, Utpanna and Adhana: the lord of the 4th, 5th and 8th star from
    /// the Moon's, with the Moon's balance (16.4).
    #[test]
    fn special_stars() {
        let c = blair();
        for (star, offset) in [(Star::Kshema, 3), (Star::Utpanna, 4), (Star::Adhana, 7)] {
            let s = NakStart { star, ..NakStart::default() };
            let a = Vimshottari::from_start(&c, &s).mahadasas();
            let b = Vimshottari::from_moon(&c, offset).mahadasas();
            assert_eq!(a[0].path, b[0].path);
            assert!((a[0].start - b[0].start).abs() < 1e-6 && (a[0].end - b[0].end).abs() < 1e-6);
        }
    }

    /// Another body in a divisional chart: the star of its longitude there.
    #[test]
    fn body_in_a_varga() {
        let c = blair();
        // Mars: Ashwini in D-9 (2°08' Aries), so Ketu's dasa first.
        let s = NakStart { body: Body::Planet(Planet::Mars), varga: 9, star: Star::Janma };
        assert_eq!(Vimshottari::from_start(&c, &s).first_lord, Planet::Ketu);
        let lagna = NakStart { body: Body::Lagna, ..NakStart::default() };
        assert!((lagna.longitude(&c) - c.nak_lon(Body::Lagna)).abs() < 1e-9);
    }
}
