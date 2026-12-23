//! Simple strengths used to pick co-lords, dasa seeds etc. (chapter 15.5).

use crate::chart::Chart;
use crate::types::{Modality, Planet, Rasi};
use crate::varga;

/// Rasi and advancement-in-rasi of the nine grahas in some divisional chart.
#[derive(Clone, Debug)]
pub struct Positions {
    pub rasi: [Rasi; 9],
    /// Degrees within the rasi (for nodes this is still measured from the start).
    pub deg: [f64; 9],
}

impl Positions {
    /// Positions in divisional chart D-`n` (D-1 = rasi chart).
    pub fn from_chart(chart: &Chart, n: u32) -> Positions {
        let mut rasi = [Rasi(0); 9];
        let mut deg = [0.0; 9];
        for p in Planet::GRAHAS {
            let lon = chart.pos(p).lon;
            rasi[p.idx()] = varga::varga_rasi(lon, n);
            deg[p.idx()] = varga::varga_degree(lon, n);
        }
        Positions { rasi, deg }
    }

    pub fn rasi_of(&self, p: Planet) -> Rasi {
        self.rasi[p.idx()]
    }

    /// Advancement used in strength tie-breaks (nodes measured from the end).
    pub fn advancement(&self, p: Planet) -> f64 {
        let d = self.deg[p.idx()];
        if p.is_node() {
            30.0 - d
        } else {
            d
        }
    }

    pub fn occupants(&self, r: Rasi) -> Vec<Planet> {
        Planet::GRAHAS.iter().copied().filter(|p| self.rasi_of(*p) == r).collect()
    }

    /// Lords of a rasi (two for Sc and Aq).
    pub fn lords(r: Rasi) -> Vec<Planet> {
        let mut v = vec![r.lord()];
        v.extend(r.co_lord());
        v
    }

    /// Does planet `p` occupy or aspect (rasi drishti) rasi `r`?
    pub fn influences(&self, p: Planet, r: Rasi) -> bool {
        let pr = self.rasi_of(p);
        pr == r || pr.aspects(r)
    }

    fn is_exalted(&self, p: Planet) -> bool {
        p.exaltation().map(|e| e.0) == Some(self.rasi_of(p))
    }

    /// Stronger of the two lords of Scorpio or Aquarius (15.5.1). For other rasis
    /// this is simply the lord. `dasa_years` breaks a final tie for dasa purposes
    /// (pick the planet giving the longer dasa); otherwise advancement decides.
    pub fn stronger_lord(&self, r: Rasi, dasa_years: Option<&dyn Fn(Planet) -> i32>) -> Planet {
        let a = r.lord();
        let Some(b) = r.co_lord() else { return a };
        let (a_in, b_in) = (self.rasi_of(a) == r, self.rasi_of(b) == r);
        // Basic rule: if one co-lord occupies the rasi, take the other.
        if a_in && !b_in {
            return b;
        }
        if b_in && !a_in {
            return a;
        }
        match self.compare_planets(a, b) {
            std::cmp::Ordering::Greater => a,
            std::cmp::Ordering::Less => b,
            std::cmp::Ordering::Equal => {
                if let Some(f) = dasa_years {
                    let (ya, yb) = (f(a), f(b));
                    if ya != yb {
                        return if ya > yb { a } else { b };
                    }
                }
                if self.advancement(a) >= self.advancement(b) {
                    a
                } else {
                    b
                }
            }
        }
    }

    /// Compare two planets by rules (1)-(4) of 15.5.1.
    pub fn compare_planets(&self, a: Planet, b: Planet) -> std::cmp::Ordering {
        let conj = |p: Planet| self.occupants(self.rasi_of(p)).len();
        let ord = conj(a).cmp(&conj(b));
        if ord.is_ne() {
            return ord;
        }
        let infl = |p: Planet| {
            let r = self.rasi_of(p);
            let mut helpers = vec![Planet::Jupiter, Planet::Mercury];
            helpers.extend(Self::lords(r));
            helpers.sort();
            helpers.dedup();
            helpers.into_iter().filter(|&h| h != p && self.influences(h, r)).count()
        };
        let ord = infl(a).cmp(&infl(b));
        if ord.is_ne() {
            return ord;
        }
        let ord = self.is_exalted(a).cmp(&self.is_exalted(b));
        if ord.is_ne() {
            return ord;
        }
        modality_strength(self.rasi_of(a)).cmp(&modality_strength(self.rasi_of(b)))
    }

    /// Compare the strengths of two rasis (15.5.2), rules (1)-(6).
    pub fn compare_rasis(&self, a: Rasi, b: Rasi) -> std::cmp::Ordering {
        let ord = self.occupants(a).len().cmp(&self.occupants(b).len());
        if ord.is_ne() {
            return ord;
        }
        let infl = |r: Rasi| {
            let mut helpers = vec![Planet::Jupiter, Planet::Mercury];
            helpers.extend(Self::lords(r));
            helpers.sort();
            helpers.dedup();
            helpers.into_iter().filter(|&h| self.influences(h, r)).count()
        };
        let ord = infl(a).cmp(&infl(b));
        if ord.is_ne() {
            return ord;
        }
        let has_exalted = |r: Rasi| self.occupants(r).iter().any(|&p| self.is_exalted(p));
        let ord = has_exalted(a).cmp(&has_exalted(b));
        if ord.is_ne() {
            return ord;
        }
        let la = self.stronger_lord(a, None);
        let lb = self.stronger_lord(b, None);
        let diff_oddity = |r: Rasi, l: Planet| r.is_odd() != self.rasi_of(l).is_odd();
        let ord = diff_oddity(a, la).cmp(&diff_oddity(b, lb));
        if ord.is_ne() {
            return ord;
        }
        let ord = modality_strength(a).cmp(&modality_strength(b));
        if ord.is_ne() {
            return ord;
        }
        self.advancement(la).partial_cmp(&self.advancement(lb)).unwrap_or(std::cmp::Ordering::Equal)
    }

    /// The stronger of two rasis (ties go to `a`).
    pub fn stronger_rasi(&self, a: Rasi, b: Rasi) -> Rasi {
        if self.compare_rasis(a, b).is_lt() {
            b
        } else {
            a
        }
    }
}

fn modality_strength(r: Rasi) -> u8 {
    match r.modality() {
        Modality::Movable => 0,
        Modality::Fixed => 1,
        Modality::Dual => 2,
    }
}
