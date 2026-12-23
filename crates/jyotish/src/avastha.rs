//! Avasthas (planetary states), chapter 15.4: age, alertness, mood and
//! activity (sayanaadi) with its intensity, as Jagannatha Hora lists them.

use crate::chart::Chart;
use crate::dignity::{compound_relation, natural_relation, temporary_friend, Relation};
use crate::nakshatra::NakshatraInfo;
use crate::types::{Planet, Rasi};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgeAvastha {
    Saisava,
    Kumara,
    Yuva,
    Vriddha,
    Mrita,
}

impl AgeAvastha {
    /// Age-related state (Table 35). Order reverses in even rasis.
    pub fn of(lon: f64) -> AgeAvastha {
        let r = Rasi::of(lon);
        let mut part = (lon.rem_euclid(30.0) / 6.0).floor() as usize;
        part = part.min(4);
        if !r.is_odd() {
            part = 4 - part;
        }
        [AgeAvastha::Saisava, AgeAvastha::Kumara, AgeAvastha::Yuva, AgeAvastha::Vriddha, AgeAvastha::Mrita][part]
    }

    // i18n: translated where shown.
    /// Jagannatha Hora's labels for the five age states.
    pub fn label(self) -> &'static str {
        match self {
            AgeAvastha::Saisava => "Infant",
            AgeAvastha::Kumara => "Youth.",
            AgeAvastha::Yuva => "Adoles.",
            AgeAvastha::Vriddha => "Old",
            AgeAvastha::Mrita => "Dead",
        }
    }

    // i18n: translated where shown.
    pub fn name(self) -> &'static str {
        match self {
            AgeAvastha::Saisava => "Baala (infant)",
            AgeAvastha::Kumara => "Kumara (adolescent)",
            AgeAvastha::Yuva => "Yuva (young)",
            AgeAvastha::Vriddha => "Vriddha (old)",
            AgeAvastha::Mrita => "Mrita (dead)",
        }
    }
}

/// Alertness (15.4.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alertness {
    Jaagrita,
    Swapna,
    Sushupta,
}

impl Alertness {
    // i18n: translated where shown.
    pub fn name(self) -> &'static str {
        match self {
            Alertness::Jaagrita => "Jaagrita (awake)",
            Alertness::Swapna => "Swapna (dreaming)",
            Alertness::Sushupta => "Sushupta (asleep)",
        }
    }
}

/// Attitude and mood (15.4.3): the deeptaadi states (Vikala left out, see
/// [`moods`]), and Lajjita and Garvita from the lajjitaadi states.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Deepta,
    Swastha,
    Mudita,
    Saanta,
    Deena,
    Duhkhita,
    Khala,
    Kopita,
    Lajjita,
    Garvita,
}

impl Mood {
    // i18n: translated where shown.
    pub fn name(self) -> &'static str {
        match self {
            Mood::Deepta => "Deepta (glowing)",
            Mood::Swastha => "Swastha (comfortable)",
            Mood::Mudita => "Mudita (delighted)",
            Mood::Saanta => "Saanta (peaceful)",
            Mood::Deena => "Deena (sad)",
            Mood::Duhkhita => "Duhkhita (distressed)",
            Mood::Khala => "Khala (mischievous)",
            Mood::Kopita => "Kopita (angry)",
            Mood::Lajjita => "Lajjita (ashamed)",
            Mood::Garvita => "Garvita (proud)",
        }
    }
}

// i18n: translated where shown.
/// The twelve sayanaadi (activity) states, Table 36; index 1 = Sayana.
pub const ACTIVITIES: [&str; 12] = [
    "Sayana (lying down)",
    "Upavesana (sitting)",
    "Netrapaani (eyes and hands)",
    "Prakasana (glowing)",
    "Gamana (on the move)",
    "Aagamana (coming)",
    "Sabha (assembly)",
    "Aagama (returning)",
    "Bhojana (eating)",
    "Nritya lipsa (longing to dance)",
    "Kautuka (eager)",
    "Nidra (sleeping)",
];

/// Strength of the activity state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intensity {
    Drishti,
    Cheshta,
    Vicheshta,
}

impl Intensity {
    // i18n: translated where shown.
    pub fn name(self) -> &'static str {
        match self {
            Intensity::Drishti => "Drishti (medium)",
            Intensity::Cheshta => "Cheshta (full)",
            Intensity::Vicheshta => "Vicheshta (little)",
        }
    }
}

/// The five groups of name sounds (Table 37) the intensity depends on,
/// group 1 first.
pub const SOUND_GROUPS: [&str; 5] = [
    "a, ka, chha, Da, dha, bha, va",
    "i, kha, ja, Dha, na, ma, sha",
    "u, ga, jha, ta, pa, ya, Sha",
    "e, gha, Ta, tha, pha, ra, sa",
    "o, cha, Tha, da, ba, la, ha",
];

/// All the avasthas of one graha.
#[derive(Clone, Debug, PartialEq)]
pub struct Avasthas {
    pub planet: Planet,
    pub age: AgeAvastha,
    pub alertness: Alertness,
    pub moods: Vec<Mood>,
    /// Sayanaadi state, 1-12 (see [`ACTIVITIES`]).
    pub activity: usize,
    /// Intensity of the activity for a name starting with a sound of group 1-5.
    pub intensity: [Intensity; 5],
}

/// Natural relationship as Jagannatha Hora uses it for avasthas. Rahu and
/// Ketu: friends Venus and Saturn, enemies Sun, Moon and Mars, the rest
/// neutral (Ketu in Cancer is asleep; Rahu with Mercury in Gemini is
/// distressed, Ketu in Sagittarius with Jupiter in the 2nd from it peaceful).
fn natural(p: Planet, other: Planet) -> Relation {
    use Planet::*;
    if p.is_node() {
        match other {
            Venus | Saturn => Relation::Friend,
            Sun | Moon | Mars => Relation::Enemy,
            _ => Relation::Neutral,
        }
    } else {
        natural_relation(p, other)
    }
}

/// Alertness of `p` in rasi `r`: awake when exalted or in an own sign, else
/// by its natural relationship with the sign's lord. As in Jagannatha Hora,
/// debilitation alone does not make it asleep (Jupiter in Capricorn dreams).
pub fn alertness(p: Planet, r: Rasi) -> Alertness {
    if p.exaltation().map(|e| e.0) == Some(r) || p.own_rasis().contains(&r) {
        Alertness::Jaagrita
    } else if matches!(natural(p, r.lord()), Relation::Enemy | Relation::GreatEnemy) {
        Alertness::Sushupta
    } else {
        Alertness::Swapna
    }
}

/// Combustion distances from the Sun (BPHS), the smaller ones when retrograde.
fn combust_orb(p: Planet, retro: bool) -> Option<f64> {
    use Planet::*;
    Some(match p {
        Moon => 12.0,
        Mars => 17.0,
        Mercury if retro => 12.0,
        Mercury => 14.0,
        Jupiter => 11.0,
        Venus if retro => 8.0,
        Venus => 10.0,
        Saturn => 15.0,
        _ => return None,
    })
}

/// Moods of `p` in `chart`. Matched to Jagannatha Hora (Tony Blair and a
/// 2020 chart with Venus combust): in an exaltation sign a planet also takes
/// the mood of its compound relationship with the sign's lord; Khala is any
/// sign of the Sun, Mars or Saturn, own included; Kopita is combust; Lajjita
/// is in the 5th house joined by the Sun, Mars, Saturn, Rahu or Ketu.
/// Left out because JH shows them where the book's rules apply: Vikala
/// (Jupiter with Mars), Kshudhita (in an enemy's sign; joined by Saturn) and
/// Kshobhita (Venus with the Sun, aspected by Mars). Trishita and the
/// lajjitaadi Mudita are not shown either (unverified).
pub fn moods(chart: &Chart, p: Planet) -> Vec<Mood> {
    let pos = chart.pos(p);
    let r = pos.rasi();
    let lord = r.lord();
    let exalted = p.exaltation().map(|e| e.0) == Some(r);
    let own = p.own_rasis().contains(&r) || lord == p;
    let mut m = Vec::new();
    if exalted {
        m.push(Mood::Deepta);
    }
    if own {
        m.push(Mood::Swastha);
    } else {
        let rel = compound_relation(natural(p, lord), temporary_friend(r, chart.rasi(lord)));
        m.push(match rel {
            Relation::GreatFriend => Mood::Mudita,
            Relation::Friend => Mood::Saanta,
            Relation::Neutral => Mood::Deena,
            Relation::Enemy | Relation::GreatEnemy => Mood::Duhkhita,
        });
    }
    if matches!(lord, Planet::Sun | Planet::Mars | Planet::Saturn) {
        m.push(Mood::Khala);
    }
    let sun = chart.pos(Planet::Sun).lon;
    let gap = (pos.lon - sun).rem_euclid(360.0);
    if combust_orb(p, pos.speed < 0.0).is_some_and(|orb| gap.min(360.0 - gap) <= orb) {
        m.push(Mood::Kopita);
    }
    let malefics = [Planet::Sun, Planet::Mars, Planet::Saturn, Planet::Rahu, Planet::Ketu];
    if chart.lagna_rasi().count_to(r) == 5 && malefics.iter().any(|&q| q != p && chart.rasi(q) == r) {
        m.push(Mood::Lajjita);
    }
    if exalted || p.moolatrikona() == Some(r) {
        m.push(Mood::Garvita);
    }
    m
}

/// Planet number for the activity formula: Sun 1 … Saturn 7, Rahu 8, Ketu 9.
fn number(p: Planet) -> usize {
    Planet::GRAHAS.iter().position(|&g| g == p).map_or(0, |i| i + 1)
}

/// Sayanaadi state (1-12) of `p` (15.4.4): (C × P × A + M + G + L) mod 12,
/// with C its nakshatra, A its navamsa within the sign, M the Moon's
/// nakshatra, G the ghati running at birth and L the lagna's sign.
pub fn activity(chart: &Chart, p: Planet) -> usize {
    use crate::chart::Body;
    let lon = chart.pos(p).lon;
    // Nakshatras sidereal (also with tropical signs), the navamsa in the sign.
    let c = NakshatraInfo::of(chart.nak_lon(Body::Planet(p))).index + 1;
    let a = ((lon.rem_euclid(30.0) / (30.0 / 9.0)).floor() as usize).min(8) + 1;
    let m = NakshatraInfo::of(chart.nak_lon(Body::Planet(Planet::Moon))).index + 1;
    let g = chart.sunrise.map_or(1, |rise| ((chart.jd_ut - rise) * 60.0).floor().max(0.0) as usize + 1);
    let l = chart.lagna_rasi().0 as usize + 1;
    match (c * number(p) * a + m + g + l) % 12 {
        0 => 12,
        i => i,
    }
}

/// Intensity of activity state `index` for `p` and a name sound of `group` (1-5).
pub fn intensity(p: Planet, index: usize, group: usize) -> Intensity {
    use Planet::*;
    let adjust = match p {
        Sun | Jupiter => 5,
        Moon | Mars => 2,
        Rahu | Ketu => 4,
        _ => 3,
    };
    match ((index * index + group) % 12 + adjust) % 3 {
        1 => Intensity::Drishti,
        2 => Intensity::Cheshta,
        _ => Intensity::Vicheshta,
    }
}

/// The avasthas of the nine grahas in `chart` (rasi chart).
pub fn avasthas(chart: &Chart) -> Vec<Avasthas> {
    Planet::GRAHAS
        .into_iter()
        .map(|p| {
            let activity = activity(chart, p);
            Avasthas {
                planet: p,
                age: AgeAvastha::of(chart.pos(p).lon),
                alertness: alertness(p, chart.rasi(p)),
                moods: moods(chart, p),
                activity,
                intensity: [1, 2, 3, 4, 5].map(|g| intensity(p, activity, g)),
            }
        })
        .collect()
}
