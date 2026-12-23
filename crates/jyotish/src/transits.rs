//! Transit hit list: aspects of transiting planets to natal and to other
//! transiting planets, sign and nakshatra ingresses, stations, stationary
//! phases, lunations and eclipses over a period.

use crate::ephemeris::{self, EclipseKind};
use crate::lang::{fill, tr};
use crate::nakshatra::NakshatraInfo;
use crate::types::{Planet, Rasi};
use crate::{wrap180, Settings};

/// Aspects searched for. Full drishti is graha drishti (with the special
/// aspects of Mars, Jupiter, Saturn and the nodes) at exact angles; the rest
/// are the usual western aspects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Aspect {
    FullDrishti,
    Conjunct,
    Opposition,
    Trine,
    Square,
    Sextile,
    SemiSquare,
    SemiSextile,
    Inconjunct,
}

impl Aspect {
    pub const ALL: [Aspect; 9] = [
        Aspect::FullDrishti,
        Aspect::Conjunct,
        Aspect::Opposition,
        Aspect::Trine,
        Aspect::Square,
        Aspect::Sextile,
        Aspect::SemiSquare,
        Aspect::SemiSextile,
        Aspect::Inconjunct,
    ];

    // i18n: translated where shown.
    pub fn label(self) -> &'static str {
        match self {
            Aspect::FullDrishti => "Full Drishti",
            Aspect::Conjunct => "Conjunct",
            Aspect::Opposition => "Opposition (180°)",
            Aspect::Trine => "Trine (120°)",
            Aspect::Square => "Square (90°)",
            Aspect::Sextile => "Sextile (60°)",
            Aspect::SemiSquare => "Semi Square (45°)",
            Aspect::SemiSextile => "Semi Sextile (30°)",
            Aspect::Inconjunct => "Inconjunct (150°)",
        }
    }

    // i18n: translated where shown.
    fn word(self) -> &'static str {
        match self {
            Aspect::FullDrishti => "full drishti",
            Aspect::Conjunct => "conjunct",
            Aspect::Opposition => "opposition",
            Aspect::Trine => "trine",
            Aspect::Square => "square",
            Aspect::Sextile => "sextile",
            Aspect::SemiSquare => "semi square",
            Aspect::SemiSextile => "semi sextile",
            Aspect::Inconjunct => "inconjunct",
        }
    }

    /// Angles (target minus aspecting planet) at which the aspect is exact,
    /// with a label for full drishti ("4th"; Chiron casts none).
    fn angles(self, from: Point) -> Vec<(f64, Option<&'static str>)> {
        let sym = |a: f64| vec![(a, None), (360.0 - a, None)];
        match self {
            Aspect::FullDrishti => match from {
                Point::Planet(p) => {
                    p.drishti_houses().iter().map(|&h| ((h as f64 - 1.0) * 30.0, Some(ordinal(h)))).collect()
                }
                Point::Chiron => Vec::new(),
            },
            Aspect::Conjunct => vec![(0.0, None)],
            Aspect::Opposition => vec![(180.0, None)],
            Aspect::Trine => sym(120.0),
            Aspect::Square => sym(90.0),
            Aspect::Sextile => sym(60.0),
            Aspect::SemiSquare => sym(45.0),
            Aspect::SemiSextile => sym(30.0),
            Aspect::Inconjunct => sym(150.0),
        }
    }
}

// i18n: translated where shown.
/// The houses a planet can aspect.
fn ordinal(house: i32) -> &'static str {
    match house {
        3 => "3rd",
        4 => "4th",
        5 => "5th",
        7 => "7th",
        8 => "8th",
        9 => "9th",
        10 => "10th",
        _ => unreachable!(),
    }
}

/// A body the list searches for: a planet or Chiron.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Point {
    Planet(Planet),
    Chiron,
}

impl From<Planet> for Point {
    fn from(p: Planet) -> Point {
        Point::Planet(p)
    }
}

/// How many points there are: the planets (by [`Planet::idx`]), then Chiron.
const POINTS: usize = 13;

impl Point {
    pub fn name(self) -> &'static str {
        match self {
            Point::Planet(p) => p.name(),
            Point::Chiron => crate::western::Asteroid::Chiron.name(),
        }
    }

    fn idx(self) -> usize {
        match self {
            Point::Planet(p) => p.idx(),
            Point::Chiron => POINTS - 1,
        }
    }

    fn is_node(self) -> bool {
        matches!(self, Point::Planet(p) if p.is_node())
    }
}

/// Whether Chiron's position is known all through a period (1800–2400).
pub fn has_chiron(settings: Settings, from: f64, until: f64) -> bool {
    // With the days searched either side of it.
    [from.min(until) - 1.0, from.max(until) + 1.5].into_iter().all(|jd| settings.chiron(jd).is_ok())
}

/// Astrodienst's stationary thresholds (speed in arc seconds per day);
/// Chiron, for which none was found, has that of Uranus.
pub fn stationary_threshold(p: Point) -> Option<f64> {
    let Point::Planet(p) = p else { return Some(20.0) };
    Some(match p {
        Planet::Mercury => 300.0,
        Planet::Venus => 180.0,
        Planet::Mars => 90.0,
        Planet::Jupiter | Planet::Saturn => 60.0,
        Planet::Uranus => 20.0,
        Planet::Neptune | Planet::Pluto => 10.0,
        _ => return None,
    })
}

#[derive(Clone, Debug, Default)]
pub struct Query {
    /// (Chiron is left out of a period where [`has_chiron`] is false.)
    pub transiting: Vec<Point>,
    /// Include eclipse points as transiting bodies (and list the eclipses).
    pub eclipses: bool,
    pub aspects: Vec<Aspect>,
    /// Natal targets ("Moon", "Ascendant"...) with their sidereal longitudes.
    pub to_natal: Vec<(String, f64)>,
    pub to_transiting: Vec<Point>,
    pub rasi_ingress: bool,
    pub nakshatra_ingress: bool,
    pub retro_direct: bool,
    pub stationary: bool,
    pub lunations: bool,
    /// Orb in degrees: 0 lists only exact aspects; otherwise also when the
    /// orb is entered and left (eclipse points: aspects within the orb).
    pub orb: f64,
    pub from: f64,
    pub until: f64,
}

/// One hit: its moment (UT) and the text after the date and time.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub jd_ut: f64,
    pub text: String,
}

/// `02°55’34” Capricorn` (degrees within the sign).
pub fn fmt_pos(lon: f64) -> String {
    let lon = crate::norm360(lon);
    let total = (lon * 3600.0).round() as i64 % (360 * 3600);
    let r = Rasi((total / 108000) as u8);
    let s = total % 108000;
    format!("{:02}°{:02}’{:02}” {}", s / 3600, (s / 60) % 60, s % 60, tr(r.name()))
}

/// `04°42′ Aquarius` (to the minute).
fn fmt_pos_dm(lon: f64) -> String {
    let lon = crate::norm360(lon);
    let total = (lon * 60.0).round() as i64 % (360 * 60);
    let r = Rasi((total / 1800) as u8);
    let m = total % 1800;
    format!("{:02}°{:02}′ {}", m / 60, m % 60, tr(r.name()))
}

/// Nakshatra names as written in the list ("Purva Phalguni").
pub fn nakshatra_long_name(index: usize) -> &'static str {
    match index {
        10 => "Purva Phalguni",
        11 => "Uttara Phalguni",
        19 => "Purva Ashadha",
        20 => "Uttara Ashadha",
        24 => "Purva Bhadrapada",
        25 => "Uttara Bhadrapada",
        i => crate::nakshatra::NAMES[i],
    }
}

/// Sampled positions of the bodies over the search period.
struct Samples {
    t0: f64,
    step: f64,
    lon: Vec<Vec<f64>>,
    speed: Vec<Vec<f64>>,
}

const STEP: f64 = 0.125;

struct Search<'a> {
    s: Settings,
    q: &'a Query,
    samples: Samples,
    out: Vec<Event>,
}

/// Longitude and speed of `p` at `jd`.
fn pos_at(st: Settings, p: Point, jd: f64) -> (f64, f64) {
    let pos = match p {
        Point::Planet(p) => st.planet(jd, p),
        Point::Chiron => st.chiron(jd),
    };
    pos.map(|b| (b.longitude, b.speed)).unwrap_or((0.0, 0.0))
}

/// Sidereal longitude of `p` at `jd`, for nakshatras (also with tropical signs).
fn nak_at(st: Settings, p: Point, jd: f64) -> f64 {
    let pos = match p {
        Point::Planet(p) => st.sidereal_planet(jd, p),
        Point::Chiron => st.sidereal_chiron(jd),
    };
    pos.map(|b| b.longitude).unwrap_or(0.0)
}

impl Search<'_> {
    fn pos(&self, p: Point, jd: f64) -> (f64, f64) {
        pos_at(self.s, p, jd)
    }

    fn n(&self) -> usize {
        self.samples.lon[0].len()
    }

    fn t(&self, i: usize) -> f64 {
        self.samples.t0 + i as f64 * self.samples.step
    }

    fn in_range(&self, jd: f64) -> bool {
        jd >= self.q.from && jd < self.q.until
    }

    /// Roots of `f` (a wrapped angle function) between consecutive samples,
    /// where `fs` holds its sampled values; refined by bisection.
    fn roots(&self, fs: &[f64], f: impl Fn(f64) -> f64) -> Vec<f64> {
        let mut out = Vec::new();
        for i in 1..fs.len() {
            let (a, b) = (fs[i - 1], fs[i]);
            if (a <= 0.0) == (b <= 0.0) || a.abs() > 60.0 || b.abs() > 60.0 {
                continue;
            }
            let (mut lo, mut hi) = (self.t(i - 1), self.t(i));
            let lo_neg = a <= 0.0;
            for _ in 0..40 {
                let mid = 0.5 * (lo + hi);
                if (f(mid) <= 0.0) == lo_neg {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            out.push(0.5 * (lo + hi));
        }
        out
    }

    fn push(&mut self, jd: f64, text: String) {
        if self.in_range(jd) {
            self.out.push(Event { jd_ut: jd, text });
        }
    }

    fn retro_mark(&self, p: Point, jd: f64) -> &'static str {
        if !p.is_node() && self.pos(p, jd).1 < 0.0 {
            " R"
        } else {
            ""
        }
    }

    /// Aspects of transiting `a` to a target given by its longitude function.
    fn aspect_hits(
        &mut self,
        a: Point,
        aspects: &[Aspect],
        target_name: &str,
        target: &dyn Fn(f64) -> f64,
        target_planet: Option<Point>,
    ) {
        let ia = a.idx();
        // The target's longitude at each sample (cached for planets).
        let targets: Vec<f64> = match target_planet {
            Some(b) => self.samples.lon[b.idx()].clone(),
            None => (0..self.n()).map(|i| target(self.t(i))).collect(),
        };
        for &asp in aspects {
            for (angle, label) in asp.angles(a) {
                let st = self.s;
                let f = |t: f64| wrap180(target(t) - pos_at(st, a, t).0 - angle);
                let fs: Vec<f64> =
                    (0..self.n()).map(|i| wrap180(targets[i] - self.samples.lon[ia][i] - angle)).collect();
                let word = match label {
                    Some(h) => format!("{} ({})", tr(asp.word()), tr(h)),
                    None => tr(asp.word()).to_string(),
                };
                for jd in self.roots(&fs, f) {
                    let (la, lt) = (self.pos(a, jd).0, target(jd));
                    let positions = if asp == Aspect::Conjunct {
                        fmt_pos(la)
                    } else {
                        let rt = target_planet.map_or("", |p| self.retro_mark(p, jd));
                        format!("{}{} {}{}", fmt_pos(la), self.retro_mark(a, jd), fmt_pos(lt), rt)
                    };
                    let text = trf!(
                        "{planet} {aspect} {target} exact {positions}",
                        planet = tr(a.name()),
                        aspect = word,
                        target = target_name,
                        positions = positions
                    );
                    self.push(jd, text);
                }
                if self.q.orb > 0.0 {
                    for sign in [1.0, -1.0] {
                        let o = sign * self.q.orb;
                        let g = |t: f64| wrap180(target(t) - pos_at(st, a, t).0 - angle - o);
                        let gs: Vec<f64> = fs.iter().map(|v| wrap180(v - o)).collect();
                        for jd in self.roots(&gs, g) {
                            // Entering when |f| shrinks through the orb.
                            let d = (f(jd + 0.01).abs() - f(jd - 0.01).abs()).signum();
                            let what = if d < 0.0 {
                                tr("{planet} {aspect} {target} begins ({orb} orb)")
                            } else {
                                tr("{planet} {aspect} {target} ends ({orb} orb)")
                            };
                            let text = fill(
                                what,
                                &[
                                    ("planet", tr(a.name()).into()),
                                    ("aspect", word.clone()),
                                    ("target", target_name.into()),
                                    ("orb", fmt_orb(self.q.orb)),
                                ],
                            );
                            self.push(jd, text);
                        }
                    }
                }
            }
        }
    }
}

fn fmt_orb(orb: f64) -> String {
    let m = (orb * 60.0).round() as i64;
    if m % 60 == 0 {
        format!("{}°", m / 60)
    } else {
        format!("{}°{:02}′", m / 60, m % 60)
    }
}

pub fn search(settings: Settings, q: &Query) -> Vec<Event> {
    let (from, until) = (q.from.min(q.until), q.from.max(q.until));
    let t0 = from - 1.0;
    let n = ((until - from + 2.0) / STEP).ceil() as usize + 1;
    let mut q = Query { from, until, ..q.clone() };
    let chiron = |v: &[Point]| v.contains(&Point::Chiron);
    if (chiron(&q.transiting) || chiron(&q.to_transiting)) && !has_chiron(settings, from, until) {
        q.transiting.retain(|&p| p != Point::Chiron);
        q.to_transiting.retain(|&p| p != Point::Chiron);
    }
    let q = &q;
    let (sun, moon) = (Point::Planet(Planet::Sun), Point::Planet(Planet::Moon));
    let mut lon = vec![Vec::new(); POINTS];
    let mut speed = vec![Vec::new(); POINTS];
    let mut needed: Vec<Point> = q.transiting.clone();
    needed.extend(q.to_transiting.iter().copied());
    if q.lunations {
        needed.extend([sun, moon]);
    }
    needed.sort_by_key(|p| p.idx());
    needed.dedup();
    for &p in &needed {
        for i in 0..n {
            let b = pos_at(settings, p, t0 + i as f64 * STEP);
            lon[p.idx()].push(b.0);
            speed[p.idx()].push(b.1);
        }
    }
    // Bodies not needed still get an empty-but-sized vector for indexing.
    for v in lon.iter_mut().chain(speed.iter_mut()) {
        if v.is_empty() {
            v.resize(n, 0.0);
        }
    }
    let mut s = Search { s: settings, q, samples: Samples { t0, step: STEP, lon, speed }, out: Vec::new() };

    for &a in &q.transiting {
        // Aspects to natal positions.
        for (b, natal) in &q.to_natal {
            let (name, natal) = (trf!("natal {point}", point = b), *natal);
            s.aspect_hits(a, &q.aspects, &name, &move |_| natal, None);
        }
        // Aspects to other transiting planets (each pair once for symmetric
        // aspects; full drishti is directional).
        for &b in &q.to_transiting {
            if a == b || (a.is_node() && b.is_node()) {
                continue;
            }
            let both = q.transiting.contains(&b) && q.to_transiting.contains(&a);
            let settings2 = settings;
            let target = move |t: f64| pos_at(settings2, b, t).0;
            let aspects: Vec<Aspect> = if both && b.idx() < a.idx() {
                // The pair was done the other way round; only drishti remains.
                q.aspects.iter().copied().filter(|x| *x == Aspect::FullDrishti).collect()
            } else {
                q.aspects.clone()
            };
            s.aspect_hits(a, &aspects, tr(b.name()), &target, Some(b));
        }
        let ia = a.idx();
        // Ingresses.
        for (on, span, kind) in [(q.rasi_ingress, 30.0, 0), (q.nakshatra_ingress, 360.0 / 27.0, 1)] {
            if !on {
                continue;
            }
            // Signs in the chart's zodiac, nakshatras always sidereal.
            let st = s.s;
            let shift = |t: f64| if kind == 0 { 0.0 } else { st.planet_shift(t) };
            let at = move |t: f64| if kind == 0 { pos_at(st, a, t).0 } else { nak_at(st, a, t) };
            for i in 1..s.n() {
                let (ti, tj) = (s.t(i - 1), s.t(i));
                let x = (s.samples.lon[ia][i - 1] - shift(ti)).rem_euclid(360.0);
                let y = (s.samples.lon[ia][i] - shift(tj)).rem_euclid(360.0);
                if (x / span).floor() == (y / span).floor() {
                    continue;
                }
                let target = (y / span).floor();
                let (mut lo, mut hi) = (ti, tj);
                for _ in 0..40 {
                    let mid = 0.5 * (lo + hi);
                    if (at(mid) / span).floor() == target {
                        hi = mid;
                    } else {
                        lo = mid;
                    }
                }
                let jd = hi;
                let lon_in = at(jd);
                let name = if kind == 0 {
                    tr(Rasi::of(lon_in).name()).to_string()
                } else {
                    nakshatra_long_name(NakshatraInfo::of(lon_in).index).to_string()
                };
                let r = s.retro_mark(a, jd);
                s.push(jd, trf!("{planet} in {sign}", planet = tr(a.name()), sign = format!("{name}{r}")));
            }
        }
        // Stations (retrograde / direct) and stationary phases.
        let has_stations = a != sun && a != moon && !a.is_node();
        if q.retro_direct && has_stations {
            let sp: Vec<f64> = s.samples.speed[ia].clone();
            let st = s.s;
            let f = |t: f64| pos_at(st, a, t).1;
            for i in 1..sp.len() {
                if (sp[i - 1] < 0.0) == (sp[i] < 0.0) {
                    continue;
                }
                let (mut lo, mut hi) = (s.t(i - 1), s.t(i));
                let lo_neg = sp[i - 1] < 0.0;
                for _ in 0..40 {
                    let mid = 0.5 * (lo + hi);
                    if (f(mid) < 0.0) == lo_neg {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                let jd = 0.5 * (lo + hi);
                let what = if lo_neg { tr("direct") } else { tr("retro") };
                s.push(jd, format!("{} {what} {}", tr(a.name()), fmt_pos(s.pos(a, jd).0)));
            }
        }
        if let (true, Some(limit)) = (q.stationary && has_stations, stationary_threshold(a)) {
            let limit = limit / 3600.0;
            let sp: Vec<f64> = s.samples.speed[ia].iter().map(|v| v.abs() - limit).collect();
            let st = s.s;
            let f = |t: f64| pos_at(st, a, t).1.abs() - limit;
            for i in 1..sp.len() {
                if (sp[i - 1] <= 0.0) == (sp[i] <= 0.0) {
                    continue;
                }
                let (mut lo, mut hi) = (s.t(i - 1), s.t(i));
                let lo_in = sp[i - 1] <= 0.0;
                for _ in 0..40 {
                    let mid = 0.5 * (lo + hi);
                    if (f(mid) <= 0.0) == lo_in {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                let jd = 0.5 * (lo + hi);
                let what = if lo_in { tr("stationary ends") } else { tr("stationary begins") };
                s.push(jd, format!("{} {what} {}", tr(a.name()), fmt_pos(s.pos(a, jd).0)));
            }
        }
    }

    // Lunations: Moon minus Sun at 0° and 180°.
    if q.lunations {
        let (is, im) = (sun.idx(), moon.idx());
        for (angle, name) in [(0.0, tr("New Moon")), (180.0, tr("Full Moon"))] {
            let fs: Vec<f64> =
                (0..s.n()).map(|i| wrap180(s.samples.lon[im][i] - s.samples.lon[is][i] - angle)).collect();
            let st = s.s;
            let f = |t: f64| wrap180(pos_at(st, moon, t).0 - pos_at(st, sun, t).0 - angle);
            for jd in s.roots(&fs, f) {
                let at = s.pos(moon, jd).0;
                let nak = nakshatra_long_name(NakshatraInfo::of(nak_at(s.s, moon, jd)).index);
                s.push(
                    jd,
                    trf!("{event} in {nakshatra} {position}", event = name, nakshatra = nak, position = fmt_pos(at)),
                );
            }
        }
    }

    // Eclipses, and their points' aspects to natal positions within the orb.
    // With natal targets and (non-drishti) aspects chosen, only the eclipses
    // making one of them are listed; otherwise every eclipse is.
    if q.eclipses {
        let aspects: Vec<Aspect> = q.aspects.iter().copied().filter(|a| *a != Aspect::FullDrishti).collect();
        let filtered = !q.to_natal.is_empty() && !aspects.is_empty();
        let orb = if q.orb > 0.0 { q.orb } else { 1.0 };
        for (kind, name) in [(EclipseKind::Solar, tr("Solar Eclipse")), (EclipseKind::Lunar, tr("Lunar Eclipse"))] {
            let mut t = from;
            while let Some((jd, _)) = ephemeris::next_eclipse(t, kind) {
                if jd >= until {
                    break;
                }
                t = jd + 1.0;
                let at = s.pos(moon, jd).0;
                // Graha drishti belongs to planets, not eclipse points.
                let mut hits = Vec::new();
                for (b, natal) in &q.to_natal {
                    for &asp in &aspects {
                        for (angle, _) in asp.angles(sun) {
                            let off = wrap180(natal - at - angle);
                            if off.abs() <= orb {
                                hits.push(trf!(
                                    "{event} {aspect} natal {point} (orb {orb}) {position}",
                                    event = name,
                                    aspect = tr(asp.word()),
                                    point = b,
                                    orb = fmt_orb(off.abs()),
                                    position = fmt_pos_dm(at)
                                ));
                            }
                        }
                    }
                }
                if filtered && hits.is_empty() {
                    continue;
                }
                let nak = nakshatra_long_name(NakshatraInfo::of(nak_at(s.s, moon, jd)).index);
                s.push(
                    jd,
                    trf!("{event} in {nakshatra} {position}", event = name, nakshatra = nak, position = fmt_pos_dm(at)),
                );
                for h in hits {
                    s.push(jd, h);
                }
            }
        }
    }

    let mut out = s.out;
    out.sort_by(|a, b| a.jd_ut.total_cmp(&b.jd_ut));
    out
}
