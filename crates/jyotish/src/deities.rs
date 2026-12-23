//! Ruling deities of the divisional charts (Parashara; V.P. Goel,
//! *Comprehensive Prediction through Divisional Charts*): each part of a
//! sign in D-n is ruled by a deity. D-5, D-6, D-8 and D-11 have none.
//!
//! Matched against Jagannatha Hora for Blair and Merkel (all points, all 15
//! charts). The rules, with `k` the part of the sign (1…n):
//! - D-2: Devas (Sun's hora) and Pitris (Moon's), Devas first in odd signs.
//! - D-3 and D-9: counted on from the first, second or third deity for
//!   movable, fixed and dual signs.
//! - D-4, D-12, D-20, D-27, D-40: counted on from the first deity in every
//!   sign (D-20 has one list for odd signs and another for even ones).
//! - D-7, D-10, D-16, D-24, D-60: forward in odd signs; in even signs the
//!   other way, from the last part.
//! - D-30: Agni, Vayu, Indra, Kubera, Varuna over 5°, 5°, 8°, 7°, 5° in odd
//!   signs, reversed in even ones; JH numbers the part by the degree (1-30).
//! - D-45: Brahma, Shiva, Vishnu, starting by modality as D-3, and mirrored
//!   in even signs.

/// Divisional charts that have ruling deities.
pub const VARGAS: [u32; 15] = [2, 3, 4, 7, 9, 10, 12, 16, 20, 24, 27, 30, 40, 45, 60];

// i18n: translated where shown.
const D2: [&str; 2] = ["Devas (Sun)", "Pitris (Moon)"];
const D3: [&str; 3] = ["Naarada", "Agastya", "Durvaasa"];
const D4: [&str; 4] = ["Sanaka", "Sananda", "Kumaara", "Sanaatana"];
const D7: [&str; 7] = ["Kshaara", "Ksheera", "Dadhi", "Ghrita", "Ikshu Rasa", "Madya", "Suddha Jala"];
const D9: [&str; 3] = ["Deva", "Manushya", "Raakshasa"];
const D10: [&str; 10] = ["Indra", "Agni", "Yama", "Nirriti", "Varuna", "Vaayu", "Kubera", "Isaana", "Brahma", "Ananta"];
const D12: [&str; 4] = ["Ganesa", "Aswini Kumaras", "Yama", "Ahi (Sarpa)"];
const D16: [&str; 4] = ["Brahma", "Vishnu", "Shiva", "Surya"];
const D20_ODD: [&str; 20] = [
    "Kaali",
    "Gouri",
    "Jayaa",
    "Lakshmi",
    "Vijayaa",
    "Vimalaa",
    "Sati",
    "Taaraa",
    "Jwaalaa-mukhi",
    "Swethaa",
    "Lalitaa",
    "Bagala-mukhi",
    "Pratyangiraa",
    "Sachi",
    "Roudri",
    "Bhavaani",
    "Varadaa",
    "Jayaa",
    "Tripuraa",
    "Sumukhi",
];
const D20_EVEN: [&str; 20] = [
    "Dayaa",
    "Medhaa",
    "Chinna-seershaa",
    "Pisaachini",
    "Dhoomaavati",
    "Maatangi",
    "Baalaa",
    "Bhadraa",
    "Arunaa",
    "Analaa",
    "Pingalaa",
    "Chuchchukaa",
    "Ghoraa",
    "Vaaraahi",
    "Vaishnavi",
    "Sitaa",
    "Bhuvaneswari",
    "Bhairavi",
    "Mangalaa",
    "Aparaajitaa",
];
const D24: [&str; 12] = [
    "Skanda",
    "Parasu Raama",
    "Anala",
    "Viswa-karmaa",
    "Bhaga",
    "Mitra",
    "Maya",
    "Antaka",
    "Vrisha-dhwaja",
    "Govinda",
    "Madana",
    "Bheema",
];
/// The nakshatra deities.
const D27: [&str; 27] = [
    "Aswini Kumaara",
    "Yama",
    "Agni",
    "Brahma",
    "Chandra",
    "Shiva",
    "Aditi",
    "Brihaspati",
    "Ahi (Sarpa - Rahu)",
    "Pitris",
    "Bhaga",
    "Aryamaan",
    "Surya",
    "Tvashta",
    "Vaayu",
    "Shakragni",
    "Mitra",
    "Indra",
    "Nirriti",
    "Varuna",
    "Viswadeva",
    "Vishnu",
    "Vasu",
    "Varuna",
    "Ajapada",
    "Ahirbudhanya",
    "Pooshan",
];
const D30: [&str; 5] = ["Agni", "Vaayu", "Indra", "Kubera", "Varuna"];
const D40: [&str; 12] = [
    "Vishnu",
    "Chandra",
    "Marichi",
    "Tvashtaa",
    "Brahma",
    "Shiva",
    "Surya",
    "Yama",
    "Yaksha",
    "Gandharva",
    "Kaala",
    "Varuna",
];
const D45: [&str; 3] = ["Brahma", "Shiva", "Vishnu"];
const D60: [&str; 60] = [
    "Ghora",
    "Raakshasa",
    "Deva",
    "Kubera",
    "Yaksha",
    "Kinnara",
    "Bhrashta",
    "Kulaghna",
    "Garala",
    "Vahni",
    "Maayaa",
    "Pureeshaka",
    "Apaampati",
    "Marutvaan",
    "Kaala",
    "Sarpa",
    "Amrita",
    "Indu",
    "Mridu",
    "Komala",
    "Heramba",
    "Brahma",
    "Vishnu",
    "Maheswara",
    "Deva",
    "Aardra",
    "Kali-naasa",
    "Kshiteesa",
    "Kamalaakara",
    "Gulika",
    "Mrityu",
    "Kaala",
    "Daavaagni",
    "Ghora",
    "Yama",
    "Kantaka",
    "Sudhaa",
    "Amrita",
    "Poorna-chandra",
    "Visha-dagdha",
    "Kula-naasa",
    "Vamsa-kshaya",
    "Utpaata",
    "Kaala",
    "Saumya",
    "Komala",
    "Seetala",
    "Karaala-damshtra",
    "Chandra-mukhi",
    "Praveena",
    "Kaala Paavaka",
    "Dandaayudha",
    "Nirmala",
    "Saumya",
    "Kroora",
    "Ati-seetala",
    "Amrita",
    "Payodhi",
    "Bhramana",
    "Chandra-rekha",
];

/// The deity ruling a point's part of its sign in D-`n`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deity {
    /// The part of the sign (1…n), as Jagannatha Hora's "Division"; for
    /// D-30, the degree (1-30).
    pub part: u32,
    /// 1-based place of the deity in its list.
    pub index: usize,
    pub name: &'static str,
}

/// The ruling deity of longitude `lon` in D-`n`; None for charts without
/// deities.
pub fn deity(lon: f64, n: u32) -> Option<Deity> {
    let lon = crate::norm360(lon);
    let sign = (lon / 30.0).floor() as usize % 12;
    let deg = lon - sign as f64 * 30.0;
    let odd = sign.is_multiple_of(2); // Aries (0) is odd
    let modality = sign % 3; // movable, fixed, dual
    if n == 30 {
        let part = (deg.floor() as u32 + 1).min(30);
        let ends: [f64; 4] = if odd { [5.0, 10.0, 18.0, 25.0] } else { [5.0, 12.0, 20.0, 25.0] };
        let i = ends.iter().take_while(|&&e| deg >= e).count();
        let i = if odd { i } else { 4 - i };
        return Some(Deity { part, index: i + 1, name: D30[i] });
    }
    let list: &[&str] = match n {
        2 => &D2,
        3 => &D3,
        4 => &D4,
        7 => &D7,
        9 => &D9,
        10 => &D10,
        12 => &D12,
        16 => &D16,
        20 if odd => &D20_ODD,
        20 => &D20_EVEN,
        24 => &D24,
        27 => &D27,
        40 => &D40,
        45 => &D45,
        60 => &D60,
        _ => return None,
    };
    let k = ((deg / (30.0 / n as f64)).floor() as usize).min(n as usize - 1) + 1;
    let len = list.len();
    let i = match n {
        2 => (k - 1 + usize::from(!odd)) % len,
        3 | 9 => (modality + k - 1) % len,
        4 | 12 | 20 | 27 | 40 => (k - 1) % len,
        45 if odd => (modality + k - 1) % len,
        // Even signs mirror odd ones of the same modality.
        45 => (modality + n as usize - k) % len,
        _ if odd => (k - 1) % len,
        _ => (n as usize - k) % len,
    };
    Some(Deity { part: k as u32, index: i + 1, name: list[i] })
}
