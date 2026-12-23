//! Ashtakavarga (chapter 12): bhinnashtakavarga (BAV) of the seven planets and
//! of the lagna, and the sarvashtakavarga (SAV = sum of the seven planets' BAVs).

use crate::types::{Planet, Rasi};

/// Benefic places (houses counted from each contributor) for each planet's BAV.
/// Contributors are, in order: Sun, Moon, Mars, Mercury, Jupiter, Venus, Saturn, Lagna.
const TABLE: [[&[u8]; 8]; 7] = [
    // Sun (48)
    [
        &[1, 2, 4, 7, 8, 9, 10, 11],
        &[3, 6, 10, 11],
        &[1, 2, 4, 7, 8, 9, 10, 11],
        &[3, 5, 6, 9, 10, 11, 12],
        &[5, 6, 9, 11],
        &[6, 7, 12],
        &[1, 2, 4, 7, 8, 9, 10, 11],
        &[3, 4, 6, 10, 11, 12],
    ],
    // Moon (49)
    [
        &[3, 6, 7, 8, 10, 11],
        &[1, 3, 6, 7, 10, 11],
        &[2, 3, 5, 6, 9, 10, 11],
        &[1, 3, 4, 5, 7, 8, 10, 11],
        &[1, 4, 7, 8, 10, 11, 12],
        &[3, 4, 5, 7, 9, 10, 11],
        &[3, 5, 6, 11],
        &[3, 6, 10, 11],
    ],
    // Mars (39)
    [
        &[3, 5, 6, 10, 11],
        &[3, 6, 11],
        &[1, 2, 4, 7, 8, 10, 11],
        &[3, 5, 6, 11],
        &[6, 10, 11, 12],
        &[6, 8, 11, 12],
        &[1, 4, 7, 8, 9, 10, 11],
        &[1, 3, 6, 10, 11],
    ],
    // Mercury (54)
    [
        &[5, 6, 9, 11, 12],
        &[2, 4, 6, 8, 10, 11],
        &[1, 2, 4, 7, 8, 9, 10, 11],
        &[1, 3, 5, 6, 9, 10, 11, 12],
        &[6, 8, 11, 12],
        &[1, 2, 3, 4, 5, 8, 9, 11],
        &[1, 2, 4, 7, 8, 9, 10, 11],
        &[1, 2, 4, 6, 8, 10, 11],
    ],
    // Jupiter (56)
    [
        &[1, 2, 3, 4, 7, 8, 9, 10, 11],
        &[2, 5, 7, 9, 11],
        &[1, 2, 4, 7, 8, 10, 11],
        &[1, 2, 4, 5, 6, 9, 10, 11],
        &[1, 2, 3, 4, 7, 8, 10, 11],
        &[2, 5, 6, 9, 10, 11],
        &[3, 5, 6, 12],
        &[1, 2, 4, 5, 6, 7, 9, 10, 11],
    ],
    // Venus (52)
    [
        &[8, 11, 12],
        &[1, 2, 3, 4, 5, 8, 9, 11, 12],
        &[3, 5, 6, 9, 11, 12],
        &[3, 5, 6, 9, 11],
        &[5, 8, 9, 10, 11],
        &[1, 2, 3, 4, 5, 8, 9, 10, 11],
        &[3, 4, 5, 8, 9, 10, 11],
        &[1, 2, 3, 4, 5, 8, 9, 11],
    ],
    // Saturn (39)
    [
        &[1, 2, 4, 7, 8, 10, 11],
        &[3, 6, 11],
        &[3, 5, 6, 10, 11, 12],
        &[6, 8, 9, 10, 11, 12],
        &[5, 6, 11, 12],
        &[6, 11, 12],
        &[3, 5, 6, 11],
        &[1, 3, 4, 6, 10, 11],
    ],
];

/// The lagna's BAV (49 bindus), same contributor order.
const LAGNA_TABLE: [&[u8]; 8] = [
    &[3, 4, 6, 10, 11, 12],
    &[3, 6, 10, 11, 12],
    &[1, 3, 6, 10, 11],
    &[1, 2, 4, 6, 8, 10, 11],
    &[1, 2, 4, 5, 6, 7, 9, 10, 11],
    &[1, 2, 3, 4, 5, 8, 9],
    &[1, 3, 4, 6, 10, 11],
    &[3, 6, 10, 11],
];

#[derive(Clone, Debug)]
pub struct Ashtakavarga {
    /// `bav[planet][rasi]` for the seven planets.
    pub bav: [[u8; 12]; 7],
    /// The lagna's BAV (not part of the SAV).
    pub lagna_bav: [u8; 12],
    pub sav: [u8; 12],
}

impl Ashtakavarga {
    /// `rasi_of` gives the rasi of each of the seven planets; `lagna` the lagna rasi.
    pub fn compute(rasi_of: impl Fn(Planet) -> Rasi, lagna: Rasi) -> Ashtakavarga {
        let contributors: [Rasi; 8] = std::array::from_fn(|i| if i < 7 { rasi_of(Planet::SEVEN[i]) } else { lagna });
        let bav_of = |table: &[&[u8]; 8]| {
            let mut row = [0u8; 12];
            for (ci, houses) in table.iter().enumerate() {
                for &h in houses.iter() {
                    row[contributors[ci].nth(h as i32).idx()] += 1;
                }
            }
            row
        };
        let bav: [[u8; 12]; 7] = std::array::from_fn(|i| bav_of(&TABLE[i]));
        let lagna_bav = bav_of(&LAGNA_TABLE);
        let mut sav = [0u8; 12];
        for row in &bav {
            for (i, v) in row.iter().enumerate() {
                sav[i] += v;
            }
        }
        Ashtakavarga { bav, lagna_bav, sav }
    }

    /// Bindus of a planet in its own BAV in the rasi it occupies.
    pub fn own_bindus(&self, p: Planet, r: Rasi) -> Option<u8> {
        (p.idx() < 7).then(|| self.bav[p.idx()][r.idx()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn totals() {
        let av = Ashtakavarga::compute(|p| Rasi(p.idx() as u8), Rasi(3));
        let totals: Vec<u32> = av.bav.iter().map(|r| r.iter().map(|&x| x as u32).sum()).collect();
        assert_eq!(totals, vec![48, 49, 39, 54, 56, 52, 39]);
        assert_eq!(av.sav.iter().map(|&x| x as u32).sum::<u32>(), 337);
        assert_eq!(av.lagna_bav.iter().map(|&x| x as u32).sum::<u32>(), 49);
    }
}
