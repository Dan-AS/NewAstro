//! Raw bindings to the Swiss Ephemeris (vendored C sources in `csrc/`).
//!
//! Only the functions used by this project are declared. The library keeps
//! global state, so callers must serialise access (see `jyotish::ephemeris`).
#![allow(non_camel_case_types)]

use std::os::raw::{c_char, c_double, c_int};

pub type int32 = i32;

pub const SE_JUL_CAL: c_int = 0;
pub const SE_GREG_CAL: c_int = 1;

pub const SE_SUN: int32 = 0;
pub const SE_MOON: int32 = 1;
pub const SE_MERCURY: int32 = 2;
pub const SE_VENUS: int32 = 3;
pub const SE_MARS: int32 = 4;
pub const SE_JUPITER: int32 = 5;
pub const SE_SATURN: int32 = 6;
pub const SE_URANUS: int32 = 7;
pub const SE_NEPTUNE: int32 = 8;
pub const SE_PLUTO: int32 = 9;
/// Main asteroids and Chiron (need `seas_18.se1`; 1800–2400).
pub const SE_CHIRON: int32 = 15;
pub const SE_CERES: int32 = 17;
pub const SE_PALLAS: int32 = 18;
pub const SE_JUNO: int32 = 19;
pub const SE_VESTA: int32 = 20;
pub const SE_MEAN_NODE: int32 = 10;
pub const SE_TRUE_NODE: int32 = 11;
/// Pseudo-body returning obliquity and nutation: [eps_true, eps_mean, dpsi, deps].
pub const SE_ECL_NUT: int32 = -1;

pub const SEFLG_HELCTR: int32 = 8;
pub const SEFLG_EQUATORIAL: int32 = 2048;
pub const SEFLG_SWIEPH: int32 = 2;
pub const SEFLG_MOSEPH: int32 = 4;
pub const SEFLG_SPEED: int32 = 256;
pub const SEFLG_NONUT: int32 = 64;
pub const SEFLG_TOPOCTR: int32 = 32 * 1024;
pub const SEFLG_SIDEREAL: int32 = 64 * 1024;

pub const SE_SIDM_FAGAN_BRADLEY: int32 = 0;
pub const SE_SIDM_LAHIRI: int32 = 1;
pub const SE_SIDM_RAMAN: int32 = 3;
pub const SE_SIDM_USHASHASHI: int32 = 4;
pub const SE_SIDM_KRISHNAMURTI: int32 = 5;
pub const SE_SIDM_YUKTESHWAR: int32 = 7;
pub const SE_SIDM_JN_BHASIN: int32 = 8;
pub const SE_SIDM_TRUE_CITRA: int32 = 27;
pub const SE_SIDM_TRUE_PUSHYA: int32 = 29;
/// Galactic equator cutting the ecliptic mid-Mula and at the start of Ardra
/// (Ernst Wilhelm's "Ardra Galactic Plane").
pub const SE_SIDM_GALEQU_MULA: int32 = 33;
pub const SE_SIDM_TRUE_MULA: int32 = 35;
pub const SE_SIDM_GALCENT_MULA_WILHELM: int32 = 36;
pub const SE_SIDM_LAHIRI_1940: int32 = 43;
pub const SE_SIDM_LAHIRI_VP285: int32 = 44;
pub const SE_SIDM_KRISHNAMURTI_VP291: int32 = 45;
pub const SE_SIDM_LAHIRI_ICRC: int32 = 46;
/// Do not correct an ayanamsa for differences between precession models.
pub const SE_SIDBIT_NO_PREC_OFFSET: int32 = 4096;

pub const SE_DELTAT_AUTOMATIC: f64 = -1e-10;

pub const SE_CALC_RISE: int32 = 1;
pub const SE_CALC_SET: int32 = 2;
pub const SE_BIT_DISC_CENTER: int32 = 256;
pub const SE_BIT_NO_REFRACTION: int32 = 512;
pub const SE_BIT_HINDU_RISING: int32 = 128 | 256 | 512;

pub const SE_ECL_TOTAL: int32 = 4;
pub const SE_ECL_ANNULAR: int32 = 8;
pub const SE_ECL_PARTIAL: int32 = 16;
pub const SE_ECL_ANNULAR_TOTAL: int32 = 32;
pub const SE_ECL_PENUMBRAL: int32 = 64;

extern "C" {
    pub fn swe_sol_eclipse_when_glob(
        tjd_start: c_double,
        ifl: int32,
        ifltype: int32,
        tret: *mut c_double,
        backward: int32,
        serr: *mut c_char,
    ) -> int32;
    pub fn swe_lun_eclipse_when(
        tjd_start: c_double,
        ifl: int32,
        ifltype: int32,
        tret: *mut c_double,
        backward: int32,
        serr: *mut c_char,
    ) -> int32;
    pub fn swe_set_ephe_path(path: *const c_char);
    pub fn swe_close();
    pub fn swe_version(s: *mut c_char) -> *mut c_char;
    pub fn swe_set_sid_mode(sid_mode: int32, t0: c_double, ayan_t0: c_double);
    pub fn swe_get_ayanamsa_name(isidmode: int32) -> *const c_char;
    pub fn swe_julday(year: c_int, month: c_int, day: c_int, hour: c_double, gregflag: c_int) -> c_double;
    pub fn swe_revjul(
        tjd: c_double,
        gregflag: c_int,
        jyear: *mut c_int,
        jmon: *mut c_int,
        jday: *mut c_int,
        jut: *mut c_double,
    );
    pub fn swe_day_of_week(jd: c_double) -> c_int;
    pub fn swe_calc_ut(tjd_ut: c_double, ipl: int32, iflag: int32, xx: *mut c_double, serr: *mut c_char) -> int32;
    /// A fixed star (`star` is read and overwritten: at least 41 bytes).
    pub fn swe_fixstar2_ut(
        star: *mut c_char,
        tjd_ut: c_double,
        iflag: int32,
        xx: *mut c_double,
        serr: *mut c_char,
    ) -> int32;
    pub fn swe_get_ayanamsa_ex_ut(tjd_ut: c_double, iflag: int32, daya: *mut c_double, serr: *mut c_char) -> int32;
    pub fn swe_houses_ex(
        tjd_ut: c_double,
        iflag: int32,
        geolat: c_double,
        geolon: c_double,
        hsys: c_int,
        cusps: *mut c_double,
        ascmc: *mut c_double,
    ) -> c_int;
    /// Emulate the astronomical models of an older version, e.g. `"SE1.80"`.
    pub fn swe_set_astro_models(samod: *mut c_char, iflag: int32);
    /// Delta T (TT − UT) in days.
    pub fn swe_deltat(tjd: c_double) -> c_double;
    /// Set Delta T explicitly (days); `SE_DELTAT_AUTOMATIC` restores the default.
    pub fn swe_set_delta_t_userdef(t_acc: c_double);
    /// Apparent (true) Greenwich sidereal time in hours.
    pub fn swe_sidtime(tjd_ut: c_double) -> c_double;
    pub fn swe_houses_armc(
        armc: c_double,
        geolat: c_double,
        eps: c_double,
        hsys: c_int,
        cusps: *mut c_double,
        ascmc: *mut c_double,
    ) -> c_int;
    pub fn swe_rise_trans(
        tjd_ut: c_double,
        ipl: int32,
        starname: *mut c_char,
        epheflag: int32,
        rsmi: int32,
        geopos: *mut c_double,
        atpress: c_double,
        attemp: c_double,
        tret: *mut c_double,
        serr: *mut c_char,
    ) -> int32;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn julday_roundtrip() {
        unsafe {
            let jd = swe_julday(2000, 1, 1, 12.0, SE_GREG_CAL);
            assert!((jd - 2451545.0).abs() < 1e-9);
        }
    }
}
