//! Argala (intervention) and virodhaargala (obstruction), chapter 10.5–10.6.

use crate::strength::Positions;
use crate::types::{Planet, Rasi};

/// Houses from a sign giving argala (2nd, 4th, 11th; the 5th is secondary),
/// each paired with the house that obstructs it (12th, 10th, 3rd, 9th).
pub const PAIRS: [(i32, i32); 4] = [(2, 12), (4, 10), (11, 3), (5, 9)];

/// Signs with argala and with virodhaargala on a sign (and on the planets in
/// it), in the order of [`PAIRS`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Argala {
    pub argala: Vec<Rasi>,
    pub virodha: Vec<Rasi>,
}

/// Argala on `target`: always the four of [`PAIRS`] (as Jagannatha Hora;
/// malefics in the 3rd do not turn its virodhaargala into argala). With
/// Ketu in `target` the houses are counted anti-zodiacally.
pub fn argala_on(pos: &Positions, target: Rasi) -> Argala {
    let reverse = pos.rasi_of(Planet::Ketu) == target;
    let house = |n: i32| if reverse { target.nth_back(n) } else { target.nth(n) };
    let argala = PAIRS.iter().map(|&(a, _)| house(a)).collect();
    let virodha = PAIRS.iter().map(|&(_, v)| house(v)).collect();
    Argala { argala, virodha }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn positions(placed: &[(Planet, u8)]) -> Positions {
        // Everything else in Sg, out of the way of the examples.
        let mut rasi = [Rasi(8); 9];
        for &(p, r) in placed {
            rasi[p.idx()] = Rasi(r);
        }
        Positions { rasi, deg: [15.0; 9] }
    }

    fn names(v: &[Rasi]) -> Vec<&'static str> {
        v.iter().map(|r| r.abbr()).collect()
    }

    /// 10.6: Mercury in Ge, Jupiter in Pi, Venus in Ar, Saturn in Vi. Saturn
    /// (4th) and Venus (11th) have argala on Ge; Jupiter (10th) obstructs
    /// Saturn; Le (3rd) would obstruct Venus.
    #[test]
    fn book_example() {
        let pos = positions(&[(Planet::Mercury, 2), (Planet::Jupiter, 11), (Planet::Venus, 0), (Planet::Saturn, 5)]);
        let a = argala_on(&pos, Rasi(2));
        assert_eq!(names(&a.argala), ["Cn", "Vi", "Ar", "Li"]);
        assert_eq!(names(&a.virodha), ["Ta", "Pi", "Le", "Aq"]);
    }

    /// 10.6 note: with Ketu in Vi, Le, Ge, Sc and Ta are its 2nd, 4th, 11th
    /// and 5th.
    #[test]
    fn ketu_counts_backwards() {
        let pos = positions(&[(Planet::Ketu, 5), (Planet::Rahu, 11)]);
        let a = argala_on(&pos, Rasi(5));
        assert_eq!(names(&a.argala), ["Le", "Ge", "Sc", "Ta"]);
        assert_eq!(names(&a.virodha), ["Li", "Sg", "Cn", "Cp"]);
    }

    /// Edgar Cayce's D-9 (`bugs/argala_correct.png`,
    /// `virodhargla_correct.png`): Ketu and Mars in Vi, the 3rd from Cn, keep
    /// it a virodhaargala; four of each, as in Jagannatha Hora.
    #[test]
    fn malefics_in_third_still_obstruct() {
        let pos = positions(&[(Planet::Ketu, 5), (Planet::Mars, 5), (Planet::Rahu, 11)]);
        let a = argala_on(&pos, Rasi(3));
        assert_eq!(names(&a.argala), ["Le", "Li", "Ta", "Sc"]);
        assert_eq!(names(&a.virodha), ["Ge", "Ar", "Vi", "Pi"]);
    }
}
