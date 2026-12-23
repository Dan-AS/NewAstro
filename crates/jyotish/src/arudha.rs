//! Bhava arudha padas (chapter 9, section 9.2).

use crate::chart::Settings;
use crate::strength::Positions;
use crate::types::Rasi;

/// Choices in computing arudha padas (both on by default, as in JH).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArudhaRules {
    /// Sc and Aq: the stronger of their two lords, Rahu / Ketu included;
    /// otherwise always Mars / Saturn.
    pub nodes: bool,
    /// A pada in the 1st or 7th from the house moves to the 10th from it.
    pub exception: bool,
}

impl Default for ArudhaRules {
    fn default() -> Self {
        ArudhaRules { nodes: true, exception: true }
    }
}

impl ArudhaRules {
    pub fn of(s: &Settings) -> Self {
        ArudhaRules { nodes: s.arudha_nodes, exception: s.arudha_exception }
    }
}

/// Arudha pada of the rasi `house_rasi`.
pub fn arudha_of(pos: &Positions, house_rasi: Rasi, rules: ArudhaRules) -> Rasi {
    let lord = if rules.nodes { pos.stronger_lord(house_rasi, None) } else { house_rasi.lord() };
    let lord_rasi = pos.rasi_of(lord);
    let count = house_rasi.count_to(lord_rasi);
    let pada = lord_rasi.nth(count);
    if rules.exception && (pada == house_rasi || pada == house_rasi.nth(7)) {
        pada.nth(10)
    } else {
        pada
    }
}

/// Arudha padas A1 (AL) … A12 (UL) for a chart with lagna in `lagna`.
pub fn bhava_arudhas(pos: &Positions, lagna: Rasi, rules: ArudhaRules) -> [Rasi; 12] {
    std::array::from_fn(|i| arudha_of(pos, lagna.nth(i as i32 + 1), rules))
}

pub fn arudha_label(house: usize) -> String {
    match house {
        1 => "AL".into(),
        12 => "UL".into(),
        h => format!("A{h}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Planet;

    /// Chart 1 of the book (Example 29): lagna Vi; Mercury, Venus, Sun in Pi;
    /// Mars, Jupiter, Saturn in Ar; Moon in Ge; Ketu with only one planet.
    #[test]
    fn example_29() {
        let mut rasi = [Rasi(0); 9];
        rasi[Planet::Sun.idx()] = Rasi(11);
        rasi[Planet::Moon.idx()] = Rasi(2);
        rasi[Planet::Mars.idx()] = Rasi(0);
        rasi[Planet::Mercury.idx()] = Rasi(11);
        rasi[Planet::Jupiter.idx()] = Rasi(0);
        rasi[Planet::Venus.idx()] = Rasi(11);
        rasi[Planet::Saturn.idx()] = Rasi(0);
        rasi[Planet::Rahu.idx()] = Rasi(4);
        rasi[Planet::Ketu.idx()] = Rasi(10);
        let pos = Positions { rasi, deg: [15.0; 9] };
        let a = bhava_arudhas(&pos, Rasi(5), ArudhaRules::default());
        let expect = [2, 4, 5, 4, 0, 2, 1, 9, 9, 5, 1, 6];
        for (i, e) in expect.iter().enumerate() {
            assert_eq!(a[i], Rasi(*e), "A{}", i + 1);
        }
    }
}
