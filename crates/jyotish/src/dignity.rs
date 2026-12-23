//! Planetary dignities and relationships (chapter 3, sections 3.3-3.4).

use crate::types::{Planet, Rasi};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Relation {
    GreatEnemy,
    Enemy,
    Neutral,
    Friend,
    GreatFriend,
}

/// Natural (permanent) relationship of `p` towards `other` (Table 7).
/// Only defined for the seven planets; nodes and outer planets are neutral.
pub fn natural_relation(p: Planet, other: Planet) -> Relation {
    use Planet::*;
    use Relation::*;
    let (friends, enemies): (&[Planet], &[Planet]) = match p {
        Sun => (&[Moon, Mars, Jupiter], &[Venus, Saturn]),
        Moon => (&[Sun, Mercury], &[]),
        Mars => (&[Sun, Moon, Jupiter], &[Mercury]),
        Mercury => (&[Sun, Venus], &[Moon]),
        Jupiter => (&[Sun, Moon, Mars], &[Mercury, Venus]),
        Venus => (&[Mercury, Saturn], &[Sun, Moon]),
        Saturn => (&[Mercury, Venus], &[Sun, Moon, Mars]),
        // Rahu behaves like Saturn, Ketu like Mars (common convention).
        Rahu => (&[Mercury, Venus, Saturn], &[Sun, Moon, Mars]),
        Ketu => (&[Sun, Moon, Mars], &[Mercury, Venus]),
        _ => (&[], &[]),
    };
    if friends.contains(&other) {
        Friend
    } else if enemies.contains(&other) {
        Enemy
    } else {
        Neutral
    }
}

/// Temporary relationship: planets in the 2nd, 3rd, 4th, 10th, 11th and 12th
/// from a planet are its temporary friends.
pub fn temporary_friend(from: Rasi, other: Rasi) -> bool {
    matches!(from.count_to(other), 2 | 3 | 4 | 10 | 11 | 12)
}

/// Compound relationship (Table 8).
pub fn compound_relation(natural: Relation, temp_friend: bool) -> Relation {
    use Relation::*;
    match (natural, temp_friend) {
        (Friend, true) => GreatFriend,
        (Friend, false) => Neutral,
        (Neutral, true) => Friend,
        (Neutral, false) => Enemy,
        (Enemy, true) => Neutral,
        (Enemy, false) => GreatEnemy,
        (r, _) => r,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dignity {
    Exalted,
    Moolatrikona,
    Own,
    GreatFriend,
    Friend,
    Neutral,
    Enemy,
    GreatEnemy,
    Debilitated,
}

impl Dignity {
    // i18n: translated where shown.
    /// Label in Jagannatha Hora's style.
    pub fn label(self) -> &'static str {
        match self {
            Dignity::Exalted => "Exalt.",
            Dignity::Moolatrikona => "Moolatr.",
            Dignity::Own => "Own",
            Dignity::GreatFriend => "GrFrnd.",
            Dignity::Friend => "Frnd.",
            Dignity::Neutral => "Neutr.",
            Dignity::Enemy => "Enemy",
            Dignity::GreatEnemy => "GrEnemy",
            Dignity::Debilitated => "Debil.",
        }
    }

    pub fn is_strong(self) -> bool {
        matches!(self, Dignity::Exalted | Dignity::Moolatrikona | Dignity::Own)
    }
}

/// Moolatrikona degree ranges within the moolatrikona rasi (section 3.3 notes).
fn moolatrikona_range(p: Planet) -> Option<(f64, f64)> {
    use Planet::*;
    Some(match p {
        Sun => (0.0, 20.0),
        Moon => (3.0, 30.0),
        Mars => (0.0, 12.0),
        Mercury => (15.0, 20.0),
        Jupiter => (0.0, 10.0),
        Venus => (0.0, 15.0),
        Saturn => (0.0, 20.0),
        _ => return None,
    })
}

/// Basic dignity of a planet at a sidereal longitude, ignoring relationships.
pub fn basic_dignity(p: Planet, lon: f64) -> Option<Dignity> {
    let r = Rasi::of(lon);
    let deg = lon.rem_euclid(30.0);
    if let Some((mt_rasi, (a, b))) = p.moolatrikona().zip(moolatrikona_range(p)) {
        if r == mt_rasi {
            // Moon/Mercury: exaltation part of the moolatrikona rasi comes first.
            return Some(if deg >= a && deg < b {
                Dignity::Moolatrikona
            } else if p.exaltation().map(|e| e.0) == Some(r) && deg < a {
                Dignity::Exalted
            } else {
                Dignity::Own
            });
        }
    }
    if p.exaltation().map(|e| e.0) == Some(r) {
        return Some(Dignity::Exalted);
    }
    if p.debilitation() == Some(r) {
        return Some(Dignity::Debilitated);
    }
    if p.own_rasis().contains(&r) {
        return Some(Dignity::Own);
    }
    None
}

/// Full dignity: exaltation/own etc., otherwise the compound relationship with
/// the dispositor. `positions` gives the rasi of every graha (for temporary
/// relationships).
pub fn dignity(p: Planet, lon: f64, rasi_of: impl Fn(Planet) -> Rasi) -> Option<Dignity> {
    if p.is_outer() {
        return None;
    }
    if let Some(d) = basic_dignity(p, lon) {
        return Some(d);
    }
    if p.is_node() {
        // Jagannatha Hora shows nodes outside own/exaltation signs as neutral.
        return Some(Dignity::Neutral);
    }
    let r = Rasi::of(lon);
    let lord = r.lord();
    let rel = compound_relation(natural_relation(p, lord), temporary_friend(r, rasi_of(lord)));
    Some(match rel {
        Relation::GreatFriend => Dignity::GreatFriend,
        Relation::Friend => Dignity::Friend,
        Relation::Neutral => Dignity::Neutral,
        Relation::Enemy => Dignity::Enemy,
        Relation::GreatEnemy => Dignity::GreatEnemy,
    })
}
