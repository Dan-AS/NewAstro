//! Birth panchanga (1.3.7-1.3.12): tithi, weekday, nakshatra, yoga and karana
//! with their lords, the lunar year and month, hora, sunrise/sunset, janma
//! ghatis, ayanamsa and sidereal time, as Jagannatha Hora shows them.

use crate::chart::Chart;
use crate::ephemeris;
use crate::nakshatra::{NakshatraInfo, VIMSHOTTARI_ORDER};
use crate::types::{Planet, Rasi};

/// Table 3: tithis 1-15 of a fortnight (the 30th is Amavasya).
pub const TITHIS: [&str; 15] = [
    "Pratipada",
    "Dwitiya",
    "Tritiya",
    "Chaturthi",
    "Panchami",
    "Shashti",
    "Saptami",
    "Ashtami",
    "Navami",
    "Dasami",
    "Ekadasi",
    "Dwadasi",
    "Trayodasi",
    "Chaturdasi",
    "Pournimasya",
];

/// Lords of tithis 1, 2, 3 … of each fortnight in an 8-fold cycle (Table 3);
/// Amavasya is Rahu's.
const TITHI_LORDS: [Planet; 8] = [
    Planet::Sun,
    Planet::Moon,
    Planet::Mars,
    Planet::Mercury,
    Planet::Jupiter,
    Planet::Venus,
    Planet::Saturn,
    Planet::Rahu,
];

/// Table 5.
pub const YOGAS: [&str; 27] = [
    "Vishkambha",
    "Preeti",
    "Ayushman",
    "Saubhagya",
    "Sobhana",
    "Atiganda",
    "Sukarma",
    "Dhriti",
    "Shoola",
    "Ganda",
    "Vriddhi",
    "Dhruva",
    "Vyaghata",
    "Harshana",
    "Vajra",
    "Siddhi",
    "Vyatipata",
    "Variyan",
    "Parigha",
    "Shiva",
    "Siddha",
    "Sadhya",
    "Subha",
    "Sukla",
    "Brahma",
    "Indra",
    "Vaidhriti",
];

/// 1.3.10: the 7 movable karanas (lords: the weekday lords Sun … Saturn) and
/// the 4 fixed ones.
pub const KARANAS: [&str; 11] = [
    "Bava",
    "Balava",
    "Kaulava",
    "Taitula",
    "Garija",
    "Vanija",
    "Vishti",
    "Sakuna",
    "Chatushpada",
    "Naga",
    "Kimstughna",
];

/// Table 4: lunar month named by the sign of the Sun-Moon conjunction that
/// starts it (Pisces → Chaitra …).
pub const LUNAR_MONTHS: [&str; 12] = [
    "Chaitra",
    "Vaisakha",
    "Jyeshtha",
    "Ashadha",
    "Sravana",
    "Bhadrapada",
    "Aswayuja",
    "Kartika",
    "Margasira",
    "Pushya",
    "Magha",
    "Phalguna",
];

/// The 60 years of the cycle from Prabhava (Brihat Samhita, ch. VIII).
pub const SAMVATSARAS: [&str; 60] = [
    "Prabhava",
    "Vibhava",
    "Sukla",
    "Pramoda",
    "Prajapati",
    "Angirasa",
    "Srimukha",
    "Bhava",
    "Yuva",
    "Dhatu",
    "Isvara",
    "Bahudhanya",
    "Pramathi",
    "Vikrama",
    "Vrisha",
    "Chitrabhanu",
    "Subhanu",
    "Tarana",
    "Parthiva",
    "Vyaya",
    "Sarvajit",
    "Sarvadhari",
    "Virodhi",
    "Vikriti",
    "Khara",
    "Nandana",
    "Vijaya",
    "Jaya",
    "Manmatha",
    "Durmukha",
    "Hemalamba",
    "Vilambi",
    "Vikari",
    "Sarvari",
    "Plava",
    "Subhakrit",
    "Sobhakrit",
    "Krodhi",
    "Visvavasu",
    "Parabhava",
    "Plavanga",
    "Kilaka",
    "Saumya",
    "Sadharana",
    "Virodhikrit",
    "Paridhavi",
    "Pramadi",
    "Ananda",
    "Rakshasa",
    "Nala",
    "Pingala",
    "Kalayukta",
    "Siddharthi",
    "Raudri",
    "Durmati",
    "Dundubhi",
    "Rudhirodgari",
    "Raktakshi",
    "Krodhana",
    "Akshaya",
];

/// Weekday names, Sunday first.
// i18n: translated where shown.
pub const WEEKDAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const WEEKDAY_LORDS: [Planet; 7] =
    [Planet::Sun, Planet::Moon, Planet::Mars, Planet::Mercury, Planet::Jupiter, Planet::Venus, Planet::Saturn];

/// A panchanga limb: its name, lord and the part of it still to run.
#[derive(Clone, Debug, PartialEq)]
pub struct Limb {
    pub name: String,
    pub lord: Planet,
    /// Fraction of the limb left at birth, `(0, 1]`.
    pub left: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Panchanga {
    /// Samvatsara of the lunar year (from Chaitra), e.g. "Vijaya".
    pub year: &'static str,
    /// Lunar month (amanta), e.g. "Adhika Vaisakha".
    pub month: String,
    pub tithi: Limb,
    /// Vedic weekday (changes at sunrise), 0 = Sunday.
    pub weekday: usize,
    pub nakshatra: Limb,
    pub yoga: Limb,
    pub karana: Limb,
    pub hora_lord: Option<Planet>,
    /// UT Julian days.
    pub sunrise: Option<f64>,
    pub sunset: Option<f64>,
    /// Ghatis (24 minutes) from sunrise to birth.
    pub janma_ghatis: Option<f64>,
    /// Mean ayanamsa (no nutation), degrees.
    pub ayanamsa: f64,
    /// Local sidereal time, hours.
    pub sidereal_time: f64,
}

impl Panchanga {
    pub fn weekday_name(&self) -> &'static str {
        WEEKDAYS[self.weekday]
    }

    pub fn weekday_lord(&self) -> Planet {
        WEEKDAY_LORDS[self.weekday]
    }
}

/// Moon minus Sun, degrees in `[0, 360)`.
fn elongation(sun: f64, moon: f64) -> f64 {
    crate::norm360(moon - sun)
}

fn sun_moon(chart: &Chart, jd: f64) -> Result<(f64, f64), String> {
    let s = chart.settings;
    // Sidereal: yogas and nakshatras need it; tithis and karanas do not care.
    let sun = s.sidereal_planet(jd, Planet::Sun)?.longitude;
    let moon = s.sidereal_planet(jd, Planet::Moon)?.longitude;
    Ok((sun, moon))
}

/// The Sun-Moon conjunction (new moon) at or before `jd` (`dir` = -1) or
/// after it (`dir` = 1).
fn new_moon(chart: &Chart, jd: f64, dir: f64) -> Result<f64, String> {
    // The elongation grows ~12.2°/day; step towards the conjunction, then bisect.
    let gap = |t: f64| -> Result<f64, String> {
        let (s, m) = sun_moon(chart, t)?;
        Ok(elongation(s, m))
    };
    let e = gap(jd)?;
    let mut guess = if dir < 0.0 { jd - e / 12.19 } else { jd + (360.0 - e) / 12.19 };
    // Newton-like refinement on the wrapped elongation.
    for _ in 0..30 {
        let e = gap(guess)?;
        let off = if e > 180.0 { e - 360.0 } else { e };
        if off.abs() < 1e-7 {
            break;
        }
        guess -= off / 12.19;
    }
    Ok(guess)
}

/// Sidereal sign of the Sun at `jd`.
fn sun_sign(chart: &Chart, jd: f64) -> Result<Rasi, String> {
    Ok(Rasi::of(sun_moon(chart, jd)?.0))
}

/// Lunar month at birth (amanta: from new moon to new moon), named by the
/// Sun's sign at the conjunction that starts it; when the next conjunction
/// falls in the same sign, this month is the extra (adhika) one.
fn lunar_month(chart: &Chart) -> Result<(String, f64), String> {
    let start = new_moon(chart, chart.jd_ut, -1.0)?;
    let next = new_moon(chart, start + 2.0, 1.0)?;
    let sign = sun_sign(chart, start)?;
    let name = LUNAR_MONTHS[(sign.0 as usize + 1) % 12];
    let adhika = sun_sign(chart, next)? == sign;
    Ok((if adhika { format!("Adhika {name}") } else { name.to_string() }, start))
}

/// Samvatsara of the lunar year running at birth. The year starts with
/// Chaitra (the month whose conjunction is in Pisces); Saka year S is year
/// (S - 1909) of the cycle that began with Prabhava in 1987.
fn samvatsara(chart: &Chart, month_start: f64) -> Result<&'static str, String> {
    // Walk back month by month to the start of Chaitra.
    let mut start = month_start;
    for _ in 0..14 {
        if sun_sign(chart, start)? == Rasi(11) {
            // An adhika Chaitra before it would start the year instead.
            let prev = new_moon(chart, start - 2.0, -1.0)?;
            if sun_sign(chart, prev)? == Rasi(11) {
                start = prev;
            }
            break;
        }
        start = new_moon(chart, start - 2.0, -1.0)?;
    }
    let (y, _, _, _) = crate::time::revjul(start);
    let saka = y - 78;
    Ok(SAMVATSARAS[(saka - 1909).rem_euclid(60) as usize])
}

/// Dagdha ("burnt") rashis of tithi `t` (0-29), the same in both pakshas
/// (`DadghaRashis_corrected.txt`; the earlier table image had
/// Ekadasi and Dwadasi wrong); none for Pournimasya and Amavasya.
pub fn dagdha_rashis(t: usize) -> &'static [Rasi] {
    const TABLE: [&[Rasi]; 14] = [
        &[Rasi(6), Rasi(9)],                    // Pratipada: Libra, Capricorn
        &[Rasi(8), Rasi(11)],                   // Dwitiya: Sagittarius, Pisces
        &[Rasi(4), Rasi(9)],                    // Tritiya: Leo, Capricorn
        &[Rasi(1), Rasi(10)],                   // Chaturthi: Taurus, Aquarius
        &[Rasi(2), Rasi(5)],                    // Panchami: Gemini, Virgo
        &[Rasi(0), Rasi(4)],                    // Shashti: Aries, Leo
        &[Rasi(3), Rasi(8)],                    // Saptami: Cancer, Sagittarius
        &[Rasi(2), Rasi(5)],                    // Ashtami: Gemini, Virgo
        &[Rasi(4), Rasi(7)],                    // Navami: Leo, Scorpio
        &[Rasi(4), Rasi(7)],                    // Dasami: Leo, Scorpio
        &[Rasi(8), Rasi(11)],                   // Ekadasi: Sagittarius, Pisces
        &[Rasi(6), Rasi(9)],                    // Dwadasi: Libra, Capricorn
        &[Rasi(1), Rasi(4)],                    // Trayodasi: Taurus, Leo
        &[Rasi(11), Rasi(2), Rasi(5), Rasi(8)], // Chaturdasi: Pisces, Gemini, Virgo, Sagittarius
    ];
    match t % 15 {
        14 => &[],
        i => TABLE[i],
    }
}

/// The 22nd drekkana from `body`: the 8th sign from its sign in the D-3.
pub fn drekkana_22(chart: &Chart, body: crate::chart::Body) -> Rasi {
    chart.varga_rasi(body, 3).nth(8)
}

/// The 64th navamsa from `body`: the 4th sign from its sign in the D-9.
pub fn navamsa_64(chart: &Chart, body: crate::chart::Body) -> Rasi {
    chart.varga_rasi(body, 9).nth(4)
}

/// Lord of tithi `t` of the month (0 = Sukla Pratipada … 29 = Amavasya).
pub fn tithi_lord(t: usize) -> Planet {
    if t == 29 {
        Planet::Rahu
    } else {
        TITHI_LORDS[(t % 15) % 8]
    }
}

/// Tithi running at birth (0-29) and the fraction of it already elapsed.
pub fn birth_tithi(chart: &Chart) -> (usize, f64) {
    let e = elongation(chart.pos(Planet::Sun).lon, chart.pos(Planet::Moon).lon) / 12.0;
    ((e.floor() as usize).min(29), e.fract())
}

/// The "tithi" of D-`n` (as Jagannatha Hora's Tithi Ashtottari in a
/// divisional chart): the Moon-Sun angle between their D-`n` longitudes, in
/// 12° parts, and the fraction of it elapsed. D-1 is [`birth_tithi`].
pub fn varga_tithi(chart: &Chart, n: u32) -> (usize, f64) {
    use crate::chart::Body;
    if n <= 1 {
        return birth_tithi(chart);
    }
    let sun = chart.nak_varga_lon(Body::Planet(Planet::Sun), n);
    let moon = chart.nak_varga_lon(Body::Planet(Planet::Moon), n);
    let e = elongation(sun, moon) / 12.0;
    ((e.floor() as usize).min(29), e.fract())
}

/// Karana `k` of the month (half-tithis 0-59) and its lord: 0 = Kimstughna
/// (Ketu), 1-56 the movable seven (lords Sun … Saturn), 57-59 Sakuna (Rahu),
/// Chatushpada (Ketu) and Naga (Rahu), per the karana tables in
/// `Panchanga_*KaranaTable.png`.
pub fn karana_of(k: usize) -> (&'static str, Planet) {
    match k {
        0 => (KARANAS[10], Planet::Ketu),
        57 => (KARANAS[7], Planet::Rahu),
        58 => (KARANAS[8], Planet::Ketu),
        59 => (KARANAS[9], Planet::Rahu),
        _ => (KARANAS[(k - 1) % 7], WEEKDAY_LORDS[(k - 1) % 7]),
    }
}

/// Yogi point: Sun + Moon + 93°20' (sidereal, as the yogas, also with
/// tropical signs).
pub fn yogi_point(chart: &Chart) -> f64 {
    use crate::chart::Body;
    let (sun, moon) = (chart.nak_lon(Body::Planet(Planet::Sun)), chart.nak_lon(Body::Planet(Planet::Moon)));
    crate::norm360(sun + moon + 93.0 + 20.0 / 60.0)
}

/// Yogi (lord of the yogi point's nakshatra), duplicate yogi (lord of its
/// sign) and avayogi (lord of the nakshatra 6 after it, i.e. the avayoga
/// point 186°40' further), as in the yoga table
/// (`Panchanga_YogaTable.png`).
pub fn yogi_avayogi(chart: &Chart) -> (Planet, Planet, Planet) {
    let point = yogi_point(chart);
    let n = (point / (360.0 / 27.0)).floor() as usize % 27;
    (VIMSHOTTARI_ORDER[n % 9], Rasi::of(point).lord(), VIMSHOTTARI_ORDER[(n + 5) % 9])
}

/// Lord ("yogi planet") of yoga `y` (0 = Vishkambha): the lord of the yoga's
/// nakshatra, Pushya for Vishkambha onwards (`Panchanga_YogaTable.png`).
pub fn yoga_lord(y: usize) -> Planet {
    VIMSHOTTARI_ORDER[(y + 7) % 9]
}

pub fn panchanga(chart: &Chart) -> Result<Panchanga, String> {
    // Sidereal: the nakshatra and yoga (the tithi and karana are the same in
    // either zodiac).
    use crate::chart::Body;
    let (sun, moon) = (chart.nak_lon(Body::Planet(Planet::Sun)), chart.nak_lon(Body::Planet(Planet::Moon)));
    let e = elongation(sun, moon);

    let t = (e / 12.0).floor() as usize; // 0..29
    let tithi_name = match t {
        14 => "Pournimasya".to_string(),
        29 => "Amavasya".to_string(),
        _ => format!("{} {}", if t < 15 { "Sukla" } else { "Krishna" }, TITHIS[t % 15]),
    };
    let tithi = Limb { name: tithi_name, lord: tithi_lord(t), left: 1.0 - (e / 12.0).fract() };

    let n = NakshatraInfo::of(moon);
    let nakshatra = Limb { name: n.name().to_string(), lord: n.lord(), left: 1.0 - n.fraction };

    let span = 360.0 / 27.0;
    let sum = crate::norm360(sun + moon);
    let y = (sum / span).floor() as usize % 27;
    let yoga = Limb { name: YOGAS[y].into(), lord: yoga_lord(y), left: 1.0 - (sum / span).fract() };

    let k = (e / 6.0).floor() as usize;
    let (kname, klord) = karana_of(k);
    let karana = Limb { name: kname.into(), lord: klord, left: 1.0 - (e / 6.0).fract() };

    let (month, month_start) = lunar_month(chart)?;
    let year = samvatsara(chart, month_start)?;

    let hora_lord = crate::shadbala::birth_hora_lord(chart);

    let lst = (ephemeris::sidereal_time(chart.jd_ut) + chart.birth.longitude / 15.0).rem_euclid(24.0);
    Ok(Panchanga {
        year,
        month,
        tithi,
        weekday: chart.vedic_weekday(),
        nakshatra,
        yoga,
        karana,
        hora_lord,
        sunrise: chart.sunrise,
        sunset: chart.sunset,
        janma_ghatis: chart.sunrise.map(|sr| (chart.jd_ut - sr) * 60.0),
        ayanamsa: ephemeris::mean_ayanamsa_value(chart.jd_ut, chart.settings.ayanamsa),
        sidereal_time: lst,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use Planet::*;

    /// Yogi planets of the 27 yogas, from the yoga table.
    #[test]
    fn yoga_table() {
        #[rustfmt::skip]
        let yogi = [
            Saturn, Mercury, Ketu, Venus, Sun, Moon, Mars, Rahu, Jupiter,
            Saturn, Mercury, Ketu, Venus, Sun, Moon, Mars, Rahu, Jupiter,
            Saturn, Mercury, Ketu, Venus, Sun, Moon, Mars, Rahu, Jupiter,
        ];
        for (y, p) in yogi.iter().enumerate() {
            assert_eq!(yoga_lord(y), *p, "{}", YOGAS[y]);
        }
    }

    /// Both halves of every tithi, from the Shukla and Krishna karana tables.
    #[test]
    fn karana_tables() {
        #[rustfmt::skip]
        let shukla = [
            (Ketu, Sun), (Moon, Mars), (Mercury, Jupiter), (Venus, Saturn), (Sun, Moon),
            (Mars, Mercury), (Jupiter, Venus), (Saturn, Sun), (Moon, Mars), (Mercury, Jupiter),
            (Venus, Saturn), (Sun, Moon), (Mars, Mercury), (Jupiter, Venus), (Saturn, Sun),
        ];
        #[rustfmt::skip]
        let krishna = [
            (Moon, Mars), (Mercury, Jupiter), (Venus, Saturn), (Sun, Moon), (Mars, Mercury),
            (Jupiter, Venus), (Saturn, Sun), (Moon, Mars), (Mercury, Jupiter), (Venus, Saturn),
            (Sun, Moon), (Mars, Mercury), (Jupiter, Venus), (Saturn, Rahu), (Ketu, Rahu),
        ];
        for (t, (first, second)) in shukla.iter().chain(krishna.iter()).enumerate() {
            assert_eq!((karana_of(2 * t).1, karana_of(2 * t + 1).1), (*first, *second), "tithi {}", t + 1);
        }
        assert_eq!(karana_of(0).0, "Kimstughna");
        assert_eq!((karana_of(57).0, karana_of(58).0, karana_of(59).0), ("Sakuna", "Chatushpada", "Naga"));
    }

    /// The avayogi of every yoga in the yoga table: 5 places after the yogi in
    /// the Vimshottari order.
    #[test]
    fn avayogi_table() {
        #[rustfmt::skip]
        let avayogi = [Moon, Mars, Rahu, Jupiter, Saturn, Mercury, Ketu, Venus, Sun];
        for y in 0..27 {
            let yogi = VIMSHOTTARI_ORDER.iter().position(|p| *p == yoga_lord(y)).unwrap();
            assert_eq!(VIMSHOTTARI_ORDER[(yogi + 5) % 9], avayogi[y % 9], "{}", YOGAS[y]);
        }
    }

    #[test]
    fn dagdha_rashis_table() {
        let names = |t| dagdha_rashis(t).iter().map(|r| r.name()).collect::<Vec<_>>().join(", ");
        assert_eq!(names(0), "Libra, Capricorn");
        assert_eq!(names(22), "Gemini, Virgo"); // Krishna Ashtami (Blair)
        assert_eq!(names(13), "Pisces, Gemini, Virgo, Sagittarius");
        assert_eq!(names(10), "Sagittarius, Pisces"); // Ekadasi
        assert_eq!(names(26), "Libra, Capricorn"); // Krishna Dwadasi
        assert_eq!(names(28), "Pisces, Gemini, Virgo, Sagittarius");
        assert_eq!((names(14), names(29)), (String::new(), String::new()));
    }
}
