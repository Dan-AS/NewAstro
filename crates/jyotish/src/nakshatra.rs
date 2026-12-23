//! Nakshatras (constellations), padas, name syllables and Vimshottari
//! sub-divisions (star lord / sub lord / sub-sub lord).

use crate::types::Planet;

pub const NAK_SPAN: f64 = 360.0 / 27.0;

pub const NAMES: [&str; 27] = [
    "Ashwini",
    "Bharani",
    "Krittika",
    "Rohini",
    "Mrigashira",
    "Ardra",
    "Punarvasu",
    "Pushya",
    "Ashlesha",
    "Magha",
    "PPhalguni",
    "UPhalguni",
    "Hasta",
    "Chitra",
    "Swati",
    "Vishakha",
    "Anuradha",
    "Jyeshtha",
    "Moola",
    "PShadha",
    "UShadha",
    "Shravana",
    "Dhanishtha",
    "Shatabishak",
    "PBhadra",
    "UBhadra",
    "Revati",
];

/// Vimshottari order of lords, starting with Ashwini's lord Ketu.
pub const VIMSHOTTARI_ORDER: [Planet; 9] = [
    Planet::Ketu,
    Planet::Venus,
    Planet::Sun,
    Planet::Moon,
    Planet::Mars,
    Planet::Rahu,
    Planet::Jupiter,
    Planet::Saturn,
    Planet::Mercury,
];

/// Name syllables (avakahada chakra) for the 108 padas, in Jagannatha Hora's spelling.
const SYLLABLES: [[&str; 4]; 27] = [
    ["Chu", "Chay", "Cho", "La"],
    ["Lee", "Lu", "Lay", "Lo"],
    ["Aa", "Ee", "Oo", "Ay"],
    ["Oh", "Va", "Vee", "Vo"],
    ["Vay", "Vo", "Ka", "Kee"],
    ["Ku", "Gha", "Ng", "Chha"],
    ["Kay", "Ko", "Ha", "Hee"],
    ["Hu", "Hay", "Ho", "Dah"],
    ["Dee", "Du", "Day", "Doh"],
    ["Ma", "Mee", "Mu", "May"],
    ["Mo", "Ta", "Tee", "Tu"],
    ["Tay", "To", "Pa", "Pee"],
    ["Pu", "Sha", "Na", "Tha"],
    ["Pay", "Poh", "Ra", "Ree"],
    ["Ru", "Ray", "Ro", "Ta"],
    ["Tee", "Tu", "Tay", "To"],
    ["Na", "Nee", "Nu", "Nay"],
    ["No", "Ya", "Yee", "Yu"],
    ["Yay", "Yo", "Ba", "Bee"],
    ["Bu", "Dha", "Bha", "Dha"],
    ["Bay", "Bo", "Ja", "Jee"],
    ["Khi", "Khu", "Khe", "Kho"],
    ["Ga", "Gee", "Gu", "Gay"],
    ["Go", "Sa", "See", "Su"],
    ["Say", "So", "Da", "Dee"],
    ["Du", "Tha", "Jha", "Da"],
    ["Day", "Doh", "Cha", "Chee"],
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NakshatraInfo {
    /// 0 = Ashwini … 26 = Revati.
    pub index: usize,
    /// 1-4.
    pub pada: usize,
    /// Fraction of the nakshatra already traversed, `[0, 1)`.
    pub fraction: f64,
}

impl NakshatraInfo {
    pub fn of(lon: f64) -> NakshatraInfo {
        let lon = crate::norm360(lon);
        let x = lon / NAK_SPAN;
        let index = (x.floor() as usize).min(26);
        let fraction = x - index as f64;
        let pada = ((fraction * 4.0).floor() as usize).min(3) + 1;
        NakshatraInfo { index, pada, fraction }
    }

    pub fn name(&self) -> &'static str {
        NAMES[self.index]
    }

    pub fn lord(&self) -> Planet {
        VIMSHOTTARI_ORDER[self.index % 9]
    }

    pub fn syllable(&self) -> &'static str {
        SYLLABLES[self.index][self.pada - 1]
    }
}

/// The four name syllables of a nakshatra (0 = Ashwini), pada 1 first.
pub fn syllables(index: usize) -> [&'static str; 4] {
    SYLLABLES[index]
}

/// Position in the Vimshottari order of a planet.
pub fn vimshottari_pos(p: Planet) -> usize {
    VIMSHOTTARI_ORDER.iter().position(|&q| q == p).unwrap_or(0)
}

/// Star lord, sub lord and sub-sub lord of a longitude (KP-style divisions in
/// proportion to Vimshottari years).
pub fn sub_lords(lon: f64) -> (Planet, Planet, Planet) {
    let n = NakshatraInfo::of(lon);
    let star = n.lord();
    let (sub, frac) = divide(star, n.fraction);
    let (subsub, _) = divide(sub, frac);
    (star, sub, subsub)
}

/// Divide a unit span into 9 parts in Vimshottari proportions starting with
/// `first`; return the lord of the part containing `frac` and the fraction
/// traversed within that part.
fn divide(first: Planet, frac: f64) -> (Planet, f64) {
    let start = vimshottari_pos(first);
    let mut acc = 0.0;
    for i in 0..9 {
        let p = VIMSHOTTARI_ORDER[(start + i) % 9];
        let len = p.vimshottari_years() / 120.0;
        if frac < acc + len || i == 8 {
            return (p, ((frac - acc) / len).clamp(0.0, 1.0));
        }
        acc += len;
    }
    unreachable!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sub_lords_of_blair_lagna() {
        // Lagna 11Ta39:07 in JH: Rohini pada 1, Mo/Ma/Ke.
        let lon = 30.0 + 11.0 + 39.0 / 60.0 + 7.0 / 3600.0;
        let n = NakshatraInfo::of(lon);
        assert_eq!(n.name(), "Rohini");
        assert_eq!(n.pada, 1);
        assert_eq!(n.syllable(), "Oh");
        assert_eq!(sub_lords(lon), (Planet::Moon, Planet::Mars, Planet::Ketu));
    }
}
