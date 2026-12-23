//! Special lagnas (chapter 5) and upagrahas (chapter 4). Vighati, Varnada and
//! Pranapada lagnas follow Jagannatha Hora, checked against Sarajit Poddar's
//! *The Special Lagnas* (ISJ Book 16); see [`longitude`].

use crate::chart::{Chart, GulikaMaandi};
use crate::nakshatra::NakshatraInfo;
use crate::norm360;
use crate::types::Planet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpecialPoint {
    BhavaLagna,
    HoraLagna,
    GhatiLagna,
    VighatiLagna,
    VarnadaLagna,
    SreeLagna,
    PranapadaLagna,
    Dhuma,
    Vyatipata,
    Parivesha,
    Indrachapa,
    Upaketu,
    Kaala,
    Mrityu,
    ArthaPrahara,
    YamaGhantaka,
    Gulika,
    Maandi,
}

impl SpecialPoint {
    /// In Jagannatha Hora's order.
    pub const LAGNAS: [SpecialPoint; 7] = [
        SpecialPoint::BhavaLagna,
        SpecialPoint::HoraLagna,
        SpecialPoint::GhatiLagna,
        SpecialPoint::VighatiLagna,
        SpecialPoint::VarnadaLagna,
        SpecialPoint::SreeLagna,
        SpecialPoint::PranapadaLagna,
    ];
    pub const UPAGRAHAS: [SpecialPoint; 11] = [
        SpecialPoint::Dhuma,
        SpecialPoint::Vyatipata,
        SpecialPoint::Parivesha,
        SpecialPoint::Indrachapa,
        SpecialPoint::Upaketu,
        SpecialPoint::Kaala,
        SpecialPoint::Mrityu,
        SpecialPoint::ArthaPrahara,
        SpecialPoint::YamaGhantaka,
        SpecialPoint::Gulika,
        SpecialPoint::Maandi,
    ];

    pub fn abbr(self) -> &'static str {
        use SpecialPoint::*;
        match self {
            BhavaLagna => "BL",
            HoraLagna => "HL",
            GhatiLagna => "GL",
            VighatiLagna => "ViL",
            VarnadaLagna => "VL",
            SreeLagna => "SL",
            PranapadaLagna => "PP",
            Dhuma => "Dh",
            Vyatipata => "Vy",
            Parivesha => "Pa",
            Indrachapa => "In",
            Upaketu => "Up",
            Kaala => "Ka",
            Mrityu => "Mr",
            ArthaPrahara => "AP",
            YamaGhantaka => "YG",
            Gulika => "Gk",
            Maandi => "Md",
        }
    }

    pub fn name(self) -> &'static str {
        use SpecialPoint::*;
        match self {
            BhavaLagna => "Bhava Lagna",
            HoraLagna => "Hora Lagna",
            GhatiLagna => "Ghati Lagna",
            VighatiLagna => "Vighati Lagna",
            VarnadaLagna => "Varnada Lagna",
            SreeLagna => "Sree Lagna",
            PranapadaLagna => "Pranapada Lagna",
            Dhuma => "Dhuma",
            Vyatipata => "Vyatipata",
            Parivesha => "Parivesha",
            Indrachapa => "Indrachapa",
            Upaketu => "Upaketu",
            Kaala => "Kaala",
            Mrityu => "Mrityu",
            ArthaPrahara => "Artha Prahara",
            YamaGhantaka => "Yama Ghantaka",
            Gulika => "Gulika",
            Maandi => "Maandi",
        }
    }
}

/// Sun's longitude at sunrise and minutes elapsed since sunrise.
fn since_sunrise(chart: &Chart) -> Option<(f64, f64)> {
    let sr = chart.sunrise?;
    let sun = chart.settings.planet(sr, Planet::Sun).ok()?;
    Some((sun.longitude, (chart.jd_ut - sr) * 1440.0))
}

/// Longitude of a special point, or `None` if sunrise could not be computed
/// (polar regions).
pub fn longitude(chart: &Chart, sp: SpecialPoint) -> Option<f64> {
    use SpecialPoint::*;
    let sun = chart.pos(Planet::Sun).lon;
    let dhuma = norm360(sun + 133.0 + 20.0 / 60.0);
    let vyatipata = norm360(360.0 - dhuma);
    let parivesha = norm360(vyatipata + 180.0);
    let indrachapa = norm360(360.0 - parivesha);
    Some(match sp {
        // BL moves 1 rasi per 2 hours, HL 1 rasi per hour, GL 1 rasi per ghati (24 min).
        BhavaLagna => {
            let (s, m) = since_sunrise(chart)?;
            norm360(s + m / 4.0)
        }
        HoraLagna => {
            let (s, m) = since_sunrise(chart)?;
            norm360(s + m / 2.0)
        }
        GhatiLagna => {
            let (s, m) = since_sunrise(chart)?;
            norm360(s + m * 5.0 / 4.0)
        }
        // Vighati and Pranapada both move 1 rasi per 15 vighatis (6 min), as
        // in JH: Vighati from the Sun at sunrise, Pranapada from the Sun at
        // birth (BPHS 3.71-74). Poddar's Vighati moves 1 rasi per vighati
        // and his Pranapada starts from the Sun at sunrise, with a day-length
        // adjustment; JH uses none of these. Seven charts agree to 1" once
        // JH's sunrise, 1-2 s off ours, is allowed for, with the Sun in
        // movable, fixed (Jobs, Trump) and dual signs (Loveless, Russia
        // Ancient): only Pranapada takes the trikona correction.
        VighatiLagna => {
            let (s, m) = since_sunrise(chart)?;
            norm360(s + m * 5.0)
        }
        PranapadaLagna => {
            let (_, m) = since_sunrise(chart)?;
            // Sun in a fixed sign: +240°, dual: +120° (trines of a movable sign).
            let trikona = [0.0, 240.0, 120.0][(sun / 30.0) as usize % 3];
            norm360(sun + m * 5.0 + trikona)
        }
        VarnadaLagna => varnada(chart.lagna, longitude(chart, HoraLagna)?),
        SreeLagna => {
            // The Moon's place within its 13°20' part in the chart's zodiac:
            // with tropical signs JH takes the tropical Moon (Blair: 15 Li
            // 12' 20.61").
            let n = NakshatraInfo::of(chart.pos(Planet::Moon).lon);
            norm360(chart.lagna + n.fraction * 360.0)
        }
        Dhuma => dhuma,
        Vyatipata => vyatipata,
        Parivesha => parivesha,
        Indrachapa => indrachapa,
        Upaketu => norm360(indrachapa + 16.0 + 40.0 / 60.0),
        Kaala => kaala_type(chart, Planet::Sun, true)?,
        Mrityu => kaala_type(chart, Planet::Mars, true)?,
        ArthaPrahara => kaala_type(chart, Planet::Mercury, true)?,
        YamaGhantaka => kaala_type(chart, Planet::Jupiter, true)?,
        Gulika => kaala_type(chart, Planet::Saturn, chart.settings.gulika_maandi == GulikaMaandi::Book)?,
        Maandi => kaala_type(chart, Planet::Saturn, chart.settings.gulika_maandi == GulikaMaandi::Jh)?,
    })
}

/// Bhrigu Bindu: midway from Rahu forward to the Moon, as in JH (which can
/// differ from the shorter-arc midpoint by 180°: Trump, Russia Ancient).
pub fn bhrigu_bindu(chart: &Chart) -> f64 {
    let rahu = chart.pos(Planet::Rahu).lon;
    norm360(rahu + norm360(chart.pos(Planet::Moon).lon - rahu) / 2.0)
}

/// Varnada lagna from the lagna and hora lagna (BPHS 5.10-13½, as Raman and
/// Rath read it, and as JH computes it). Each is counted in signs, from Aries
/// if odd, backwards from Pisces if even. The counts are added when both
/// signs are odd or both even, else the smaller is taken from the larger.
/// The result is counted from Aries if the lagna is odd, backwards from
/// Pisces if even. JH keeps the lagna's degree within the sign.
///
/// Poddar recommends counting with longitudes and choosing the direction
/// from the result instead: that matches JH in only 2 of 6 charts.
pub fn varnada(lagna: f64, hora_lagna: f64) -> f64 {
    let sign = |lon: f64| (lon / 30.0) as i32 % 12;
    let odd = |s: i32| s % 2 == 0;
    let count = |s: i32| if odd(s) { s + 1 } else { 12 - s };
    let (l, h) = (sign(lagna), sign(hora_lagna));
    let n = if odd(l) == odd(h) { count(l) + count(h) } else { (count(l) - count(h)).abs() };
    let s = if odd(l) { n - 1 } else { 12 - n }.rem_euclid(12);
    s as f64 * 30.0 + lagna.rem_euclid(30.0)
}

/// The varnadas of the twelve houses (VL, V2 … V12): the varnada of house
/// `k` takes the `k`th sign from the lagna and the `k`th from the hora lagna
/// in [`varnada`], as JH does; each keeps the lagna's degree.
pub fn varnadas(lagna: f64, hora_lagna: f64) -> [f64; 12] {
    std::array::from_fn(|k| varnada(norm360(lagna + 30.0 * k as f64), norm360(hora_lagna + 30.0 * k as f64)))
}

/// The varnadas in D-`n`, from the lagna and hora lagna of D-`n` (JH's
/// navamsa column of V2 … V12), as longitudes in D-`n`; with the hora lagna
/// there (None in polar regions).
pub fn varga_varnadas(chart: &Chart, n: u32) -> Option<([f64; 12], f64)> {
    let in_varga = |lon: f64| crate::varga::varga_rasi(lon, n).0 as f64 * 30.0 + crate::varga::varga_degree(lon, n);
    let hl = in_varga(longitude(chart, SpecialPoint::HoraLagna)?);
    Some((varnadas(in_varga(chart.lagna), hl), hl))
}

/// A special point's place in D-`n` (sign × 30 + degree). The Varnada lagna
/// of D-`n` comes from the lagna and hora lagna of D-`n`, as in JH (Merkel's
/// D-9: Ge, where the D-1 Varnada lagna would fall in Li); the others are
/// their D-1 longitudes taken to D-`n`.
pub fn varga_longitude(chart: &Chart, sp: SpecialPoint, n: u32) -> Option<f64> {
    if sp == SpecialPoint::VarnadaLagna && n != 1 {
        return varga_varnadas(chart, n).map(|(vs, _)| vs[0]);
    }
    let lon = longitude(chart, sp)?;
    Some(crate::varga::varga_rasi(lon, n).0 as f64 * 30.0 + crate::varga::varga_degree(lon, n))
}

/// The sidereal longitude, for its nakshatra, of a special point in D-`n`:
/// a varga's Varnada lagna keeps that varga lagna's place in its sign.
pub fn varga_nak_point(chart: &Chart, sp: SpecialPoint, n: u32) -> Option<f64> {
    if sp == SpecialPoint::VarnadaLagna && n != 1 {
        let vl = varga_longitude(chart, sp, n)?;
        let deg = chart.nak_varga_lon(crate::chart::Body::Lagna, n).rem_euclid(30.0);
        return Some((vl / 30.0).floor() * 30.0 + deg);
    }
    Some(chart.nak_point(longitude(chart, sp)?, n))
}

/// Label of the varnada of house `k` (1-12): VL, V2 … V12.
pub fn varnada_label(k: usize) -> String {
    if k == 1 {
        "VL".into()
    } else {
        format!("V{k}")
    }
}

/// Kaala, Mrityu, Artha Prahara, Yama Ghantaka (middle of the ruling planet's
/// part), Gulika and Maandi (start or middle of Saturn's part, see
/// [`GulikaMaandi`]), section 4.3.
fn kaala_type(chart: &Chart, ruler: Planet, middle: bool) -> Option<f64> {
    let (sr, ss, nsr) = (chart.sunrise?, chart.sunset?, chart.next_sunrise?);
    let day = chart.is_day_birth();
    let (start, end) = if day { (sr, ss) } else { (ss, nsr) };
    let part_len = (end - start) / 8.0;
    let weekday = chart.vedic_weekday(); // 0 = Sunday, same order as Planet::SEVEN
                                         // First part: weekday lord by day, 5th planet from it by night.
    let first = if day { weekday } else { (weekday + 4) % 7 };
    // Parts follow weekday order; the part after Saturn's has no lord, then Sun.
    let mut lord = first;
    let mut part = None;
    for i in 0..8 {
        if lord == ruler.idx() {
            part = Some(i);
            break;
        }
        lord = if lord == 6 {
            7
        } else if lord == 7 {
            0
        } else {
            lord + 1
        };
    }
    let part = part?;
    let t = start + part_len * (part as f64 + if middle { 0.5 } else { 0.0 });
    let (asc, _) = chart.settings.ascendant(t, chart.birth.latitude, chart.birth.longitude);
    Some(asc)
}

#[cfg(test)]
mod tests {
    use crate::norm360;

    /// JH's Varnada lagnas: (lagna, hora lagna, varnada). Merkel, Blair,
    /// Parton, Blair's TP 2001 and 2026 and his 2026 Varshaphala.
    #[test]
    fn varnada_vs_jh() {
        let dms = |s: u32, d: f64, m: f64, sec: f64| s as f64 * 30.0 + d + m / 60.0 + sec / 3600.0;
        let cases = [
            (dms(7, 22.0, 7.0, 43.66), dms(4, 18.0, 34.0, 11.32), dms(0, 22.0, 7.0, 43.66)),
            (dms(1, 11.0, 39.0, 37.05), dms(1, 14.0, 13.0, 46.39), dms(2, 11.0, 39.0, 37.05)),
            (dms(4, 21.0, 36.0, 39.73), dms(10, 24.0, 33.0, 57.44), dms(3, 21.0, 36.0, 39.73)),
            (dms(1, 20.0, 25.0, 13.16), dms(1, 24.0, 12.0, 56.49), dms(2, 20.0, 25.0, 13.16)),
            (dms(4, 15.0, 37.0, 26.69), dms(9, 15.0, 37.0, 57.72), dms(1, 15.0, 37.0, 26.69)),
            (dms(7, 16.0, 54.0, 2.56), dms(6, 18.0, 41.0, 20.74), dms(10, 16.0, 54.0, 2.56)),
        ];
        for (l, h, v) in cases {
            assert!((super::varnada(l, h) - v).abs() < 1e-9, "{l} {h}: {} != {v}", super::varnada(l, h));
        }
    }

    /// JH's VL, V2 … V12 signs (Aries = 0) from the lagna and hora lagna
    /// signs: Merkel, Blair, Loveless (research VarnadasCheck.txt) in D-1,
    /// then the same in D-9 (JH's navamsa column).
    #[test]
    fn varnadas_vs_jh() {
        let cases: [(i32, i32, [i32; 12]); 6] = [
            (7, 4, [0, 1, 8, 5, 4, 1, 0, 1, 4, 5, 8, 1]),
            (1, 1, [2, 5, 6, 9, 10, 1, 2, 5, 6, 9, 10, 1]),
            (7, 4, [0, 1, 8, 5, 4, 1, 0, 1, 4, 5, 8, 1]),
            (9, 5, [2, 5, 6, 9, 10, 1, 2, 5, 6, 9, 10, 1]),
            (0, 1, [9, 4, 5, 8, 1, 0, 1, 8, 5, 4, 9, 0]),
            (3, 8, [0, 1, 8, 5, 8, 1, 0, 1, 8, 5, 8, 1]),
        ];
        for (l, h, want) in cases {
            let got = super::varnadas(l as f64 * 30.0 + 12.5, h as f64 * 30.0 + 7.25);
            let signs: Vec<i32> = got.iter().map(|v| (v / 30.0) as i32).collect();
            assert_eq!(signs, want, "lagna {l}, hora lagna {h}");
            assert!(got.iter().all(|v| (v.rem_euclid(30.0) - 12.5).abs() < 1e-9));
        }
    }

    #[test]
    fn book_hora_ghati_examples() {
        // Example 8/9: 766 minutes after sunrise, Sun at 294°17'.
        let s = 294.0 + 17.0 / 60.0;
        let hl = norm360(s + 766.0 / 2.0);
        let gl = norm360(s + 766.0 * 5.0 / 4.0);
        assert!((hl - (317.0 + 17.0 / 60.0)).abs() < 1e-9);
        assert!((gl - (171.0 + 47.0 / 60.0)).abs() < 1e-9);
    }
}
