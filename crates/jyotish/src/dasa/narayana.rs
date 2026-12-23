//! Narayana dasa (chapter 18).

use super::{DasaLord, DasaSystem, Period};
use crate::chart::Chart;
use crate::strength::Positions;
use crate::types::{Modality, Planet, Rasi};
use crate::varga;

#[derive(Clone, Debug)]
pub struct Narayana {
    pub positions: Positions,
    /// Sign treated as lagna: the real lagna for D-1; for other vargas see [`Narayana::new`].
    pub lagna: Rasi,
    /// Stronger of `lagna` and the 7th from it.
    pub seed: Rasi,
    pub sequence: [Rasi; 12],
    /// First-cycle years of each rasi (indexed by rasi).
    pub years: [i32; 12],
    pub birth_jd: f64,
    pub year_days: f64,
    /// Divisional chart this dasa was computed for.
    pub varga: u32,
}

impl Narayana {
    /// Narayana dasa of divisional chart D-`n` (D-1 = rasi chart).
    ///
    /// For a varga (18.5) the varga's own lagna is ignored: the seed house of
    /// D-n is the n-th house of the rasi chart (counting past 12 again), and
    /// the sign its lord occupies in D-n is used as lagna. Everything else
    /// follows the rasi chart rules within D-n. For Sc/Aq the stronger lord is
    /// judged in D-n, as Jagannatha Hora does (the book does not say; Blair's
    /// D-7 needs it).
    pub fn new(chart: &Chart, n: u32) -> Narayana {
        Narayana::with_lagna(chart, n, chart.lagna_rasi())
    }

    /// Narayana dasa taking `rasi_lagna` as the rasi chart's lagna (Varsha
    /// Narayana dasa uses the muntha, 30.5).
    pub fn with_lagna(chart: &Chart, n: u32, rasi_lagna: Rasi) -> Narayana {
        let positions = Positions::from_chart(chart, n);
        let lagna = if n == 1 {
            rasi_lagna
        } else {
            let house = rasi_lagna.nth(((varga::divisions(n) as i32 - 1) % 12) + 1);
            let lord = positions.stronger_lord(house, None);
            positions.rasi_of(lord)
        };
        let seed = positions.stronger_rasi(lagna, lagna.nth(7));
        let sequence = progression(&positions, seed);
        let years = std::array::from_fn(|i| dasa_years(&positions, Rasi(i as u8)));
        Narayana {
            positions,
            lagna,
            seed,
            sequence,
            years,
            birth_jd: chart.jd_ut,
            year_days: chart.settings.rasi_dasa_year_days,
            varga: n,
        }
    }

    /// Stronger lords of Aquarius (Saturn/Rahu) and Scorpio (Mars/Ketu) in
    /// this dasa's chart, as used for the dasa lengths.
    pub fn stronger_lords(&self) -> (Planet, Planet) {
        (dasa_lord(&self.positions, Rasi(10)), dasa_lord(&self.positions, Rasi(7)))
    }
}

/// Count from `r` to the rasi of `lord`, forward for odd-footed rasis and backward
/// for even-footed ones, minus one; 0 becomes 12; ±1 for exalted/debilitated lord.
fn years_with_lord(pos: &Positions, r: Rasi, lord: Planet) -> i32 {
    let lr = pos.rasi_of(lord);
    let count = if r.is_odd_footed() { r.count_to(lr) } else { r.count_back_to(lr) };
    let mut years = count - 1;
    if years == 0 {
        years = 12;
    }
    if lord.exaltation().map(|e| e.0) == Some(lr) {
        years += 1;
    } else if lord.debilitation() == Some(lr) {
        years -= 1;
    }
    years
}

pub fn dasa_years(pos: &Positions, r: Rasi) -> i32 {
    years_with_lord(pos, r, dasa_lord(pos, r))
}

/// Lord of `r` used for its dasa length: the stronger one for Sc and Aq (a
/// final tie goes to the planet giving the longer dasa).
fn dasa_lord(pos: &Positions, r: Rasi) -> Planet {
    let tie = |p: Planet| years_with_lord(pos, r, p);
    pos.stronger_lord(r, Some(&tie))
}

/// Order of dasas from a seed rasi (18.2.1 and Table 40).
pub fn progression(pos: &Positions, seed: Rasi) -> [Rasi; 12] {
    let mut forward = seed.nth(9).is_odd_footed();
    let mut modality = seed.modality();
    if pos.rasi_of(Planet::Saturn) == seed {
        forward = true;
        modality = Modality::Movable;
    }
    if pos.rasi_of(Planet::Ketu) == seed {
        forward = !forward;
    }
    let step = |r: Rasi, n: i32| if forward { r.nth(n) } else { r.nth_back(n) };
    let mut out = [seed; 12];
    match modality {
        Modality::Movable => {
            for i in 1..12 {
                out[i] = step(out[i - 1], 2);
            }
        }
        Modality::Fixed => {
            for i in 1..12 {
                out[i] = step(out[i - 1], 6);
            }
        }
        Modality::Dual => {
            let mut i = 0;
            for k in [1, 10, 7, 4] {
                let base = step(seed, k);
                for t in [1, 5, 9] {
                    out[i] = step(base, t);
                    i += 1;
                }
            }
        }
    }
    out
}

impl DasaSystem for Narayana {
    fn name(&self) -> String {
        if self.varga == 1 {
            "Narayana".into()
        } else {
            format!("Narayana ({})", varga::short_name(self.varga))
        }
    }

    fn mahadasas(&self) -> Vec<Period> {
        let mut out = Vec::new();
        let mut t = self.birth_jd;
        // Odd cycles use the computed years, even cycles 12 minus them. Dasas
        // of 0 years are listed (as in the book's examples and JH) but take no time.
        let until = super::horizon(self.birth_jd, 0.0, self.year_days);
        for cycle in 0.. {
            if cycle >= 3 && t >= until {
                break;
            }
            for &r in &self.sequence {
                let y = self.years[r.idx()];
                let y = (if cycle % 2 == 0 { y } else { 12 - y }).max(0);
                let end = t + y as f64 * self.year_days;
                out.push(Period { path: vec![DasaLord::Rasi(r)], start: t, end });
                t = end;
            }
        }
        out
    }

    /// Twelve equal antardasas (18.3), applied recursively for deeper levels.
    /// They start from the rasi holding the lord of the stronger of the dasa rasi
    /// and its 7th, going forward from an odd rasi and backward from an even one;
    /// Saturn in the antardasa seed makes it forward and Ketu there reverses it.
    fn subdivide(&self, parent: &Period) -> Vec<Period> {
        antardasas(&self.positions, parent)
    }
}

/// Narayana dasa's antardasas (18.3), also used by other rasi dasas.
pub fn antardasas(pos: &Positions, parent: &Period) -> Vec<Period> {
    let DasaLord::Rasi(r) = parent.lord() else { return vec![] };
    let ad_seed = pos.stronger_rasi(r, r.nth(7));
    let lord = pos.stronger_lord(ad_seed, None);
    let start = pos.rasi_of(lord);
    let mut forward = start.is_odd();
    if pos.rasi_of(Planet::Saturn) == ad_seed {
        forward = true;
    }
    if pos.rasi_of(Planet::Ketu) == ad_seed {
        forward = !forward;
    }
    twelve_parts(parent, start, forward)
}

/// Twelve equal sub-periods of the signs from `start`, forward or backward.
pub fn twelve_parts(parent: &Period, start: Rasi, forward: bool) -> Vec<Period> {
    let len = (parent.end - parent.start) / 12.0;
    (0..12)
        .map(|i| {
            let rasi = if forward { start.nth(i + 1) } else { start.nth_back(i + 1) };
            let mut path = parent.path.clone();
            path.push(DasaLord::Rasi(rasi));
            let s = parent.start + len * i as f64;
            Period { path, start: s, end: s + len }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_positions() -> Positions {
        // Park everything in Gemini so no exceptions trigger for the seeds tested.
        Positions { rasi: [Rasi(2); 9], deg: [10.0; 9] }
    }

    fn names(seq: [Rasi; 12]) -> Vec<&'static str> {
        seq.iter().map(|r| r.abbr()).collect()
    }

    #[test]
    fn table_40_normal() {
        let pos = empty_positions();
        assert_eq!(
            names(progression(&pos, Rasi(7))),
            ["Sc", "Ge", "Cp", "Le", "Pi", "Li", "Ta", "Sg", "Cn", "Aq", "Vi", "Ar"]
        );
        assert_eq!(
            names(progression(&pos, Rasi(11))),
            ["Pi", "Cn", "Sc", "Sg", "Ar", "Le", "Vi", "Cp", "Ta", "Ge", "Li", "Aq"]
        );
        assert_eq!(
            names(progression(&pos, Rasi(9))),
            ["Cp", "Sg", "Sc", "Li", "Vi", "Le", "Cn", "Ge", "Ta", "Ar", "Pi", "Aq"]
        );
    }

    #[test]
    fn table_40_exceptions() {
        let mut pos = empty_positions();
        pos.rasi[Planet::Ketu.idx()] = Rasi(7);
        assert_eq!(names(progression(&pos, Rasi(7)))[..6], ["Sc", "Ar", "Vi", "Aq", "Cn", "Sg"]);
        pos.rasi[Planet::Ketu.idx()] = Rasi(11);
        assert_eq!(names(progression(&pos, Rasi(11)))[..6], ["Pi", "Sc", "Cn", "Ge", "Aq", "Li"]);
        pos.rasi[Planet::Ketu.idx()] = Rasi(2);
        pos.rasi[Planet::Saturn.idx()] = Rasi(7);
        assert_eq!(names(progression(&pos, Rasi(7)))[..4], ["Sc", "Sg", "Cp", "Aq"]);
    }
}
