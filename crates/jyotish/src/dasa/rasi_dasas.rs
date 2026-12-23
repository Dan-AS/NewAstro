//! Rasi dasas of chapters 19-23: Lagna Kendradi Rasi dasa, Sudasa, Drigdasa,
//! Niryaana Shoola dasa and Shoola dasa. They differ in where they start, the
//! order of the signs, the years and the antardasas; checked against
//! Jagannatha Hora for Tony Blair (natal and Tithi Pravesha 2026). Also
//! K.N. Rao's Mandooka dasa (*Predicting through Karakamsha and Jaimini's
//! Mandook Dasha*), a conditional rasi dasa.

use super::narayana::{self, twelve_parts};
use super::{DasaLord, DasaSystem, Period};
use crate::chart::Chart;
use crate::special::{self, SpecialPoint};
use crate::strength::Positions;
use crate::types::{Modality, Planet, Rasi};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    LagnaKendradi,
    Sudasa,
    Drigdasa,
    NiryaanaShoola,
    Shoola,
    /// Mandooka dasa as taught by K.N. Rao.
    Mandooka,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::LagnaKendradi => "Lagna Kendradi Rasi",
            Kind::Sudasa => "Sudasa",
            Kind::Drigdasa => "Drigdasa",
            Kind::NiryaanaShoola => "Niryaana Shoola",
            Kind::Shoola => "Shoola",
            Kind::Mandooka => "Mandooka (K.N. Rao)",
        }
    }

    /// Years compressed into a Tithi Pravesha year (as Jagannatha Hora):
    /// 120 for the dasas with Narayana years, one full cycle for the others.
    pub fn tp_cycle_years(self) -> f64 {
        match self {
            Kind::LagnaKendradi | Kind::Sudasa | Kind::Drigdasa => 120.0,
            Kind::NiryaanaShoola => 96.0,
            Kind::Shoola => 108.0,
            // Chart-dependent: one cycle (see `RasiDasa::cycle_years`).
            Kind::Mandooka => 120.0,
        }
    }

    /// Mandooka's condition, as in the book.
    pub const MANDOOKA_CONDITION: &'static str =
        "Four or more of Sun, Moon, Mars, Mercury, Jupiter, Venus and Saturn in kendras from the lagna";
}

/// Whether Mandooka dasa applies: four or more planets other than Rahu and
/// Ketu in kendras from the lagna.
pub fn mandooka_applies(chart: &Chart) -> bool {
    let pos = Positions::from_chart(chart, 1);
    let lagna = chart.lagna_rasi();
    Planet::SEVEN.iter().filter(|&&p| (pos.rasi_of(p).idx() + 12 - lagna.idx()).is_multiple_of(3)).count() >= 4
}

/// Mandooka years of `r`: counted from the sign to its lord, forward for an
/// odd sign and backward for an even one, with no deduction; the lord in the
/// sign gives 12 and in the 7th gives 10. Scorpio and Aquarius count to Mars
/// and Saturn only.
fn mandooka_years(pos: &Positions, r: Rasi) -> f64 {
    let lord = pos.rasi_of(r.lord());
    let n = if r.is_odd() { (lord.idx() + 12 - r.idx()) % 12 } else { (r.idx() + 12 - lord.idx()) % 12 } + 1;
    match n {
        1 => 12.0,
        7 => 10.0,
        n => n as f64,
    }
}

#[derive(Clone, Debug)]
pub struct RasiDasa {
    pub kind: Kind,
    pub positions: Positions,
    pub sequence: [Rasi; 12],
    /// Years of each sign's dasa in the first cycle (indexed by rasi).
    pub years: [f64; 12],
    /// Part of the first dasa left at birth (Sudasa; 1 for the others).
    pub balance: f64,
    pub birth_jd: f64,
    pub year_days: f64,
}

/// The kendras, then panapharas, then apoklimas from `seed` (19.2).
fn kendradi(seed: Rasi, forward: bool) -> [Rasi; 12] {
    const HOUSES: [i32; 12] = [1, 4, 7, 10, 2, 5, 8, 11, 3, 6, 9, 12];
    HOUSES.map(|h| if forward { seed.nth(h) } else { seed.nth_back(h) })
}

/// Sudasa's order as Jagannatha Hora computes it (checked on three charts).
/// The book (20.2) takes the kendras, panapharas and apoklimas from SL's
/// sign; JH takes the four signs of SL's modality, then of the next two
/// (movable → fixed → dual), each group starting from its strongest sign:
/// most planets, then most of Jupiter, Mercury and its lord occupying or
/// aspecting it (a tie keeps the earlier sign, counted on from SL). Signs
/// follow forward from an odd SL sign and backward from an even one.
fn sudasa_order(pos: &Positions, sl: Rasi) -> [Rasi; 12] {
    let strength = |r: Rasi| {
        let mut helpers = vec![Planet::Jupiter, Planet::Mercury];
        helpers.extend(Positions::lords(r));
        helpers.sort();
        helpers.dedup();
        (pos.occupants(r).len(), helpers.into_iter().filter(|&h| pos.influences(h, r)).count())
    };
    let forward = sl.is_odd();
    let mut out = [sl; 12];
    for g in 0..3 {
        let first = sl.nth(g + 1);
        let start =
            (1..4)
                .map(|k| first.nth(3 * k + 1))
                .fold(first, |best, r| if strength(r) > strength(best) { r } else { best });
        for k in 0..4 {
            out[g as usize * 4 + k as usize] = if forward { start.nth(3 * k + 1) } else { start.nth_back(3 * k + 1) };
        }
    }
    out
}

/// Saturn in the seed makes the order forward; Ketu there reverses it.
fn with_exceptions(pos: &Positions, seed: Rasi, forward: bool) -> bool {
    let forward = forward || pos.rasi_of(Planet::Saturn) == seed;
    if pos.rasi_of(Planet::Ketu) == seed {
        !forward
    } else {
        forward
    }
}

impl RasiDasa {
    pub fn new(chart: &Chart, kind: Kind) -> RasiDasa {
        RasiDasa::with_natal(chart, chart, kind)
    }

    /// The dasa of `chart` (e.g. a Tithi Pravesha chart) of a native born
    /// with `natal`: Sudasa then keeps the natal Sree Lagna, as Jagannatha
    /// Hora does.
    pub fn with_natal(chart: &Chart, natal: &Chart, kind: Kind) -> RasiDasa {
        let pos = Positions::from_chart(chart, 1);
        let lagna = chart.lagna_rasi();
        let narayana_years = || std::array::from_fn(|i| narayana::dasa_years(&pos, Rasi(i as u8)) as f64);
        let mut balance = 1.0;
        let (sequence, years) = match kind {
            // 19.2: from the stronger of lagna and the 7th; forward from an odd lagna.
            Kind::LagnaKendradi => {
                let seed = pos.stronger_rasi(lagna, lagna.nth(7));
                (kendradi(seed, with_exceptions(&pos, seed, lagna.is_odd())), narayana_years())
            }
            // 20.2: from Sree Lagna, forward if its sign is odd (order: see
            // `sudasa_order`); only the part of the first dasa SL has still
            // to cross is left at birth.
            Kind::Sudasa => {
                let sl = special::longitude(natal, SpecialPoint::SreeLagna).unwrap_or(natal.lagna);
                let seed = Rasi((sl / 30.0).floor().rem_euclid(12.0) as u8);
                balance = (30.0 - sl.rem_euclid(30.0)) / 30.0;
                (sudasa_order(&pos, seed), narayana_years())
            }
            // 21.2: the 9th, 10th and 11th houses, each followed by the signs
            // it aspects, counted forward or backward by its footedness.
            Kind::Drigdasa => {
                let mut seq = Vec::with_capacity(12);
                for h in [9, 10, 11] {
                    let s = lagna.nth(h);
                    let forward = s.is_odd_footed();
                    seq.push(s);
                    for k in 2..=12 {
                        let r = if forward { s.nth(k) } else { s.nth_back(k) };
                        if s.aspects(r) {
                            seq.push(r);
                        }
                    }
                }
                (seq.try_into().expect("three signs and the three each aspects"), narayana_years())
            }
            // 22.2.1: from the stronger of the 2nd and 8th, forward from an odd
            // sign; 7, 8 and 9 years for movable, fixed and dual signs.
            Kind::NiryaanaShoola => {
                let seed = pos.stronger_rasi(lagna.nth(2), lagna.nth(8));
                let forward = with_exceptions(&pos, seed, seed.is_odd());
                let seq =
                    std::array::from_fn(|i| if forward { seed.nth(i as i32 + 1) } else { seed.nth_back(i as i32 + 1) });
                let years = std::array::from_fn(|i| match Rasi(i as u8).modality() {
                    Modality::Movable => 7.0,
                    Modality::Fixed => 8.0,
                    Modality::Dual => 9.0,
                });
                (seq, years)
            }
            // From the lagna forward if it is odd, else from the 7th backward;
            // the kendras, then the next four, then the last four.
            Kind::Mandooka => {
                let (seed, forward) = if lagna.is_odd() { (lagna, true) } else { (lagna.nth(7), false) };
                (kendradi(seed, forward), std::array::from_fn(|i| mandooka_years(&pos, Rasi(i as u8))))
            }
            // 23.2: from the stronger of lagna and the 7th, always forward, 9 years each.
            Kind::Shoola => {
                let seed = pos.stronger_rasi(lagna, lagna.nth(7));
                (std::array::from_fn(|i| seed.nth(i as i32 + 1)), [9.0; 12])
            }
        };
        RasiDasa {
            kind,
            positions: pos,
            sequence,
            years,
            balance,
            birth_jd: chart.jd_ut,
            year_days: chart.settings.rasi_dasa_year_days,
        }
    }

    /// Narayana-style years: the second cycle gives each sign 12 minus its
    /// first-cycle years (as in Jagannatha Hora; the book gives one cycle).
    fn alternates(&self) -> bool {
        matches!(self.kind, Kind::LagnaKendradi | Kind::Sudasa | Kind::Drigdasa)
    }

    /// Whether the signs follow in the zodiac's order.
    fn forward(&self) -> bool {
        self.sequence[1] == self.sequence[0].nth(4)
    }

    /// Years of one cycle of the twelve dasas.
    pub fn cycle_years(&self) -> f64 {
        self.years.iter().sum()
    }
}

impl DasaSystem for RasiDasa {
    fn name(&self) -> String {
        self.kind.name().into()
    }

    fn mahadasas(&self) -> Vec<Period> {
        let mut out = Vec::new();
        let mut t = self.birth_jd;
        let mut first_actual = 0.0;
        let until = super::horizon(self.birth_jd, 150.0, self.year_days);
        for cycle in 0.. {
            if t >= until && cycle >= 2 {
                break;
            }
            // A cycle of no years would never reach the end.
            if cycle >= 1 && t <= self.birth_jd {
                break;
            }
            for (i, &r) in self.sequence.iter().enumerate() {
                let full = self.years[r.idx()];
                let y = match (cycle, i) {
                    (0, 0) => {
                        first_actual = full * self.balance;
                        first_actual
                    }
                    // The first sign's two cycles add up to 12 years, the
                    // part before birth included (Jagannatha Hora's Sudasa).
                    (1, 0) if self.alternates() => 12.0 - first_actual,
                    _ if self.alternates() && cycle % 2 == 1 => 12.0 - full,
                    _ => full,
                };
                let end = t + y.max(0.0) * self.year_days;
                out.push(Period { path: vec![DasaLord::Rasi(r)], start: t, end });
                t = end;
            }
        }
        out
    }

    fn subdivide(&self, parent: &Period) -> Vec<Period> {
        let DasaLord::Rasi(r) = parent.lord() else { return vec![] };
        match self.kind {
            Kind::LagnaKendradi | Kind::Drigdasa | Kind::NiryaanaShoola => {
                narayana::antardasas(&self.positions, parent)
            }
            // 23.2: as the dasas, with the dasa sign as lagna.
            Kind::Shoola => twelve_parts(parent, self.positions.stronger_rasi(r, r.nth(7)), true),
            // Not in the book; Jagannatha Hora starts from the stronger of the
            // dasa sign and its 7th (forward from an odd sign).
            Kind::Sudasa => {
                let start = self.positions.stronger_rasi(r, r.nth(7));
                twelve_parts(parent, start, start.is_odd())
            }
            // Equal parts from the dasa sign, in the dasas' order and direction.
            Kind::Mandooka => {
                let len = (parent.end - parent.start) / 12.0;
                kendradi(r, self.forward())
                    .into_iter()
                    .enumerate()
                    .map(|(i, a)| {
                        let mut path = parent.path.clone();
                        path.push(DasaLord::Rasi(a));
                        let s = parent.start + len * i as f64;
                        Period { path, start: s, end: s + len }
                    })
                    .collect()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(seq: &[Rasi]) -> Vec<&'static str> {
        seq.iter().map(|r| r.abbr()).collect()
    }

    /// 19.2's examples: from Ge forward, and from Ta backward.
    #[test]
    fn kendradi_orders() {
        assert_eq!(
            names(&kendradi(Rasi(2), true)),
            ["Ge", "Vi", "Sg", "Pi", "Cn", "Li", "Cp", "Ar", "Le", "Sc", "Aq", "Ta"]
        );
        assert_eq!(
            names(&kendradi(Rasi(1), false)),
            ["Ta", "Aq", "Sc", "Le", "Ar", "Cp", "Li", "Cn", "Pi", "Sg", "Vi", "Ge"]
        );
        // The book's Example 77 (Sudasa from Cp, backward; JH orders Sudasa
        // differently, see `sudasa_order`).
        assert_eq!(
            names(&kendradi(Rasi(9), false)),
            ["Cp", "Li", "Cn", "Ar", "Sg", "Vi", "Ge", "Pi", "Sc", "Le", "Ta", "Aq"]
        );
    }
}
