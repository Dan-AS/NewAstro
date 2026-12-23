//! Navatara and nadi nakshatras: the 27 nakshatras counted from a janma
//! nakshatra (the Moon's, the lagna's or another point's), in nine taras of
//! three paryayas, with the nadi nakshatras' added roles (Jati 4th, Matru
//! 8th, Karma 10th, Sanghatika 16th, Samudaya 18th, Aadhana 19th, Vinasha
//! 23rd, Manasa 25th, Abhishekha 27th) as in the book's table. Jagannatha
//! Hora's special taras count 28 nakshatras with Abhijit, so some fall
//! elsewhere there.

use crate::chart::{Body, Chart};
use crate::nakshatra::NakshatraInfo;
use crate::types::Planet;

// i18n: the second text of each row, translated where shown.
/// The nine taras with their meanings.
pub const TARAS: [(&str, &str); 9] = [
    ("Janma", "birth"),
    ("Sampat", "wealth"),
    ("Vipat", "danger"),
    ("Kshema", "happiness"),
    ("Prayatak", "obstacles"),
    ("Sadhana", "attainment"),
    ("Naidhana", "poverty"),
    ("Mitra", "friend"),
    ("Param Mitra", "great friend"),
];

/// Nadi nakshatras by their count from janma (1-27).
pub const NADI: [(usize, &str); 10] = [
    (1, "Janma"),
    (4, "Jati"),
    (8, "Matru"),
    (10, "Karma"),
    (16, "Sanghatika"),
    (18, "Samudaya"),
    (19, "Aadhana"),
    (23, "Vinasha"),
    (25, "Manasa"),
    (27, "Abhishekha"),
];

/// The nadi role of the `count`th nakshatra from janma (1-27).
pub fn nadi(count: usize) -> Option<&'static str> {
    NADI.iter().find(|n| n.0 == count).map(|n| n.1)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    /// 1-27, counted from janma.
    pub count: usize,
    /// 0 = Ashwini … 26 = Revati.
    pub nakshatra: usize,
    pub nadi: Option<&'static str>,
    /// The lagna and planets in this nakshatra, lagna first.
    pub bodies: Vec<Body>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    /// The point whose nakshatra is janma.
    pub from: Body,
    /// `rows[tara][paryaya]`.
    pub rows: [[Cell; 3]; 9],
}

impl Table {
    pub fn new(chart: &Chart, from: Body) -> Table {
        let janma = NakshatraInfo::of(chart.nak_lon(from)).index;
        let bodies: Vec<(Body, usize)> = std::iter::once(Body::Lagna)
            .chain(Planet::GRAHAS.into_iter().map(Body::Planet))
            .map(|b| (b, NakshatraInfo::of(chart.nak_lon(b)).index))
            .collect();
        let rows = std::array::from_fn(|t| {
            std::array::from_fn(|p| {
                let count = p * 9 + t + 1;
                let nakshatra = (janma + count - 1) % 27;
                Cell {
                    count,
                    nakshatra,
                    nadi: nadi(count),
                    bodies: bodies.iter().filter(|b| b.1 == nakshatra).map(|b| b.0).collect(),
                }
            })
        });
        Table { from, rows }
    }

    /// The lord shared by the three nakshatras of tara `t` (0-8).
    pub fn lord(&self, t: usize) -> Planet {
        NakshatraInfo { index: self.rows[t][0].nakshatra, pada: 1, fraction: 0.0 }.lord()
    }

    /// The cell holding the `count`th nakshatra from janma (1-27).
    pub fn cell(&self, count: usize) -> &Cell {
        &self.rows[(count - 1) % 9][(count - 1) / 9]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nadi_positions() {
        assert_eq!(nadi(16), Some("Sanghatika"));
        assert_eq!(nadi(23), Some("Vinasha"));
        assert_eq!(nadi(2), None);
    }
}
