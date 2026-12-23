//! Rasis (signs) and planets. Chapters 2 and 3 of the book.

use std::fmt;

/// A rasi (sign). `0` = Aries … `11` = Pisces.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct Rasi(pub u8);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Modality {
    Movable,
    Fixed,
    Dual,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Element {
    Fire,
    Earth,
    Air,
    Water,
}

// i18n: translated where shown.
const RASI_NAMES: [&str; 12] = [
    "Aries",
    "Taurus",
    "Gemini",
    "Cancer",
    "Leo",
    "Virgo",
    "Libra",
    "Scorpio",
    "Sagittarius",
    "Capricorn",
    "Aquarius",
    "Pisces",
];
const RASI_SHORT: [&str; 12] = ["Ari", "Tau", "Gem", "Can", "Leo", "Vir", "Lib", "Sco", "Sag", "Cap", "Aqu", "Pis"];
const RASI_ABBR: [&str; 12] = ["Ar", "Ta", "Ge", "Cn", "Le", "Vi", "Li", "Sc", "Sg", "Cp", "Aq", "Pi"];
const RASI_GLYPHS: [&str; 12] = ["♈", "♉", "♊", "♋", "♌", "♍", "♎", "♏", "♐", "♑", "♒", "♓"];

impl Rasi {
    pub const ALL: [Rasi; 12] =
        [Rasi(0), Rasi(1), Rasi(2), Rasi(3), Rasi(4), Rasi(5), Rasi(6), Rasi(7), Rasi(8), Rasi(9), Rasi(10), Rasi(11)];

    pub fn of(lon: f64) -> Rasi {
        Rasi(((crate::norm360(lon) / 30.0).floor() as u8).min(11))
    }

    pub fn idx(self) -> usize {
        self.0 as usize
    }

    /// The `n`th rasi counted zodiacally from this one (1st = itself).
    pub fn nth(self, n: i32) -> Rasi {
        Rasi(((self.0 as i32 + n - 1).rem_euclid(12)) as u8)
    }

    /// The `n`th rasi counted anti-zodiacally from this one (1st = itself).
    pub fn nth_back(self, n: i32) -> Rasi {
        Rasi(((self.0 as i32 - (n - 1)).rem_euclid(12)) as u8)
    }

    /// Count of rasis from `self` to `to`, zodiacally, inclusive (same rasi = 1).
    pub fn count_to(self, to: Rasi) -> i32 {
        (to.0 as i32 - self.0 as i32).rem_euclid(12) + 1
    }

    /// Count of rasis from `self` to `to`, anti-zodiacally, inclusive.
    pub fn count_back_to(self, to: Rasi) -> i32 {
        (self.0 as i32 - to.0 as i32).rem_euclid(12) + 1
    }

    /// Ar, Ge, Le... are odd (the 1st, 3rd, 5th... signs).
    pub fn is_odd(self) -> bool {
        self.0.is_multiple_of(2)
    }

    pub fn modality(self) -> Modality {
        match self.0 % 3 {
            0 => Modality::Movable,
            1 => Modality::Fixed,
            _ => Modality::Dual,
        }
    }

    pub fn element(self) -> Element {
        match self.0 % 4 {
            0 => Element::Fire,
            1 => Element::Earth,
            2 => Element::Air,
            _ => Element::Water,
        }
    }

    /// Odd-footed signs: Ar, Ta, Ge, Li, Sc, Sg (used by Narayana dasa).
    pub fn is_odd_footed(self) -> bool {
        matches!(self.0, 0 | 1 | 2 | 6 | 7 | 8)
    }

    /// Lord of the rasi (Sc → Mars, Aq → Saturn; see [`Rasi::co_lord`]).
    pub fn lord(self) -> Planet {
        use Planet::*;
        [Mars, Venus, Mercury, Moon, Sun, Mercury, Venus, Mars, Jupiter, Saturn, Saturn, Jupiter][self.idx()]
    }

    /// Second lord of Scorpio (Ketu) and Aquarius (Rahu).
    pub fn co_lord(self) -> Option<Planet> {
        match self.0 {
            7 => Some(Planet::Ketu),
            10 => Some(Planet::Rahu),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        RASI_NAMES[self.idx()]
    }
    pub fn short(self) -> &'static str {
        RASI_SHORT[self.idx()]
    }
    pub fn abbr(self) -> &'static str {
        RASI_ABBR[self.idx()]
    }
    pub fn glyph(self) -> &'static str {
        RASI_GLYPHS[self.idx()]
    }

    /// Rasi aspects (rasi drishti), chapter 10.3: movable signs aspect fixed signs
    /// except the adjacent one, fixed aspect movable except the adjacent one, and
    /// dual signs aspect the other dual signs.
    pub fn aspects(self, other: Rasi) -> bool {
        if self == other {
            return false;
        }
        match (self.modality(), other.modality()) {
            (Modality::Dual, Modality::Dual) => true,
            (Modality::Movable, Modality::Fixed) => other != self.nth(2),
            (Modality::Fixed, Modality::Movable) => other != self.nth(12),
            _ => false,
        }
    }
}

impl fmt::Display for Rasi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.short())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum Planet {
    Sun,
    Moon,
    Mars,
    Mercury,
    Jupiter,
    Venus,
    Saturn,
    Rahu,
    Ketu,
    Uranus,
    Neptune,
    Pluto,
}

impl Planet {
    /// The nine grahas used in Vedic astrology.
    pub const GRAHAS: [Planet; 9] = [
        Planet::Sun,
        Planet::Moon,
        Planet::Mars,
        Planet::Mercury,
        Planet::Jupiter,
        Planet::Venus,
        Planet::Saturn,
        Planet::Rahu,
        Planet::Ketu,
    ];
    /// The seven visible planets (weekday order).
    pub const SEVEN: [Planet; 7] =
        [Planet::Sun, Planet::Moon, Planet::Mars, Planet::Mercury, Planet::Jupiter, Planet::Venus, Planet::Saturn];
    pub const ALL: [Planet; 12] = [
        Planet::Sun,
        Planet::Moon,
        Planet::Mars,
        Planet::Mercury,
        Planet::Jupiter,
        Planet::Venus,
        Planet::Saturn,
        Planet::Rahu,
        Planet::Ketu,
        Planet::Uranus,
        Planet::Neptune,
        Planet::Pluto,
    ];
    pub const OUTER: [Planet; 3] = [Planet::Uranus, Planet::Neptune, Planet::Pluto];

    pub fn idx(self) -> usize {
        self as usize
    }

    pub fn abbr(self) -> &'static str {
        ["Su", "Mo", "Ma", "Me", "Ju", "Ve", "Sa", "Ra", "Ke", "Ur", "Ne", "Pl"][self.idx()]
    }

    // i18n: translated where shown.
    pub fn name(self) -> &'static str {
        ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu", "Uranus", "Neptune", "Pluto"]
            [self.idx()]
    }

    pub fn is_node(self) -> bool {
        matches!(self, Planet::Rahu | Planet::Ketu)
    }

    pub fn is_outer(self) -> bool {
        matches!(self, Planet::Uranus | Planet::Neptune | Planet::Pluto)
    }

    /// Exaltation rasi and deep exaltation degree (Table 6).
    pub fn exaltation(self) -> Option<(Rasi, f64)> {
        use Planet::*;
        Some(match self {
            Sun => (Rasi(0), 10.0),
            Moon => (Rasi(1), 3.0),
            Mars => (Rasi(9), 28.0),
            Mercury => (Rasi(5), 15.0),
            Jupiter => (Rasi(3), 5.0),
            Venus => (Rasi(11), 27.0),
            Saturn => (Rasi(6), 20.0),
            Rahu => (Rasi(2), 20.0),
            Ketu => (Rasi(8), 20.0),
            _ => return None,
        })
    }

    pub fn debilitation(self) -> Option<Rasi> {
        self.exaltation().map(|(r, _)| r.nth(7))
    }

    /// Moolatrikona rasi (Table 6).
    pub fn moolatrikona(self) -> Option<Rasi> {
        use Planet::*;
        Some(Rasi(match self {
            Sun => 4,
            Moon => 1,
            Mars => 0,
            Mercury => 5,
            Jupiter => 8,
            Venus => 6,
            Saturn => 10,
            Rahu => 5,
            Ketu => 11,
            _ => return None,
        }))
    }

    /// Rasis owned by the planet.
    pub fn own_rasis(self) -> Vec<Rasi> {
        match self {
            Planet::Rahu => vec![Rasi(10)],
            Planet::Ketu => vec![Rasi(7)],
            p if p.is_outer() => vec![],
            p => Rasi::ALL.iter().copied().filter(|r| r.lord() == p).collect(),
        }
    }

    /// Jupiter, Venus are natural benefics; Mercury and Moon conditionally
    /// (handled by callers). Sun, Mars, Saturn, Rahu, Ketu are natural malefics.
    pub fn is_natural_malefic(self) -> bool {
        matches!(self, Planet::Sun | Planet::Mars | Planet::Saturn | Planet::Rahu | Planet::Ketu)
    }

    /// Houses aspected by graha drishti (chapter 10.2), counted from the
    /// planet's sign: all aspect the 7th; Mars also the 4th and 8th, Jupiter the
    /// 5th and 9th, Saturn the 3rd and 10th. Rahu and Ketu also aspect the 5th and
    /// 9th, as in many traditions (the book gives them only the 7th). Uranus,
    /// Neptune and Pluto have no graha drishti.
    pub fn drishti_houses(self) -> &'static [i32] {
        match self {
            Planet::Mars => &[4, 7, 8],
            Planet::Jupiter | Planet::Rahu | Planet::Ketu => &[5, 7, 9],
            Planet::Saturn => &[3, 7, 10],
            p if p.is_outer() => &[],
            _ => &[7],
        }
    }

    /// Rasis aspected by graha drishti from a planet in rasi `from`.
    pub fn aspected_rasis(self, from: Rasi) -> Vec<Rasi> {
        self.drishti_houses().iter().map(|&h| from.nth(h)).collect()
    }

    /// Vimshottari dasa years (Table 38).
    pub fn vimshottari_years(self) -> f64 {
        use Planet::*;
        match self {
            Sun => 6.0,
            Moon => 10.0,
            Mars => 7.0,
            Rahu => 18.0,
            Jupiter => 16.0,
            Saturn => 19.0,
            Mercury => 17.0,
            Ketu => 7.0,
            Venus => 20.0,
            _ => 0.0,
        }
    }
}

impl fmt::Display for Planet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.abbr())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counting() {
        let ge = Rasi(2);
        assert_eq!(ge.count_to(Rasi(10)), 9); // Ge → Aq = 9 (arudha example)
        assert_eq!(Rasi(10).nth(9), Rasi(6)); // 9th from Aq = Li
        assert_eq!(Rasi(7).nth_back(6), Rasi(2)); // 6th from Sc backwards = Ge
    }

    #[test]
    fn graha_drishti() {
        // Example 34: Jupiter in Ge, Mars in Le, Saturn in Sg.
        assert_eq!(Planet::Jupiter.aspected_rasis(Rasi(2)), vec![Rasi(6), Rasi(8), Rasi(10)]);
        assert_eq!(Planet::Mars.aspected_rasis(Rasi(4)), vec![Rasi(7), Rasi(10), Rasi(11)]);
        assert_eq!(Planet::Saturn.aspected_rasis(Rasi(8)), vec![Rasi(10), Rasi(2), Rasi(5)]);
        // Blair's Mars in Taurus: Leo, Scorpio, Sagittarius.
        assert_eq!(Planet::Mars.aspected_rasis(Rasi(1)), vec![Rasi(4), Rasi(7), Rasi(8)]);
        assert_eq!(Planet::Sun.aspected_rasis(Rasi(1)), vec![Rasi(7)]);
        assert!(Planet::Uranus.aspected_rasis(Rasi(1)).is_empty());
        // Blair's Rahu in Capricorn: Taurus, Cancer, Virgo.
        assert_eq!(Planet::Rahu.aspected_rasis(Rasi(9)), vec![Rasi(1), Rasi(3), Rasi(5)]);
    }

    #[test]
    fn rasi_aspects() {
        // Aries (movable) aspects Le, Sc, Aq but not Ta.
        assert!(Rasi(0).aspects(Rasi(4)));
        assert!(Rasi(0).aspects(Rasi(7)));
        assert!(Rasi(0).aspects(Rasi(10)));
        assert!(!Rasi(0).aspects(Rasi(1)));
        // Taurus (fixed) aspects Cn, Li, Cp but not Ar.
        assert!(Rasi(1).aspects(Rasi(3)));
        assert!(!Rasi(1).aspects(Rasi(0)));
        // Dual aspect dual.
        assert!(Rasi(2).aspects(Rasi(5)));
        assert!(!Rasi(2).aspects(Rasi(3)));
    }
}
