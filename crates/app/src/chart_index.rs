//! The chart browser's index: for every chart file in a folder (and its
//! subfolders), where the planets and the lagna are, so that charts can be
//! filtered by a planet's house, sign or nakshatra without computing
//! thousands of charts each time.
//!
//! An index holds, per file, its modified time and size, the moment of
//! birth and its place with the tropical longitudes of the twelve planets
//! (Rahu and Ketu by the mean and the true node), the lagna and Chiron, and
//! for an `.xml` file the name written in it. From those the positions for
//! the current ayanamsa, node, zodiac and Western house system are worked
//! out when the index is loaded (two ayanamsa values and the house cusps per
//! chart, no planets), so changing these settings does not read the charts
//! again. It is kept in the app's data folder, one file per
//! chart folder, and brought up to date on a background thread: only the
//! files added or changed since it was written are read and computed again.
//! JH parity (another Delta T) and Dhruva equatorial nakshatras (right
//! ascensions) start a new index.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};

use jyotish::chart::{Body, Settings};
use jyotish::ephemeris::{self, NodeType};
use jyotish::karaka::{self, Karaka};
use jyotish::nakshatra::NAK_SPAN;
use jyotish::{fileio, varga, western, Chart, Planet, Rasi};

use crate::descriptions::WESTERN;

/// The first bytes of an index file; the number goes up when the format or
/// what is stored changes.
const MAGIC: &[u8] = b"NewAstro chart index 4\n";

/// The bodies indexed: the twelve planets (by `Planet as usize`), then the
/// lagna and Chiron.
const BODIES: usize = 14;
const LAGNA: usize = 12;
const CHIRON: usize = 13;

/// What the indexed positions depend on: the settings, and the house system
/// of the Western chart.
#[derive(Clone, Copy, Debug, Default)]
pub struct Basis {
    pub settings: Settings,
    pub houses: western::HouseSystem,
}

/// The longitudes of one chart, by [`BODIES`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Positions {
    /// In the chart's zodiac (signs and houses). Chiron's is NaN outside
    /// 1800–2400, here and in `nak`.
    sign: [f64; BODIES],
    /// For nakshatras (sidereal, or Dhruva equatorial).
    nak: [f64; BODIES],
    /// The houses of the Western chart, in the chart's zodiac.
    houses: western::Houses,
}

fn slot(b: Body) -> usize {
    match b {
        Body::Lagna => LAGNA,
        Body::Planet(p) => p.idx(),
    }
}

/// Sign 0–11 of a longitude.
fn sign_of(lon: f64) -> u8 {
    ((lon.rem_euclid(360.0) / 30.0) as u8).min(11)
}

impl Positions {
    /// The longitude of a body in the rasi chart or varga D-`n`, in the
    /// chart's zodiac (a varga's: its sign and degree there, as Jagannatha
    /// Hora gives them; the navamsa's is the longitude times nine).
    fn lon(&self, i: usize, n: u32) -> f64 {
        match n {
            // The Western chart has the signs of the rasi chart.
            1 | WESTERN => self.sign[i],
            9 => self.sign[i].rem_euclid(360.0) * 9.0,
            n => varga::varga_rasi(self.sign[i], n).0 as f64 * 30.0 + varga::varga_degree(self.sign[i], n),
        }
    }

    fn sign_in(&self, i: usize, vg: u32) -> u8 {
        sign_of(self.lon(i, vg))
    }

    /// The sign the houses start from: the lagna's, or the Moon's if `moon`.
    fn first_sign(&self, vg: u32, moon: bool) -> u8 {
        self.sign_in(if moon { Planet::Moon.idx() } else { LAGNA }, vg)
    }

    fn house_in(&self, i: usize, vg: u32, moon: bool) -> u8 {
        if vg == WESTERN {
            return self.houses.house_of(self.sign[i]) as u8;
        }
        (self.sign_in(i, vg) + 12 - self.first_sign(vg, moon)) % 12 + 1
    }

    fn nakshatra_in(&self, i: usize, n: u32) -> u8 {
        // A varga's nakshatras are those of its longitude (as in Jagannatha
        // Hora's varga tables); the rasi chart's by `nak`.
        let lon = if n == 1 || n == WESTERN { self.nak[i] } else { self.lon(i, n) };
        ((lon.rem_euclid(360.0) / NAK_SPAN) as u8).min(26)
    }

    #[cfg(test)]
    pub fn sign(&self, b: Body) -> Rasi {
        Rasi(self.sign_in(slot(b), 1))
    }

    /// House 1–12, whole signs from the lagna.
    #[cfg(test)]
    pub fn house(&self, b: Body) -> u8 {
        self.house_in(slot(b), 1, false)
    }

    /// Nakshatra 0–26 (Ashwini to Revati).
    #[cfg(test)]
    pub fn nakshatra(&self, b: Body) -> u8 {
        self.nakshatra_in(slot(b), 1)
    }

    /// Whether the body in slot `i` is in `place` (in varga D-`vg`, 1 the rasi
    /// chart, or the Western one; houses from the Moon if `moon`).
    fn is_in(&self, i: usize, place: Place, vg: u32, moon: bool, eight_karakas: bool) -> bool {
        match place {
            Place::House(h) => self.house_in(i, vg, moon) == h,
            Place::Sign(r) => self.sign_in(i, vg) == r.0,
            Place::Nakshatra(k) => self.nakshatra_in(i, vg) == k,
            // Never with itself ("Moon conjunct Moon", the lord of the 1st
            // conjunct Mars when Mars is that lord).
            Place::Aspect(a, target) => {
                self.slot_of(target, vg, moon, eight_karakas).is_some_and(|t| t != i && self.aspects(i, t, a, vg))
            }
            // Western aspects are by degrees, in the rasi chart (or the
            // Western one, with the same longitudes but other house lords).
            Place::Western(a, target, orb) => self.slot_of(target, vg, moon, eight_karakas).is_some_and(|t| {
                let apart = (self.sign[i] - self.sign[t]).rem_euclid(360.0);
                t != i && (apart.min(360.0 - apart) - a.angle()).abs() <= orb as f64 / 2.0
            }),
            group => group.houses().contains(&self.house_in(i, vg, moon)),
        }
    }

    /// The slot of the body a subject names (a body, a house lord, a chara
    /// karaka); None for a count, a karaka the scheme does not have, or
    /// Chiron where its position is not known.
    fn slot_of(&self, s: Subject, vg: u32, moon: bool, eight_karakas: bool) -> Option<usize> {
        match s {
            Subject::Body(b) => Some(slot(b)),
            Subject::Chiron => Some(CHIRON).filter(|&i| self.sign[i].is_finite()),
            // In the Western chart, of the sign on the cusp.
            Subject::Lord(h) if vg == WESTERN => Some(Rasi::of(self.houses.cusps[h as usize - 1]).lord().idx()),
            // The lord of a house of the chart (rasi or navamsa) the
            // condition is about, from the lagna or the Moon.
            Subject::Lord(h) => Some(Rasi((self.first_sign(vg, moon) + h + 11) % 12).lord().idx()),
            // Karakas are those of the rasi chart, in either chart.
            Subject::Karaka(k) => {
                let list = karaka::chara_karakas_by(|p| self.sign[p.idx()], eight_karakas);
                karaka::planet_of(&list, k).map(|p| p.idx())
            }
            Subject::Count(..) => None,
        }
    }

    /// Whether the body in slot `i` has aspect `a` to the one in slot `t`,
    /// by their signs (in varga D-`vg`, 1 the rasi chart).
    fn aspects(&self, i: usize, t: usize, a: Aspect, vg: u32) -> bool {
        let (from, to) = (Rasi(self.sign_in(i, vg)), Rasi(self.sign_in(t, vg)));
        match a {
            Aspect::Conjunction => from == to,
            Aspect::Opposition => to == from.nth(7),
            // The lagna and Chiron cast no graha drishti.
            Aspect::Drishti => Planet::ALL.get(i).is_some_and(|p| p.drishti_houses().contains(&from.count_to(to))),
            Aspect::RasiDrishti => from.aspects(to),
        }
    }

    /// Whether the chart meets `c`, with the 8-karaka scheme (with Rahu) if
    /// `eight_karakas`, else the 7.
    pub fn matches(&self, c: &Condition, eight_karakas: bool) -> bool {
        // "Not in" applies to each planet: "at least 4 planets not in
        // kendras" counts those outside them.
        // Western aspects only in the rasi or the Western chart, lords from
        // the lagna.
        let (vg, moon) = match c.place {
            Place::Western(..) => (if c.varga == WESTERN { WESTERN } else { 1 }, false),
            _ => (c.varga, c.moon && c.varga != WESTERN),
        };
        let placed = |i| self.is_in(i, c.place, vg, moon, eight_karakas) != c.not;
        match c.subject {
            Subject::Count(cmp, n) => {
                let k = Planet::GRAHAS.iter().filter(|p| placed(p.idx())).count() as u8;
                match cmp {
                    Cmp::AtLeast => k >= n,
                    Cmp::Exactly => k == n,
                    Cmp::AtMost => k <= n,
                }
            }
            s => self.slot_of(s, vg, moon, eight_karakas).is_some_and(placed),
        }
    }
}

/// Where a condition puts its body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// 1–12, whole signs from the lagna (or the Moon).
    House(u8),
    /// The 1st, 4th, 7th or 10th house.
    Kendras,
    /// The 1st, 5th or 9th.
    Trikonas,
    /// The 6th, 8th or 12th.
    Dusthanas,
    /// The moksha houses: the 4th, 8th or 12th.
    Moksha,
    Sign(Rasi),
    /// 0–26.
    Nakshatra(u8),
    /// An aspect to a body, a house lord or a chara karaka (never a count):
    /// "Jupiter drishti Moon", "AK sign aspect Jupiter".
    Aspect(Aspect, Subject),
    /// A western aspect to a body, a house lord or a chara karaka, within
    /// an orb (in half degrees: 10 is 5°), by the longitudes of the rasi chart:
    /// "Mars square Saturn, 5°".
    Western(western::Aspect, Subject, u8),
}

/// An aspect between two bodies, by their signs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aspect {
    /// In the same sign.
    Conjunction,
    /// In the 7th sign from each other.
    Opposition,
    /// Graha drishti: all planets the 7th sign, Mars also the 4th and 8th,
    /// Jupiter, Rahu and Ketu the 5th and 9th, Saturn the 3rd and 10th
    /// (none from the lagna or the outer planets).
    Drishti,
    /// Rasi drishti, between the signs.
    RasiDrishti,
}

impl Aspect {
    pub const ALL: [Aspect; 4] = [Aspect::Conjunction, Aspect::Opposition, Aspect::Drishti, Aspect::RasiDrishti];
}

impl Place {
    /// The groups of houses, in the order offered.
    pub const GROUPS: [Place; 4] = [Place::Kendras, Place::Trikonas, Place::Dusthanas, Place::Moksha];

    /// The houses of a group (empty for any other place).
    pub fn houses(self) -> &'static [u8] {
        match self {
            Place::Kendras => &[1, 4, 7, 10],
            Place::Trikonas => &[1, 5, 9],
            Place::Dusthanas => &[6, 8, 12],
            Place::Moksha => &[4, 8, 12],
            _ => &[],
        }
    }
}

/// How a planet count compares with the number asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmp {
    AtLeast,
    Exactly,
    AtMost,
}

/// What a condition is about: one body, Chiron, the lord of a house (Mars for
/// Scorpio, Saturn for Aquarius), a chara karaka, or how many of the nine
/// grahas (Sun to Ketu, the outer planets left out).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    Body(Body),
    Chiron,
    /// 1–12.
    Lord(u8),
    Karaka(Karaka),
    Count(Cmp, u8),
}

/// "Moon in the 7th house", "Mars in Ardra", "at least 4 planets in
/// Sagittarius", "Venus in Pisces in the navamsa", "Rahu not in kendras".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Condition {
    pub subject: Subject,
    pub place: Place,
    /// Not in `place` (for a count, the planets outside it).
    pub not: bool,
    /// The chart: 1 the rasi chart, [`WESTERN`] the Western one (the same
    /// signs, houses by the cusps of its house system), else the varga (9
    /// the navamsa).
    pub varga: u32,
    /// Houses (and their lords) counted from the Moon's sign instead of
    /// the lagna's (in a varga, the Moon's sign there).
    pub moon: bool,
}

/// A set of conditions: every one (all) or at least one (any) must hold.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Filter {
    pub conditions: Vec<Condition>,
    pub any: bool,
    /// The chara karaka scheme: 8 (with Rahu) or 7.
    pub eight_karakas: bool,
}

impl Filter {
    pub fn is_empty(&self) -> bool {
        self.conditions.is_empty()
    }

    pub fn matches(&self, p: &Positions) -> bool {
        if self.any {
            self.conditions.iter().any(|c| p.matches(c, self.eight_karakas))
        } else {
            self.conditions.iter().all(|c| p.matches(c, self.eight_karakas))
        }
    }
}

/// What is kept of a chart: enough to work out its positions for any
/// ayanamsa, node and zodiac.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Raw {
    /// The moment of birth, Julian day (UT).
    jd_ut: f64,
    /// The place, for the house cusps.
    latitude: f64,
    longitude: f64,
    /// Tropical longitudes by [`BODIES`], Rahu and Ketu by the mean node;
    /// Chiron's NaN outside 1800–2400.
    tropical: [f64; BODIES],
    /// Rahu's tropical longitude by the true node; NaN if Swiss Ephemeris
    /// could not compute it.
    true_rahu: f64,
    /// The Dhruva equatorial longitudes (by the index's node), when the
    /// index is for them.
    equatorial: Option<[f64; BODIES]>,
}

impl Raw {
    fn of(birth: &jyotish::BirthData, settings: Settings) -> Result<Raw, String> {
        ephemeris::set_jh_parity(settings.jh_parity);
        let jd_ut = birth.jd_ut();
        let mut tropical = [0.0; BODIES];
        for p in Planet::ALL {
            tropical[p.idx()] = ephemeris::tropical_longitude(jd_ut, p, NodeType::Mean)?;
        }
        let (_, asc, _, _) = ephemeris::houses_tropical(jd_ut, birth.latitude, birth.longitude, b'P');
        tropical[LAGNA] = jyotish::norm360(asc);
        tropical[CHIRON] = ephemeris::chiron_tropical(jd_ut).unwrap_or(f64::NAN);
        let true_rahu = ephemeris::tropical_longitude(jd_ut, Planet::Rahu, NodeType::True).unwrap_or(f64::NAN);
        let equatorial = if equatorial(&settings) {
            let chart = Chart::compute_positions(birth, settings)?;
            let mut lons = [0.0; BODIES];
            for b in bodies() {
                lons[slot(b)] = chart.nak_lon(b);
            }
            let chiron = chart.dhruva_eq.zip(ephemeris::chiron_ra(jd_ut).ok()).map(|(eq, ra)| eq.of_ra(ra));
            lons[CHIRON] = chiron.unwrap_or(f64::NAN);
            Some(lons)
        } else {
            None
        };
        Ok(Raw { jd_ut, latitude: birth.latitude, longitude: birth.longitude, tropical, true_rahu, equatorial })
    }

    /// The positions for `basis` (its settings with the JH parity the index is for):
    /// sidereal longitudes are the tropical ones less the ayanamsa (the
    /// lagna's the mean one with JH parity), as [`Chart`] has them. None
    /// for the true node where it could not be computed.
    fn positions(&self, basis: &Basis) -> Option<Positions> {
        let settings = &basis.settings;
        ephemeris::set_jh_parity(settings.jh_parity);
        let ayanamsa = ephemeris::ayanamsa(self.jd_ut, settings.ayanamsa);
        let lagna_ayanamsa =
            if settings.jh_parity { ephemeris::mean_ayanamsa_value(self.jd_ut, settings.ayanamsa) } else { ayanamsa };
        let mut tropical = self.tropical;
        if settings.node == NodeType::True {
            if self.true_rahu.is_nan() {
                return None;
            }
            tropical[Planet::Rahu.idx()] = self.true_rahu;
            tropical[Planet::Ketu.idx()] = jyotish::norm360(self.true_rahu + 180.0);
        }
        let (mut sign, mut nak) = ([0.0; BODIES], [0.0; BODIES]);
        for i in 0..BODIES {
            let sidereal = jyotish::norm360(tropical[i] - if i == LAGNA { lagna_ayanamsa } else { ayanamsa });
            sign[i] = if settings.tropical { tropical[i] } else { sidereal };
            nak[i] = self.equatorial.map_or(sidereal, |e| e[i]);
        }
        let houses = western::houses_at(self.jd_ut, self.latitude, self.longitude, None, sign[LAGNA], basis.houses);
        Some(Positions { sign, nak, houses })
    }
}

fn bodies() -> impl Iterator<Item = Body> {
    Planet::ALL.into_iter().map(Body::Planet).chain([Body::Lagna])
}

/// Whether nakshatras are by the Dhruva equatorial longitudes.
fn equatorial(s: &Settings) -> bool {
    s.dhruva_equatorial && s.ayanamsa.has_dhruva_equatorial()
}

#[derive(Clone, Debug, PartialEq)]
struct Entry {
    /// Modified time (nanoseconds since 1970) and size, to notice changes.
    mtime: u64,
    size: u64,
    /// None: the file could not be read or its chart computed.
    raw: Option<Raw>,
    /// The name in an `.xml` file (its first and last name); None for a
    /// `.jhd` file (named by its file), or when the name is empty.
    name: Option<String>,
}

/// The positions of the charts in a folder, by their path from it.
#[derive(Clone, Debug, Default)]
pub struct Index {
    /// The settings that the stored data depends on ([`stored_key`]).
    stored: String,
    entries: HashMap<PathBuf, Entry>,
    /// The settings the positions are for ([`settings_key`]), and those
    /// positions (not saved: worked out from `entries`).
    key: String,
    positions: HashMap<PathBuf, Positions>,
}

impl Index {
    /// The positions of the chart at `rel` (from the folder); None if it is
    /// not indexed or could not be read.
    pub fn positions(&self, rel: &Path) -> Option<&Positions> {
        self.positions.get(rel)
    }

    /// Work out the positions for `basis`.
    fn derive(&mut self, basis: &Basis) {
        self.key = settings_key(basis);
        self.positions =
            self.entries.iter().filter_map(|(rel, e)| Some((rel.clone(), e.raw.as_ref()?.positions(basis)?))).collect();
    }

    /// The names in the `.xml` files, by their path from the folder.
    pub fn names(&self) -> impl Iterator<Item = (&Path, &str)> {
        self.entries.iter().filter_map(|(p, e)| Some((p.as_path(), e.name.as_deref()?)))
    }

    /// The files that could not be read, by their path from the folder.
    pub fn unreadable(&self) -> Vec<&Path> {
        let mut v: Vec<&Path> =
            self.entries.iter().filter(|(_, e)| e.raw.is_none()).map(|(p, _)| p.as_path()).collect();
        v.sort();
        v
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(MAGIC.len() + self.entries.len() * 260);
        out.extend_from_slice(MAGIC);
        put_str(&mut out, &self.stored);
        out.extend_from_slice(&(self.entries.len() as u32).to_le_bytes());
        for (rel, e) in &self.entries {
            put_str(&mut out, &rel.to_string_lossy());
            out.extend_from_slice(&e.mtime.to_le_bytes());
            out.extend_from_slice(&e.size.to_le_bytes());
            put_str(&mut out, e.name.as_deref().unwrap_or(""));
            match &e.raw {
                None => out.push(0),
                Some(raw) => {
                    out.push(if raw.equatorial.is_some() { 2 } else { 1 });
                    let eq = raw.equatorial.iter().flatten();
                    for v in
                        [raw.jd_ut, raw.true_rahu, raw.latitude, raw.longitude].iter().chain(&raw.tropical).chain(eq)
                    {
                        out.extend_from_slice(&v.to_le_bytes());
                    }
                }
            }
        }
        out
    }

    fn from_bytes(bytes: &[u8]) -> Option<Index> {
        let mut r = Reader(bytes.strip_prefix(MAGIC)?);
        let stored = r.str()?;
        let n = u32::from_le_bytes(r.take()?) as usize;
        let mut entries = HashMap::with_capacity(n.min(1 << 20));
        for _ in 0..n {
            let rel = PathBuf::from(r.str()?);
            let mtime = u64::from_le_bytes(r.take()?);
            let size = u64::from_le_bytes(r.take()?);
            let name = Some(r.str()?).filter(|n| !n.is_empty());
            let raw = match r.take::<1>()?[0] {
                0 => None,
                kind => {
                    let mut f = || r.take().map(f64::from_le_bytes);
                    let (jd_ut, true_rahu, latitude, longitude) = (f()?, f()?, f()?, f()?);
                    let mut tropical = [0.0; BODIES];
                    for v in &mut tropical {
                        *v = f()?;
                    }
                    let equatorial = if kind == 2 {
                        let mut e = [0.0; BODIES];
                        for v in &mut e {
                            *v = f()?;
                        }
                        Some(e)
                    } else {
                        None
                    };
                    Some(Raw { jd_ut, latitude, longitude, tropical, true_rahu, equatorial })
                }
            };
            entries.insert(rel, Entry { mtime, size, raw, name });
        }
        Some(Index { stored, entries, ..Default::default() })
    }
}

fn put_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u32).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn bytes(&mut self, n: usize) -> Option<&[u8]> {
        let (a, b) = (self.0.get(..n)?, self.0.get(n..)?);
        self.0 = b;
        Some(a)
    }
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.bytes(N)?.try_into().ok()
    }
    fn str(&mut self) -> Option<String> {
        let n = u32::from_le_bytes(self.take()?) as usize;
        String::from_utf8(self.bytes(n)?.to_vec()).ok()
    }
}

/// What in the settings changes the stored data: JH parity (Delta T and
/// the ayanamsa's sidereal mode) and the Dhruva equatorial longitudes
/// (with their node).
fn stored_key(s: &Settings) -> String {
    let eq = if equatorial(s) { format!(" dhruva_eq {:?} {:?}", s.ayanamsa, s.node) } else { String::new() };
    format!("jh={}{eq}", s.jh_parity)
}

/// What in the settings changes the indexed positions.
pub fn settings_key(basis: &Basis) -> String {
    let s = &basis.settings;
    format!(
        "{:?} {:?} tropical={} jh={} dhruva_eq={} houses={}",
        s.ayanamsa,
        s.node,
        s.tropical,
        s.jh_parity,
        s.dhruva_equatorial,
        basis.houses.key()
    )
}

/// The `.jhd` and `.xml` files in `dir` and its subfolders.
pub fn chart_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    files_with(dir, &["jhd", "xml"], 0, &mut out);
    out
}

/// The files with one of `exts` in `dir` and its subfolders (8 levels down
/// at most, in case of links that loop).
pub fn files_with(dir: &Path, exts: &[&str], depth: u32, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for p in entries.filter_map(|e| e.ok().map(|e| e.path())) {
        if p.is_dir() {
            if depth < 8 {
                files_with(&p, exts, depth + 1, out);
            }
        } else if p.extension().is_some_and(|x| exts.iter().any(|e| x.eq_ignore_ascii_case(e))) {
            out.push(p);
        }
    }
}

/// Where the index of `dir` is kept: in `store`, named after the folder.
pub fn index_file(store: &Path, dir: &Path) -> PathBuf {
    // FNV-1a: the same name in every build (DefaultHasher may change).
    let mut h: u64 = 0xcbf29ce484222325;
    for b in dir.to_string_lossy().bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100000001b3);
    }
    store.join(format!("chart-index-{h:016x}.bin"))
}

fn modified(meta: &std::fs::Metadata) -> u64 {
    meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos() as u64)
}

/// Bring `old` up to date with the charts in `dir`: files gone are dropped,
/// new or changed ones read and computed (all of them when `old` was made
/// with another [`stored_key`]), and the positions worked out for
/// `basis`. `done` counts the files looked at,
/// out of `total`; `cancel` stops early (returning None).
pub fn update(
    dir: &Path,
    basis: Basis,
    old: Index,
    total: &AtomicUsize,
    done: &AtomicUsize,
    cancel: &AtomicBool,
) -> Option<(Index, bool)> {
    let settings = basis.settings;
    let stored = stored_key(&settings);
    let mut old = if old.stored == stored { old.entries } else { HashMap::new() };
    let files = chart_files(dir);
    total.store(files.len(), Ordering::Relaxed);
    let mut entries = HashMap::with_capacity(files.len());
    let mut changed = old.len() != files.len();
    for path in files {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let rel = path.strip_prefix(dir).unwrap_or(&path).to_path_buf();
        let (mtime, size) = std::fs::metadata(&path).map_or((0, 0), |m| (modified(&m), m.len()));
        let entry = match old.remove(&rel) {
            Some(e) if e.mtime == mtime && e.size == size => e,
            _ => {
                changed = true;
                let birth = fileio::load(&path).ok();
                let raw = birth.as_ref().and_then(|b| Raw::of(b, settings).ok());
                let xml = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("xml"));
                let name = birth.map(|b| b.name.trim().to_string()).filter(|n| xml && !n.is_empty());
                Entry { mtime, size, raw, name }
            }
        };
        entries.insert(rel, entry);
        done.fetch_add(1, Ordering::Relaxed);
    }
    let mut index = Index { stored, entries, ..Default::default() };
    index.derive(&basis);
    Some((index, changed))
}

/// An index being brought up to date on a background thread.
pub struct Build {
    pub dir: PathBuf,
    pub key: String,
    total: Arc<AtomicUsize>,
    done: Arc<AtomicUsize>,
    cancel: Arc<AtomicBool>,
    rx: mpsc::Receiver<Index>,
}

impl Build {
    /// Start updating `old` (or, if None, the index kept in `store`) for
    /// the charts in `dir`; the result is saved in `store`. `repaint` is
    /// called when it is done.
    pub fn start(
        dir: &Path,
        basis: Basis,
        old: Option<Index>,
        store: Option<PathBuf>,
        repaint: impl Fn() + Send + 'static,
    ) -> Build {
        let (tx, rx) = mpsc::channel();
        let total = Arc::new(AtomicUsize::new(0));
        let done = Arc::new(AtomicUsize::new(0));
        let cancel = Arc::new(AtomicBool::new(false));
        let (t, d, c, folder) = (total.clone(), done.clone(), cancel.clone(), dir.to_path_buf());
        std::thread::spawn(move || {
            let file = store.as_deref().map(|s| index_file(s, &folder));
            let old = old
                .or_else(|| file.as_deref().and_then(|f| std::fs::read(f).ok()).and_then(|b| Index::from_bytes(&b)))
                .unwrap_or_default();
            let Some((index, changed)) = update(&folder, basis, old, &t, &d, &c) else { return };
            if let Some(f) = file.filter(|_| changed) {
                let _ = std::fs::create_dir_all(f.parent().unwrap_or(Path::new(".")));
                // Written beside and renamed, so a crash never leaves half an index.
                let tmp = f.with_extension("tmp");
                if std::fs::write(&tmp, index.to_bytes()).is_ok() {
                    let _ = std::fs::rename(&tmp, &f);
                }
            }
            let _ = tx.send(index);
            repaint();
        });
        Build { dir: dir.to_path_buf(), key: settings_key(&basis), total, done, cancel, rx }
    }

    /// Files looked at so far, out of how many (0 while listing them).
    pub fn progress(&self) -> (usize, usize) {
        (self.done.load(Ordering::Relaxed), self.total.load(Ordering::Relaxed))
    }

    /// The index, once done.
    pub fn result(&self) -> Option<Index> {
        self.rx.try_recv().ok()
    }
}

impl Drop for Build {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize};

    fn run(dir: &Path, old: Index) -> (Index, bool) {
        let (t, d, c) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicBool::new(false));
        update(dir, Basis::default(), old, &t, &d, &c).unwrap()
    }

    #[test]
    fn index_matches_the_chart_and_updates_only_changes() {
        let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("../jyotish/tests");
        let dir = std::env::temp_dir().join(format!("newastro_index_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::copy(tests.join("TonyBlair.jhd"), dir.join("Blair.jhd")).unwrap();
        std::fs::copy(tests.join("AMerkel.jhd"), dir.join("sub/Merkel.jhd")).unwrap();
        std::fs::write(dir.join("broken.jhd"), "not a chart").unwrap();
        std::fs::copy(tests.join("Russia1917.xml"), dir.join("sub/R.xml")).unwrap();

        let (index, changed) = run(&dir, Index::default());
        assert!(changed);
        assert_eq!(index.len(), 4);
        // The name in an .xml file; a .jhd file has none.
        let xml_name = fileio::load(&dir.join("sub/R.xml")).unwrap().name;
        assert!(!xml_name.is_empty());
        let names: Vec<_> = index.names().collect();
        assert_eq!(names, vec![(Path::new("sub/R.xml"), xml_name.as_str())]);
        assert_eq!(index.unreadable(), vec![Path::new("broken.jhd")]);

        // The same signs, houses and nakshatras as the full chart.
        let birth = fileio::load(&dir.join("Blair.jhd")).unwrap();
        let chart = Chart::compute(&birth, Settings::default()).unwrap();
        let p = index.positions(Path::new("Blair.jhd")).unwrap();
        for b in Planet::ALL.into_iter().map(Body::Planet).chain([Body::Lagna]) {
            assert_eq!(p.sign(b), Rasi::of(chart.lon(b)), "{b:?}");
            assert_eq!(p.house(b) as i32, chart.house_of(Rasi::of(chart.lon(b))), "{b:?}");
            let nak = jyotish::nakshatra::NakshatraInfo::of(chart.nak_lon(b)).index;
            assert_eq!(p.nakshatra(b) as usize, nak, "{b:?}");
        }
        let moon = Body::Planet(Planet::Moon);
        let house = Condition {
            subject: Subject::Body(moon),
            place: Place::House(p.house(moon)),
            not: false,
            varga: 1,
            moon: false,
        };
        let other = Condition { place: Place::House(p.house(moon) % 12 + 1), ..house };
        assert!(Filter { conditions: vec![house], any: false, eight_karakas: true }.matches(p));
        assert!(!Filter { conditions: vec![house, other], any: false, eight_karakas: true }.matches(p));
        assert!(Filter { conditions: vec![house, other], any: true, eight_karakas: true }.matches(p));

        // Counts of the nine grahas, kendras and the navamsa.
        let grahas = Planet::GRAHAS.map(Body::Planet);
        let lagna_sign = p.sign(Body::Lagna);
        let in_lagna = grahas.iter().filter(|&&b| p.sign(b) == lagna_sign).count() as u8;
        let count = |cmp, n, place, d9| Condition {
            subject: Subject::Count(cmp, n),
            place,
            not: false,
            varga: if d9 { 9 } else { 1 },
            moon: false,
        };
        assert!(p.matches(&count(Cmp::Exactly, in_lagna, Place::Sign(lagna_sign), false), true));
        assert!(p.matches(&count(Cmp::Exactly, in_lagna, Place::House(1), false), true));
        assert!(!p.matches(&count(Cmp::AtLeast, in_lagna + 1, Place::House(1), false), true));
        assert!(p.matches(&count(Cmp::AtMost, in_lagna, Place::House(1), false), true));
        let kendras = grahas.iter().filter(|&&b| [1, 4, 7, 10].contains(&p.house(b))).count() as u8;
        assert!(p.matches(&count(Cmp::Exactly, kendras, Place::Kendras, false), true));
        // "Not in": each planet outside the place.
        let outside = Condition { not: true, ..count(Cmp::Exactly, 9 - kendras, Place::Kendras, false) };
        assert!(p.matches(&outside, true));
        assert!(!p.matches(&Condition { not: true, ..house }, true));
        assert!(p.matches(&Condition { not: true, ..other }, true));
        let d9 = jyotish::varga::varga_rasi(chart.lon(moon), 9);
        let d9_lagna = jyotish::varga::varga_rasi(chart.lagna, 9);
        let moon_d9 = |place| Condition { subject: Subject::Body(moon), place, not: false, varga: 9, moon: false };
        assert!(p.matches(&moon_d9(Place::Sign(d9)), true));
        assert!(p.matches(&moon_d9(Place::House((d9.0 + 12 - d9_lagna.0) % 12 + 1)), true));
        assert!(!p.matches(&moon_d9(Place::Sign(Rasi((d9.0 + 1) % 12))), true));
        // Every varga and variant: signs, houses from their lagna,
        // nakshatras of their longitude, as the charts give them.
        for n in jyotish::varga::VARGAS {
            let lon = chart.lon(moon);
            let (sign, lagna) = (jyotish::varga::varga_rasi(lon, n), jyotish::varga::varga_rasi(chart.lagna, n));
            let vlon = sign.0 as f64 * 30.0 + jyotish::varga::varga_degree(lon, n);
            let nak = if n == 1 { p.nakshatra(moon) } else { (vlon / NAK_SPAN) as u8 };
            let c = |place| Condition { subject: Subject::Body(moon), place, not: false, varga: n, moon: false };
            assert!(p.matches(&c(Place::Sign(sign)), true), "D{n}");
            assert!(p.matches(&c(Place::House((sign.0 + 12 - lagna.0) % 12 + 1)), true), "D{n}");
            assert!(!p.matches(&c(Place::Sign(Rasi((sign.0 + 1) % 12))), true), "D{n}");
            assert!(p.matches(&c(Place::Nakshatra(nak)), true), "D{n}");
        }

        // House lords (of the rasi chart and the navamsa) and chara karakas.
        let lord = |h: i32, d9| {
            let lagna = if d9 { d9_lagna } else { Rasi::of(chart.lagna) };
            let p = lagna.nth(h).lord();
            let sign = if d9 { jyotish::varga::varga_rasi(chart.lon(Body::Planet(p)), 9) } else { chart.rasi(p) };
            Condition {
                subject: Subject::Lord(h as u8),
                place: Place::Sign(sign),
                not: false,
                varga: if d9 { 9 } else { 1 },
                moon: false,
            }
        };
        for h in 1..=12 {
            assert!(p.matches(&lord(h, false), true), "lord of {h}");
            assert!(p.matches(&lord(h, true), true), "D9 lord of {h}");
        }
        for eight in [true, false] {
            for (planet, k) in jyotish::karaka::chara_karakas(&chart, eight) {
                let c = Condition {
                    subject: Subject::Karaka(k),
                    place: Place::Sign(chart.rasi(planet)),
                    not: false,
                    varga: 1,
                    moon: false,
                };
                assert!(p.matches(&c, eight), "{k:?}");
                assert!(!p.matches(&Condition { not: true, ..c }, eight), "{k:?}");
            }
        }

        // The other groups of houses, counted as for the kendras.
        for (group, houses) in
            [(Place::Trikonas, [1, 5, 9]), (Place::Dusthanas, [6, 8, 12]), (Place::Moksha, [4, 8, 12])]
        {
            assert_eq!(group.houses(), houses);
            let k = grahas.iter().filter(|&&b| houses.contains(&p.house(b))).count() as u8;
            assert!(p.matches(&count(Cmp::Exactly, k, group, false), true), "{group:?}");
            assert!(!p.matches(&count(Cmp::Exactly, k + 1, group, false), true), "{group:?}");
        }

        // Houses from the Moon (D1-Mo, D9-Mo), and their lords.
        let moon_sign = chart.rasi(Planet::Moon);
        let moon_d9_sign = jyotish::varga::varga_rasi(chart.lon(moon), 9);
        for b in Planet::ALL.into_iter().map(Body::Planet).chain([Body::Lagna]) {
            let from_moon = (Rasi::of(chart.lon(b)).0 + 12 - moon_sign.0) % 12 + 1;
            let d9 = jyotish::varga::varga_rasi(chart.lon(b), 9);
            let from_moon_d9 = (d9.0 + 12 - moon_d9_sign.0) % 12 + 1;
            let c = |h, d9| Condition {
                subject: Subject::Body(b),
                place: Place::House(h),
                not: false,
                varga: if d9 { 9 } else { 1 },
                moon: true,
            };
            assert!(p.matches(&c(from_moon, false), true), "{b:?}");
            assert!(!p.matches(&c(from_moon % 12 + 1, false), true), "{b:?}");
            assert!(p.matches(&c(from_moon_d9, true), true), "{b:?} D9");
        }
        assert!(p.matches(
            &Condition { subject: Subject::Body(moon), place: Place::Kendras, not: false, varga: 9, moon: true },
            true
        ));
        for h in 1..=12 {
            let lord = moon_sign.nth(h).lord();
            let c = Condition {
                subject: Subject::Lord(h as u8),
                place: Place::Sign(chart.rasi(lord)),
                not: false,
                varga: 1,
                moon: true,
            };
            assert!(p.matches(&c, true), "lord of {h} from the Moon");
        }

        // Aspects, by the signs of the full chart (rasi and navamsa), worked
        // out here from the tables: conjunction, the 7th sign, graha drishti
        // by houses from the planet, rasi drishti by the signs' modalities.
        let all: Vec<Body> = Planet::ALL.into_iter().map(Body::Planet).chain([Body::Lagna]).collect();
        for d9 in [false, true] {
            let sign = |b: Body| if d9 { jyotish::varga::varga_rasi(chart.lon(b), 9) } else { Rasi::of(chart.lon(b)) };
            for &a in &all {
                for &t in &all {
                    let (from, to) = (sign(a).0 as i32, sign(t).0 as i32);
                    let n = (to - from).rem_euclid(12) + 1;
                    let fixed = |r: i32| r % 3 == 1;
                    let movable = |r: i32| r % 3 == 0;
                    let rasi = match () {
                        _ if from == to => false,
                        _ if from % 3 == 2 => to % 3 == 2,
                        _ if movable(from) => fixed(to) && n != 2,
                        _ => movable(to) && n != 12,
                    };
                    let drishti = match a {
                        Body::Planet(Planet::Mars) => [4, 7, 8].contains(&n),
                        Body::Planet(Planet::Jupiter | Planet::Rahu | Planet::Ketu) => [5, 7, 9].contains(&n),
                        Body::Planet(Planet::Saturn) => [3, 7, 10].contains(&n),
                        Body::Planet(p) if !p.is_outer() => n == 7,
                        _ => false,
                    };
                    let want = [
                        (Aspect::Conjunction, n == 1),
                        (Aspect::Opposition, n == 7),
                        (Aspect::Drishti, drishti),
                        (Aspect::RasiDrishti, rasi),
                    ];
                    for (aspect, want) in want {
                        let c = Condition {
                            subject: Subject::Body(a),
                            place: Place::Aspect(aspect, Subject::Body(t)),
                            not: false,
                            varga: if d9 { 9 } else { 1 },
                            moon: false,
                        };
                        let want = want && a != t;
                        assert_eq!(p.matches(&c, true), want, "{a:?} {aspect:?} {t:?} d9={d9}");
                        assert_eq!(p.matches(&Condition { not: true, ..c }, true), !want);
                    }
                }
            }
        }
        // A count of planets aspecting, and a lord and a karaka as either end.
        let jup_sign = chart.rasi(Planet::Jupiter);
        let on_jupiter = grahas
            .iter()
            .filter(|&&b| b != Body::Planet(Planet::Jupiter) && Rasi::of(chart.lon(b)).aspects(jup_sign))
            .count() as u8;
        let rasi_on_jupiter = |cmp, n| Condition {
            subject: Subject::Count(cmp, n),
            place: Place::Aspect(Aspect::RasiDrishti, Subject::Body(Body::Planet(Planet::Jupiter))),
            not: false,
            varga: 1,
            moon: false,
        };
        assert!(p.matches(&rasi_on_jupiter(Cmp::Exactly, on_jupiter), true));
        assert!(!p.matches(&rasi_on_jupiter(Cmp::Exactly, on_jupiter + 1), true));
        let lord7 = Rasi::of(chart.lagna).nth(7).lord();
        let (ak, k) = jyotish::karaka::chara_karakas(&chart, true)[0];
        let c = Condition {
            subject: Subject::Karaka(k),
            place: Place::Aspect(Aspect::Conjunction, Subject::Lord(7)),
            not: false,
            varga: 1,
            moon: false,
        };
        assert_eq!(p.matches(&c, true), ak != lord7 && chart.rasi(ak) == chart.rasi(lord7));

        // Western aspects, by the degrees between the rasi chart's longitudes,
        // within the orb; lords from the lagna even when D9 or -Mo is set.
        for &a in &all {
            for &t in &all {
                let apart = (chart.lon(a) - chart.lon(t)).rem_euclid(360.0);
                let apart = apart.min(360.0 - apart);
                for asp in western::Aspect::ALL {
                    for orb in [1, 5, 10, 20] {
                        let want = a != t && (apart - asp.angle()).abs() <= orb as f64 / 2.0;
                        let c = Condition {
                            subject: Subject::Body(a),
                            place: Place::Western(asp, Subject::Body(t), orb),
                            not: false,
                            varga: 9,
                            moon: true,
                        };
                        assert_eq!(p.matches(&c, true), want, "{a:?} {asp:?} {t:?} {orb}");
                    }
                }
            }
        }
        let lord1 = Rasi::of(chart.lagna).lord();
        let sun_lord1 = (chart.lon(Body::Planet(Planet::Sun)) - chart.lon(Body::Planet(lord1))).rem_euclid(360.0);
        let c = Condition {
            subject: Subject::Body(Body::Planet(Planet::Sun)),
            place: Place::Western(western::Aspect::Conjunction, Subject::Lord(1), 20),
            not: false,
            varga: 9,
            moon: true,
        };
        assert_eq!(p.matches(&c, true), lord1 != Planet::Sun && sun_lord1.min(360.0 - sun_lord1) <= 10.0);

        // The Western chart: houses by the cusps, their lords those of the
        // signs on the cusps, the signs and nakshatras the rasi chart's.
        let houses = western::houses(&chart, western::HouseSystem::Placidus);
        let west = |subject, place| Condition { subject, place, not: false, varga: WESTERN, moon: false };
        for &b in &all {
            let h = houses.house_of(chart.lon(b)) as u8;
            for place in [Place::House(h), Place::Sign(p.sign(b)), Place::Nakshatra(p.nakshatra(b))] {
                assert!(p.matches(&west(Subject::Body(b), place), true), "{b:?} {place:?}");
            }
            assert!(!p.matches(&west(Subject::Body(b), Place::House(h % 12 + 1)), true), "{b:?}");
        }
        let mut other_lords = 0;
        for h in 1..=12u8 {
            let lord = Rasi::of(houses.cusps[h as usize - 1]).lord();
            other_lords += (lord != Rasi::of(chart.lagna).nth(h as i32).lord()) as u32;
            let house = houses.house_of(chart.lon(Body::Planet(lord))) as u8;
            assert!(p.matches(&west(Subject::Lord(h), Place::House(house)), true), "lord of {h}");
            // A western aspect to it: from itself never, from the Sun by degrees.
            let apart = (chart.lon(Body::Planet(Planet::Sun)) - chart.lon(Body::Planet(lord))).rem_euclid(360.0);
            let place = Place::Western(western::Aspect::Square, Subject::Lord(h), 20);
            let want = lord != Planet::Sun && (apart.min(360.0 - apart) - 90.0).abs() <= 10.0;
            assert_eq!(p.matches(&west(Subject::Body(Body::Planet(Planet::Sun)), place), true), want);
        }
        assert!(other_lords > 0, "Blair's cusps skip signs");

        // Chiron, as on the Western wheel.
        let sky = western::Sky::new(&chart, Default::default());
        let chiron = sky.lon(western::Point::Asteroid(western::Asteroid::Chiron));
        let c = |place, varga| Condition { subject: Subject::Chiron, place, not: false, varga, moon: false };
        assert!(p.matches(&c(Place::Sign(Rasi::of(chiron)), 1), true));
        assert!(p.matches(&c(Place::Nakshatra((chiron / NAK_SPAN) as u8), 1), true));
        assert!(p.matches(&c(Place::House(houses.house_of(chiron) as u8), WESTERN), true));
        assert!(p.matches(&c(Place::Sign(varga::varga_rasi(chiron, 9)), 9), true));
        for t in all.iter().filter(|&&b| b != Body::Lagna) {
            assert!(!p.matches(&c(Place::Aspect(Aspect::Drishti, Subject::Body(*t)), 1), true));
            let conj = Place::Aspect(Aspect::Conjunction, Subject::Chiron);
            let with = Condition { subject: Subject::Body(*t), place: conj, not: false, varga: 1, moon: false };
            assert_eq!(p.matches(&with, true), p.sign(*t) == Rasi::of(chiron));
        }
        // Out of its years: neither in nor not in a place.
        let mut old = birth.clone();
        old.datetime.year = 1700;
        let p1700 = Raw::of(&old, Settings::default()).unwrap().positions(&Basis::default()).unwrap();
        for not in [false, true] {
            assert!(!p1700.matches(&Condition { not, ..c(Place::Kendras, 1) }, true));
        }

        // Saved and read back the same; nothing changed, nothing recomputed.
        let back = Index::from_bytes(&index.to_bytes()).unwrap();
        assert_eq!(back.entries, index.entries);
        let (again, changed) = run(&dir, back);
        assert!(!changed);
        assert_eq!(again.entries, index.entries);

        // Another ayanamsa, node and zodiac: nothing read again, the
        // positions those of the chart with them.
        let other = Settings {
            ayanamsa: jyotish::ephemeris::Ayanamsa::Raman,
            node: NodeType::True,
            tropical: true,
            ..Settings::default()
        };
        let (t, d, c) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicBool::new(false));
        let basis = Basis { settings: other, houses: western::HouseSystem::Koch };
        let (moved, changed) = update(&dir, basis, again.clone(), &t, &d, &c).unwrap();
        assert!(!changed);
        assert_eq!(moved.entries, again.entries);
        assert_eq!(moved.key(), settings_key(&basis));
        let chart = Chart::compute_positions(&birth, other).unwrap();
        let p = moved.positions(Path::new("Blair.jhd")).unwrap();
        let koch = western::houses(&chart, western::HouseSystem::Koch);
        assert!(p.houses.cusps.iter().zip(koch.cusps).all(|(a, b)| (a - b).abs() < 1e-9));
        for b in bodies() {
            assert!((p.sign[slot(b)] - chart.lon(b)).abs() < 1e-9, "{b:?}");
            assert!((p.nak[slot(b)] - chart.nak_lon(b)).abs() < 1e-9, "{b:?}");
        }
        // JH parity off: all read again (not run here: it is one setting for
        // the whole program, and the other tests compute with it on).
        let jh_off = Settings { jh_parity: false, ..Settings::default() };
        assert_ne!(stored_key(&jh_off), again.stored);

        // A removed file is dropped.
        std::fs::remove_file(dir.join("sub/Merkel.jhd")).unwrap();
        let (fewer, changed) = run(&dir, again);
        assert!(changed);
        assert_eq!(fewer.len(), 3);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Positions worked out from what is stored match a chart computed with
    /// the settings, for every ayanamsa, node and zodiac (the stored data
    /// made with other ones), Dhruva equatorial nakshatras, over four
    /// centuries.
    #[test]
    fn stored_data_gives_every_settings_positions() {
        stored_data_matches(true);
    }

    /// The same with JH parity off. It is one setting for the whole
    /// program, so this runs alone:
    /// `cargo test -p newastro --lib jh_parity_off -- --ignored`.
    #[test]
    #[ignore]
    fn stored_data_gives_every_settings_positions_jh_parity_off() {
        stored_data_matches(false);
    }

    fn stored_data_matches(jh_parity: bool) {
        use jyotish::ephemeris::Ayanamsa;
        let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("../jyotish/tests");
        let mut births = Vec::new();
        for f in ["TonyBlair.jhd", "AMerkel.jhd", "DollyParton.jhd", "HRBachchan.jhd", "query3.jhd", "Russia1917.xml"] {
            let b = fileio::load(&tests.join(f)).unwrap();
            for year in [1700, 1800, 1900, 1953, 2000, 2026, 2100] {
                let mut b = b.clone();
                b.datetime.year = year;
                births.push(b);
            }
        }
        let mut worst: (f64, String) = (0.0, String::new());
        let mut skipped = Vec::new();
        {
            for eq in [false, true] {
                // Stored once (Lahiri, mean nodes, sidereal), or for the
                // Dhruva equatorial index with its ayanamsa and node.
                let base = Settings { jh_parity, ..Settings::default() };
                for birth in &births {
                    for ayanamsa in Ayanamsa::ALL {
                        if eq && !ayanamsa.has_dhruva_equatorial() {
                            continue;
                        }
                        for node in [NodeType::Mean, NodeType::True] {
                            let stored_with =
                                if eq { Settings { ayanamsa, node, dhruva_equatorial: true, ..base } } else { base };
                            let Ok(raw) = Raw::of(birth, stored_with) else {
                                skipped.push(format!("{ayanamsa:?} {node:?} eq {}", birth.datetime.year));
                                continue;
                            };
                            for tropical in [false, true] {
                                let s = Settings { ayanamsa, node, tropical, dhruva_equatorial: eq, ..base };
                                assert_eq!(stored_key(&s), stored_key(&stored_with));
                                let p = raw.positions(&Basis { settings: s, houses: Default::default() }).unwrap();
                                // Swiss Ephemeris cannot do some (the true node with a
                                // star's ayanamsa in 1650): nor can the chart.
                                let Ok(chart) = Chart::compute_positions(birth, s) else {
                                    skipped.push(format!("{ayanamsa:?} {node:?} {}", birth.datetime.year));
                                    continue;
                                };
                                for b in bodies() {
                                    let i = slot(b);
                                    for (got, want) in [(p.sign[i], chart.lon(b)), (p.nak[i], chart.nak_lon(b))] {
                                        let d = (got - want + 540.0).rem_euclid(360.0) - 180.0;
                                        if d.abs() > worst.0 {
                                            worst = (d.abs(), format!("{ayanamsa:?} {node:?} trop={tropical} jh={jh_parity} eq={eq} {b:?} {}", birth.datetime.year));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        eprintln!("worst: {:.2e}\" {}; {} skipped", worst.0 * 3600.0, worst.1, skipped.len());
        // Sidereal positions by a star's or the galactic ayanamsa differ from
        // the tropical less the ayanamsa by a few ten-thousandths of a second
        // (0.003" for Mercury in 1700): a sign or nakshatra could differ only
        // for a planet that close to its edge.
        assert!(worst.0 * 3600.0 < 0.01, "{worst:?}");
        // Only the true node with those ayanamsas before 1800, which Swiss
        // Ephemeris cannot compute (the chart cannot either).
        assert!(skipped.iter().all(|s| s.contains("True") && s.ends_with("1700")), "{skipped:?}");
    }
}
