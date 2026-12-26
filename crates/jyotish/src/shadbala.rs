//! Shadbala, the six-fold strength of the seven planets (chapter 15.3 refers to
//! BPHS and B.V. Raman's *Graha and Bhava Balas*; this follows those).
//!
//! All values are in virupas (60 virupas = 1 rupa).

use crate::chart::Chart;
use crate::dignity::{natural_relation, temporary_friend, Relation};
use crate::types::{Planet, Rasi};
use crate::varga;

/// Minimum required strength in rupas for method 1. BPHS gives 6.5 for the Sun
/// (as method 2 has it: [`Shadbala::required`]); Jagannatha Hora uses 5 (its
/// "% Strength" column), which is followed here.
pub fn required_rupas(p: Planet) -> f64 {
    match p {
        Planet::Sun => 5.0,
        Planet::Moon => 6.0,
        Planet::Mars => 5.0,
        Planet::Mercury => 7.0,
        Planet::Jupiter => 6.5,
        Planet::Venus => 5.5,
        Planet::Saturn => 5.0,
        _ => 0.0,
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Shadbala {
    /// Planet these values belong to (the Sun's and Moon's chesta are shown
    /// but not added to the total).
    pub planet: Option<Planet>,
    // Sthana bala (positional)
    pub uchcha: f64,
    pub saptavargaja: f64,
    pub ojayugma: f64,
    pub kendra: f64,
    pub drekkana: f64,
    // Dig bala (directional)
    pub dig: f64,
    // Kala bala (temporal)
    pub nathonnatha: f64,
    pub paksha: f64,
    pub tribhaga: f64,
    pub abda: f64,
    pub masa: f64,
    pub vara: f64,
    pub hora: f64,
    pub ayana: f64,
    pub yuddha: f64,
    // Chesta bala (motional)
    pub chesta: f64,
    // Naisargika bala (natural)
    pub naisargika: f64,
    // Drik bala (aspectual)
    pub drik: f64,
    /// Computed with method 2 ([`crate::Settings::shadbala_method2`]), whose
    /// totals, required strength and phalas differ.
    pub method2: bool,
    /// Method 2 counts yuddha bala ([`crate::Settings::shadbala2_yuddha`]).
    pub(crate) yuddha2: bool,
    /// The chesta that ishta and kashta phala take in method 2.
    pub(crate) chesta_phala: f64,
}

impl Shadbala {
    pub fn sthana(&self) -> f64 {
        self.uchcha + self.saptavargaja + self.ojayugma + self.kendra + self.drekkana
    }
    pub fn kala(&self) -> f64 {
        self.nathonnatha
            + self.paksha
            + self.tribhaga
            + self.abda
            + self.masa
            + self.vara
            + self.hora
            + self.ayana
            // Method 2 counts the war's gain and loss only when asked to.
            + if self.yuddha_counted() { self.yuddha } else { 0.0 }
    }
    /// Total in virupas. As in JH (and BPHS), the Sun's and Moon's chesta bala
    /// are not added: they repeat their ayana and paksha bala. Method 2 adds
    /// them.
    pub fn total(&self) -> f64 {
        let chesta =
            if !self.method2 && matches!(self.planet, Some(Planet::Sun | Planet::Moon)) { 0.0 } else { self.chesta };
        self.sthana() + self.dig + self.kala() + chesta + self.naisargika + self.drik
    }
    /// The total without yuddha bala.
    fn total_before_war(&self) -> f64 {
        self.total() - if self.yuddha_counted() { self.yuddha } else { 0.0 }
    }
    pub fn rupas(&self) -> f64 {
        self.total() / 60.0
    }
    /// Whether yuddha bala is part of kala bala and the total.
    pub fn yuddha_counted(&self) -> bool {
        !self.method2 || self.yuddha2
    }
    /// The planet's minimum required strength in rupas.
    pub fn required(&self) -> f64 {
        match self.planet {
            Some(Planet::Sun) if self.method2 => 6.5,
            Some(p) => required_rupas(p),
            None => 0.0,
        }
    }
    /// Strength as a share of the required one (1 = just enough).
    pub fn ratio(&self) -> f64 {
        self.rupas() / self.required()
    }
    /// Ishta phala (auspiciousness), √(uchcha × chesta); their mean in method 2.
    pub fn ishta_phala(&self) -> f64 {
        if self.method2 {
            return (self.uchcha + self.chesta_phala) / 2.0;
        }
        (self.uchcha * self.chesta).max(0.0).sqrt()
    }
    /// Kashta phala (inauspiciousness), √((60 − uchcha) × (60 − chesta));
    /// 60 − ishta in method 2.
    pub fn kashta_phala(&self) -> f64 {
        if self.method2 {
            return 60.0 - self.ishta_phala();
        }
        ((60.0 - self.uchcha) * (60.0 - self.chesta)).max(0.0).sqrt()
    }
}

pub(crate) fn arc(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(360.0);
    if d > 180.0 {
        360.0 - d
    } else {
        d
    }
}

/// Points for a planet's placement in one divisional chart (saptavargaja bala),
/// following JH: BPHS points (45 moolatrikona, 30 own, 22.5 / 15 / 7.5 / 3.75 /
/// 1.875 for great friend … great enemy), moolatrikona only in D-1, and the
/// compound relationship with the sign lord using D-1 temporary relationships.
fn varga_points(chart: &Chart, p: Planet, n: u32) -> f64 {
    let lon = chart.pos(p).lon;
    let r = varga::varga_rasi(lon, n);
    if n == 1 && crate::dignity::basic_dignity(p, lon) == Some(crate::dignity::Dignity::Moolatrikona) {
        return 45.0;
    }
    if p.own_rasis().contains(&r) {
        return 30.0;
    }
    let lord = r.lord();
    let natural = match natural_relation(p, lord) {
        Relation::Friend => 1,
        Relation::Enemy => -1,
        _ => 0,
    };
    let temporary = if temporary_friend(chart.rasi(p), chart.rasi(lord)) { 1 } else { -1 };
    match natural + temporary {
        2 => 22.5,
        1 => 15.0,
        0 => 7.5,
        -1 => 3.75,
        _ => 1.875,
    }
}

/// Aspect strength (sputa drishti) every planet casts on a point `d` (0…360)
/// degrees ahead.
pub(crate) fn normal_drishti(d: f64) -> f64 {
    match d {
        x if x < 30.0 => 0.0,
        x if x < 60.0 => (x - 30.0) / 2.0,
        x if x < 90.0 => x - 60.0 + 15.0,
        x if x < 120.0 => (120.0 - x) / 2.0 + 30.0,
        x if x < 150.0 => 150.0 - x,
        x if x < 180.0 => (x - 150.0) * 2.0,
        x if x < 300.0 => (300.0 - x) / 2.0,
        _ => 0.0,
    }
}

/// Aspect strength cast by a planet, with its special aspects, on a point `d`
/// degrees ahead.
fn drishti(aspecting: Planet, d: f64) -> f64 {
    let d = d.rem_euclid(360.0);
    let mut v = normal_drishti(d);
    // Special aspects are full (60) at the start of their 30° window and taper
    // to the normal value at its end.
    let window = |start: f64| (d >= start && d < start + 30.0).then_some(start + 30.0 - d);
    v += match aspecting {
        Planet::Mars => window(90.0).or(window(210.0)).map_or(0.0, |x| x / 2.0),
        Planet::Jupiter => window(120.0).or(window(240.0)).unwrap_or(0.0),
        Planet::Saturn => window(60.0).or(window(270.0)).map_or(0.0, |x| x * 1.5),
        _ => 0.0,
    };
    v
}

/// Declination (kranti) of the ecliptic point at tropical longitude `lon`, from
/// the classical table (24° obliquity, 15° steps, linear interpolation), as JH
/// uses for ayana bala. North positive.
fn kranti(lon: f64) -> f64 {
    const TABLE: [f64; 7] = [0.0, 362.0, 703.0, 1002.0, 1238.0, 1388.0, 1440.0]; // arc-minutes
    let lon = crate::norm360(lon);
    let bhuja = match lon {
        l if l <= 90.0 => l,
        l if l <= 180.0 => 180.0 - l,
        l if l <= 270.0 => l - 180.0,
        l => 360.0 - l,
    };
    let i = ((bhuja / 15.0).floor() as usize).min(5);
    let minutes = TABLE[i] + (TABLE[i + 1] - TABLE[i]) * (bhuja - 15.0 * i as f64) / 15.0;
    let k = minutes / 60.0;
    if lon <= 180.0 {
        k
    } else {
        -k
    }
}

/// Mean longitudes and seeghrochchas from B.V. Raman's *Graha and Bhava Balas*
/// (ch. VI and tables IV-IX, after Kedarnath Dutt's *Book of Fate*): epoch
/// 1 January 1900, 0h at Ujjain (76° E), sidereal ("ex-precession") values.
/// Returns the mean longitude and the seeghrochcha used for chesta bala.
fn raman_mean_and_seeghrochcha(chart: &Chart, p: Planet) -> (f64, f64) {
    const EPOCH_JD_UT: f64 = 2415020.5 - 76.0 / 360.0;
    let days = chart.jd_ut - EPOCH_JD_UT;
    let t = (chart.birth.datetime.year - 1900) as f64;
    let at = |epoch: f64, rate: f64| crate::norm360(epoch + rate * days);
    let mean_sun = at(257.4568, 0.985602654);
    match p {
        Planet::Mars => (at(270.22, 0.524019), mean_sun),
        Planet::Jupiter => (crate::norm360(at(220.04, 0.083096) - (3.33 + 0.0067 * t)), mean_sun),
        Planet::Saturn => (crate::norm360(at(236.74, 0.033439) + 5.0 + 0.001 * t), mean_sun),
        // Mercury and Venus: mean longitude = mean Sun; own seeghrochcha.
        Planet::Mercury => (mean_sun, crate::norm360(at(164.0, 4.092318) + 6.67 - 0.00133 * t)),
        Planet::Venus => (mean_sun, crate::norm360(at(328.51, 1.6021467) - (5.0 + 0.001 * t))),
        _ => (mean_sun, mean_sun),
    }
}

/// Reduce an arc to 0…180°.
fn reduce(x: f64) -> f64 {
    let x = x.rem_euclid(360.0);
    if x > 180.0 {
        360.0 - x
    } else {
        x
    }
}

/// Natural benefic/malefic status used for aspects. Mercury is benefic unless
/// joined by more malefics than benefics (section 3.2.2); the Moon is benefic from
/// the 8th tithi of the bright half to the 8th of the dark half (90°-270° from the Sun).
fn is_benefic(chart: &Chart, p: Planet) -> bool {
    let moon_benefic = {
        let e = (chart.pos(Planet::Moon).lon - chart.pos(Planet::Sun).lon).rem_euclid(360.0);
        (90.0..270.0).contains(&e)
    };
    match p {
        Planet::Jupiter | Planet::Venus => true,
        Planet::Moon => moon_benefic,
        Planet::Mercury => {
            let r = chart.rasi(Planet::Mercury);
            let (mut good, mut bad) = (0, 0);
            for q in Planet::GRAHAS {
                if q == Planet::Mercury || chart.rasi(q) != r {
                    continue;
                }
                let benefic = match q {
                    Planet::Jupiter | Planet::Venus => true,
                    Planet::Moon => moon_benefic,
                    _ => false,
                };
                if benefic {
                    good += 1
                } else {
                    bad += 1
                }
            }
            bad <= good
        }
        _ => false,
    }
}

/// Day-strong planets get their maximum at noon, night-strong ones at midnight.
fn is_day_strong(p: Planet) -> bool {
    matches!(p, Planet::Sun | Planet::Jupiter | Planet::Venus)
}

/// Days since the Kali Yuga epoch (a Friday), counted in Vedic days (sunrise to sunrise).
fn kali_ahargana(chart: &Chart) -> i64 {
    const KALI_EPOCH_JD: f64 = 588465.5;
    let sunrise = chart.sunrise.unwrap_or(chart.jd_ut);
    (sunrise + chart.birth.utc_offset() / 24.0 - KALI_EPOCH_JD + 0.5).floor() as i64
}

fn weekday_lord(weekday: i64) -> Planet {
    Planet::SEVEN[weekday.rem_euclid(7) as usize]
}

/// Lord of the year (`days` 360) or month (30): the weekday lord of the first
/// day of the current period counted from the Kali epoch. JH counts one more
/// day than our ahargana (epoch taken a day earlier), which matches its output;
/// `shift` starts the count that many days later.
pub(crate) fn masa_or_abda_lord(chart: &Chart, days: i64, shift: i64) -> Planet {
    let ahargana = kali_ahargana(chart);
    weekday_lord(KALI_WEEKDAY + ahargana - (ahargana + 1 - shift).rem_euclid(days))
}

/// Lord of the hora (planetary hour) at birth, as used for hora bala: horas of
/// one hour each from sunrise, the first ruled by the lord of the Vedic weekday.
pub fn birth_hora_lord(chart: &Chart) -> Option<Planet> {
    hora_lord(chart, KALI_WEEKDAY + kali_ahargana(chart))
}

const KALI_WEEKDAY: i64 = 5; // Friday

/// Lord of the hora (planetary hour) running at birth: horas of one hour each from
/// sunrise, the first ruled by the weekday lord, in descending order of speed.
fn hora_lord(chart: &Chart, weekday: i64) -> Option<Planet> {
    const CHALDEAN: [Planet; 7] =
        [Planet::Saturn, Planet::Jupiter, Planet::Mars, Planet::Sun, Planet::Venus, Planet::Mercury, Planet::Moon];
    let sunrise = chart.sunrise?;
    let hours = ((chart.jd_ut - sunrise) * 24.0).floor() as i64;
    let first = CHALDEAN.iter().position(|&p| p == weekday_lord(weekday))? as i64;
    Some(CHALDEAN[(first + hours).rem_euclid(7) as usize])
}

/// Shadbala of the seven planets, in `Planet::SEVEN` order, by the method of
/// the chart's settings.
pub fn shadbala(chart: &Chart) -> [Shadbala; 7] {
    let mut out: [Shadbala; 7] =
        std::array::from_fn(|i| Shadbala { planet: Some(Planet::SEVEN[i]), ..Default::default() });
    let lagna = chart.lagna_rasi();
    let sun = chart.pos(Planet::Sun).lon;
    let moon = chart.pos(Planet::Moon).lon;
    let elongation = arc(moon, sun);

    // Time-related quantities shared by all planets.
    // Natonnata: JH measures the Sun's distance from the nadir (lagna + 90°),
    // the same point used for dig bala, rather than clock time.
    let from_midnight = arc(sun, chart.lagna + 90.0); // 0 at midnight, 180 at noon
    let day = chart.is_day_birth();
    let tribhaga_lord = match (chart.sunrise, chart.sunset, chart.next_sunrise) {
        (Some(sr), Some(ss), Some(nsr)) => {
            let (start, end) = if day { (sr, ss) } else { (ss, nsr) };
            let third = (((chart.jd_ut - start) / (end - start)) * 3.0).floor().clamp(0.0, 2.0) as usize;
            let lords = if day {
                [Planet::Mercury, Planet::Sun, Planet::Saturn]
            } else {
                [Planet::Moon, Planet::Venus, Planet::Mars]
            };
            Some(lords[third])
        }
        _ => None,
    };
    let ahargana = kali_ahargana(chart);
    let abda_lord = masa_or_abda_lord(chart, 360, 0);
    let masa_lord = masa_or_abda_lord(chart, 30, 0);
    let vara = KALI_WEEKDAY + ahargana;
    let vara_lord = weekday_lord(vara);
    let hora = hora_lord(chart, vara);
    debug_assert_eq!(hora, birth_hora_lord(chart));

    for (i, &p) in Planet::SEVEN.iter().enumerate() {
        let pos = chart.pos(p);
        let lon = pos.lon;
        let r = pos.rasi();
        let b = &mut out[i];

        // --- Sthana bala ---
        let (exalt_rasi, exalt_deg) = p.exaltation().unwrap_or((Rasi(0), 0.0));
        let deep_debil = crate::norm360(exalt_rasi.0 as f64 * 30.0 + exalt_deg + 180.0);
        b.uchcha = arc(lon, deep_debil) / 3.0;
        b.saptavargaja = [1, 2, 3, 7, 9, 12, 30].iter().map(|&n| varga_points(chart, p, n)).sum();
        let female = matches!(p, Planet::Moon | Planet::Venus);
        let odd_points = |rasi: Rasi| if rasi.is_odd() != female { 15.0 } else { 0.0 };
        b.ojayugma = odd_points(r) + odd_points(varga::varga_rasi(lon, 9));
        b.kendra = match lagna.count_to(r) {
            1 | 4 | 7 | 10 => 60.0,
            2 | 5 | 8 | 11 => 30.0,
            _ => 15.0,
        };
        let decanate = (lon.rem_euclid(30.0) / 10.0).floor() as usize;
        let gender_decanate = match p {
            Planet::Sun | Planet::Mars | Planet::Jupiter => 0,
            Planet::Mercury | Planet::Saturn => 1,
            _ => 2,
        };
        b.drekkana = if decanate == gender_decanate { 15.0 } else { 0.0 };

        // --- Dig bala: distance from the point of no strength. As in JH, the
        // 4th and 10th house points are lagna + 90° and lagna + 270° (equal
        // houses from the lagna), not the astronomical IC/MC.
        let asc = chart.lagna;
        let zero = match p {
            Planet::Jupiter | Planet::Mercury => asc + 180.0,
            Planet::Sun | Planet::Mars => asc + 90.0,
            Planet::Saturn => asc,
            _ => asc + 270.0, // Moon, Venus: strong at the nadir
        };
        b.dig = arc(lon, zero) / 3.0;

        // --- Kala bala ---
        b.nathonnatha = match p {
            Planet::Mercury => 60.0,
            p if is_day_strong(p) => from_midnight / 3.0,
            _ => (180.0 - from_midnight) / 3.0,
        };
        let paksha = if is_benefic(chart, p) { elongation / 3.0 } else { 60.0 - elongation / 3.0 };
        b.paksha = if p == Planet::Moon { 2.0 * paksha } else { paksha };
        b.tribhaga = if p == Planet::Jupiter || tribhaga_lord == Some(p) { 60.0 } else { 0.0 };
        b.abda = if abda_lord == p { 15.0 } else { 0.0 };
        b.masa = if masa_lord == p { 30.0 } else { 0.0 };
        b.vara = if vara_lord == p { 45.0 } else { 0.0 };
        b.hora = if hora == Some(p) { 60.0 } else { 0.0 };
        // JH converts to tropical longitude with the ayanamsa in whole degrees
        // (23° for 1953 reproduces its values to 0.004 virupas; a fixed 23° would
        // fit equally well — needs a chart from another era to tell apart).
        let decl = kranti(crate::norm360(lon + chart.ayanamsa.floor()));
        let ayana = match p {
            Planet::Moon | Planet::Saturn => (24.0 - decl) / 48.0 * 60.0,
            Planet::Mercury => (24.0 + decl.abs()) / 48.0 * 60.0,
            _ => (24.0 + decl) / 48.0 * 60.0,
        };
        b.ayana = if p == Planet::Sun { 2.0 * ayana } else { ayana };

        // --- Chesta bala ---
        b.chesta = match p {
            // Raman §136: the Sun's chesta kendra is its sayana longitude + 90°
            // (sayana with the whole-degree ayanamsa, as for ayana bala).
            Planet::Sun => reduce(lon + chart.ayanamsa.floor() + 90.0) / 3.0,
            // The Moon's chesta kendra is its elongation from the Sun.
            Planet::Moon => elongation / 3.0,
            // Raman ch. VI: chesta kendra = seeghrochcha − (mean + true)/2, with a
            // plain (not circular) average of the two longitudes.
            _ => {
                let (mean, seeghrochcha) = raman_mean_and_seeghrochcha(chart, p);
                reduce(seeghrochcha - (mean + lon) / 2.0) / 3.0
            }
        };

        // --- Naisargika bala ---
        b.naisargika = match p {
            Planet::Sun => 60.0,
            Planet::Moon => 51.43,
            Planet::Venus => 42.85,
            Planet::Jupiter => 34.28,
            Planet::Mercury => 25.70,
            Planet::Mars => 17.14,
            _ => 8.57,
        };
    }

    // --- Drik bala: (benefic aspects - malefic aspects) / 4 ---
    for (i, &target) in Planet::SEVEN.iter().enumerate() {
        let tl = chart.pos(target).lon;
        let mut sum = 0.0;
        for &a in &Planet::SEVEN {
            if a == target {
                continue;
            }
            let v = drishti(a, tl - chart.pos(a).lon);
            let benefic = is_benefic(chart, a);
            sum += if benefic { v } else { -v };
        }
        out[i].drik = sum / 4.0;
    }

    // --- Yuddha (planetary war) ---
    apply_wars(chart, &mut out);
    if chart.settings.shadbala_method2 {
        crate::shadbala2::apply(chart, &mut out);
    }
    out
}

/// The planetary wars (yuddha) of a chart as (winner, loser): two of Mars …
/// Saturn within 1°. By the method of `sb`, the chart's Shadbala, the winner is
/// the stronger planet (its total without the war), or in method 2 the more
/// northerly one.
pub fn wars(chart: &Chart, sb: &[Shadbala; 7]) -> Vec<(Planet, Planet)> {
    const WARRIORS: [Planet; 5] = [Planet::Mars, Planet::Mercury, Planet::Jupiter, Planet::Venus, Planet::Saturn];
    let rank = |p: Planet| if sb[p.idx()].method2 { chart.pos(p).lat } else { sb[p.idx()].total_before_war() };
    let mut out = Vec::new();
    for (i, &a) in WARRIORS.iter().enumerate() {
        for &b in &WARRIORS[i + 1..] {
            if arc(chart.pos(a).lon, chart.pos(b).lon) < 1.0 {
                out.push(if rank(a) >= rank(b) { (a, b) } else { (b, a) });
            }
        }
    }
    out
}

/// Yuddha bala: the difference of the two totals before any war, gained by the
/// winner and lost by the loser.
pub(crate) fn apply_wars(chart: &Chart, out: &mut [Shadbala; 7]) {
    let base = out.map(|b| b.total_before_war());
    for (won, lost) in wars(chart, out) {
        let diff = (base[won.idx()] - base[lost.idx()]).abs();
        out[won.idx()].yuddha += diff;
        out[lost.idx()].yuddha -= diff;
    }
}
