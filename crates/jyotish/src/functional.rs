//! Functional nature of planets for a given lagna.
//!
//! A fixed table by lagna, mostly after BPHS (`functional_nature_planets.txt`),
//! not Jagannatha Hora's "Func." column. Rahu and Ketu have no nature of their
//! own: they act like the planets joined with them and the lord of their sign.

use crate::types::{Planet, Rasi};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FunctionalNature {
    Benefic,
    Neutral,
    Malefic,
}

impl FunctionalNature {
    // i18n: translated where shown.
    pub fn label(self) -> &'static str {
        match self {
            FunctionalNature::Benefic => "Benefic",
            FunctionalNature::Neutral => "Neutral",
            FunctionalNature::Malefic => "Malefic",
        }
    }
}

/// Nature of the Sun … Saturn (order of `Planet::SEVEN`) for each lagna, Aries
/// to Pisces: B(enefic), M(alefic), N(eutral or mixed).
const NATURES: [&[u8; 7]; 12] = [
    b"BNBMBMM", // Aries
    b"BMNBMNB", // Taurus
    b"MNMBMBN", // Gemini
    b"NBBMBMN", // Cancer
    b"BNBMBMM", // Leo
    b"NMMBMBN", // Virgo
    b"MNMBMNB", // Libra
    b"BBNMBMM", // Scorpio
    b"BNBNNMN", // Sagittarius
    b"NMMBMBB", // Capricorn
    b"NMMNMBB", // Aquarius
    b"MBBMBMM", // Pisces
];

/// Functional nature of `p` for `lagna`; `rasi_of` gives each planet's sign in
/// the same chart. None for Uranus, Neptune and Pluto.
///
/// Rahu and Ketu take the nature most of the planets in their sign have, a
/// neutral one counting only when all there are neutral. With none there, or
/// as many benefics as malefics, they take that of the sign's lord.
pub fn functional_nature(p: Planet, lagna: Rasi, rasi_of: impl Fn(Planet) -> Rasi) -> Option<FunctionalNature> {
    let of_seven = |q: Planet| match NATURES[lagna.idx()][q.idx()] {
        b'B' => FunctionalNature::Benefic,
        b'M' => FunctionalNature::Malefic,
        _ => FunctionalNature::Neutral,
    };
    if p.is_outer() {
        return None;
    }
    if !p.is_node() {
        return Some(of_seven(p));
    }
    let sign = rasi_of(p);
    let with: Vec<_> = Planet::SEVEN.into_iter().filter(|&q| rasi_of(q) == sign).map(of_seven).collect();
    let count = |nature| with.iter().filter(|&&w| w == nature).count();
    let (good, bad) = (count(FunctionalNature::Benefic), count(FunctionalNature::Malefic));
    Some(match good.cmp(&bad) {
        std::cmp::Ordering::Greater => FunctionalNature::Benefic,
        std::cmp::Ordering::Less => FunctionalNature::Malefic,
        _ if good == 0 && !with.is_empty() => FunctionalNature::Neutral,
        _ => of_seven(sign.lord()),
    })
}

/// Whether the Moon is a natural benefic: from Shukla Ashtami to Krishna
/// Ashtami (Moon 84°-276° ahead of the Sun), as Jagannatha Hora counts it.
pub fn moon_is_benefic(chart: &crate::Chart) -> bool {
    let elong = crate::norm360(chart.pos(Planet::Moon).lon - chart.pos(Planet::Sun).lon);
    (84.0..276.0).contains(&elong)
}

/// Natural nature: Jupiter, Venus and Mercury are natural benefics, and the
/// Moon when [`moon_is_benefic`]; the Sun, Mars, Saturn, Rahu and Ketu are
/// natural malefics. The same in every divisional chart; None for Uranus,
/// Neptune and Pluto.
pub fn natural_nature(chart: &crate::Chart, p: Planet) -> Option<FunctionalNature> {
    use Planet::*;
    match p {
        Jupiter | Venus | Mercury => Some(FunctionalNature::Benefic),
        Moon if moon_is_benefic(chart) => Some(FunctionalNature::Benefic),
        Moon | Sun | Mars | Saturn | Rahu | Ketu => Some(FunctionalNature::Malefic),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use FunctionalNature::*;

    /// The table against the document it was taken from, and the houses the
    /// document gives each planet.
    #[test]
    fn natures_match_document() {
        let doc = include_str!("../tests/functional_natures.txt");
        for lagna in (0..12).map(Rasi) {
            let row = doc.lines().find(|l| l.starts_with(lagna.name())).unwrap();
            let cells: Vec<&str> = row.split('|').collect();
            for p in Planet::SEVEN {
                let mut houses: Vec<i32> = p.own_rasis().iter().map(|r| lagna.count_to(*r)).collect();
                houses.sort();
                let houses: Vec<String> = houses.iter().map(|h| h.to_string()).collect();
                let entry = format!("{} ({})", p.name(), houses.join(","));
                let nature = functional_nature(p, lagna, |_| lagna).unwrap();
                let cell = match nature {
                    Benefic => cells[1],
                    Malefic => cells[2],
                    Neutral => cells[3],
                };
                assert!(cell.contains(&entry), "{} lagna: {entry} {nature:?}", lagna.name());
            }
        }
    }

    #[test]
    fn nodes_follow_companions_then_sign_lord() {
        // Taurus lagna, Rahu in Capricorn (lord Saturn, a benefic); the
        // planets listed are with it, the others in Aries.
        let rahu = |with: &[Planet]| {
            let rasi_of = |q| Rasi(if q == Planet::Rahu || with.contains(&q) { 9 } else { 0 });
            functional_nature(Planet::Rahu, Rasi(1), rasi_of).unwrap()
        };
        assert_eq!(rahu(&[]), Benefic);
        assert_eq!(rahu(&[Planet::Moon]), Malefic);
        assert_eq!(rahu(&[Planet::Moon, Planet::Sun]), Benefic);
        assert_eq!(rahu(&[Planet::Moon, Planet::Jupiter, Planet::Sun]), Malefic);
        assert_eq!(rahu(&[Planet::Venus]), Neutral);
        assert_eq!(rahu(&[Planet::Venus, Planet::Mars]), Neutral);
        assert_eq!(rahu(&[Planet::Venus, Planet::Moon]), Malefic);
        // Uranus, Neptune, Pluto and the other node do not count.
        assert_eq!(rahu(&[Planet::Ketu, Planet::Pluto]), Benefic);
    }
}
