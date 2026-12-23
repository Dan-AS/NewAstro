//! Yogini dasa: a 36-year nakshatra dasa of eight yoginis, each ruled by a
//! planet (`yogini_Book_2018.pdf`, chapter II).

use super::{DasaLord, DasaSystem, Period};
use crate::chart::Chart;
use crate::nakshatra::NakshatraInfo;
use crate::types::Planet;

/// Table II-1: yoginis in order, their lords and dasa lengths in years.
pub const YOGINIS: [(&str, Planet, f64); 8] = [
    ("Mangala", Planet::Moon, 1.0),
    ("Pingala", Planet::Sun, 2.0),
    ("Dhanya", Planet::Jupiter, 3.0),
    ("Bhramari", Planet::Mars, 4.0),
    ("Bhadrika", Planet::Mercury, 5.0),
    ("Ulka", Planet::Saturn, 6.0),
    ("Siddha", Planet::Venus, 7.0),
    ("Sankata", Planet::Rahu, 8.0),
];

const CYCLE_YEARS: f64 = 36.0;

/// Yogini ruled by `p` (each planet rules exactly one).
pub fn yogini_of(p: Planet) -> Option<&'static str> {
    YOGINIS.iter().find(|y| y.1 == p).map(|y| y.0)
}

fn index_of(p: Planet) -> usize {
    YOGINIS.iter().position(|y| y.1 == p).unwrap_or(0)
}

#[derive(Clone, Debug)]
pub struct Yogini {
    /// Index into [`YOGINIS`] of the first mahadasa, and its (virtual) start
    /// before birth.
    pub first: usize,
    pub first_start: f64,
    pub year_days: f64,
    /// Number of mahadasas to generate (32 = four 36-year cycles).
    pub count: usize,
}

impl Yogini {
    pub fn from_moon(chart: &Chart) -> Yogini {
        Self::from_longitude(
            chart.nak_lon(crate::chart::Body::Planet(Planet::Moon)),
            chart.jd_ut,
            chart.settings.dasa_year_days,
        )
    }

    /// Dasa from `start` (a body's star in a divisional chart, or a star
    /// counted from it) instead of the Moon.
    pub fn from_start(chart: &Chart, start: &super::NakStart) -> Yogini {
        Self::from_longitude(start.longitude(chart), chart.jd_ut, chart.settings.dasa_year_days)
    }

    /// The Moon's nakshatra number (Ashwini = 1) plus 3, divided by 8: the
    /// remainder gives the yogini (1 = Mangala … 0 = Sankata). The part of the
    /// nakshatra already crossed is the part of that dasa already over.
    pub fn from_longitude(lon: f64, birth_jd: f64, year_days: f64) -> Yogini {
        let n = NakshatraInfo::of(lon);
        let first = (n.index + 1 + 3 + 7) % 8;
        let elapsed = n.fraction * YOGINIS[first].2;
        Yogini { first, first_start: birth_jd - elapsed * year_days, year_days, count: 32 }
    }
}

impl DasaSystem for Yogini {
    fn name(&self) -> String {
        "Yogini".into()
    }

    fn mahadasas(&self) -> Vec<Period> {
        super::repeating(self.first_start, self.year_days, self.count, |i| {
            let (_, p, years) = YOGINIS[(self.first + i) % 8];
            (DasaLord::Planet(p), years)
        })
    }

    /// All eight yoginis in order from the period's own, in proportion to
    /// their dasa lengths.
    fn subdivide(&self, parent: &Period) -> Vec<Period> {
        let DasaLord::Planet(lord) = parent.lord() else { return vec![] };
        let len = parent.end - parent.start;
        let start = index_of(lord);
        let mut t = parent.start;
        (0..8)
            .map(|i| {
                let (_, p, years) = YOGINIS[(start + i) % 8];
                let end = t + len * years / CYCLE_YEARS;
                let mut path = parent.path.clone();
                path.push(DasaLord::Planet(p));
                let period = Period { path, start: t, end };
                t = end;
                period
            })
            .collect()
    }

    /// `(Pingala-Ulka)`: the yoginis behind the planets of a period.
    fn annotation(&self, period: &Period) -> Option<String> {
        let names: Vec<&str> = period
            .path
            .iter()
            .filter_map(|l| match l {
                DasaLord::Planet(p) => yogini_of(*p),
                DasaLord::Rasi(_) | DasaLord::Lagna => None,
            })
            .collect();
        Some(format!("({})", names.join("-")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_ii_1_adds_up() {
        assert_eq!(YOGINIS.iter().map(|y| y.2).sum::<f64>(), CYCLE_YEARS);
    }

    /// The book's example: Moon in Poorvashadha (nakshatra 20) runs Siddha.
    #[test]
    fn poorvashadha_runs_siddha() {
        let lon = 19.5 * 360.0 / 27.0;
        assert_eq!(YOGINIS[Yogini::from_longitude(lon, 0.0, 1.0).first].0, "Siddha");
        // Revati (27): 30 mod 8 = 6, Ulka; Ashwini (1): 4, Bhramari.
        assert_eq!(YOGINIS[Yogini::from_longitude(359.0, 0.0, 1.0).first].0, "Ulka");
        assert_eq!(YOGINIS[Yogini::from_longitude(1.0, 0.0, 1.0).first].0, "Bhramari");
    }
}
