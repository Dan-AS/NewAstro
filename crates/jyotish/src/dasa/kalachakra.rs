//! Kalachakra dasa (chapter 24).
//!
//! The wheel of Table 43 is the 108 nakshatra padas of the zodiac: each pada
//! stands for its navamsa sign, or for that sign's "mirror" (the other sign
//! of the same lord) when its nakshatra is apasavya. A nakshatra pada of the
//! Moon selects nine consecutive padas (one sign's worth, Tables 44-47):
//! savya nakshatras walk them forward through the groups of Ar…Sc, apasavya
//! ones backward through Sc…Ar.
//!
//! Two details follow Jagannatha Hora rather than the book: the part of the
//! nine dasas over at birth is the Moon's elapsed fraction of its pada times
//! 100, 85, 83 or 86 years for padas 1-4 (the savya paramayush, also for
//! apasavya nakshatras), and antardasas go round the dasa's own nine signs
//! instead of continuing into the next group.

use super::{DasaLord, DasaSystem, Period};
use crate::chart::Chart;
use crate::types::{Planet, Rasi};

/// Dasa years by sign (Table 48).
pub fn years(r: Rasi) -> f64 {
    match r.lord() {
        Planet::Sun => 5.0,
        Planet::Moon => 21.0,
        Planet::Mars => 7.0,
        Planet::Mercury => 9.0,
        Planet::Jupiter => 10.0,
        Planet::Venus => 16.0,
        _ => 4.0, // Saturn
    }
}

/// The other sign of the same lord (Cn and Le are their own mirrors).
fn mirror(r: Rasi) -> Rasi {
    Rasi(match r.0 {
        3 | 4 => r.0,
        n if n < 8 => 7 - n, // Ar↔Sc, Ta↔Li, Ge↔Vi
        n => 19 - n,         // Sg↔Pi, Cp↔Aq
    })
}

/// Savya nakshatras: the first three of every six (Table 42).
fn is_savya(nakshatra: usize) -> bool {
    nakshatra % 6 < 3
}

/// Sign standing for zodiac pada `k` (0 = Ashwini 1 … 107 = Revati 4).
fn pada_rasi(k: usize) -> Rasi {
    let nav = Rasi((k % 12) as u8);
    if is_savya(k / 4) {
        nav
    } else {
        mirror(nav)
    }
}

/// Short names for the labels, as Jagannatha Hora writes them (`Hast3`).
const SHORT: [&str; 27] = [
    "Aswi", "Bhar", "Krit", "Rohi", "Mrig", "Ardr", "Puna", "Push", "Asre", "Magh", "PPha", "UPha", "Hast", "Chit",
    "Swat", "Visa", "Anu", "Jye", "Mool", "PSha", "USha", "Srav", "Dhan", "Sata", "PBha", "UBha", "Reva",
];

/// A place on the wheel: a group (one sign's nine padas) and a step in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Step {
    /// Sign whose padas make the group (Ar…Sc).
    group: u8,
    /// 0-8 along the group in the direction of travel.
    i: usize,
}

#[derive(Clone, Debug)]
pub struct Kalachakra {
    savya: bool,
    /// The Moon's pada's group of nine signs (Tables 44-47).
    pada_group: u8,
    /// The dasa running at birth.
    first: Step,
    /// When that dasa started (before birth).
    first_start: f64,
    birth_jd: f64,
    year_days: f64,
}

impl Kalachakra {
    pub fn new(chart: &Chart) -> Kalachakra {
        // The Moon's nakshatra pada: sidereal, also with tropical signs.
        let moon = chart.nak_lon(crate::chart::Body::Planet(Planet::Moon)).rem_euclid(360.0);
        let k = ((moon / (10.0 / 3.0)) as usize).min(107);
        let fraction = moon / (10.0 / 3.0) - k as f64;
        let n = k / 4;
        let pada = k % 4; // 0-3
        let savya = is_savya(n);
        // Tables 44-47: savya-1 padas → Ar…Cn, savya-2 → Le…Sc,
        // apasavya-1 → Sc…Le, apasavya-2 → Cn…Ar.
        let group = match n % 6 {
            0 | 2 => pada,
            1 => 4 + pada,
            3 => 7 - pada,
            _ => 3 - pada,
        } as u8;
        let mut kc = Kalachakra {
            savya,
            pada_group: group,
            first: Step { group, i: 0 },
            first_start: chart.jd_ut,
            birth_jd: chart.jd_ut,
            year_days: chart.settings.dasa_year_days,
        };
        // Years over before birth, then walk to the dasa running at birth.
        let mut over = fraction * [100.0, 85.0, 83.0, 86.0][pada];
        let mut step = kc.first;
        loop {
            let y = years(kc.rasi(step));
            if over < y {
                break;
            }
            over -= y;
            step = kc.next(step);
        }
        kc.first = step;
        kc.first_start = chart.jd_ut - over * kc.year_days;
        kc
    }

    /// Zodiac pada of a step.
    fn pada(&self, s: Step) -> usize {
        let base = 9 * s.group as usize;
        if self.savya {
            base + s.i
        } else {
            base + 8 - s.i
        }
    }

    fn rasi(&self, s: Step) -> Rasi {
        pada_rasi(self.pada(s))
    }

    /// The next dasa: on along the group, then into the next group.
    fn next(&self, s: Step) -> Step {
        if s.i < 8 {
            return Step { i: s.i + 1, ..s };
        }
        let group = if self.savya { (s.group + 1) % 8 } else { (s.group + 7) % 8 };
        Step { group, i: 0 }
    }

    /// `Hast3`: the nakshatra pada a step stands for.
    fn label(&self, s: Step) -> String {
        let k = self.pada(s);
        format!("{}{}", SHORT[k / 4], k % 4 + 1)
    }

    /// Sum of the nine dasas from the one running at birth (Jagannatha
    /// Hora's "paramayush"; the cycle a Tithi Pravesha year holds).
    pub fn paramayush(&self) -> f64 {
        let mut s = self.first;
        let mut total = 0.0;
        for _ in 0..9 {
            total += years(self.rasi(s));
            s = self.next(s);
        }
        total
    }

    /// Deha and jeeva rasis of the Moon's pada (Tables 44-47): the first and
    /// last of its nine signs, the other way round for an apasavya nakshatra.
    /// As Jagannatha Hora shows them; 24.3.2 also mentions taking the first
    /// and ninth dasas from the one running at birth instead.
    pub fn deha_jeeva(&self) -> (Rasi, Rasi) {
        let first = self.rasi(Step { group: self.pada_group, i: 0 });
        let last = self.rasi(Step { group: self.pada_group, i: 8 });
        if self.savya {
            (first, last)
        } else {
            (last, first)
        }
    }

    /// The wheel steps of a period, from its mahadasa down.
    fn steps(&self, period: &Period) -> Vec<Step> {
        let mid = (period.start + period.end) / 2.0;
        let mut out = Vec::new();
        let mut list = self.mahadasas_steps();
        for _ in 0..period.level() {
            let Some((p, s)) = list.into_iter().find(|(p, _)| p.contains(mid)) else { break };
            out.push(s);
            list = self.children(&p, s);
        }
        out
    }

    fn mahadasas_steps(&self) -> Vec<(Period, Step)> {
        let mut out = Vec::new();
        let mut t = self.first_start;
        let mut s = self.first;
        let until = super::horizon(self.birth_jd, 150.0, self.year_days);
        while t < until || out.len() < 9 {
            let end = t + years(self.rasi(s)) * self.year_days;
            out.push((Period { path: vec![DasaLord::Rasi(self.rasi(s))], start: t, end }, s));
            t = end;
            s = self.next(s);
        }
        out
    }

    /// Sub-periods: the nine signs of the period's group, from its own sign
    /// round, in proportion to their years.
    fn children(&self, parent: &Period, s: Step) -> Vec<(Period, Step)> {
        let steps: Vec<Step> = (0..9).map(|j| Step { group: s.group, i: (s.i + j) % 9 }).collect();
        let total: f64 = steps.iter().map(|&x| years(self.rasi(x))).sum();
        let len = parent.end - parent.start;
        let mut t = parent.start;
        steps
            .into_iter()
            .map(|x| {
                let end = t + len * years(self.rasi(x)) / total;
                let mut path = parent.path.clone();
                path.push(DasaLord::Rasi(self.rasi(x)));
                let p = Period { path, start: t, end };
                t = end;
                (p, x)
            })
            .collect()
    }
}

impl DasaSystem for Kalachakra {
    fn name(&self) -> String {
        "Kalachakra".into()
    }

    fn mahadasas(&self) -> Vec<Period> {
        self.mahadasas_steps().into_iter().map(|(p, _)| p).collect()
    }

    fn subdivide(&self, parent: &Period) -> Vec<Period> {
        match self.steps(parent).last() {
            Some(&s) => self.children(parent, s).into_iter().map(|(p, _)| p).collect(),
            None => Vec::new(),
        }
    }

    fn annotation(&self, period: &Period) -> Option<String> {
        self.steps(period).last().map(|&s| self.label(s))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(kc: &Kalachakra, g: u8) -> Vec<&'static str> {
        (0..9).map(|i| kc.rasi(Step { group: g, i }).abbr()).collect()
    }

    fn wheel(savya: bool) -> Kalachakra {
        Kalachakra {
            savya,
            pada_group: 0,
            first: Step { group: 0, i: 0 },
            first_start: 0.0,
            birth_jd: 0.0,
            year_days: 365.25,
        }
    }

    /// Tables 44-47.
    #[test]
    fn tables() {
        let s = wheel(true);
        assert_eq!(group(&s, 0), ["Ar", "Ta", "Ge", "Cn", "Le", "Vi", "Li", "Sc", "Sg"]);
        assert_eq!(group(&s, 1), ["Cp", "Aq", "Pi", "Sc", "Li", "Vi", "Cn", "Le", "Ge"]);
        assert_eq!(group(&s, 2), ["Ta", "Ar", "Pi", "Aq", "Cp", "Sg", "Ar", "Ta", "Ge"]);
        assert_eq!(group(&s, 4), ["Sc", "Li", "Vi", "Cn", "Le", "Ge", "Ta", "Ar", "Pi"]);
        assert_eq!(group(&s, 7), ["Cn", "Le", "Ge", "Ta", "Ar", "Pi", "Aq", "Cp", "Sg"]);
        let a = wheel(false);
        assert_eq!(group(&a, 7), ["Sg", "Cp", "Aq", "Pi", "Ar", "Ta", "Ge", "Le", "Cn"]);
        assert_eq!(group(&a, 6), ["Vi", "Li", "Sc", "Pi", "Aq", "Cp", "Sg", "Sc", "Li"]);
        assert_eq!(group(&a, 5), ["Vi", "Le", "Cn", "Ge", "Ta", "Ar", "Sg", "Cp", "Aq"]);
        assert_eq!(group(&a, 4), ["Pi", "Ar", "Ta", "Ge", "Le", "Cn", "Vi", "Li", "Sc"]);
        assert_eq!(group(&a, 3), ["Pi", "Aq", "Cp", "Sg", "Sc", "Li", "Vi", "Le", "Cn"]);
        assert_eq!(group(&a, 0), ["Sg", "Sc", "Li", "Vi", "Le", "Cn", "Ge", "Ta", "Ar"]);
        // Paramayush of the first table rows.
        let sum = |kc: &Kalachakra, g| (0..9).map(|i| years(kc.rasi(Step { group: g, i }))).sum::<f64>();
        assert_eq!([sum(&s, 0), sum(&s, 1), sum(&s, 2), sum(&s, 3)], [100.0, 85.0, 83.0, 86.0]);
        assert_eq!([sum(&a, 7), sum(&a, 6), sum(&a, 5), sum(&a, 4)], [86.0, 83.0, 85.0, 100.0]);
    }

    /// Deha and jeeva of the tables' first rows (born at a pada's start).
    #[test]
    fn deha_jeeva() {
        let at = |savya: bool, group: u8| {
            let (d, j) = Kalachakra { pada_group: group, ..wheel(savya) }.deha_jeeva();
            (d.abbr(), j.abbr())
        };
        assert_eq!(at(true, 0), ("Ar", "Sg"));
        assert_eq!(at(true, 1), ("Cp", "Ge"));
        assert_eq!(at(true, 4), ("Sc", "Pi"));
        assert_eq!(at(false, 7), ("Cn", "Sg"));
        assert_eq!(at(false, 6), ("Li", "Vi"));
        assert_eq!(at(false, 3), ("Cn", "Pi"));
    }
}
