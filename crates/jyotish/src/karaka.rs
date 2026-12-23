//! Chara karakas (chapter 8, section 8.2).

use crate::chart::Chart;
use crate::types::Planet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Karaka {
    Atma,
    Amatya,
    Bhratri,
    Matri,
    Pitri,
    Putra,
    Jnati,
    Dara,
}

impl Karaka {
    /// Label for the 8-karaka scheme (with Rahu), as printed next to planets.
    pub fn abbr8(self) -> &'static str {
        match self {
            Karaka::Atma => "AK",
            Karaka::Amatya => "AmK",
            Karaka::Bhratri => "BK",
            Karaka::Matri => "MK",
            Karaka::Pitri => "PiK",
            Karaka::Putra => "PuK",
            Karaka::Jnati => "GK",
            Karaka::Dara => "DK",
        }
    }

    /// Label in the chosen scheme: with 7 karakas Pitri and Putra karaka are
    /// one, shown as PK.
    pub fn abbr(self, eight: bool) -> &'static str {
        match self {
            Karaka::Pitri | Karaka::Putra if !eight => "PK",
            k => k.abbr8(),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Karaka::Atma => "Atma Karaka",
            Karaka::Amatya => "Amatya Karaka",
            Karaka::Bhratri => "Bhratri Karaka",
            Karaka::Matri => "Matri Karaka",
            Karaka::Pitri => "Pitri Karaka",
            Karaka::Putra => "Putra Karaka",
            Karaka::Jnati => "Jnati Karaka",
            Karaka::Dara => "Dara Karaka",
        }
    }
}

const ORDER8: [Karaka; 8] = [
    Karaka::Atma,
    Karaka::Amatya,
    Karaka::Bhratri,
    Karaka::Matri,
    Karaka::Pitri,
    Karaka::Putra,
    Karaka::Jnati,
    Karaka::Dara,
];
/// Seven-karaka scheme: Putra karaka is merged with Matri karaka.
const ORDER7: [Karaka; 7] =
    [Karaka::Atma, Karaka::Amatya, Karaka::Bhratri, Karaka::Matri, Karaka::Pitri, Karaka::Jnati, Karaka::Dara];

/// Advancement used for karaka ranking; Rahu is measured from the end of his rasi.
pub fn advancement(p: Planet, lon: f64) -> f64 {
    let d = lon.rem_euclid(30.0);
    if p.is_node() {
        30.0 - d
    } else {
        d
    }
}

/// The karakas of the 8- or 7-karaka scheme, Atma karaka first.
pub fn order(include_rahu: bool) -> &'static [Karaka] {
    if include_rahu {
        &ORDER8
    } else {
        &ORDER7
    }
}

/// Chara karakas. With `include_rahu` the 8-karaka scheme of Table 13 is used,
/// otherwise the 7-karaka scheme (seven planets only).
pub fn chara_karakas(chart: &Chart, include_rahu: bool) -> Vec<(Planet, Karaka)> {
    chara_karakas_by(|p| chart.pos(p).lon, include_rahu)
}

/// [`chara_karakas`] from the planets' longitudes.
pub fn chara_karakas_by(lon: impl Fn(Planet) -> f64, include_rahu: bool) -> Vec<(Planet, Karaka)> {
    let mut ps: Vec<Planet> = Planet::SEVEN.to_vec();
    if include_rahu {
        ps.push(Planet::Rahu);
    }
    ps.sort_by(|a, b| {
        advancement(*b, lon(*b)).partial_cmp(&advancement(*a, lon(*a))).unwrap_or(std::cmp::Ordering::Equal)
    });
    ps.into_iter().zip(order(include_rahu).iter().copied()).collect()
}

pub fn karaka_of(list: &[(Planet, Karaka)], p: Planet) -> Option<Karaka> {
    list.iter().find(|(q, _)| *q == p).map(|(_, k)| *k)
}

pub fn planet_of(list: &[(Planet, Karaka)], k: Karaka) -> Option<Planet> {
    list.iter().find(|(_, q)| *q == k).map(|(p, _)| *p)
}
