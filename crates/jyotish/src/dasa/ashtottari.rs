//! Ashtottari dasa (chapter 17): a 108-year nakshatra dasa of the Sun to
//! Saturn and Rahu, from the Moon's position in eight unequal arcs.

use super::{DasaLord, DasaSystem, Period};
use crate::chart::Chart;
use crate::types::Planet;

/// Table 39: dasa lords in order, the number of nakshatras in each one's arc
/// (the arcs run on from Ardra, 66°40'), and the dasa length in years.
pub const ASHTOTTARI: [(Planet, u32, f64); 8] = [
    (Planet::Sun, 4, 6.0),
    (Planet::Moon, 3, 15.0),
    (Planet::Mars, 4, 8.0),
    (Planet::Mercury, 3, 17.0),
    (Planet::Saturn, 3, 10.0),
    (Planet::Jupiter, 3, 19.0),
    (Planet::Rahu, 4, 12.0),
    (Planet::Venus, 3, 21.0),
];

/// Start of the Sun's arc (the beginning of Ardra).
const ARC_START: f64 = 5.0 * NAKSHATRA;
const NAKSHATRA: f64 = 360.0 / 27.0;
const TOTAL_YEARS: f64 = 108.0;

#[derive(Clone, Debug)]
pub struct Ashtottari {
    /// Index into [`ASHTOTTARI`] of the first mahadasa, and its (virtual)
    /// start before birth.
    pub first: usize,
    pub first_start: f64,
    pub year_days: f64,
    /// Number of mahadasas to generate (16 = two 108-year cycles).
    pub count: usize,
    /// Tithi Ashtottari (first dasa from the birth tithi).
    pub tithi: bool,
}

impl Ashtottari {
    /// Dasa from the Moon's longitude (17.2.1): the arc holding the Moon gives
    /// the first lord, and the part of the arc already crossed is the part of
    /// that dasa already over at birth.
    pub fn from_moon(chart: &Chart) -> Ashtottari {
        Self::from_longitude(
            chart.nak_lon(crate::chart::Body::Planet(Planet::Moon)),
            chart.jd_ut,
            chart.settings.dasa_year_days,
        )
    }

    /// Dasa from `start` (a body's star in a divisional chart, or a star
    /// counted from it) instead of the Moon.
    pub fn from_start(chart: &Chart, start: &super::NakStart) -> Ashtottari {
        Self::from_longitude(start.longitude(chart), chart.jd_ut, chart.settings.dasa_year_days)
    }

    pub fn from_longitude(lon: f64, birth_jd: f64, year_days: f64) -> Ashtottari {
        let mut x = crate::norm360(lon - ARC_START);
        let mut first = 0;
        for (i, (_, naks, _)) in ASHTOTTARI.iter().enumerate() {
            let arc = *naks as f64 * NAKSHATRA;
            if x < arc || i == ASHTOTTARI.len() - 1 {
                first = i;
                break;
            }
            x -= arc;
        }
        let (_, naks, years) = ASHTOTTARI[first];
        let elapsed = x / (naks as f64 * NAKSHATRA) * years;
        Ashtottari { first, first_start: birth_jd - elapsed * year_days, year_days, count: 16, tithi: false }
    }

    /// Tithi Ashtottari (Sanjay Rath, *Vimsottari & Udu Dasas*, 7.5): the
    /// lord of the birth tithi gives the first dasa, and the part of the
    /// tithi already elapsed is the part of that dasa already over. Otherwise
    /// as Ashtottari, except that (as in Jagannatha Hora) antardasas start
    /// from the next lord, as the book has it.
    pub fn from_tithi(chart: &Chart) -> Ashtottari {
        Self::from_tithi_in(chart, 1)
    }

    /// Tithi Ashtottari from the "tithi" of D-`varga`: the Moon-Sun angle in
    /// that divisional chart ([`crate::panchanga::varga_tithi`]).
    pub fn from_tithi_in(chart: &Chart, varga: u32) -> Ashtottari {
        let (t, elapsed) = crate::panchanga::varga_tithi(chart, varga);
        let first = index_of(crate::panchanga::tithi_lord(t));
        let years = ASHTOTTARI[first].2;
        let year_days = chart.settings.dasa_year_days;
        Ashtottari { first, first_start: chart.jd_ut - elapsed * years * year_days, year_days, count: 16, tithi: true }
    }
}

fn index_of(p: Planet) -> usize {
    ASHTOTTARI.iter().position(|(q, _, _)| *q == p).unwrap_or(0)
}

impl DasaSystem for Ashtottari {
    fn name(&self) -> String {
        if self.tithi { "Tithi Ashtottari" } else { "Ashtottari" }.into()
    }

    fn mahadasas(&self) -> Vec<Period> {
        super::repeating(self.first_start, self.year_days, self.count, |i| {
            let (p, _, years) = ASHTOTTARI[(self.first + i) % 8];
            (DasaLord::Planet(p), years)
        })
    }

    /// Eight sub-periods in proportion to the dasa lengths, in table order.
    /// For Ashtottari, Jagannatha Hora starts them from the period's own lord;
    /// the book (17.2.2), and JH's Tithi Ashtottari, start from the next one
    /// and end with the lord.
    fn subdivide(&self, parent: &Period) -> Vec<Period> {
        let DasaLord::Planet(lord) = parent.lord() else { return vec![] };
        let len = parent.end - parent.start;
        let start = index_of(lord) + usize::from(self.tithi);
        let mut t = parent.start;
        (0..8)
            .map(|i| {
                let (p, _, years) = ASHTOTTARI[(start + i) % 8];
                let end = t + len * years / TOTAL_YEARS;
                let mut path = parent.path.clone();
                path.push(DasaLord::Planet(p));
                let period = Period { path, start: t, end };
                t = end;
                period
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_39_adds_up() {
        assert_eq!(ASHTOTTARI.iter().map(|a| a.1).sum::<u32>(), 27);
        assert_eq!(ASHTOTTARI.iter().map(|a| a.2).sum::<f64>(), TOTAL_YEARS);
    }

    /// Example 59: Moon at 24° Leo runs Moon dasa with 6 of 15 years left.
    #[test]
    fn example_59() {
        let a = Ashtottari::from_longitude(144.0, 0.0, 1.0);
        assert_eq!(ASHTOTTARI[a.first].0, Planet::Moon);
        let md = &a.mahadasas()[0];
        assert!((md.end - 6.0).abs() < 1e-9, "{}", md.end);
    }

    /// The book's note: Moon at 10° Aries and at 20° Pisces are both in Rahu's arc.
    #[test]
    fn rahu_arc_wraps() {
        let a = Ashtottari::from_longitude(10.0, 0.0, 1.0);
        assert_eq!(ASHTOTTARI[a.first].0, Planet::Rahu);
        assert!((a.mahadasas()[0].end - 12.0 * (16.0 + 2.0 / 3.0) / (160.0 / 3.0)).abs() < 1e-9);
        let b = Ashtottari::from_longitude(350.0, 0.0, 1.0);
        assert_eq!(ASHTOTTARI[b.first].0, Planet::Rahu);
        assert!((b.mahadasas()[0].end - 12.0 * (36.0 + 2.0 / 3.0) / (160.0 / 3.0)).abs() < 1e-9);
    }
}
