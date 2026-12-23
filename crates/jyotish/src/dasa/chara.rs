//! Chara dasa as taught by K.N. Rao (V.P. Goel, *Predicting Through Jaimini
//! Astrology*, chapter 3, method 1).

use super::{DasaLord, DasaSystem, Period};
use crate::chart::Chart;
use crate::types::{Planet, Rasi};

/// Signs of the direct (savya) group: Aries-Gemini and Libra-Sagittarius.
fn is_direct(r: Rasi) -> bool {
    matches!(r.0, 0..=2 | 6..=8)
}

/// The 12 signs from `start`, forward or backward as the 9th sign from it
/// is in the direct or indirect group.
fn order_from(start: Rasi) -> [Rasi; 12] {
    let forward = is_direct(start.nth(9));
    std::array::from_fn(|i| if forward { start.nth(i as i32 + 1) } else { start.nth_back(i as i32 + 1) })
}

#[derive(Clone, Debug)]
pub struct CharaKnRao {
    pub sequence: [Rasi; 12],
    /// Years of each sign's dasa (indexed by rasi).
    pub years: [i32; 12],
    pub birth_jd: f64,
    pub year_days: f64,
}

impl CharaKnRao {
    pub fn new(chart: &Chart) -> CharaKnRao {
        let rasi_of = |p: Planet| chart.rasi(p);
        // Planets sharing a sign with `p` (its "association").
        let company = |p: Planet| Planet::GRAHAS.iter().filter(|&&q| q != p && rasi_of(q) == rasi_of(p)).count();
        let count = |from: Rasi, to: Rasi| {
            if is_direct(from) {
                from.count_to(to)
            } else {
                from.count_back_to(to)
            }
        };
        let years = std::array::from_fn(|i| {
            let r = Rasi(i as u8);
            // Scorpio (Mars/Ketu) and Aquarius (Saturn/Rahu) have two lords.
            let (a, b) = match r.0 {
                7 => (Planet::Mars, Planet::Ketu),
                10 => (Planet::Saturn, Planet::Rahu),
                _ => (r.lord(), r.lord()),
            };
            let target = if a == b {
                rasi_of(a)
            } else {
                let (ra, rb) = (rasi_of(a), rasi_of(b));
                match (ra == r, rb == r) {
                    (true, true) => r,
                    (true, false) => rb,
                    (false, true) => ra,
                    // Elsewhere: together, or the stronger: more planets in
                    // its sign, then the higher degree.
                    (false, false) if ra == rb => ra,
                    (false, false) => {
                        let key = |p: Planet| (company(p), chart.pos(p).deg_in_rasi());
                        let (ka, kb) = (key(a), key(b));
                        if ka.0 != kb.0 {
                            if ka.0 > kb.0 {
                                ra
                            } else {
                                rb
                            }
                        } else if ka.1 >= kb.1 {
                            ra
                        } else {
                            rb
                        }
                    }
                }
            };
            if target == r {
                12
            } else {
                count(r, target) - 1
            }
        });
        CharaKnRao {
            sequence: order_from(chart.lagna_rasi()),
            years,
            birth_jd: chart.jd_ut,
            year_days: chart.settings.rasi_dasa_year_days,
        }
    }
}

impl DasaSystem for CharaKnRao {
    fn name(&self) -> String {
        "Chara (K.N. Rao)".into()
    }

    /// The 12 signs in order, repeated with the same years.
    fn mahadasas(&self) -> Vec<Period> {
        let mut out = Vec::new();
        let mut t = self.birth_jd;
        let until = super::horizon(self.birth_jd, 150.0, self.year_days);
        while out.len() < 12 || t < until {
            for &r in &self.sequence {
                let end = t + self.years[r.idx()] as f64 * self.year_days;
                out.push(Period { path: vec![DasaLord::Rasi(r)], start: t, end });
                t = end;
            }
        }
        out
    }

    /// Twelve equal parts: the dasa sign's own order, from the sign after it,
    /// ending with the sign itself.
    fn subdivide(&self, parent: &Period) -> Vec<Period> {
        let DasaLord::Rasi(r) = parent.lord() else { return vec![] };
        let order = order_from(r);
        let len = (parent.end - parent.start) / 12.0;
        (0..12)
            .map(|i| {
                let mut path = parent.path.clone();
                path.push(DasaLord::Rasi(order[(i + 1) % 12]));
                let s = parent.start + len * i as f64;
                Period { path, start: s, end: s + len }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(seq: [Rasi; 12]) -> Vec<&'static str> {
        seq.iter().map(|r| r.abbr()).collect()
    }

    /// The book's "Chara dasha order" table.
    #[test]
    fn dasa_order_table() {
        assert_eq!(names(order_from(Rasi(0)))[..4], ["Ar", "Ta", "Ge", "Cn"]);
        assert_eq!(names(order_from(Rasi(1)))[..4], ["Ta", "Ar", "Pi", "Aq"]);
        assert_eq!(names(order_from(Rasi(4)))[..4], ["Le", "Vi", "Li", "Sc"]);
        assert_eq!(names(order_from(Rasi(7)))[..4], ["Sc", "Li", "Vi", "Le"]);
        assert_eq!(names(order_from(Rasi(10)))[..4], ["Aq", "Pi", "Ar", "Ta"]);
        assert_eq!(names(order_from(Rasi(9)))[..4], ["Cp", "Sg", "Sc", "Li"]);
    }
}
