//! Vimsopaka bala: a planet's overall strength out of 20, from its dignity in a
//! group of divisional charts (chapter 6.6 groups, chapter 15.2). Matches
//! Jagannatha Hora exactly (see `tests/blair_vs_jh.rs`).

use crate::chart::Chart;
use crate::dignity::{compound_relation, natural_relation, temporary_friend, Relation};
use crate::types::Planet;
use crate::varga;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VargaGroup {
    Shadvarga,
    Saptavarga,
    Dasavarga,
    Shodasavarga,
}

impl VargaGroup {
    pub const ALL: [VargaGroup; 4] =
        [VargaGroup::Shadvarga, VargaGroup::Saptavarga, VargaGroup::Dasavarga, VargaGroup::Shodasavarga];

    pub fn name(self) -> &'static str {
        match self {
            VargaGroup::Shadvarga => "Shadvarga (6)",
            VargaGroup::Saptavarga => "Saptavarga (7)",
            VargaGroup::Dasavarga => "Dasavarga (10)",
            VargaGroup::Shodasavarga => "Shodasavarga (16)",
        }
    }

    /// Divisional charts and their weights (summing to 20).
    pub fn weights(self) -> &'static [(u32, f64)] {
        match self {
            VargaGroup::Shadvarga => &[(1, 6.0), (2, 2.0), (3, 4.0), (9, 5.0), (12, 2.0), (30, 1.0)],
            // Jagannatha Hora's weights (BPHS has D-7 2.5, D-9 4.5, D-12 2, D-30 1);
            // fitted exactly to JH output for two charts.
            VargaGroup::Saptavarga => &[(1, 5.0), (2, 2.0), (3, 3.0), (7, 1.0), (9, 2.5), (12, 4.5), (30, 2.0)],
            VargaGroup::Dasavarga => &[
                (1, 3.0),
                (2, 1.5),
                (3, 1.5),
                (7, 1.5),
                (9, 1.5),
                (10, 1.5),
                (12, 1.5),
                (16, 1.5),
                (30, 1.5),
                (60, 5.0),
            ],
            VargaGroup::Shodasavarga => &[
                (1, 3.5),
                (2, 1.0),
                (3, 1.0),
                (4, 0.5),
                (7, 0.5),
                (9, 3.0),
                (10, 0.5),
                (12, 0.5),
                (16, 2.0),
                (20, 0.5),
                (24, 0.5),
                (27, 0.5),
                (30, 1.0),
                (40, 0.5),
                (45, 0.5),
                (60, 4.0),
            ],
        }
    }
}

/// Natural relationship used for Vimsopaka. For Rahu and Ketu, Jagannatha Hora
/// uses the same table for both: friends Venus and Saturn, neutral to Mercury
/// and Jupiter, enemies of the Sun, Moon and Mars.
fn natural(p: Planet, lord: Planet) -> Relation {
    if p.is_node() {
        return match lord {
            Planet::Venus | Planet::Saturn => Relation::Friend,
            Planet::Mercury | Planet::Jupiter => Relation::Neutral,
            _ => Relation::Enemy,
        };
    }
    natural_relation(p, lord)
}

/// Points (out of 20) for a planet's placement in D-`n`, as in Jagannatha Hora:
/// 20 in an own sign (nodes have none), otherwise by compound relationship with
/// the sign's lord, the temporary relationship being taken within the same
/// varga: great friend 18, friend 15, neutral 10, enemy 7, great enemy 5.
/// Exaltation and moolatrikona earn nothing extra.
fn points(chart: &Chart, p: Planet, n: u32) -> f64 {
    let r = varga::varga_rasi(chart.pos(p).lon, n);
    if !p.is_node() && p.own_rasis().contains(&r) {
        return 20.0;
    }
    let lord = r.lord();
    let lord_rasi = varga::varga_rasi(chart.pos(lord).lon, n);
    match compound_relation(natural(p, lord), temporary_friend(r, lord_rasi)) {
        Relation::GreatFriend => 18.0,
        Relation::Friend => 15.0,
        Relation::Neutral => 10.0,
        Relation::Enemy => 7.0,
        Relation::GreatEnemy => 5.0,
    }
}

/// Vimsopaka bala (0-20) of a graha in a varga group.
pub fn vimsopaka(chart: &Chart, p: Planet, group: VargaGroup) -> f64 {
    group.weights().iter().map(|&(n, w)| w * points(chart, p, n) / 20.0).sum()
}
