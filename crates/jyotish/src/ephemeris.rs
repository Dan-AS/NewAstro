//! Safe wrapper around the Swiss Ephemeris.
//!
//! The C library keeps global state (ephemeris path, sidereal mode), so every
//! call goes through a process-wide mutex.

use std::ffi::{CStr, CString};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, Ordering};
use std::sync::Mutex;

use swisseph_sys as sys;

use crate::types::Planet;

static LOCK: Mutex<Option<PathBuf>> = Mutex::new(None);

/// JH parity: imitate the Swiss Ephemeris 2.00-era build Jagannatha Hora
/// ships (its astro models and Delta T, no precession offset for the
/// ayanamsa, the Lahiri trim, the lagna from the mean ayanamsa). Off: this
/// library's own current behaviour. Set from `Settings::jh_parity`.
static JH_PARITY: AtomicBool = AtomicBool::new(true);
/// Which models the library was last set up with: 0 none yet, 1 JH's, 2 its own.
static MODELS: AtomicU8 = AtomicU8::new(0);

/// Turn JH parity on or off (see [`JH_PARITY`]); takes effect with the next call.
pub fn set_jh_parity(on: bool) {
    JH_PARITY.store(on, Ordering::Relaxed);
}

fn jh_parity() -> bool {
    JH_PARITY.load(Ordering::Relaxed)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ayanamsa {
    /// Chitrapaksha / Lahiri (Indian government standard) — Jagannatha Hora default.
    Lahiri,
    /// Lahiri as recomputed for VP285.
    LahiriVp285,
    /// Lahiri, Indian Calendar Reform Committee definition.
    LahiriIcrc,
    /// Spica fixed at exactly 180°.
    TrueChitra,
    TruePushya,
    Raman,
    Krishnamurti,
    Yukteshwar,
    /// J.N. Bhasin's, as Swiss Ephemeris has it.
    JnBhasin,
    /// Usha and Shashi's ("Hindu Astrological Calculations", 1978), as Swiss
    /// Ephemeris has it.
    UshaShashi,
    FaganBradley,
    /// The galactic equator cuts the ecliptic in the middle of Mula and at
    /// the start of Ardra (Ernst Wilhelm, 2004).
    ArdraGalacticPlane,
    /// The galactic centre, projected on the ecliptic, in the middle of Mula
    /// (Ernst Wilhelm's Dhruva ayanamsa).
    DhruvaMula,
    /// The newer Dhruva ayanamsa of Ernst Wilhelm's software, which his
    /// students use: [`Ayanamsa::DhruvaMula`] plus the nutation (counted
    /// again) and 197.14" − 86.21" per century from J2000. Fitted to six
    /// values from his program (1700–2026, whole seconds), all within 1.3".
    DhruvaMula2,
    /// The star Mula (λ Scorpionis) at 0° Sagittarius (K. Chandra Hari).
    TrueMula,
}

impl Ayanamsa {
    pub const ALL: [Ayanamsa; 15] = [
        Ayanamsa::Lahiri,
        Ayanamsa::LahiriVp285,
        Ayanamsa::LahiriIcrc,
        Ayanamsa::TrueChitra,
        Ayanamsa::TruePushya,
        Ayanamsa::Raman,
        Ayanamsa::Krishnamurti,
        Ayanamsa::Yukteshwar,
        Ayanamsa::JnBhasin,
        Ayanamsa::UshaShashi,
        Ayanamsa::FaganBradley,
        Ayanamsa::ArdraGalacticPlane,
        Ayanamsa::DhruvaMula,
        Ayanamsa::DhruvaMula2,
        Ayanamsa::TrueMula,
    ];

    /// Swiss Ephemeris sidereal mode. `SE_SIDBIT_NO_PREC_OFFSET` reproduces
    /// versions before 2.05 (and hence Jagannatha Hora), which did not adjust an
    /// ayanamsa for the precession model it was originally defined with. For Lahiri
    /// this makes the ayanamsa 0.13" smaller.
    fn sid_mode(self) -> i32 {
        if jh_parity() {
            self.base_mode() | sys::SE_SIDBIT_NO_PREC_OFFSET
        } else {
            self.base_mode()
        }
    }

    /// Degrees taken off Swiss Ephemeris' ayanamsa (added to sidereal
    /// longitudes) at `jd_ut`. Call with the lock held and this ayanamsa's
    /// sidereal mode set.
    ///
    /// Lahiri with JH parity: the residual difference from Jagannatha Hora's
    /// ayanamsa after emulating Swiss Ephemeris 2.00, measured as 0.007" on
    /// every body of the reference charts; without it Vimshottari dates
    /// differ from JH by ~45 s. Dhruva 2: minus its correction to Dhruva.
    fn jh_trim(self, jd_ut: f64) -> f64 {
        match self {
            Ayanamsa::Lahiri if jh_parity() => 0.0072 / 3600.0,
            Ayanamsa::DhruvaMula2 => {
                let nutation = true_ayanamsa(jd_ut) - mean_ayanamsa(jd_ut);
                let t = (jd_ut - 2451545.0) / 36525.0;
                -(nutation + (197.14 - 86.21 * t) / 3600.0)
            }
            _ => 0.0,
        }
    }

    fn base_mode(self) -> i32 {
        match self {
            Ayanamsa::Lahiri => sys::SE_SIDM_LAHIRI,
            Ayanamsa::LahiriVp285 => sys::SE_SIDM_LAHIRI_VP285,
            Ayanamsa::LahiriIcrc => sys::SE_SIDM_LAHIRI_ICRC,
            Ayanamsa::TrueChitra => sys::SE_SIDM_TRUE_CITRA,
            Ayanamsa::TruePushya => sys::SE_SIDM_TRUE_PUSHYA,
            Ayanamsa::Raman => sys::SE_SIDM_RAMAN,
            Ayanamsa::Krishnamurti => sys::SE_SIDM_KRISHNAMURTI,
            Ayanamsa::Yukteshwar => sys::SE_SIDM_YUKTESHWAR,
            Ayanamsa::JnBhasin => sys::SE_SIDM_JN_BHASIN,
            Ayanamsa::UshaShashi => sys::SE_SIDM_USHASHASHI,
            Ayanamsa::FaganBradley => sys::SE_SIDM_FAGAN_BRADLEY,
            Ayanamsa::ArdraGalacticPlane => sys::SE_SIDM_GALEQU_MULA,
            Ayanamsa::DhruvaMula | Ayanamsa::DhruvaMula2 => sys::SE_SIDM_GALCENT_MULA_WILHELM,
            Ayanamsa::TrueMula => sys::SE_SIDM_TRUE_MULA,
        }
    }

    /// Ernst Wilhelm's ayanamsas, which can take nakshatras from the Dhruva
    /// equatorial longitude.
    pub fn has_dhruva_equatorial(self) -> bool {
        matches!(self, Ayanamsa::ArdraGalacticPlane | Ayanamsa::DhruvaMula | Ayanamsa::DhruvaMula2)
    }

    /// Short label used in the chart centre (`Ayan. -23:12:32 Lahiri`).
    pub fn label(self) -> &'static str {
        match self {
            Ayanamsa::Lahiri => "Lahiri",
            Ayanamsa::LahiriVp285 => "Lahiri VP285",
            Ayanamsa::LahiriIcrc => "Lahiri ICRC",
            Ayanamsa::TrueChitra => "True Chitra",
            Ayanamsa::TruePushya => "True Pushya (PVRN Rao)",
            Ayanamsa::Raman => "Raman",
            Ayanamsa::Krishnamurti => "KP",
            Ayanamsa::Yukteshwar => "Yukteshwar",
            Ayanamsa::JnBhasin => "JN Bhasin",
            Ayanamsa::UshaShashi => "Usha-Shashi",
            Ayanamsa::FaganBradley => "Fagan",
            Ayanamsa::ArdraGalacticPlane => "Ardra/Galactic Plane",
            Ayanamsa::DhruvaMula => "Dhruva/Mula (Wilhelm)",
            Ayanamsa::DhruvaMula2 => "Dhruva/Mula 2 (Wilhelm)",
            Ayanamsa::TrueMula => "True Mula (Chandra Hari)",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NodeType {
    Mean,
    True,
}

impl NodeType {
    /// The other node type.
    pub fn other(self) -> NodeType {
        match self {
            NodeType::Mean => NodeType::True,
            NodeType::True => NodeType::Mean,
        }
    }

    /// `Mean` / `True`.
    pub fn name(self) -> &'static str {
        match self {
            NodeType::Mean => "Mean",
            NodeType::True => "True",
        }
    }
}

/// Which point of the solar disc defines sunrise.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SunriseMode {
    /// Upper limb with refraction — what the book recommends ("first ray").
    UpperLimb,
    /// Centre of the disc with refraction.
    DiscCenter,
    /// Centre of the disc, no refraction (Hindu rising).
    HinduRising,
}

/// Default location of the bundled `.se1` files: `$NEWASTRO_EPHE`, an `ephe`
/// directory next to the executable, or (not in packages, see
/// `scripts/hide-paths.sh`) the repository's `ephe` directory.
pub fn default_ephe_path() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("NEWASTRO_EPHE") {
        return Some(PathBuf::from(p));
    }
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("ephe"));
            candidates.push(dir.join("../share/newastro/ephe"));
            candidates.push(dir.join("../Resources/ephe"));
        }
    }
    // Not in packages: the path would tell where they were built.
    if option_env!("NEWASTRO_PACKAGED").is_none() {
        candidates.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ephe"));
    }
    candidates.into_iter().find(|p| p.join("sepl_18.se1").exists())
}

/// Set the directory containing Swiss Ephemeris data files. Without data files the
/// library falls back to the (slightly less precise) Moshier ephemeris.
pub fn set_ephe_path(path: &Path) {
    let mut guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    apply_path(path);
    MODELS.store(0, Ordering::Relaxed);
    *guard = Some(path.to_path_buf());
    set_up_models(path);
}

/// Give the library the models JH parity asks for, when it has others.
/// Setting the path resets the library (and its saved positions) to its own
/// models, so a change of parity never mixes the two. Call with `LOCK` held.
fn set_up_models(path: &Path) {
    let want = if jh_parity() { 1 } else { 2 };
    let had = MODELS.swap(want, Ordering::Relaxed);
    if had == want {
        return;
    }
    if had != 0 {
        apply_path(path);
    }
    if want == 1 {
        use_jh_models();
    }
}

fn apply_path(path: &Path) {
    if let Ok(c) = CString::new(path.to_string_lossy().as_bytes()) {
        unsafe { sys::swe_set_ephe_path(c.as_ptr()) };
        // Setting the path closes the library and with it the sidereal mode.
        SID_MODE.store(SID_MODE_UNSET, Ordering::Relaxed);
    }
}

/// The sidereal mode the library was last given (only touched under `LOCK`).
static SID_MODE: AtomicI32 = AtomicI32::new(SID_MODE_UNSET);
const SID_MODE_UNSET: i32 = -1;

/// Select the ayanamsa; call with `LOCK` held. Setting a mode makes the
/// library drop its saved positions, so it is only told about a change:
/// the same mode again would cost every following call a recomputation.
fn set_sid_mode(ayanamsa: Ayanamsa) {
    let mode = ayanamsa.sid_mode();
    if SID_MODE.swap(mode, Ordering::Relaxed) != mode {
        unsafe { sys::swe_set_sid_mode(mode, 0.0, 0.0) };
    }
}

/// Jagannatha Hora is built on Swiss Ephemeris 2.00-era models. Their Delta T
/// before 1955 (Astronomical Almanac table) differs from 2.10's by ~0.15 s,
/// which moves the Moon by ~0.08" and Vimshottari dates by ~10 minutes.
/// Must be called after `swe_set_ephe_path`, which resets the models.
fn use_jh_models() {
    if let Ok(mut m) = CString::new("SE2.00").map(CString::into_bytes_with_nul) {
        unsafe { sys::swe_set_astro_models(m.as_mut_ptr() as *mut std::os::raw::c_char, 0) };
    }
}

fn with_lock<T>(f: impl FnOnce() -> T) -> T {
    let mut guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        if let Some(p) = default_ephe_path() {
            apply_path(&p);
            *guard = Some(p);
        } else {
            *guard = Some(PathBuf::new());
        }
    }
    if let Some(p) = guard.clone() {
        set_up_models(&p);
    }
    f()
}

/// Like `with_lock`, with Delta T set as Jagannatha Hora has it around `jd_ut`.
fn with_lock_at<T>(jd_ut: f64, f: impl FnOnce() -> T) -> T {
    with_lock(|| {
        let jh = if jh_parity() { jh_delta_t(jd_ut) } else { None };
        unsafe { sys::swe_set_delta_t_userdef(jh.map_or(SE_DELTAT_AUTOMATIC, |dt| dt / 86400.0)) };
        f()
    })
}

const SE_DELTAT_AUTOMATIC: f64 = -1e-10;

/// Delta T (seconds) of Swiss Ephemeris 2.02.01, which Jagannatha Hora ships,
/// from 2000 on; `None` before, where the bundled version agrees with it.
///
/// Its table ends in 2019 (2016-2019 extrapolated) and later years follow
/// Stephenson's parabola, blended in over a century. Measured against JH on
/// Mars returns: ~12 s more than 2.10's in 2026 and ~15 s in 2028.
fn jh_delta_t(jd_ut: f64) -> Option<f64> {
    const START: f64 = 1990.0;
    #[rustfmt::skip]
    const DT: [f64; 30] = [
        56.86, 57.57, 58.31, 59.12, 59.98, 60.78, 61.63, 62.30, 62.97, 63.47,
        63.83, 64.09, 64.30, 64.47, 64.57, 64.69, 64.85, 65.15, 65.46, 65.78,
        66.07, 66.32, 66.60, 66.907, 67.281, 67.644, 68.01, 68.50, 69.00, 69.50,
    ];
    let tabend = START + (DT.len() - 1) as f64;
    let y = 2000.0 + (jd_ut - 2451545.0) / 365.2425;
    if y < 2000.0 {
        return None;
    }
    if y > tabend {
        let parabola = |y: f64| -20.0 + 31.0 * (0.01 * (y - 1820.0)).powi(2);
        let mut ans = parabola(y);
        if y <= tabend + 100.0 {
            ans += (parabola(tabend) - DT[DT.len() - 1]) * (y - (tabend + 100.0)) * 0.01;
        }
        return Some(ans);
    }
    // Swiss Ephemeris' interpolation with up to fourth differences.
    let n = DT.len() as i64;
    let iy = (y.floor() - START) as i64;
    let p = y - y.floor();
    let at = |i: i64| DT[i as usize];
    let mut ans = at(iy);
    if iy + 1 >= n {
        return Some(ans);
    }
    ans += p * (at(iy + 1) - at(iy));
    if iy + 2 >= n {
        return Some(ans);
    }
    let mut d = [0.0; 5];
    for (i, di) in d.iter_mut().enumerate() {
        let k = iy - 2 + i as i64;
        *di = if k + 1 >= n { 0.0 } else { at(k + 1) - at(k) };
    }
    for i in 0..4 {
        d[i] = d[i + 1] - d[i];
    }
    let mut b = 0.25 * p * (p - 1.0);
    ans += b * (d[1] + d[2]);
    for i in 0..3 {
        d[i] = d[i + 1] - d[i];
    }
    b = 2.0 * b / 3.0;
    ans += (p - 0.5) * b * d[1];
    if iy + 3 > n {
        return Some(ans);
    }
    for i in 0..2 {
        d[i] = d[i + 1] - d[i];
    }
    b = 0.125 * b * (p + 1.0) * (p - 2.0);
    ans += b * (d[0] + d[1]);
    Some(ans)
}

pub fn version() -> String {
    let mut buf = [0 as std::os::raw::c_char; 256];
    unsafe {
        sys::swe_version(buf.as_mut_ptr());
        CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned()
    }
}

/// True when the ephemeris directory in use holds the data file `name`
/// (e.g. `seas_18.se1`, without which there are no asteroids).
pub fn has_data_file(name: &str) -> bool {
    with_lock(|| ()); // settle on a path, if none was set yet
    let path = LOCK.lock().unwrap_or_else(|e| e.into_inner()).clone();
    path.is_some_and(|p| !p.as_os_str().is_empty() && p.join(name).is_file())
}

/// True when the Swiss Ephemeris data files are being used (vs. Moshier fallback).
pub fn using_data_files(jd_ut: f64) -> bool {
    with_lock(|| {
        let mut xx = [0.0f64; 6];
        let mut serr = [0 as std::os::raw::c_char; 256];
        let ret =
            unsafe { sys::swe_calc_ut(jd_ut, sys::SE_MOON, sys::SEFLG_SWIEPH, xx.as_mut_ptr(), serr.as_mut_ptr()) };
        ret >= 0 && ret & sys::SEFLG_SWIEPH != 0
    })
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BodyPosition {
    /// Sidereal longitude, degrees.
    pub longitude: f64,
    pub latitude: f64,
    /// Speed in longitude, degrees/day.
    pub speed: f64,
}

fn swe_planet(p: Planet, node: NodeType) -> i32 {
    match p {
        Planet::Sun => sys::SE_SUN,
        Planet::Moon => sys::SE_MOON,
        Planet::Mars => sys::SE_MARS,
        Planet::Mercury => sys::SE_MERCURY,
        Planet::Jupiter => sys::SE_JUPITER,
        Planet::Venus => sys::SE_VENUS,
        Planet::Saturn => sys::SE_SATURN,
        Planet::Uranus => sys::SE_URANUS,
        Planet::Neptune => sys::SE_NEPTUNE,
        Planet::Pluto => sys::SE_PLUTO,
        Planet::Rahu | Planet::Ketu => match node {
            NodeType::Mean => sys::SE_MEAN_NODE,
            NodeType::True => sys::SE_TRUE_NODE,
        },
    }
}

/// Sidereal position of a planet at `jd_ut`. Ketu is derived from Rahu.
pub fn planet(jd_ut: f64, p: Planet, ayanamsa: Ayanamsa, node: NodeType) -> Result<BodyPosition, String> {
    let mut pos = body(jd_ut, swe_planet(p, node), ayanamsa)?;
    if p == Planet::Ketu {
        pos.longitude = crate::norm360(pos.longitude + 180.0);
        pos.latitude = -pos.latitude;
    }
    Ok(pos)
}

/// Tropical longitude of a planet at `jd_ut` (apparent, ecliptic and
/// equinox of date): the sidereal one of [`planet`] plus [`ayanamsa`]. Ketu
/// is opposite Rahu.
pub fn tropical_longitude(jd_ut: f64, p: Planet, node: NodeType) -> Result<f64, String> {
    let lon = calc_first(jd_ut, swe_planet(p, node), sys::SEFLG_SWIEPH)?;
    Ok(crate::norm360(if p == Planet::Ketu { lon + 180.0 } else { lon }))
}

/// Chiron's tropical longitude; an error outside 1800–2400 (the years of
/// the asteroid file).
pub fn chiron_tropical(jd_ut: f64) -> Result<f64, String> {
    calc_first(jd_ut, sys::SE_CHIRON, sys::SEFLG_SWIEPH).map(crate::norm360)
}

/// Chiron's true right ascension (see [`planet_ra`]).
pub fn chiron_ra(jd_ut: f64) -> Result<f64, String> {
    calc_first(jd_ut, sys::SE_CHIRON, sys::SEFLG_SWIEPH | sys::SEFLG_EQUATORIAL).map(crate::norm360)
}

/// The first coordinate (longitude or right ascension) of body `ipl`.
fn calc_first(jd_ut: f64, ipl: i32, flags: i32) -> Result<f64, String> {
    with_lock_at(jd_ut, || {
        let mut xx = [0.0f64; 6];
        let mut serr = [0 as std::os::raw::c_char; 256];
        let ret = unsafe { sys::swe_calc_ut(jd_ut, ipl, flags, xx.as_mut_ptr(), serr.as_mut_ptr()) };
        if ret < 0 {
            return Err(unsafe { CStr::from_ptr(serr.as_ptr()) }.to_string_lossy().into_owned());
        }
        Ok(xx[0])
    })
}

/// Sidereal position of Swiss Ephemeris body `ipl` (`sys::SE_*`) at `jd_ut`.
pub fn body(jd_ut: f64, ipl: i32, ayanamsa: Ayanamsa) -> Result<BodyPosition, String> {
    with_lock_at(jd_ut, || {
        set_sid_mode(ayanamsa);
        let mut xx = [0.0f64; 6];
        let mut serr = [0 as std::os::raw::c_char; 256];
        let flags = sys::SEFLG_SWIEPH | sys::SEFLG_SPEED | sys::SEFLG_SIDEREAL;
        let ret = unsafe { sys::swe_calc_ut(jd_ut, ipl, flags, xx.as_mut_ptr(), serr.as_mut_ptr()) };
        if ret < 0 {
            return Err(unsafe { CStr::from_ptr(serr.as_ptr()) }.to_string_lossy().into_owned());
        }
        Ok(BodyPosition { longitude: crate::norm360(xx[0] + ayanamsa.jh_trim(jd_ut)), latitude: xx[1], speed: xx[3] })
    })
}

/// True right ascension of `p` at `jd_ut` (equator and equinox of date),
/// degrees. Ketu is opposite Rahu.
pub fn planet_ra(jd_ut: f64, p: Planet, node: NodeType) -> Result<f64, String> {
    let ra = calc_first(jd_ut, swe_planet(p, node), sys::SEFLG_SWIEPH | sys::SEFLG_EQUATORIAL)?;
    Ok(crate::norm360(if p == Planet::Ketu { ra + 180.0 } else { ra }))
}

/// The galactic centre's (Sgr A*) true right ascension at `jd_ut`, and the
/// true obliquity of the ecliptic, in degrees.
pub fn galactic_centre_ra(jd_ut: f64) -> Result<(f64, f64), String> {
    with_lock_at(jd_ut, || {
        let mut star = [0 as std::os::raw::c_char; 64];
        for (d, s) in star.iter_mut().zip(b",SgrA*") {
            *d = *s as std::os::raw::c_char;
        }
        let mut xx = [0.0f64; 6];
        let mut serr = [0 as std::os::raw::c_char; 256];
        let flags = sys::SEFLG_SWIEPH | sys::SEFLG_EQUATORIAL;
        let ret = unsafe { sys::swe_fixstar2_ut(star.as_mut_ptr(), jd_ut, flags, xx.as_mut_ptr(), serr.as_mut_ptr()) };
        if ret < 0 {
            return Err(unsafe { CStr::from_ptr(serr.as_ptr()) }.to_string_lossy().into_owned());
        }
        let mut nut = [0.0f64; 6];
        unsafe { sys::swe_calc_ut(jd_ut, sys::SE_ECL_NUT, 0, nut.as_mut_ptr(), serr.as_mut_ptr()) };
        Ok((xx[0], nut[0]))
    })
}

/// Right ascension of a point at tropical longitude `lon` and latitude
/// `lat` for obliquity `eps` (degrees).
pub fn ecliptic_to_ra(lon: f64, lat: f64, eps: f64) -> f64 {
    let (l, b, e) = (lon.to_radians(), lat.to_radians(), eps.to_radians());
    crate::norm360((l.sin() * e.cos() - b.tan() * e.sin()).atan2(l.cos()).to_degrees())
}

/// Ayanamsa (degrees) at `jd_ut`, including nutation, as used for sidereal positions.
pub fn ayanamsa(jd_ut: f64, ayanamsa: Ayanamsa) -> f64 {
    with_lock_at(jd_ut, || {
        set_sid_mode(ayanamsa);
        let mut daya = 0.0;
        let mut serr = [0 as std::os::raw::c_char; 256];
        unsafe { sys::swe_get_ayanamsa_ex_ut(jd_ut, sys::SEFLG_SWIEPH, &mut daya, serr.as_mut_ptr()) };
        daya - ayanamsa.jh_trim(jd_ut)
    })
}

/// Mean ayanamsa (without nutation) at `jd_ut`, as Jagannatha Hora shows it
/// in its panchanga.
pub fn mean_ayanamsa_value(jd_ut: f64, ayanamsa: Ayanamsa) -> f64 {
    with_lock_at(jd_ut, || {
        set_sid_mode(ayanamsa);
        mean_ayanamsa(jd_ut) - ayanamsa.jh_trim(jd_ut)
    })
}

/// Greenwich apparent sidereal time at `jd_ut`, in hours.
pub fn sidereal_time(jd_ut: f64) -> f64 {
    with_lock_at(jd_ut, || unsafe { sys::swe_sidtime(jd_ut) })
}

/// True ayanamsa (with nutation) at `jd_ut`, for the current sidereal mode.
fn true_ayanamsa(jd_ut: f64) -> f64 {
    let mut daya = 0.0;
    let mut serr = [0 as std::os::raw::c_char; 256];
    unsafe { sys::swe_get_ayanamsa_ex_ut(jd_ut, sys::SEFLG_SWIEPH, &mut daya, serr.as_mut_ptr()) };
    daya
}

/// Mean ayanamsa (without nutation) at `jd_ut`.
fn mean_ayanamsa(jd_ut: f64) -> f64 {
    let mut daya = 0.0;
    let mut serr = [0 as std::os::raw::c_char; 256];
    unsafe { sys::swe_get_ayanamsa_ex_ut(jd_ut, sys::SEFLG_SWIEPH | sys::SEFLG_NONUT, &mut daya, serr.as_mut_ptr()) };
    daya
}

/// Sidereal ascendant and MC at `jd_ut` for the given location (east longitude positive).
///
/// With JH parity, as Jagannatha Hora: the tropical ascendant minus the
/// *mean* ayanamsa (without nutation), as older Swiss Ephemeris versions'
/// `swe_get_ayanamsa` returned. This differs from a sidereal `swe_houses_ex`
/// by the nutation in longitude (up to ~17"). Without it, the true ayanamsa,
/// as for the planets.
pub fn ascendant(jd_ut: f64, lat: f64, lon: f64, ayanamsa: Ayanamsa) -> (f64, f64) {
    with_lock_at(jd_ut, || {
        set_sid_mode(ayanamsa);
        let mut cusps = [0.0f64; 13];
        let mut ascmc = [0.0f64; 10];
        unsafe { sys::swe_houses_ex(jd_ut, 0, lat, lon, b'P' as i32, cusps.as_mut_ptr(), ascmc.as_mut_ptr()) };
        let base = if jh_parity() { mean_ayanamsa(jd_ut) } else { true_ayanamsa(jd_ut) };
        let daya = base - ayanamsa.jh_trim(jd_ut);
        (crate::norm360(ascmc[0] - daya), crate::norm360(ascmc[1] - daya))
    })
}

/// Tropical house cusps (1–12), ascendant and MC at `jd_ut` for the given
/// location (east longitude positive), with Swiss Ephemeris house system
/// `hsys` (`b'P'` Placidus, `b'K'` Koch, ...). `false` when the system cannot
/// be computed there (Placidus and Koch in polar latitudes) and Swiss
/// Ephemeris fell back to Porphyry.
pub fn houses_tropical(jd_ut: f64, lat: f64, lon: f64, hsys: u8) -> ([f64; 12], f64, f64, bool) {
    with_lock_at(jd_ut, || {
        let mut cusps = [0.0f64; 13];
        let mut ascmc = [0.0f64; 10];
        let ret =
            unsafe { sys::swe_houses_ex(jd_ut, 0, lat, lon, hsys as i32, cusps.as_mut_ptr(), ascmc.as_mut_ptr()) };
        let mut out = [0.0; 12];
        out.copy_from_slice(&cusps[1..13]);
        (out, ascmc[0], ascmc[1], ret >= 0)
    })
}

/// Tropical house cusps (1–12), ascendant and MC for a sidereal time given
/// as the right ascension of the MC (`armc`, degrees), at latitude `lat`
/// with obliquity `eps`; `false` when Swiss Ephemeris fell back to Porphyry.
/// For charts whose angles are directed rather than of a moment (secondary
/// progressions).
pub fn houses_armc(armc: f64, lat: f64, eps: f64, hsys: u8) -> ([f64; 12], f64, f64, bool) {
    with_lock(|| {
        let mut cusps = [0.0f64; 13];
        let mut ascmc = [0.0f64; 10];
        let ret = unsafe { sys::swe_houses_armc(armc, lat, eps, hsys as i32, cusps.as_mut_ptr(), ascmc.as_mut_ptr()) };
        let mut out = [0.0; 12];
        out.copy_from_slice(&cusps[1..13]);
        (out, ascmc[0], ascmc[1], ret >= 0)
    })
}

/// True obliquity of the ecliptic at `jd_ut`, degrees.
pub fn obliquity(jd_ut: f64) -> f64 {
    with_lock_at(jd_ut, || {
        let mut x = [0.0f64; 6];
        let mut serr = [0 as std::os::raw::c_char; 256];
        unsafe { sys::swe_calc_ut(jd_ut, sys::SE_ECL_NUT, 0, x.as_mut_ptr(), serr.as_mut_ptr()) };
        x[0]
    })
}

/// Next sunrise (`rise = true`) or sunset after `jd_ut`. Returns `None` in polar day/night.
#[allow(clippy::too_many_arguments)]
pub fn next_sun_event(
    jd_ut: f64,
    lat: f64,
    lon: f64,
    alt: f64,
    pressure: f64,
    temperature: f64,
    mode: SunriseMode,
    rise: bool,
) -> Option<f64> {
    with_lock_at(jd_ut, || {
        let mut geopos = [lon, lat, alt];
        let mut tret = 0.0;
        let mut serr = [0 as std::os::raw::c_char; 256];
        let mut rsmi = if rise { sys::SE_CALC_RISE } else { sys::SE_CALC_SET };
        rsmi |= match mode {
            SunriseMode::UpperLimb => 0,
            SunriseMode::DiscCenter => sys::SE_BIT_DISC_CENTER,
            SunriseMode::HinduRising => sys::SE_BIT_HINDU_RISING,
        };
        let ret = unsafe {
            sys::swe_rise_trans(
                jd_ut,
                sys::SE_SUN,
                std::ptr::null_mut(),
                sys::SEFLG_SWIEPH,
                rsmi,
                geopos.as_mut_ptr(),
                pressure,
                temperature,
                &mut tret,
                serr.as_mut_ptr(),
            )
        };
        (ret == 0).then_some(tret)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jh_delta_t_joins_bundled_table() {
        let jd = crate::time::julday(2005, 7, 1, 0.0);
        let bundled = with_lock(|| {
            unsafe { sys::swe_set_delta_t_userdef(SE_DELTAT_AUTOMATIC) };
            (unsafe { sys::swe_deltat(jd) }) * 86400.0
        });
        assert!((jh_delta_t(jd).unwrap() - bundled).abs() < 0.02);
        assert_eq!(jh_delta_t(jd - 365.0 * 6.0), None);
        // Past the 2019 table end JH's Delta T runs away from the observed ~69 s.
        let dt = jh_delta_t(crate::time::julday(2026, 7, 5, 0.0)).unwrap();
        assert!((dt - 81.4).abs() < 0.1, "{dt}");
    }
}

/// Kind of an eclipse found by [`next_eclipse`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EclipseKind {
    Solar,
    Lunar,
}

/// The next solar or lunar eclipse (any type) after `jd_ut`: the moment of
/// greatest eclipse (UT) and a description of its type.
pub fn next_eclipse(jd_ut: f64, kind: EclipseKind) -> Option<(f64, &'static str)> {
    with_lock_at(jd_ut, || {
        let mut tret = [0.0f64; 10];
        let mut serr = [0 as std::os::raw::c_char; 256];
        let ret = unsafe {
            match kind {
                EclipseKind::Solar => {
                    sys::swe_sol_eclipse_when_glob(jd_ut, sys::SEFLG_SWIEPH, 0, tret.as_mut_ptr(), 0, serr.as_mut_ptr())
                }
                EclipseKind::Lunar => {
                    sys::swe_lun_eclipse_when(jd_ut, sys::SEFLG_SWIEPH, 0, tret.as_mut_ptr(), 0, serr.as_mut_ptr())
                }
            }
        };
        if ret <= 0 {
            return None;
        }
        let what = if ret & sys::SE_ECL_TOTAL != 0 {
            "total"
        } else if ret & sys::SE_ECL_ANNULAR_TOTAL != 0 {
            "hybrid"
        } else if ret & sys::SE_ECL_ANNULAR != 0 {
            "annular"
        } else if ret & sys::SE_ECL_PARTIAL != 0 {
            "partial"
        } else if ret & sys::SE_ECL_PENUMBRAL != 0 {
            "penumbral"
        } else {
            ""
        };
        Some((tret[0], what))
    })
}

#[cfg(test)]
mod ayanamsa_tests {
    use super::*;

    /// Values on 1 Jan 2000 from their definitions: the galactic node mid-Mula
    /// (the node is at tropical ~270°, 30° past Skydram's 0° Sagittarius minus
    /// 6°40'), λ Scorpionis (tropical 264°35') at 0° Sagittarius, and the
    /// galactic centre (tropical ~266°51') mid-Mula.
    #[test]
    fn new_ayanamsas_at_j2000() {
        let jd = 2451545.0;
        let v = |a: Ayanamsa| mean_ayanamsa_value(jd, a);
        assert!((v(Ayanamsa::Lahiri) - 23.86).abs() < 0.02, "{}", v(Ayanamsa::Lahiri));
        assert!((v(Ayanamsa::ArdraGalacticPlane) - 23.4).abs() < 0.3, "{}", v(Ayanamsa::ArdraGalacticPlane));
        assert!((v(Ayanamsa::TrueMula) - 24.58).abs() < 0.05, "{}", v(Ayanamsa::TrueMula));
        assert!((v(Ayanamsa::DhruvaMula) - 20.2).abs() < 0.3, "{}", v(Ayanamsa::DhruvaMula));
        assert!((v(Ayanamsa::JnBhasin) - 22.762).abs() < 0.002, "{}", v(Ayanamsa::JnBhasin));
        assert!((v(Ayanamsa::UshaShashi) - 20.058).abs() < 0.002, "{}", v(Ayanamsa::UshaShashi));
    }

    /// Dhruva/Mula 2 against the values Ernst Wilhelm's program shows
    /// (London; Blair's chart as in the sample).
    #[test]
    fn dhruva_mula_2_matches_wilhelm() {
        let b = crate::fileio::parse_jhd(include_str!("../../../samples/TonyBlair.jhd"), "Tony Blair").unwrap();
        let jd = |y, m, d| unsafe { sys::swe_julday(y, m, d, 12.0, 1) };
        for (when, jd_ut, (d, m, s)) in [
            ("1700", jd(1700, 1, 1), (15, 47, 34)),
            ("1900", jd(1900, 1, 1), (18, 40, 12)),
            ("1950", jd(1950, 1, 1), (19, 22, 30)),
            ("Blair", b.jd_ut(), (19, 26, 31)),
            ("J2000", 2451545.0, (20, 5, 10)),
            ("25 Nov 2026", jd(2026, 11, 25), (20, 29, 6)),
        ] {
            let got = ayanamsa(jd_ut, Ayanamsa::DhruvaMula2) * 3600.0;
            let want = (d * 3600 + m * 60 + s) as f64;
            // His values are whole seconds.
            assert!((got - want).abs() < 1.5, "{when}: {got:.1}\" vs {want}\"");
        }
    }

    /// Planets and lagna shift together by the difference between the two
    /// Dhruva ayanamsas.
    #[test]
    fn dhruva_mula_2_shifts_planets_and_lagna() {
        let b = crate::fileio::parse_jhd(include_str!("../../../samples/TonyBlair.jhd"), "Tony Blair").unwrap();
        let chart = |a| crate::Chart::compute(&b, crate::Settings { ayanamsa: a, ..Default::default() }).unwrap();
        let (one, two) = (chart(Ayanamsa::DhruvaMula), chart(Ayanamsa::DhruvaMula2));
        let diff = two.ayanamsa - one.ayanamsa;
        assert!((diff * 3600.0 - 250.0).abs() < 1.5, "{}", diff * 3600.0);
        for p in crate::Planet::ALL {
            let d = crate::wrap180(one.pos(p).lon - two.pos(p).lon);
            assert!((d - diff).abs() < 1e-6, "{p:?}");
        }
        assert!((crate::wrap180(one.lagna - two.lagna) - diff).abs() < 1e-6);
    }

    /// The Dhruva equatorial longitude against Ernst Wilhelm's Kala: every
    /// nakshatra and pada with the option on (1 Jan 1700, 12:00, London),
    /// and the 62-day shift it makes in the Vimshottari dates.
    #[test]
    fn dhruva_equatorial_matches_kala() {
        use crate::chart::Body;
        let mut b = crate::fileio::parse_jhd(include_str!("../../../samples/TonyBlair.jhd"), "x").unwrap();
        (b.latitude, b.longitude, b.tz_hours, b.dst_hours) = (51.5074, -0.1278, 0.0, 0.0);
        b.datetime = crate::time::DateTime { year: 1700, month: 1, day: 1, hour: 12, minute: 0, second: 0.0 };
        let settings = crate::Settings { ayanamsa: Ayanamsa::DhruvaMula2, ..Default::default() };
        let ecl = crate::Chart::compute(&b, settings).unwrap();
        let eq = crate::Chart::compute(&b, crate::Settings { dhruva_equatorial: true, ..settings }).unwrap();
        // Signs and degrees do not change.
        assert_eq!(ecl.lagna, eq.lagna);
        assert_eq!(ecl.pos(Planet::Moon).lon, eq.pos(Planet::Moon).lon);
        let pada = |lon: f64| ((lon / (40.0 / 3.0)) as usize, ((lon % (40.0 / 3.0)) / (10.0 / 3.0)) as usize + 1);
        use Planet::*;
        // (nakshatra from Ashwini = 0, pada), as Kala shows them.
        for (body, want) in [
            (Body::Lagna, (0, 3)),
            (Body::Planet(Sun), (20, 1)),
            (Body::Planet(Moon), (2, 2)),
            (Body::Planet(Mars), (14, 1)),
            (Body::Planet(Mercury), (21, 3)),
            (Body::Planet(Jupiter), (19, 4)),
            (Body::Planet(Venus), (21, 1)),
            (Body::Planet(Saturn), (23, 3)),
            (Body::Planet(Rahu), (11, 3)),
            (Body::Planet(Ketu), (25, 1)),
            (Body::Planet(Uranus), (6, 2)),
            (Body::Planet(Neptune), (26, 1)),
            (Body::Planet(Pluto), (9, 1)),
        ] {
            assert_eq!(pada(eq.nak_lon(body)), want, "{body:?} at {}", eq.nak_lon(body));
        }
        // Kala's Ke/Su moves from 27/07/1792 05:22 to 27/09/1792 06:51: the
        // Moon (in Krittika, the Sun's dasa) 62.06 days of 6 years less far in.
        let moon = |c: &crate::Chart| c.nak_lon(Body::Planet(Moon));
        let days = (moon(&ecl) - moon(&eq)) / (40.0 / 3.0) * 6.0 * 365.25;
        assert!((days - 62.06).abs() < 1.5, "{days}");
    }

    /// The option works with the Ardra/Galactic Plane ayanamsa too: the same
    /// equatorial nakshatras, as they do not depend on the ayanamsa; the
    /// signs stay by it. With the others it does nothing.
    #[test]
    fn dhruva_equatorial_with_ardra() {
        use crate::chart::Body;
        let b = crate::fileio::parse_jhd(include_str!("../../../samples/TonyBlair.jhd"), "Tony Blair").unwrap();
        let chart = |ayanamsa, dhruva_equatorial| {
            crate::Chart::compute(&b, crate::Settings { ayanamsa, dhruva_equatorial, ..Default::default() }).unwrap()
        };
        let (off, on) = (chart(Ayanamsa::ArdraGalacticPlane, false), chart(Ayanamsa::ArdraGalacticPlane, true));
        let dhruva = chart(Ayanamsa::DhruvaMula2, true);
        assert_eq!(off.lagna, on.lagna);
        for body in Planet::ALL.into_iter().map(Body::Planet).chain([Body::Lagna]) {
            assert_eq!(off.lon(body), on.lon(body), "{body:?}");
            assert_eq!(on.nak_lon(body), dhruva.nak_lon(body), "{body:?}");
        }
        let moon = Body::Planet(Planet::Moon);
        assert_ne!(off.nak_lon(moon), on.nak_lon(moon));
        assert!(chart(Ayanamsa::Lahiri, true).dhruva_eq.is_none());
    }

    /// The same against Kala for the Blair sample: nakshatras and padas, and
    /// the Ketu mahadasa's start, 25/07/2029 22:13 (birth's zone, UT+1).
    #[test]
    fn dhruva_equatorial_matches_kala_blair() {
        use crate::chart::Body;
        use crate::dasa::DasaSystem;
        let b = crate::fileio::parse_jhd(include_str!("../../../samples/TonyBlair.jhd"), "Tony Blair").unwrap();
        let settings =
            crate::Settings { ayanamsa: Ayanamsa::DhruvaMula2, dhruva_equatorial: true, ..Default::default() };
        let c = crate::Chart::compute(&b, settings).unwrap();
        let pada = |lon: f64| ((lon / (40.0 / 3.0)) as usize, ((lon % (40.0 / 3.0)) / (10.0 / 3.0)) as usize + 1);
        use Planet::*;
        for (body, want) in [
            (Body::Lagna, (3, 2)),
            (Body::Planet(Sun), (1, 4)),
            (Body::Planet(Moon), (22, 1)),
            (Body::Planet(Mars), (3, 1)),
            (Body::Planet(Mercury), (0, 2)),
            (Body::Planet(Jupiter), (2, 4)),
            (Body::Planet(Venus), (26, 3)),
            (Body::Planet(Saturn), (13, 3)),
            (Body::Planet(Rahu), (21, 4)),
            (Body::Planet(Ketu), (8, 2)),
            (Body::Planet(Uranus), (6, 3)),
            (Body::Planet(Neptune), (13, 3)),
            (Body::Planet(Pluto), (9, 3)),
        ] {
            assert_eq!(pada(c.nak_lon(body)), want, "{body:?} at {}", c.nak_lon(body));
        }
        let v = crate::dasa::vimshottari::Vimshottari::from_moon(&c, 0);
        let ketu = v
            .mahadasas()
            .into_iter()
            .find(|p| p.start > c.jd_ut && p.lord() == crate::dasa::DasaLord::Planet(Ketu))
            .unwrap();
        let kala = unsafe { sys::swe_julday(2029, 7, 25, 21.0 + 13.0 / 60.0, 1) };
        assert!((ketu.start - kala).abs() * 1440.0 < 10.0, "{} min", (ketu.start - kala) * 1440.0);
    }
}
