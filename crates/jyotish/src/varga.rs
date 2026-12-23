//! Divisional charts (vargas). Chapter 6 of the book, section 6.2.

use crate::lang::tr;
use crate::types::{Element, Modality, Rasi};

/// The 20 divisional charts covered by the book, then the variants.
pub const VARGAS: [u32; 30] = [
    1,
    2,
    3,
    4,
    5,
    6,
    7,
    8,
    9,
    10,
    11,
    12,
    16,
    20,
    24,
    27,
    30,
    40,
    45,
    60,
    D2_IYER,
    D3_IYER,
    D4_IYER,
    D30_IYER,
    D2_KN,
    D2_SN,
    D2_US,
    D3_JAGANNATHA,
    D3_SOMANATHA,
    D24_REV,
];

/// The Iyer variants (V.P. Goel, "Comprehensive Prediction Through
/// Divisional Charts"): cyclical ("parivritti") divisions, counted on from
/// Aries through the zodiac, as Jagannatha Hora's "(Pv)" charts.
pub const IYER: [u32; 4] = [D2_IYER, D3_IYER, D4_IYER, D30_IYER];

/// Somanatha drekkana, a D-3 variant ("D3-SN"). Vargas are identified by
/// number throughout; variants get numbers that no real division uses.
pub const D3_SOMANATHA: u32 = 103;
/// Jagannatha drekkana, a D-3 variant ("D3-JN").
pub const D3_JAGANNATHA: u32 = 104;
/// Iyer (cyclical, Varanasi) hora ("D2-Iyer").
pub const D2_IYER: u32 = 105;
/// Iyer (Parivritti) drekkana ("D3-Iyer").
pub const D3_IYER: u32 = 106;
/// Iyer (cyclical) chaturthamsa ("D4-Iyer").
pub const D4_IYER: u32 = 107;
/// Iyer (cyclical, Varanasi) trimsamsa ("D30-Iyer").
pub const D30_IYER: u32 = 108;

/// Other variants, in the "Variants" menus: by division, then alphabetically
/// (D2-KN, D2-SN, D2-US, D3-JN, D3-SN, D24-Rev).
pub const VARIANTS: [u32; 6] = [D2_KN, D2_SN, D2_US, D3_JAGANNATHA, D3_SOMANATHA, D24_REV];

/// Reversed siddhamsa (P.V.R. Narasimha Rao, "Correct Siddhamsa Chart of
/// Parasara"): odd signs from Leo onward,
/// even signs from Cancer backward ("D24-Rev").
pub const D24_REV: u32 = 109;
/// Uma-Shambhu hora (P.V.R. Narasimha Rao):
/// two cycles of the zodiac from Aries over the 24 horas, the two horas of
/// even signs taken in reverse ("D2-US").
pub const D2_US: u32 = 110;
/// Kashinatha hora (Sanjay Rath's tradition):
/// the Sun's hora goes to the day sign of the sign's
/// lord, the Moon's hora to its night sign ("D2-KN").
pub const D2_KN: u32 = 111;
/// Samasaptaka hora: the first half of a
/// sign stays in it, the second half goes to the 7th from it ("D2-SN").
pub const D2_SN: u32 = 112;

/// The standard vargas that have variants (with the same number of parts).
pub const VARIANT_BASES: [u32; 5] = [2, 3, 4, 24, 30];

/// The standard varga a chart is a variant of (itself for a standard one).
pub fn base_of(n: u32) -> u32 {
    divisions(n)
}

/// A standard varga and its variants: the standard one first, then the
/// variants in menu order.
pub fn variants_of(base: u32) -> Vec<u32> {
    VARGAS.into_iter().filter(|&n| divisions(n) == base).collect()
}

/// Number of parts each sign is divided into (3 for the D-3 variants).
pub fn divisions(n: u32) -> u32 {
    match n {
        D3_SOMANATHA | D3_JAGANNATHA | D3_IYER => 3,
        D2_IYER | D2_US | D2_KN | D2_SN => 2,
        D24_REV => 24,
        D4_IYER => 4,
        D30_IYER => 30,
        n => n,
    }
}

/// `D9`, `D3-SN`.
pub fn short_name(n: u32) -> String {
    match n {
        D3_SOMANATHA => "D3-SN".into(),
        D3_JAGANNATHA => "D3-JN".into(),
        D24_REV => "D24-Rev".into(),
        D2_US => "D2-US".into(),
        D2_KN => "D2-KN".into(),
        D2_SN => "D2-SN".into(),
        n if IYER.contains(&n) => format!("D{}-Iyer", divisions(n)),
        n => format!("D{n}"),
    }
}

pub fn varga_name(n: u32) -> &'static str {
    match n {
        1 => "Rasi",
        2 => "Hora",
        3 => "Drekkana",
        4 => "Chaturthamsa",
        5 => "Panchamsa",
        6 => "Shashthamsa",
        7 => "Saptamsa",
        8 => "Ashtamsa",
        9 => "Navamsa",
        10 => "Dasamsa",
        11 => "Rudramsa",
        12 => "Dwadasamsa",
        16 => "Shodasamsa",
        20 => "Vimsamsa",
        24 => "Chaturvimsamsa",
        27 => "Nakshatramsa",
        30 => "Trimsamsa",
        40 => "Khavedamsa",
        45 => "Akshavedamsa",
        60 => "Shashtyamsa",
        D3_SOMANATHA => "Somanatha Drekkana",
        D3_JAGANNATHA => "Jagannatha Drekkana",
        // The Iyer variants by their varga's name ("D3-Iyer Drekkana").
        D2_IYER => "Hora",
        D3_IYER => "Drekkana",
        D4_IYER => "Chaturthamsa",
        D30_IYER => "Trimsamsa",
        D24_REV => "Siddhamsha",
        D2_US => "Uma-Shambhu Hora",
        D2_KN => "Kashinatha Hora",
        D2_SN => "Samasaptaka Hora",
        _ => "Varga",
    }
}

/// `D9 Navamsa`, `Birth Chart` for D-1, `D3-Iyer Drekkana`.
pub fn varga_title(n: u32) -> String {
    if n == 1 {
        tr("Birth Chart").into()
    } else {
        format!("{} {}", short_name(n), varga_name(n))
    }
}

// i18n: translated where shown.
/// Signification of each divisional chart (Table 11).
pub fn varga_signification(n: u32) -> &'static str {
    match n {
        1 => "Main chart, physical matters",
        2 => "Wealth and money",
        3 => "Siblings, competition and the 3rd house",
        4 => "Home, real estate, travel, properties and fortune",
        5 => "Fame, authority and power",
        6 => "Health troubles and accidents",
        7 => "Everything related to kids (and grandkids)",
        8 => "Sudden and unexpected troubles, litigation etc",
        9 => "Dharma, fruits of the tree, marriage, partner, later life, inner self",
        10 => "Karma, career, prestige and achievements in society",
        11 => "Death and destruction",
        12 => "Parents and grandparents, ancestry",
        16 => "Vehicles, pleasures, comforts and discomforts",
        20 => "Religious activities, faith and spirituality",
        24 => "Learning, knowledge and higher education",
        27 => "Strengths and weaknesses, inherent nature",
        30 => "Evils and punishment, sub-conscious self, diseases",
        40 => "Auspicious and inauspicious events",
        45 => "All matters",
        60 => "Karmas of the past life, inner force of planets, all matters",
        D3_SOMANATHA => "D3 (Somanatha) variant, focused on sexual matters",
        D3_JAGANNATHA => "D3 (Jagannatha) variant, related to karma and life focus",
        D2_IYER => "D2 (cyclical) variant: areas of success or failure in the world",
        D3_IYER => "D3 (Parivritti, cyclical) variant",
        D4_IYER => "D4 (cyclical) variant: materialistic happiness",
        D30_IYER => "D30 (cyclical, Varanasi) variant; the Sun's lord shows the quality of the soul",
        D24_REV => "D24 variant (even signs reversed): learning, knowledge and education",
        D2_US => "D2 (Uma-Shambhu) variant: wealth",
        D2_KN => "D2 (Kashinatha) variant: the flow of wealth",
        D2_SN => "D2 (Samasaptaka) variant: wealth",
        _ => "",
    }
}

fn by_modality(r: Rasi, movable: u8, fixed: u8, dual: u8) -> Rasi {
    Rasi(match r.modality() {
        Modality::Movable => movable,
        Modality::Fixed => fixed,
        Modality::Dual => dual,
    })
}

fn by_element(r: Rasi, fire: u8, earth: u8, air: u8, water: u8) -> Rasi {
    Rasi(match r.element() {
        Element::Fire => fire,
        Element::Earth => earth,
        Element::Air => air,
        Element::Water => water,
    })
}

fn by_oddity(r: Rasi, odd: u8, even: u8) -> Rasi {
    Rasi(if r.is_odd() { odd } else { even })
}

/// Rasi occupied in D-`n` by a body at sidereal longitude `lon`.
pub fn varga_rasi(lon: f64, n: u32) -> Rasi {
    let lon = crate::norm360(lon);
    let r = Rasi::of(lon);
    let deg = lon - 30.0 * r.0 as f64;
    if n == 30 {
        return trimsamsa(r, deg);
    }
    if n == D3_SOMANATHA {
        return somanatha(r, deg);
    }
    if n == D24_REV {
        let part = ((deg * 24.0 / 30.0).floor() as i32).clamp(0, 23);
        return if r.is_odd() { Rasi(4).nth(1 + part) } else { Rasi(3).nth_back(1 + part) };
    }
    if n == D2_US {
        // The horas of Ar (1st, 2nd), Ta (2nd, 1st), ... counted on from Aries.
        let half = u8::from(deg >= 15.0);
        let k = if r.is_odd() { half } else { 1 - half };
        return Rasi((2 * r.0 + k) % 12);
    }
    if n == D2_KN {
        // Sun's hora: first half of odd signs, second half of even signs.
        let sun = r.is_odd() == (deg < 15.0);
        return kashinatha(r.lord(), sun);
    }
    if n == D2_SN {
        return if deg < 15.0 { r } else { r.nth(7) };
    }
    if IYER.contains(&n) {
        // Cyclical: the parts run on through the zodiac from Aries.
        let d = divisions(n);
        let part = ((deg * d as f64 / 30.0).floor() as u32).min(d - 1);
        return Rasi(((r.0 as u32 * d + part) % 12) as u8);
    }
    if n == D3_JAGANNATHA {
        // 1st, 5th, 9th from the movable sign of the rasi's element
        // degrees as in D-3.
        let part = ((deg / 10.0).floor() as i32).clamp(0, 2);
        return by_element(r, 0, 9, 6, 3).nth(1 + 4 * part);
    }
    let part = ((deg * n as f64 / 30.0).floor() as i32).clamp(0, n as i32 - 1); // 0-based
    let start = match n {
        1 => r,
        // Parasara hora: Sun's hora = Leo, Moon's hora = Cancer.
        2 => {
            let first_half = part == 0;
            return Rasi(if r.is_odd() == first_half { 4 } else { 3 });
        }
        // 1st, 5th, 9th from the rasi.
        3 => return r.nth(1 + 4 * part),
        // 1st, 4th, 7th, 10th from the rasi.
        4 => return r.nth(1 + 3 * part),
        5 => {
            const ODD: [u8; 5] = [0, 10, 8, 2, 6]; // Ar, Aq, Sg, Ge, Li
            const EVEN: [u8; 5] = [1, 5, 11, 9, 7]; // Ta, Vi, Pi, Cp, Sc
            return Rasi(if r.is_odd() { ODD } else { EVEN }[part as usize]);
        }
        6 => by_oddity(r, 0, 6),
        7 => {
            if r.is_odd() {
                r
            } else {
                r.nth(7)
            }
        }
        8 => by_modality(r, 0, 8, 4),
        9 => by_element(r, 0, 9, 6, 3),
        10 => {
            if r.is_odd() {
                r
            } else {
                r.nth(9)
            }
        }
        11 => Rasi((12 - r.0) % 12),
        12 => r,
        16 => by_modality(r, 0, 4, 8),
        20 => by_modality(r, 0, 8, 4),
        24 => by_oddity(r, 4, 3),
        27 => by_element(r, 0, 3, 6, 9),
        40 => by_oddity(r, 0, 6),
        45 => by_modality(r, 0, 4, 8),
        60 => r,
        // Generic "parivritti" division for other numbers: cyclic from Aries.
        _ => return Rasi(((r.0 as u32 * n + part as u32) % 12) as u8),
    };
    start.nth(part + 1)
}

fn trimsamsa(r: Rasi, deg: f64) -> Rasi {
    if r.is_odd() {
        Rasi(match deg {
            d if d < 5.0 => 0,
            d if d < 10.0 => 10,
            d if d < 18.0 => 8,
            d if d < 25.0 => 2,
            _ => 6,
        })
    } else {
        Rasi(match deg {
            d if d < 5.0 => 1,
            d if d < 12.0 => 5,
            d if d < 20.0 => 11,
            d if d < 25.0 => 9,
            _ => 7,
        })
    }
}

/// Longitude within the varga rasi, as shown in Jagannatha Hora: `(lon * n) mod 30`.
pub fn varga_degree(lon: f64, n: u32) -> f64 {
    if IYER.contains(&n) {
        return varga_degree(lon, divisions(n));
    }
    if n == D3_JAGANNATHA || n == D2_KN || n == D2_SN {
        return varga_degree(lon, divisions(n));
    }
    if n == D24_REV || n == D2_US {
        // Counted backwards in even signs (Jagannatha Hora).
        let lon = crate::norm360(lon);
        let d = (lon * divisions(n) as f64).rem_euclid(30.0);
        return if Rasi::of(lon).is_odd() { d } else { (30.0 - d).rem_euclid(30.0) };
    }
    if n == D3_SOMANATHA {
        // As for D-3, but counted backwards in even signs (Jagannatha Hora).
        let lon = crate::norm360(lon);
        let d = (lon * 3.0).rem_euclid(30.0);
        return if Rasi::of(lon).is_odd() { d } else { (30.0 - d).rem_euclid(30.0) };
    }
    (crate::norm360(lon) * n as f64).rem_euclid(30.0)
}

/// Kashinatha hora: the day sign (Sun's hora) or night sign (Moon's hora)
/// of a planet's two signs (Saravali's day signs Le-Sc, Aq, Pi); Cancer and
/// Leo for the luminaries.
fn kashinatha(lord: crate::types::Planet, sun: bool) -> Rasi {
    use crate::types::Planet::*;
    let (day, night) = match lord {
        Mars => (7, 0),
        Venus => (6, 1),
        Mercury => (5, 2),
        Jupiter => (11, 8),
        Saturn => (10, 9),
        _ => (4, 3),
    };
    Rasi(if sun { day } else { night })
}

/// Somanatha drekkana: an 8-sign cycle in
/// which odd signs run forward and even signs backward from a starting sign:
/// Ar → Ar Ta Ge, Ta → Pi Aq Cp, Ge → Cn Le Vi, Cn → Sg Sc Li, Le → Li Sc Sg,
/// Vi → Vi Le Cn, Li → Cp Aq Pi, Sc → Ge Ta Ar, then again from Sagittarius.
fn somanatha(r: Rasi, deg: f64) -> Rasi {
    const START: [u8; 8] = [0, 11, 3, 8, 6, 5, 9, 2];
    let part = ((deg / 10.0).floor() as i32).clamp(0, 2);
    let start = Rasi(START[r.0 as usize % 8]);
    if r.is_odd() {
        start.nth(1 + part)
    } else {
        start.nth_back(1 + part)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lon(r: u8, d: f64) -> f64 {
        r as f64 * 30.0 + d
    }

    /// Every cell of the Somanatha table; its
    /// "11 Aries" row is Aquarius, and "4 Capricorn" there is 4 Cancer).
    #[test]
    fn somanatha_table() {
        #[rustfmt::skip]
        let table: [[u8; 3]; 12] = [
            [1, 2, 3], [12, 11, 10], [4, 5, 6], [9, 8, 7], [7, 8, 9], [6, 5, 4],
            [10, 11, 12], [3, 2, 1], [1, 2, 3], [12, 11, 10], [4, 5, 6], [9, 8, 7],
        ];
        for (r, row) in table.iter().enumerate() {
            for (part, sign) in row.iter().enumerate() {
                let l = lon(r as u8, 5.0 + 10.0 * part as f64);
                assert_eq!(varga_rasi(l, D3_SOMANATHA), Rasi(sign - 1), "sign {} part {}", r + 1, part + 1);
            }
        }
    }

    /// The Jagannatha table.
    #[test]
    fn jagannatha_table() {
        // Fire, water, air, earth signs and their three drekkanas.
        #[rustfmt::skip]
        let rows: [([u8; 3], [u8; 3]); 4] = [
            ([0, 4, 8], [0, 4, 8]), ([3, 7, 11], [3, 7, 11]), ([6, 10, 2], [6, 10, 2]), ([9, 1, 5], [9, 1, 5]),
        ];
        for (signs, drekkanas) in rows {
            for r in signs {
                for (part, d) in drekkanas.iter().enumerate() {
                    let l = lon(r, 5.0 + 10.0 * part as f64);
                    assert_eq!(varga_rasi(l, D3_JAGANNATHA), Rasi(*d), "sign {} part {}", r + 1, part + 1);
                }
            }
        }
    }

    /// The book's cyclical hora, drekkana and chaturthamsa tables, and its
    /// Varanasi trimsamsa rule (odd signs from Aries, even from Libra).
    #[test]
    fn iyer_tables() {
        let hora = [[0, 1], [2, 3], [4, 5], [6, 7], [8, 9], [10, 11]];
        let drekkana = [[0, 1, 2], [3, 4, 5], [6, 7, 8], [9, 10, 11]];
        let chaturthamsa = [[0, 1, 2, 3], [4, 5, 6, 7], [8, 9, 10, 11]];
        for r in 0..12u8 {
            for (part, sign) in hora[r as usize % 6].iter().enumerate() {
                assert_eq!(varga_rasi(lon(r, 7.5 + 15.0 * part as f64), D2_IYER), Rasi(*sign), "D2 {r} {part}");
            }
            for (part, sign) in drekkana[r as usize % 4].iter().enumerate() {
                assert_eq!(varga_rasi(lon(r, 5.0 + 10.0 * part as f64), D3_IYER), Rasi(*sign), "D3 {r} {part}");
            }
            for (part, sign) in chaturthamsa[r as usize % 3].iter().enumerate() {
                assert_eq!(varga_rasi(lon(r, 3.75 + 7.5 * part as f64), D4_IYER), Rasi(*sign), "D4 {r} {part}");
            }
            for part in 0..30u8 {
                let start = if r % 2 == 0 { 0 } else { 6 };
                assert_eq!(
                    varga_rasi(lon(r, 0.5 + part as f64), D30_IYER),
                    Rasi((start + part) % 12),
                    "D30 {r} {part}"
                );
            }
        }
        assert_eq!(varga_title(D3_IYER), "D3-Iyer Drekkana");
    }

    /// The tables of the papers: Narasimha Rao's reversed siddhamsa and
    /// Uma-Shambhu hora, and Sanjay Rath's Kashinatha hora.
    #[test]
    fn variant_tables() {
        for r in 0..12u8 {
            for part in 0..24 {
                let want = if r % 2 == 0 { (4 + part) % 12 } else { (3 + 24 - part) % 12 };
                let got = varga_rasi(lon(r, 0.625 + 1.25 * part as f64), D24_REV);
                assert_eq!(got, Rasi(want as u8), "D24-Rev sign {} part {}", r + 1, part + 1);
            }
        }
        // First and second half of Ar … Pi.
        let us = [[0, 1], [3, 2], [4, 5], [7, 6], [8, 9], [11, 10], [0, 1], [3, 2], [4, 5], [7, 6], [8, 9], [11, 10]];
        let kn = [[7, 0], [1, 6], [5, 2], [3, 4], [4, 3], [2, 5], [6, 1], [0, 7], [11, 8], [9, 10], [10, 9], [8, 11]];
        for r in 0..12u8 {
            for half in 0..2 {
                let l = lon(r, 7.5 + 15.0 * half as f64);
                assert_eq!(varga_rasi(l, D2_US), Rasi(us[r as usize][half]), "D2-US sign {} half {}", r + 1, half + 1);
                assert_eq!(varga_rasi(l, D2_KN), Rasi(kn[r as usize][half]), "D2-KN sign {} half {}", r + 1, half + 1);
                assert_eq!(
                    varga_rasi(l, D2_SN),
                    Rasi((r + 6 * half as u8) % 12),
                    "D2-SN sign {} half {}",
                    r + 1,
                    half + 1
                );
            }
        }
        assert_eq!(varga_title(D2_US), "D2-US Uma-Shambhu Hora");
        let keys: Vec<(u32, String)> = VARIANTS.iter().map(|&n| (divisions(n), varga_title(n))).collect();
        let mut sorted = keys.clone();
        sorted.sort();
        assert_eq!(keys, sorted);
    }

    #[test]
    fn variant_groups() {
        for n in VARGAS {
            let group = variants_of(base_of(n));
            assert_eq!(group[0], base_of(n), "{n}");
            assert_eq!(group.len() > 1, VARIANT_BASES.contains(&base_of(n)), "{n}");
        }
        assert_eq!(variants_of(2), vec![2, D2_IYER, D2_KN, D2_SN, D2_US]);
        assert_eq!(variants_of(3), vec![3, D3_IYER, D3_JAGANNATHA, D3_SOMANATHA]);
    }

    // Examples 11-26 of chapter 6.
    #[test]
    fn book_examples() {
        let (ge, sc, ta, vi) = (2, 7, 1, 5);
        assert_eq!(varga_rasi(lon(ge, 3.0), 3), Rasi(2));
        assert_eq!(varga_rasi(lon(ge, 19.0), 3), Rasi(6));
        assert_eq!(varga_rasi(lon(ge, 21.0), 3), Rasi(10));
        assert_eq!(varga_rasi(lon(ta, 3.0), 4), Rasi(1));
        assert_eq!(varga_rasi(lon(ta, 14.0), 4), Rasi(4));
        assert_eq!(varga_rasi(lon(ta, 23.0), 4), Rasi(10));
        assert_eq!(varga_rasi(lon(ge, 11.0), 6), Rasi(2));
        assert_eq!(varga_rasi(lon(sc, 19.0), 6), Rasi(9));
        assert_eq!(varga_rasi(lon(ge, 10.0), 7), Rasi(4));
        assert_eq!(varga_rasi(lon(vi, 19.0), 7), Rasi(3));
        assert_eq!(varga_rasi(lon(ge, 10.0), 8), Rasi(6));
        assert_eq!(varga_rasi(lon(sc, 19.0), 8), Rasi(1));
        assert_eq!(varga_rasi(lon(ge, 11.0), 9), Rasi(9));
        assert_eq!(varga_rasi(lon(sc, 19.0), 9), Rasi(8));
        assert_eq!(varga_rasi(lon(ge, 10.0), 10), Rasi(5));
        assert_eq!(varga_rasi(lon(sc, 19.0), 10), Rasi(9));
        assert_eq!(varga_rasi(lon(ge, 11.0), 11), Rasi(2));
        assert_eq!(varga_rasi(lon(sc, 19.0), 11), Rasi(11));
        assert_eq!(varga_rasi(lon(ge, 11.0), 12), Rasi(6));
        assert_eq!(varga_rasi(lon(sc, 19.0), 12), Rasi(2));
        assert_eq!(varga_rasi(lon(ge, 11.0), 16), Rasi(1));
        assert_eq!(varga_rasi(lon(sc, 19.0), 16), Rasi(2));
        assert_eq!(varga_rasi(lon(ge, 11.0), 20), Rasi(11));
        assert_eq!(varga_rasi(lon(sc, 19.0), 20), Rasi(8));
        assert_eq!(varga_rasi(lon(ge, 11.0), 24), Rasi(0));
        assert_eq!(varga_rasi(lon(sc, 19.0), 24), Rasi(6));
        // The book says Le here, but the 10th from Li is Cn (counting error in Example 23).
        assert_eq!(varga_rasi(lon(ge, 11.0), 27), Rasi(3));
        assert_eq!(varga_rasi(lon(sc, 19.0), 27), Rasi(2));
        assert_eq!(varga_rasi(lon(ge, 11.0), 40), Rasi(2));
        assert_eq!(varga_rasi(lon(sc, 19.0), 40), Rasi(7));
        assert_eq!(varga_rasi(lon(ge, 11.0), 45), Rasi(0));
        assert_eq!(varga_rasi(lon(sc, 19.0), 45), Rasi(8));
        assert_eq!(varga_rasi(lon(sc, 12.0 + 58.0 / 60.0), 60), Rasi(8));
    }
}
