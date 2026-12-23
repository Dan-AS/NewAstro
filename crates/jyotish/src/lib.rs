//! Vedic astrology calculations.
//!
//! The rules implemented here follow P.V.R. Narasimha Rao's
//! *Vedic Astrology: An Integrated Approach* (chapter references are given
//! in each module) and are checked against Jagannatha Hora output.

#[macro_use]
pub mod lang;

pub mod argala;
pub mod arudha;
pub mod ashtakavarga;
pub mod avastha;
pub mod bhavabala;
pub mod birth;
pub mod chart;
pub mod dasa;
pub mod deities;
pub mod dignity;
pub mod ephemeris;
pub mod fileio;
pub mod functional;
pub mod karaka;
pub mod nakshatra;
pub mod navatara;
pub mod panchanga;
pub mod progression;
pub mod shadbala;
mod shadbala2;
pub mod special;
pub mod strength;
pub mod tajaka;
pub mod time;
pub mod tp;
pub mod transit;
pub mod transits;
pub mod types;
pub mod varga;
pub mod vimsopaka;
pub mod western;
pub mod yogas;

pub use birth::BirthData;
pub use chart::{Chart, Settings};
pub use types::{Planet, Rasi};

/// Normalise an angle to `[0, 360)`.
pub fn norm360(x: f64) -> f64 {
    let r = x.rem_euclid(360.0);
    if r >= 360.0 {
        0.0
    } else {
        r
    }
}

/// Wrap an angle (or a difference of two) to `(-180, 180]`.
pub fn wrap180(x: f64) -> f64 {
    let d = norm360(x);
    if d > 180.0 {
        d - 360.0
    } else {
        d
    }
}

/// Format degrees as `dd:mm:ss` (rounded to the nearest second, like Jagannatha Hora).
pub fn fmt_dms(deg: f64) -> String {
    let (d, m, s) = split_dms(deg);
    format!("{d:02}:{m:02}:{s:02}")
}

/// Format degrees as `dd:mm` (truncating minutes, like Jagannatha Hora's charts).
pub fn fmt_dm(deg: f64) -> String {
    let total = (deg.abs() * 60.0 + 1e-7).floor() as u64;
    let (d, m) = (total / 60, total % 60);
    format!("{d:02}:{m:02}")
}

/// Split an angle into whole degrees, minutes and seconds (rounded to the second).
pub fn split_dms(deg: f64) -> (u32, u32, u32) {
    let total = (deg.abs() * 3600.0).round() as u64;
    ((total / 3600) as u32, ((total / 60) % 60) as u32, (total % 60) as u32)
}
