//! Jaimini's predictive rasi dasas of Upadesa Sutras 2.4 as Ernst Wilhelm
//! teaches them (*Predicting with Jaimini's Rasi Dasas*): Caranavamsa, Aya,
//! Chatushtaya, Manduka and Niryana; and Padanadhamsa (below). The handout
//! gives only the sutras, so the rules were fitted to Kala's tables for Tony
//! Blair, Angela Merkel, Dolly Parton, Fernando Alonso and six test charts,
//! six of them also with tropical signs (`tests/jaimini_kala/`):
//!
//! - Years (the first five): counted forward from the sign to its lord, minus one;
//!   the lord in the sign gives 12 (1.1.28). Scorpio and Aquarius count to
//!   Mars and Saturn only, with no change for exaltation or debilitation.
//! - Antardasas: twelve equal parts, ordered by the dasa's own rule applied
//!   to the dasa sign (2.4.34); the same again for the third level.
//! - An even sign's "mirror" (adarsa) is the odd sign of the same lord, with
//!   Cancer ↔ Aquarius and Capricorn ↔ Leo for the luminaries' signs.
//!
//! Padanadhamsa follows Ashutosh Bhardwaj's *Padanadhamsha Dasha*, checked
//! against another program's tables for Blair and Merkel (two cycles) and
//! the book's Bachchan example: it starts from the navamsa sign of the arudha lagna's lord, runs
//! in the pattern of that first sign, and counts its years in the navamsa
//! (see [`Settings::padanadhamsa_method2`](crate::Settings) for the two
//! methods).

use super::{DasaLord, DasaSystem, Period};
use crate::chart::Chart;
use crate::dignity::{self, Dignity};
use crate::strength::Positions;
use crate::types::{Modality, Planet, Rasi};
use crate::varga;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Caranavamsa,
    Aya,
    Chatushtaya,
    Manduka,
    Niryana,
    Padanadhamsa,
}

impl Kind {
    /// In the "Jaimini" menu's order (the order of the sutras).
    pub const ALL: [Kind; 6] =
        [Kind::Caranavamsa, Kind::Aya, Kind::Chatushtaya, Kind::Manduka, Kind::Niryana, Kind::Padanadhamsa];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Caranavamsa => "Caranavamsa",
            Kind::Aya => "Aya",
            Kind::Chatushtaya => "Chatushtaya",
            Kind::Manduka => "Manduka",
            Kind::Niryana => "Niryana",
            Kind::Padanadhamsa => "Padanadhamsa",
        }
    }

    // i18n: translated where shown.
    /// Where the dasa starts, for the menu's tooltip.
    pub fn rule(self) -> &'static str {
        match self {
            Kind::Caranavamsa => "From the navamsa lagna (its mirror if even), forward",
            Kind::Aya => "In the order of the lagna's pair of signs, from the stronger sign of the pair (or its 12th)",
            Kind::Chatushtaya => {
                "From the stronger of the lagna's two odd kendras (lagna and 7th, or 4th and 10th): its kendras, then the next four, then the last four"
            }
            Kind::Manduka => "From the lagna (its mirror if even): the odd signs, then the even ones",
            Kind::Niryana => "From the 7th house, forward if odd, backward if even",
            Kind::Padanadhamsa => {
                "In the navamsa, from the sign of the arudha lagna's lord: movable signs in order, fixed every 6th, dual by trines; forward from an odd sign, backward from an even one"
            }
        }
    }
}

/// An odd sign itself; an even sign's mirror, the odd sign of its lord
/// (Cancer → Aquarius, Capricorn → Leo).
pub fn mirror(r: Rasi) -> Rasi {
    if r.is_odd() {
        return r;
    }
    // Ta Li, Cn Aq, Vi Ge, Sc Ar, Cp Le, Pi Sg
    const EVEN: [u8; 6] = [6, 10, 2, 0, 4, 8];
    Rasi(EVEN[r.idx() / 2])
}

/// Years of `r`: forward from the sign to its lord (Mars for Scorpio, Saturn
/// for Aquarius), minus one; 12 with the lord in the sign.
pub fn years(pos: &Positions, r: Rasi) -> f64 {
    let n = (pos.rasi_of(r.lord()).idx() + 12 - r.idx()) % 12;
    if n == 0 {
        12.0
    } else {
        n as f64
    }
}

fn zodiacal(start: Rasi, forward: bool) -> [Rasi; 12] {
    std::array::from_fn(|i| if forward { start.nth(i as i32 + 1) } else { start.nth_back(i as i32 + 1) })
}

/// The kendras, then the next four, then the last four.
fn kendradi(start: Rasi, forward: bool) -> [Rasi; 12] {
    const HOUSES: [i32; 12] = [1, 4, 7, 10, 2, 5, 8, 11, 3, 6, 9, 12];
    HOUSES.map(|h| if forward { start.nth(h) } else { start.nth_back(h) })
}

/// The six odd signs from `start` (odd), then the six even ones from the next.
fn manduka_order(start: Rasi) -> [Rasi; 12] {
    std::array::from_fn(|i| if i < 6 { start.nth(2 * i as i32 + 1) } else { start.nth(2 * (i as i32 - 6) + 2) })
}

/// The stronger of two signs by Ernst Wilhelm's rules for Jaimini's first
/// source of strength (*Upadesa Sutras* 1.1, 2.3.6-11):
///
/// 1. the sign with more karakas (the seven planets, Sun to Saturn);
/// 2. then the one whose planets are in higher dignity (exalted,
///    moolatrikona, own, great friend ... great enemy, debilitated);
/// 3. then by modality: dual, then fixed, then movable;
/// 4. then the lords' signs, judged the same way;
/// 5. then the longer count from the sign to its lord, as for the dasa
///    years (2.3.11 in *Predicting with Jaimini's Rasi Dasas*). The
///    translation of the Sutras (p. 26) has the lord with more degrees
///    in its sign instead, which Kala does not follow: Merkel's
///    Virgo-Pisces and a test chart's Taurus-Scorpio have their two lords
///    in one sign, and Kala goes with the longer count both times;
/// 6. still tied: `a`.
///
/// Matches all 96 pair decisions in Kala's Aya tables for ten sidereal
/// charts and six tropical ones.
pub fn stronger(pos: &Positions, a: Rasi, b: Rasi) -> Rasi {
    let key = |r: Rasi| (sign_strength(pos, r), sign_strength(pos, pos.rasi_of(r.lord())), years(pos, r) as u8);
    if key(b) > key(a) {
        b
    } else {
        a
    }
}

/// Rules 1-3 of [`stronger`] for one sign: karakas in it, their best
/// dignity, its modality.
fn sign_strength(pos: &Positions, r: Rasi) -> (usize, i8, u8) {
    let karakas: Vec<Planet> = pos.occupants(r).into_iter().filter(|p| Planet::SEVEN.contains(p)).collect();
    let best = karakas
        .iter()
        .filter_map(|&p| dignity::dignity(p, r.idx() as f64 * 30.0 + pos.deg[p.idx()], |q| pos.rasi_of(q)))
        .map(dignity_rank)
        .max()
        .unwrap_or(-1);
    let modality = match r.modality() {
        Modality::Movable => 0,
        Modality::Fixed => 1,
        Modality::Dual => 2,
    };
    (karakas.len(), best, modality)
}

fn dignity_rank(d: Dignity) -> i8 {
    match d {
        Dignity::Exalted => 8,
        Dignity::Moolatrikona => 7,
        Dignity::Own => 6,
        Dignity::GreatFriend => 5,
        Dignity::Friend => 4,
        Dignity::Neutral => 3,
        Dignity::Enemy => 2,
        Dignity::GreatEnemy => 1,
        Dignity::Debilitated => 0,
    }
}

/// Aya dasa's order within a dasa of `r` (2.4.7-10: "at the first forward,
/// the opposite backward; at the second from the 12th; at the third the
/// kendras"), by the pair of opposite signs `r` belongs to, `s` being the
/// stronger sign of that pair:
///
/// - Aries-Libra: forward from `s`;
/// - Taurus-Scorpio: forward from the 12th from `s`;
/// - Gemini-Sagittarius: kendradi forward from `s`;
/// - Cancer-Capricorn: backward from `s`;
/// - Leo-Aquarius: backward from the 12th from `s`;
/// - Virgo-Pisces: from `s`, its kendras counted backward, then those of the
///   next sign and of the one after.
///
/// The mahadasas follow the lagna's order.
fn aya_order(pos: &Positions, r: Rasi) -> [Rasi; 12] {
    let s = stronger(pos, Rasi((r.idx() % 6) as u8), Rasi((r.idx() % 6 + 6) as u8));
    match r.idx() % 6 {
        0 => zodiacal(s, true),
        1 => zodiacal(s.nth(12), true),
        2 => kendradi(s, true),
        3 => zodiacal(s, false),
        4 => zodiacal(s.nth(12), false),
        // Each group of four counted backward, the groups moving forward.
        _ => std::array::from_fn(|i| s.nth(i as i32 / 4 + 1).nth_back(3 * (i as i32 % 4) + 1)),
    }
}

/// Padanadhamsa's order from `r` in the pattern of the dasa's first sign
/// `first`: consecutive signs if it is movable, every 6th if fixed, the
/// trines of each sign in turn if dual; forward if it is odd, backward if
/// even (Bhardwaj, *Padanadhamsha Dasha*, pp. 11-16).
fn padanadhamsa_order(first: Rasi, r: Rasi) -> [Rasi; 12] {
    let step = |n: i32| if first.is_odd() { r.nth(n + 1) } else { r.nth_back(n + 1) };
    std::array::from_fn(|i| {
        let i = i as i32;
        match first.modality() {
            Modality::Movable => step(i),
            Modality::Fixed => step(5 * i),
            Modality::Dual => step(i / 3 + 4 * (i % 3)),
        }
    })
}

/// Padanadhamsa years of `r`: in the navamsa `d9`, the count from the sign to
/// its lord (Mars for Scorpio, Saturn for Aquarius), forward from an odd sign
/// and backward from an even one. Method 1 (as the reference tables): 12
/// with the lord in the sign, 10 with it in the 7th (Blair's Aries, Merkel's
/// Scorpio). Method 2
/// (`plain`, Bhardwaj p. 17): no exceptions, 1 and 7 (his Bachchan example,
/// Scorpio 1 year).
fn padanadhamsa_years(d9: &Positions, r: Rasi, plain: bool) -> f64 {
    let lord = d9.rasi_of(r.lord());
    let n = if r.is_odd() { r.count_to(lord) } else { r.count_back_to(lord) };
    match n {
        1 if !plain => 12.0,
        7 if !plain => 10.0,
        n => n as f64,
    }
}

#[derive(Clone, Debug)]
pub struct JaiminiDasa {
    pub kind: Kind,
    /// Years of each sign's dasa (indexed by rasi).
    pub years: [f64; 12],
    pub sequence: [Rasi; 12],
    pub positions: Positions,
    /// Padanadhamsa: the first dasa's sign, whose pattern every level follows.
    pub first: Rasi,
    pub birth_jd: f64,
    pub year_days: f64,
}

impl JaiminiDasa {
    pub fn new(chart: &Chart, kind: Kind) -> JaiminiDasa {
        let pos = Positions::from_chart(chart, 1);
        let lagna = chart.lagna_rasi();
        let d9 = Positions::from_chart(chart, 9);
        let sequence = match kind {
            // 2.3.1-2 with Cara years (2.4.1): the navamsa of the lagna.
            Kind::Caranavamsa => zodiacal(mirror(varga::varga_rasi(chart.lagna, 9)), true),
            // 2.4.7: from the 1st or 7th; Kala runs the lagna's own order.
            Kind::Aya => aya_order(&pos, lagna),
            // 2.4.12, "the odd strong lagna angle": the stronger (as for
            // Aya) of the lagna's two odd kendras, the lagna and the 7th for
            // an odd lagna, the 4th and 10th for an even one. Matches Kala on
            // all 16 charts. Kala 2018 starts Blair, Merkel and testChatus
            // (sidereal) from the karakamsa instead; Kala 2013 agrees with
            // this rule there, so 2018's start looks like a regression.
            Kind::Chatushtaya => {
                let (a, b) = if lagna.is_odd() { (lagna, lagna.nth(7)) } else { (lagna.nth(4), lagna.nth(10)) };
                let (a, b) = if a.idx() < b.idx() { (a, b) } else { (b, a) };
                kendradi(stronger(&pos, a, b), true)
            }
            // 2.4.15: the odd 1st or its mirror; odd signs, then even.
            Kind::Manduka => manduka_order(mirror(lagna)),
            // 2.4.16-17: from the 7th, regular in an odd (male) sign.
            Kind::Niryana => {
                let s = lagna.nth(7);
                zodiacal(s, s.is_odd())
            }
            // The navamsa sign of the lord of the arudha lagna. Its lord for
            // Scorpio and Aquarius: Mars and Saturn, as the reference tables
            // (Russia Ancient: Scorpio lagna, Ketu stronger than Mars), or
            // with `padanadhamsa_al_nodes` the stronger, Rahu and Ketu
            // included; the 1st/7th exception follows the settings.
            Kind::Padanadhamsa => {
                let nodes = chart.settings.padanadhamsa_al_nodes;
                let rules = crate::arudha::ArudhaRules { nodes, ..crate::arudha::ArudhaRules::of(&chart.settings) };
                let al = crate::arudha::arudha_of(&pos, lagna, rules);
                let first = d9.rasi_of(al.lord());
                padanadhamsa_order(first, first)
            }
        };
        let years = match kind {
            Kind::Padanadhamsa => {
                let plain = chart.settings.padanadhamsa_method2;
                std::array::from_fn(|i| padanadhamsa_years(&d9, Rasi(i as u8), plain))
            }
            _ => std::array::from_fn(|i| years(&pos, Rasi(i as u8))),
        };
        JaiminiDasa {
            kind,
            years,
            first: sequence[0],
            sequence,
            positions: pos,
            birth_jd: chart.jd_ut,
            year_days: chart.settings.rasi_dasa_year_days,
        }
    }

    /// Years of one cycle of the twelve dasas.
    pub fn cycle_years(&self) -> f64 {
        self.years.iter().sum()
    }

    /// The mahadasas from birth: at least `count`, and on to 120 years from
    /// now. The cycle repeats with the same years (Kala shows one cycle).
    ///
    /// Padanadhamsa from a dual sign: each later cycle starts from the next
    /// sign of the first trine, in the same pattern, so the trines turn
    /// (Blair: Virgo, Taurus, Capricorn, Leo …, then Taurus, Capricorn,
    /// Virgo, Aries …; the third cycle from Capricorn is presumed). From a
    /// movable sign the cycle repeats as it is (Russia 1917, from
    /// Capricorn); from a fixed sign, presumably, too.
    pub fn mahadasas_at_least(&self, count: usize) -> Vec<Period> {
        super::repeating(self.birth_jd, self.year_days, count, |i| {
            let r = match self.kind {
                Kind::Padanadhamsa if self.first.modality() == Modality::Dual => {
                    padanadhamsa_order(self.first, self.sequence[(i / 12) % 3])[i % 12]
                }
                _ => self.sequence[i % 12],
            };
            (DasaLord::Rasi(r), self.years[r.idx()])
        })
    }

    /// The order of the sub-periods of a period of `r`.
    pub fn order_within(&self, r: Rasi) -> [Rasi; 12] {
        match self.kind {
            Kind::Caranavamsa => zodiacal(mirror(r), true),
            Kind::Aya => aya_order(&self.positions, r),
            Kind::Chatushtaya => kendradi(r, true),
            Kind::Manduka => manduka_order(mirror(r)),
            Kind::Niryana => zodiacal(r, r.is_odd()),
            Kind::Padanadhamsa => padanadhamsa_order(self.first, r),
        }
    }
}

impl DasaSystem for JaiminiDasa {
    fn name(&self) -> String {
        self.kind.name().into()
    }

    /// See [`JaiminiDasa::mahadasas_at_least`].
    fn mahadasas(&self) -> Vec<Period> {
        self.mahadasas_at_least(12)
    }

    fn subdivide(&self, parent: &Period) -> Vec<Period> {
        let DasaLord::Rasi(r) = parent.lord() else { return vec![] };
        let len = (parent.end - parent.start) / 12.0;
        self.order_within(r)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirrors() {
        let m: Vec<&str> = Rasi::ALL.iter().map(|&r| mirror(r).abbr()).collect();
        assert_eq!(m, ["Ar", "Li", "Ge", "Aq", "Le", "Ge", "Li", "Ar", "Sg", "Le", "Aq", "Sg"]);
    }

    #[test]
    fn manduka_from_libra() {
        let m: Vec<&str> = manduka_order(Rasi(6)).iter().map(|r| r.abbr()).collect();
        assert_eq!(m, ["Li", "Sg", "Aq", "Ar", "Ge", "Le", "Sc", "Cp", "Pi", "Ta", "Cn", "Vi"]);
    }
}
