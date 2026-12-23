//! Vimshottari dasa (chapter 16).

use super::{DasaLord, DasaSystem, Period};
use crate::chart::Chart;
use crate::nakshatra::{vimshottari_pos, NakshatraInfo, VIMSHOTTARI_ORDER};
use crate::types::Planet;

#[derive(Clone, Debug)]
pub struct Vimshottari {
    /// First mahadasa lord and its (virtual) start before birth.
    pub first_lord: Planet,
    pub first_start: f64,
    pub year_days: f64,
    /// Least number of mahadasas to generate (9 = one 120-year cycle); more
    /// follow up to [`super::horizon`].
    pub count: usize,
}

impl Vimshottari {
    /// Dasa from the Moon's nakshatra. `star_offset` 0 = janma nakshatra; 3, 4, 7
    /// give the 4th, 5th and 8th star variations of section 16.4.
    pub fn from_moon(chart: &Chart, star_offset: usize) -> Vimshottari {
        let moon = chart.nak_lon(crate::chart::Body::Planet(Planet::Moon));
        Self::from_longitude(moon, chart.jd_ut, chart.settings.dasa_year_days, star_offset)
    }

    /// Dasa from `start` (a body's star in a divisional chart, or a star
    /// counted from it).
    pub fn from_start(chart: &Chart, start: &super::NakStart) -> Vimshottari {
        Self::from_longitude(start.longitude(chart), chart.jd_ut, chart.settings.dasa_year_days, 0)
    }

    pub fn from_longitude(lon: f64, birth_jd: f64, year_days: f64, star_offset: usize) -> Vimshottari {
        let n = NakshatraInfo::of(lon);
        let lord = VIMSHOTTARI_ORDER[(n.index + star_offset) % 9];
        let elapsed_years = n.fraction * lord.vimshottari_years();
        Vimshottari { first_lord: lord, first_start: birth_jd - elapsed_years * year_days, year_days, count: 18 }
    }

    fn sequence_from(p: Planet) -> impl Iterator<Item = Planet> {
        let start = vimshottari_pos(p);
        (0..9).map(move |i| VIMSHOTTARI_ORDER[(start + i) % 9])
    }
}

impl DasaSystem for Vimshottari {
    fn name(&self) -> String {
        "Vimshottari".into()
    }

    fn mahadasas(&self) -> Vec<Period> {
        let start = vimshottari_pos(self.first_lord);
        super::repeating(self.first_start, self.year_days, self.count, |i| {
            let p = VIMSHOTTARI_ORDER[(start + i) % 9];
            (DasaLord::Planet(p), p.vimshottari_years())
        })
    }

    fn subdivide(&self, parent: &Period) -> Vec<Period> {
        let DasaLord::Planet(lord) = parent.lord() else { return vec![] };
        let len = parent.end - parent.start;
        let mut t = parent.start;
        Self::sequence_from(lord)
            .map(|p| {
                let end = t + len * p.vimshottari_years() / 120.0;
                let mut path = parent.path.clone();
                path.push(DasaLord::Planet(p));
                let period = Period { path, start: t, end };
                t = end;
                period
            })
            .collect()
    }
}
