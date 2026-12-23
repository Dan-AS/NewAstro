//! Patyayini dasa (30.3), for Tajaka charts. Lagna and the seven planets in
//! the order of their degrees within their signs ("krisamsas"); each dasa
//! is in proportion to its patyamsa (its krisamsa less the one before it),
//! and the eight together make one year. Antardasas start with the dasa's
//! own lord and go on in the same order and proportions.
//!
//! In dasa time the cycle is one year of `year_days`; it is meant to be
//! compressed onto the Sun's year (see [`crate::tajaka::sun_compression`]).

use super::{DasaLord, DasaSystem, Period};
use crate::chart::Chart;
use crate::types::Planet;

#[derive(Clone, Debug)]
pub struct Patyayini {
    /// Lords in dasa order with their share of the year.
    pub shares: Vec<(DasaLord, f64)>,
    pub start: f64,
    pub year_days: f64,
}

impl Patyayini {
    pub fn new(chart: &Chart) -> Patyayini {
        let mut k: Vec<(DasaLord, f64)> = Planet::ALL[..7]
            .iter()
            .map(|&p| (DasaLord::Planet(p), chart.pos(p).lon.rem_euclid(30.0)))
            .chain(std::iter::once((DasaLord::Lagna, chart.lagna.rem_euclid(30.0))))
            .collect();
        k.sort_by(|a, b| a.1.total_cmp(&b.1));
        // The patyamsas add up to the largest krisamsa.
        let total = k.last().map_or(1.0, |l| l.1).max(1e-9);
        let mut prev = 0.0;
        let shares = k
            .into_iter()
            .map(|(lord, kri)| {
                let share = (kri - prev) / total;
                prev = kri;
                (lord, share)
            })
            .collect();
        Patyayini { shares, start: chart.jd_ut, year_days: chart.settings.dasa_year_days }
    }

    fn share(&self, lord: DasaLord) -> f64 {
        self.shares.iter().find(|s| s.0 == lord).map_or(0.0, |s| s.1)
    }
}

impl DasaSystem for Patyayini {
    fn name(&self) -> String {
        "Patyayini".into()
    }

    /// Three years' worth (the dasas repeat each year).
    fn mahadasas(&self) -> Vec<Period> {
        let mut out = Vec::new();
        let mut t = self.start;
        for _ in 0..3 {
            for &(lord, share) in &self.shares {
                let end = t + share * self.year_days;
                out.push(Period { path: vec![lord], start: t, end });
                t = end;
            }
        }
        out
    }

    fn subdivide(&self, parent: &Period) -> Vec<Period> {
        let lord = parent.lord();
        let Some(i) = self.shares.iter().position(|s| s.0 == lord) else { return vec![] };
        let n = self.shares.len();
        let len = parent.end - parent.start;
        let mut t = parent.start;
        (0..n)
            .map(|j| {
                let l = self.shares[(i + j) % n].0;
                let end = t + len * self.share(l);
                let mut path = parent.path.clone();
                path.push(l);
                let p = Period { path, start: t, end };
                t = end;
                p
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    /// Table 75's shares (Example 122): Venus 1°38', Mercury 4°47', Moon
    /// 4°49', Saturn 6°30', Lagna 7°14', Jupiter 10°59', Sun 17°5', Mars 23°53'.
    #[test]
    fn table_75() {
        let dm = |d: f64, m: f64| d + m / 60.0;
        let kri = [
            dm(1.0, 38.0),
            dm(4.0, 47.0),
            dm(4.0, 49.0),
            dm(6.0, 30.0),
            dm(7.0, 14.0),
            dm(10.0, 59.0),
            dm(17.0, 5.0),
            dm(23.0, 53.0),
        ];
        let total = kri[7];
        let mut prev = 0.0;
        let shares: Vec<f64> = kri
            .iter()
            .map(|&k| {
                let s = (k - prev) / total;
                prev = k;
                s
            })
            .collect();
        let book = [0.0684, 0.1319, 0.0014, 0.0705, 0.0307, 0.1570, 0.2554, 0.2847];
        for (s, b) in shares.iter().zip(book) {
            assert!((s - b).abs() < 0.0001, "{s} vs {b}");
        }
    }
}
