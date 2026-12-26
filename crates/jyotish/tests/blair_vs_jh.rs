//! Regression test against Jagannatha Hora's output for Tony Blair
//! (6 May 1953, 06:10 BST, Edinburgh).
//!
//! Sources (JH screenshots and exports, kept outside the repo): `Blair_D60.png` (D-60 longitudes to 0.01", which pin
//! down the D-1 longitudes to ~0.0002"), `ref_vim_*.png` and `ref_nara_*.png`.

use jyotish::ashtakavarga::Ashtakavarga;
use jyotish::avastha::AgeAvastha;
use jyotish::chart::Body;
use jyotish::dasa::{vimshottari::Vimshottari, DasaSystem};
use jyotish::dignity::dignity;
use jyotish::functional::functional_nature;
use jyotish::karaka::{chara_karakas, karaka_of};
use jyotish::nakshatra::{sub_lords, NakshatraInfo};
use jyotish::*;

fn chart() -> Chart {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/TonyBlair.jhd");
    let birth = fileio::load(&path).unwrap();
    Chart::compute(&birth, Settings::default()).unwrap()
}

fn d60(sign: u8, d: u32, m: u32, s: f64) -> (Rasi, f64) {
    (Rasi(sign), d as f64 + m as f64 / 60.0 + s / 3600.0)
}

#[test]
fn ayanamsa_and_d60_positions() {
    let c = chart();
    assert!(ephemeris::using_data_files(c.jd_ut), "Swiss Ephemeris .se1 files not found");
    assert_eq!(fmt_dms(c.ayanamsa), "23:12:32");
    // JH "D-60 (Trd)" longitudes. 1" in D-60 is 1/60" in D-1.
    #[rustfmt::skip]
    let expected: [(Body, (Rasi, f64), f64); 13] = [
        (Body::Lagna, d60(0, 9, 37, 2.79), 1.0),
        (Body::Planet(Planet::Sun), d60(8, 9, 57, 56.58), 1.0),
        (Body::Planet(Planet::Moon), d60(9, 17, 6, 47.65), 1.0),
        (Body::Planet(Planet::Mars), d60(9, 14, 49, 36.18), 1.0),
        (Body::Planet(Planet::Mercury), d60(6, 10, 47, 51.31), 1.0),
        (Body::Planet(Planet::Jupiter), d60(0, 29, 34, 22.43), 1.0),
        (Body::Planet(Planet::Venus), d60(6, 18, 53, 24.04), 1.0),
        (Body::Planet(Planet::Saturn), d60(3, 8, 21, 11.48), 1.0),
        (Body::Planet(Planet::Rahu), d60(1, 14, 23, 19.95), 1.0),
        (Body::Planet(Planet::Ketu), d60(7, 14, 23, 19.95), 1.0),
        // Outer planets differ by up to 0.05" in D-1 (JH ships an older ephemeris).
        (Body::Planet(Planet::Uranus), d60(10, 4, 25, 54.08), 4.0),
        (Body::Planet(Planet::Neptune), d60(2, 11, 32, 25.77), 1.0),
        (Body::Planet(Planet::Pluto), d60(10, 5, 28, 24.09), 2.0),
    ];
    for (b, (rasi, deg), tol) in expected {
        let lon = c.lon(b);
        assert_eq!(varga::varga_rasi(lon, 60), rasi, "{b:?} D-60 rasi");
        let d = (varga::varga_degree(lon, 60) - deg).abs() * 3600.0;
        assert!(d <= tol, "{b:?}: D-60 off by {d:.2}\" ({:.4}\" in D-1)", d / 60.0);
    }
    for p in [Planet::Saturn, Planet::Neptune] {
        assert!(c.pos(p).retrograde(), "{p} should be retrograde");
    }
}

/// Special lagnas, Gulika and Maandi from the same D-60 table. Sree Lagna is
/// exact; the sunrise-based points differ because JH's sunrise is ~2 s earlier.
#[test]
fn special_points_d60() {
    use jyotish::special::{self, SpecialPoint};
    let c = chart();
    #[rustfmt::skip]
    let expected = [
        (SpecialPoint::SreeLagna, d60(10, 21, 40, 29.40), 0.06),
        (SpecialPoint::Gulika, d60(0, 20, 56, 10.35), 0.5),
        (SpecialPoint::Maandi, d60(7, 25, 47, 8.64), 0.5),
        (SpecialPoint::BhavaLagna, d60(7, 10, 58, 41.85), 0.75),
        (SpecialPoint::HoraLagna, d60(5, 13, 46, 23.19), 1.25),
        (SpecialPoint::GhatiLagna, d60(0, 22, 9, 27.20), 3.0),
    ];
    for (sp, (rasi, deg), tol_d1_arcmin) in expected {
        let lon = special::longitude(&c, sp).unwrap();
        assert_eq!(varga::varga_rasi(lon, 60), rasi, "{} D-60 rasi", sp.name());
        let d1_arcmin = (varga::varga_degree(lon, 60) - deg).abs() * 60.0 / 60.0;
        assert!(d1_arcmin <= tol_d1_arcmin, "{}: {d1_arcmin:.3}' in D-1", sp.name());
    }
}

/// The table columns against JH, but the functional nature, which follows
/// `functional_natures.txt` (Rahu with the Moon, Ketu in its sign).
#[test]
#[allow(clippy::type_complexity)]
fn table_columns() {
    let c = chart();
    let k8 = chara_karakas(&c, true);
    let k7 = chara_karakas(&c, false);
    let av = Ashtakavarga::compute(|p| c.rasi(p), c.lagna_rasi());
    // planet, nakshatra, pada, nama, star/sub/subsub, dignity, age avastha, K8, K7, functional nature, In
    #[rustfmt::skip]
    let rows: [(Planet, &str, usize, &str, &str, &str, &str, &str, &str, &str, &str); 9] = [
        (Planet::Sun, "Bharani", 3, "Lay", "Ve/Sa/Sa", "Exalt.", "Old", "AmK", "AmK", "Benefic", "12/4/1"),
        (Planet::Moon, "Shravana", 3, "Khe", "Mo/Me/Ve", "Enemy", "Youth.", "MK", "MK", "Malefic", "9/1/10"),
        (Planet::Mars, "Rohini", 1, "Oh", "Mo/Mo/Ra", "Frnd.", "Old", "PuK", "PiK", "Neutral", "1/5/2"),
        (Planet::Mercury, "Ashwini", 1, "Chu", "Ke/Su/Ra", "Frnd.", "Infant", "DK", "DK", "Benefic", "12/4/1"),
        (Planet::Jupiter, "Krittika", 3, "Oo", "Su/Me/Mo", "Neutr.", "Dead", "GK", "GK", "Malefic", "1/5/2"),
        (Planet::Venus, "Revati", 2, "Doh", "Me/Su/Ju", "Exalt.", "Youth.", "BK", "BK", "Neutral", "11/3/12"),
        (Planet::Saturn, "Chitra", 2, "Poh", "Ma/Sa/Mo", "Neutr.", "Infant", "AK", "AK", "Benefic", "5/9/6"),
        (Planet::Rahu, "Shravana", 2, "Khu", "Mo/Ju/Sa", "Neutr.", "Adoles.", "PiK", "", "Malefic", "9/1/10"),
        (Planet::Ketu, "Pushya", 4, "Dah", "Sa/Ra/Ve", "Neutr.", "Adoles.", "", "", "Malefic", "3/7/4"),
    ];
    let lagna = c.lagna_rasi();
    let moon = c.rasi(Planet::Moon);
    let sun = c.rasi(Planet::Sun);
    for (p, nak, pada, nama, lords, dig, age, k8l, k7l, func, inn) in rows {
        let lonp = c.pos(p).lon;
        let n = NakshatraInfo::of(lonp);
        assert_eq!(n.name(), nak, "{p} nakshatra");
        assert_eq!(n.pada, pada, "{p} pada");
        assert_eq!(n.syllable(), nama, "{p} nama");
        let (a, b, cc) = sub_lords(lonp);
        assert_eq!(format!("{a}/{b}/{cc}"), lords, "{p} lords");
        assert_eq!(dignity(p, lonp, |q| c.rasi(q)).unwrap().label(), dig, "{p} dignity");
        assert_eq!(AgeAvastha::of(lonp).label(), age, "{p} avastha");
        assert_eq!(karaka_of(&k8, p).map(|k| k.abbr8()).unwrap_or(""), k8l, "{p} K8");
        let k7label = karaka_of(&k7, p).map(|k| if k.abbr8() == "PuK" { "PiK" } else { k.abbr8() });
        assert_eq!(k7label.unwrap_or(""), k7l, "{p} K7");
        assert_eq!(functional_nature(p, lagna, |q| c.rasi(q)).unwrap().label(), func, "{p} functional");
        let r = c.rasi(p);
        assert_eq!(format!("{}/{}/{}", lagna.count_to(r), moon.count_to(r), sun.count_to(r)), inn, "{p} In");
    }
    // AV column: bindus in the planet's own bhinnashtakavarga.
    for (p, want) in [
        (Planet::Sun, 3),
        (Planet::Moon, 6),
        (Planet::Mars, 3),
        (Planet::Mercury, 5),
        (Planet::Jupiter, 6),
        (Planet::Venus, 6),
        (Planet::Saturn, 3),
    ] {
        assert_eq!(av.own_bindus(p, c.rasi(p)), Some(want), "{p} AV");
    }
}

#[test]
fn navamsa_and_drekkana() {
    let c = chart();
    let d9 = |b: Body| c.varga_rasi(b, 9).short();
    assert_eq!(d9(Body::Lagna), "Ari");
    assert_eq!(d9(Body::Planet(Planet::Mars)), "Ari");
    assert_eq!(d9(Body::Planet(Planet::Moon)), "Gem");
    assert_eq!(d9(Body::Planet(Planet::Jupiter)), "Aqu");
    assert_eq!(d9(Body::Planet(Planet::Venus)), "Cap");
    assert_eq!(d9(Body::Planet(Planet::Sun)), "Lib");
    assert_eq!(d9(Body::Planet(Planet::Saturn)), "Vir");
    assert_eq!(d9(Body::Planet(Planet::Rahu)), "Tau");
    assert_eq!(d9(Body::Planet(Planet::Ketu)), "Sco");
    assert_eq!(fmt_dm(varga::varga_degree(c.lagna, 9)), "14:56");
    let d3 = |b: Body| c.varga_rasi(b, 3).short();
    assert_eq!(d3(Body::Lagna), "Vir");
    assert_eq!(d3(Body::Planet(Planet::Sun)), "Sag");
    assert_eq!(d3(Body::Planet(Planet::Mercury)), "Ari");
    assert_eq!(d3(Body::Planet(Planet::Venus)), "Sco");
    // Time window during which the D-9 lagna stays in Aries (the mockup's
    // 06:05:31-06:14:34 came from a slightly wrong lagna).
    let (a, b) = c.varga_lagna_window(9);
    assert!(a < c.jd_ut && c.jd_ut < b);
    assert_eq!(c.at_jd(a + 1e-6).unwrap().varga_rasi(Body::Lagna, 9), Rasi(0));
    assert_ne!(c.at_jd(a - 2e-5).unwrap().varga_rasi(Body::Lagna, 9), Rasi(0));
    assert_ne!(c.at_jd(b + 2e-5).unwrap().varga_rasi(Body::Lagna, 9), Rasi(0));
}

/// Vimshottari dasa from JH (`ref_vim_1.png`, `ref_vim_2.png`).
#[test]
fn vimshottari_dates() {
    let c = chart();
    let v = Vimshottari::from_moon(&c, 0);
    #[rustfmt::skip]
    let mds: [(&str, Ymdhms); 10] = [
        ("Mo", (1947, 2, 17, 14, 2, 5)), ("Ma", (1957, 2, 17, 3, 33, 43)), ("Ra", (1964, 2, 17, 22, 37, 52)),
        ("Ju", (1982, 2, 17, 13, 22, 50)), ("Sa", (1998, 2, 17, 15, 49, 27)), ("Me", (2017, 2, 17, 12, 43, 34)),
        ("Ke", (2034, 2, 17, 21, 19, 22)), ("Ve", (2041, 2, 17, 16, 23, 31)), ("Su", (2061, 2, 17, 19, 26, 48)),
        ("end", (2067, 2, 18, 8, 21, 47)),
    ];
    let ours = v.mahadasas();
    // Dates are in local time (UT+1); allow 5 s for the remaining ~0.0005" of Moon.
    const TOL_S: f64 = 5.0;
    for (i, (label, t)) in mds.iter().enumerate() {
        let (start, ours_label) = if i < 9 { (ours[i].start, ours[i].label()) } else { (ours[8].end, "end".into()) };
        assert_eq!(ours_label, *label, "MD #{i}");
        let diff = (start - jh_local(*t)) * 86400.0;
        assert!(diff.abs() <= TOL_S, "MD {label}: {diff:.1} s");
    }
    #[rustfmt::skip]
    let ads: [(&str, Ymdhms); 9] = [
        ("Me", (2017, 2, 17, 12, 43, 34)), ("Ke", (2019, 7, 17, 4, 32, 38)), ("Ve", (2020, 7, 13, 9, 38, 44)),
        ("Su", (2023, 5, 14, 7, 4, 42)), ("Mo", (2024, 3, 19, 18, 18, 29)), ("Ma", (2025, 8, 19, 5, 1, 28)),
        ("Ra", (2026, 8, 16, 10, 7, 33)), ("Ju", (2029, 3, 4, 19, 48, 55)), ("Sa", (2031, 6, 10, 17, 45, 42)),
    ];
    let me = v.subdivide(&ours[5]);
    for (i, (label, t)) in ads.iter().enumerate() {
        assert_eq!(me[i].label(), format!("Me-{label}"), "AD #{i}");
        let diff = (me[i].start - jh_local(*t)) * 86400.0;
        assert!(diff.abs() <= TOL_S, "AD {label}: {diff:.1} s");
    }
}

/// Local date and time as `(year, month, day, hour, minute, second)`.
type Ymdhms = (i32, u32, u32, u32, u32, u32);

/// JH local date-time (birth zone incl. DST, UT+1) → Julian day UT.
fn jh_local((y, m, d, h, mi, s): Ymdhms) -> f64 {
    time::julday(y, m, d, h as f64 + mi as f64 / 60.0 + s as f64 / 3600.0) - 1.0 / 24.0
}

/// Narayana dasa of D-1 from JH (`ref_nara_1.png`, `ref_nara_2.png`).
#[test]
fn narayana_dasa_dates() {
    use jyotish::dasa::narayana::Narayana;
    let c = chart();
    let n = Narayana::new(&c, 1);
    #[rustfmt::skip]
    let mds: [(&str, Ymdhms); 24] = [
        ("Tau", (1953, 5, 6, 6, 10, 0)), ("Sag", (1964, 5, 6, 1, 50, 48)), ("Can", (1969, 5, 6, 8, 36, 38)),
        ("Aqu", (1975, 5, 6, 21, 31, 37)), ("Vir", (1976, 5, 6, 3, 40, 47)), ("Ari", (1981, 5, 6, 10, 26, 36)),
        ("Sco", (1982, 5, 6, 16, 35, 46)), ("Gem", (1988, 5, 6, 5, 30, 45)), ("Cap", (1998, 5, 6, 19, 2, 23)),
        ("Leo", (2002, 5, 6, 19, 39, 3)), ("Pis", (2007, 5, 7, 2, 24, 52)), ("Lib", (2017, 5, 6, 15, 56, 30)),
        ("Tau", (2023, 5, 7, 4, 51, 29)), ("Sag", (2024, 5, 6, 11, 0, 39)), ("Can", (2031, 5, 7, 6, 4, 48)),
        ("Aqu", (2037, 5, 6, 18, 59, 47)), ("Vir", (2048, 5, 6, 14, 40, 36)), ("Ari", (2055, 5, 7, 9, 44, 45)),
        ("Sco", (2066, 5, 7, 5, 25, 33)), ("Gem", (2072, 5, 6, 18, 20, 32)), ("Cap", (2074, 5, 7, 6, 38, 52)),
        ("Leo", (2082, 5, 7, 7, 52, 11)), ("Pis", (2089, 5, 7, 2, 56, 20)), ("Lib", (2091, 5, 7, 15, 14, 39)),
    ];
    let ours = n.mahadasas();
    for (i, (label, (y, m, d, h, mi, s))) in mds.iter().enumerate() {
        assert_eq!(ours[i].label(), *label, "MD #{i}");
        let diff = (ours[i].start - jh_local((*y, *m, *d, *h, *mi, *s))) * 86400.0;
        assert!(diff.abs() <= 2.0, "MD #{i} {label}: {diff:.1} s");
    }
    // Last MD ends 2097-05-07 04:09:38.
    let end = (ours[23].end - jh_local((2097, 5, 7, 4, 9, 38))) * 86400.0;
    assert!(end.abs() <= 2.0, "end {end:.1} s");

    #[rustfmt::skip]
    let ads: [(&str, Ymdhms); 12] = [
        ("Tau", (2024, 5, 6, 11, 0, 39)), ("Ari", (2024, 12, 5, 12, 36, 0)), ("Pis", (2025, 7, 6, 14, 11, 21)),
        ("Aqu", (2026, 2, 4, 15, 46, 42)), ("Cap", (2026, 9, 5, 17, 22, 2)), ("Sag", (2027, 4, 6, 18, 57, 23)),
        ("Sco", (2027, 11, 5, 20, 32, 44)), ("Lib", (2028, 6, 5, 22, 8, 5)), ("Vir", (2029, 1, 4, 23, 43, 25)),
        ("Leo", (2029, 8, 6, 1, 18, 46)), ("Can", (2030, 3, 7, 2, 54, 7)), ("Gem", (2030, 10, 6, 4, 29, 28)),
    ];
    let sg = n.subdivide(&ours[13]);
    for (i, (label, (y, m, d, h, mi, s))) in ads.iter().enumerate() {
        assert_eq!(sg[i].label(), format!("Sag-{label}"), "AD #{i}");
        let diff = (sg[i].start - jh_local((*y, *m, *d, *h, *mi, *s))) * 86400.0;
        assert!(diff.abs() <= 2.0, "AD {label}: {diff:.1} s");
    }
}

/// JH's Ashtakavarga of D-1 (`Ashtakavarga_ref_blair.png`), read off
/// the South Indian grids and listed here from Aries to Pisces.
#[test]
fn ashtakavarga_grids() {
    use jyotish::ashtakavarga::Ashtakavarga;
    let c = chart();
    let av = Ashtakavarga::compute(|p| c.rasi(p), c.lagna_rasi());
    // South Indian grid order: Pi Ar Ta Ge / Aq . . Cn / Cp . . Le / Sg Sc Li Vi
    let from_grid = |g: [u8; 12]| -> [u8; 12] {
        let [pi, ar, ta, ge, aq, cn, cp, le, sg, sc, li, vi] = g;
        [ar, ta, ge, cn, le, vi, li, sc, sg, cp, aq, pi]
    };
    assert_eq!(av.sav, from_grid([36, 22, 24, 29, 39, 26, 30, 26, 26, 29, 26, 24]), "SAV");
    assert_eq!(av.lagna_bav, from_grid([6, 2, 4, 5, 6, 6, 3, 1, 2, 5, 5, 4]), "As");
    #[rustfmt::skip]
    let grids: [(Planet, [u8; 12]); 7] = [
        (Planet::Sun, [6, 3, 3, 4, 5, 3, 4, 4, 4, 3, 5, 4]),
        (Planet::Moon, [4, 2, 2, 5, 6, 6, 6, 2, 2, 6, 5, 3]),
        (Planet::Mars, [5, 2, 3, 5, 6, 2, 2, 4, 2, 2, 3, 3]),
        (Planet::Mercury, [7, 5, 4, 6, 5, 2, 3, 5, 6, 3, 5, 3]),
        (Planet::Jupiter, [3, 3, 6, 4, 7, 5, 5, 6, 5, 7, 2, 3]),
        (Planet::Venus, [6, 4, 4, 4, 4, 4, 6, 3, 6, 4, 2, 5]),
        (Planet::Saturn, [5, 3, 2, 1, 6, 4, 4, 2, 1, 4, 4, 3]),
    ];
    for (p, g) in grids {
        assert_eq!(av.bav[p.idx()], from_grid(g), "{p} BAV");
    }
}

/// JH's Ashtakavarga of the 2026 annual charts' D-1 (`TP_Varsha_Check/
/// Blair2026_TP.png` and `Blair2026_Varsha.png`), in South Indian grid order:
/// SAV, lagna, then the Sun to Saturn.
#[test]
fn ashtakavarga_grids_annual() {
    use jyotish::ashtakavarga::Ashtakavarga;
    let natal = chart();
    let tp = jyotish::tp::tp_chart(&natal, 2026).unwrap().0;
    let varsha = jyotish::tajaka::annual_chart(&natal, 2026).unwrap().0;
    #[rustfmt::skip]
    let tp_grids: [[u8; 12]; 9] = [
        [29, 27, 25, 33, 26, 19, 39, 25, 26, 33, 28, 27],
        [5, 2, 5, 6, 3, 4, 6, 3, 5, 3, 3, 4],
        [4, 5, 2, 5, 3, 2, 5, 1, 4, 7, 7, 3],
        [3, 3, 4, 5, 3, 5, 8, 4, 2, 5, 4, 3],
        [5, 3, 2, 6, 2, 0, 4, 3, 3, 3, 4, 4],
        [6, 5, 3, 6, 3, 1, 6, 5, 5, 5, 3, 6],
        [3, 5, 5, 5, 6, 5, 6, 4, 5, 3, 3, 6],
        [5, 3, 4, 4, 6, 3, 5, 5, 5, 5, 3, 4],
        [3, 3, 5, 2, 3, 3, 5, 3, 2, 5, 4, 1],
    ];
    #[rustfmt::skip]
    let varsha_grids: [[u8; 12]; 9] = [
        [26, 31, 23, 25, 32, 20, 39, 26, 28, 27, 28, 32],
        [4, 3, 5, 4, 4, 4, 6, 4, 4, 3, 2, 6],
        [3, 6, 2, 3, 5, 1, 5, 2, 4, 5, 7, 5],
        [2, 4, 4, 4, 4, 4, 7, 5, 3, 4, 3, 5],
        [4, 4, 2, 4, 3, 0, 4, 3, 3, 3, 4, 5],
        [6, 5, 3, 5, 3, 2, 6, 4, 6, 4, 3, 7],
        [4, 6, 4, 5, 5, 5, 6, 5, 5, 2, 4, 5],
        [5, 2, 3, 4, 7, 5, 6, 4, 5, 5, 3, 3],
        [2, 4, 5, 0, 5, 3, 5, 3, 2, 4, 4, 2],
    ];
    // The sign (Aries = 0) of each place in the grid.
    const GRID: [usize; 12] = [11, 0, 1, 2, 10, 3, 9, 4, 8, 7, 6, 5];
    for (name, c, lagna, grids) in [("TP", tp, Rasi(4), tp_grids), ("Varshaphala", varsha, Rasi(7), varsha_grids)] {
        assert_eq!(c.lagna_rasi(), lagna, "{name} lagna");
        let av = Ashtakavarga::compute(|p| c.rasi(p), c.lagna_rasi());
        let ours = [av.sav, av.lagna_bav].into_iter().chain(Planet::SEVEN.map(|p| av.bav[p.idx()]));
        for (i, (ours, jh)) in ours.zip(grids).enumerate() {
            assert_eq!(GRID.map(|r| ours[r]), jh, "{name}, grid {i}");
        }
    }
}

/// From JH's Shadbala table (`shadbala_blair.png`). Ishta phala =
/// √(uchcha·chesta) and Kashta phala = √((60−uchcha)(60−chesta)) give JH's
/// uchcha and chesta bala exactly. Uchcha matches for all planets; chesta only
/// for Jupiter and the Moon so far (see docs/VERIFICATION.md).
#[test]
fn shadbala_from_ishta_kashta() {
    let c = chart();
    let sb = shadbala::shadbala(&c);
    // (planet, Ishta, Kashta)
    let jh: [(Planet, f64, f64); 7] = [
        (Planet::Sun, 50.21, 7.78),
        (Planet::Moon, 28.02, 31.65),
        (Planet::Mars, 13.04, 42.68),
        (Planet::Mercury, 7.60, 52.17),
        (Planet::Jupiter, 14.32, 32.87),
        (Planet::Venus, 25.21, 9.21),
        (Planet::Saturn, 52.49, 7.49),
    ];
    for (p, ishta, kashta) in jh {
        // Solve u·c = I² and (60−u)(60−c) = K² for the pair, taking the root
        // closest to our uchcha as JH's uchcha.
        let prod = ishta * ishta;
        let sum = (3600.0 + prod - kashta * kashta) / 60.0;
        let disc = (sum * sum - 4.0 * prod).max(0.0).sqrt();
        let (r1, r2) = ((sum + disc) / 2.0, (sum - disc) / 2.0);
        let ours = &sb[p.idx()];
        let (u, c_jh) = if (r1 - ours.uchcha).abs() < (r2 - ours.uchcha).abs() { (r1, r2) } else { (r2, r1) };
        assert!((u - ours.uchcha).abs() < 0.1, "{p} uchcha: JH {u:.2}, ours {:.2}", ours.uchcha);
        assert!((c_jh - ours.chesta).abs() < 0.1, "{p} chesta: JH {c_jh:.2}, ours {:.2}", ours.chesta);
    }
    // % Strength uses JH's required strengths (Sun 5 rupas).
    assert_eq!(shadbala::required_rupas(Planet::Sun), 5.0);
}

/// JH's Shadbala with the Parashara hora (`Shadbala_corrected_*.png`):
/// every component and total, for all seven planets.
#[test]
fn shadbala_components() {
    let c = chart();
    let sb = shadbala::shadbala(&c);
    // (dig, drik, chesta, kala, sthana, total)
    #[rustfmt::skip]
    let jh: [(Planet, f64, f64, f64, f64, f64, f64); 7] = [
        (Planet::Sun, 36.50, -1.31, 45.06, 167.06, 205.94, 468.19),
        (Planet::Moon, 7.79, -10.62, 31.29, 138.18, 148.85, 335.63),
        (Planet::Mars, 30.47, 0.06, 6.56, 108.68, 179.67, 342.58),
        (Planet::Mercury, 47.17, -7.02, 9.54, 296.54, 156.06, 528.00),
        (Planet::Jupiter, 58.11, 0.06, 5.08, 183.25, 201.58, 482.37),
        (Planet::Venus, 13.38, -6.71, 10.90, 135.24, 208.27, 403.94),
        (Planet::Saturn, 45.83, 4.41, 51.93, 108.13, 118.67, 337.54),
    ];
    for (p, dig, drik, chesta, kala, sthana, total) in jh {
        let s = &sb[p.idx()];
        assert!((s.kala() - kala).abs() < 0.02, "{p} kala {:.2} vs JH {kala}", s.kala());
        assert!((s.sthana() - sthana).abs() < 0.02, "{p} sthana {:.2} vs JH {sthana}", s.sthana());
        // Chesta (Raman's mean motions) is within 0.06; everything else ≤ 0.02.
        assert!((s.total() - total).abs() < 0.08, "{p} total {:.2} vs JH {total}", s.total());
        assert!((s.dig - dig).abs() < 0.01, "{p} dig {:.2} vs JH {dig}", s.dig);
        assert!((s.drik - drik).abs() < 0.01, "{p} drik {:.2} vs JH {drik}", s.drik);
        assert!((s.chesta - chesta).abs() < 0.08, "{p} chesta {:.2} vs JH {chesta}", s.chesta);
        assert!((s.naisargika - jh_naisargika(p)).abs() < 0.01);
    }
}

fn jh_naisargika(p: Planet) -> f64 {
    match p {
        Planet::Sun => 60.00,
        Planet::Moon => 51.43,
        Planet::Mars => 17.14,
        Planet::Mercury => 25.70,
        Planet::Jupiter => 34.28,
        Planet::Venus => 42.85,
        _ => 8.57,
    }
}

/// Vimsopaka bala of all nine grahas in the four varga groups, for Blair
/// (`Shadbala_corrected_1.png`) and Angela Merkel
/// (`AMerkel.jhd`, `AMerkel_vimshopaka.png`), JH with the Parashara hora.
#[test]
fn vimsopaka_two_charts() {
    use jyotish::vimsopaka::{vimsopaka, VargaGroup};
    let merkel = {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/AMerkel.jhd");
        Chart::compute(&fileio::load(&path).unwrap(), Settings::default()).unwrap()
    };
    // Dasa, Shodasa, Sapta, Shad varga, Sun … Ketu.
    #[rustfmt::skip]
    let blair: [[f64; 4]; 9] = [
        [11.95, 11.78, 13.15, 13.45], [10.68, 11.60, 10.55, 11.15], [11.13, 13.05, 10.77, 13.05],
        [11.65, 11.67, 11.17, 10.80], [13.35, 12.60, 11.48, 9.60], [15.57, 14.73, 13.93, 13.40],
        [8.90, 8.95, 8.88, 9.50], [10.75, 9.93, 10.82, 10.35], [8.05, 8.22, 7.15, 6.80],
    ];
    #[rustfmt::skip]
    let merkel_jh: [[f64; 4]; 9] = [
        [11.88, 11.35, 13.30, 12.95], [14.20, 13.93, 17.05, 17.45], [11.00, 10.98, 13.35, 13.85],
        [15.00, 14.60, 15.65, 16.20], [12.00, 12.82, 9.38, 11.25], [11.28, 10.10, 11.45, 10.10],
        [17.40, 16.33, 17.32, 16.75], [8.80, 9.93, 9.70, 10.95], [9.18, 9.05, 10.75, 9.75],
    ];
    let groups = [VargaGroup::Dasavarga, VargaGroup::Shodasavarga, VargaGroup::Saptavarga, VargaGroup::Shadvarga];
    for (name, c, jh) in [("Blair", chart(), blair), ("Merkel", merkel, merkel_jh)] {
        for (i, p) in Planet::GRAHAS.iter().enumerate() {
            for (g, want) in groups.iter().zip(jh[i]) {
                let v = vimsopaka(&c, *p, *g);
                assert!((v - want).abs() < 0.006, "{name} {p} {g:?}: {v:.3} vs JH {want}");
            }
        }
    }
}

/// JH gives Mercury the hora bala for Blair, so Mercury is the birth hora lord.
#[test]
fn hora_lord() {
    assert_eq!(shadbala::birth_hora_lord(&chart()), Some(Planet::Mercury));
}

#[test]
fn sign_changes() {
    use jyotish::time::DateTime;
    let c = chart();
    let off = c.birth.utc_offset();
    let fmt = |jd: f64| {
        let d = DateTime::from_jd_ut(jd, off);
        format!("{:02}/{:02}/{} {}", d.day, d.month, d.year, d.fmt_hms())
    };
    // JH's times. Its crossings can be up to ~1 s from the exact ones (Mars
    // into Gemini is at 02:23:40.2, JH shows :41), so compare to within 1 s.
    let check = |p: Planet, entered: &str, left: &str| {
        let s = jyotish::transit::sign_stay(&c, p, 1).unwrap();
        for (jd, jh) in [(s.entered.unwrap().jd_ut, entered), (s.left.unwrap().jd_ut, left)] {
            let ok = [-1.0, 0.0, 1.0].iter().any(|d| fmt(jd + d / 86400.0) == jh);
            assert!(ok, "{p:?}: {} vs JH {jh}", fmt(jd));
        }
        s
    };
    let s = check(Planet::Mars, "21/04/1953 15:01:19", "04/06/1953 02:23:41");
    assert_eq!((s.entered.unwrap().from, s.rasi, s.left.unwrap().to), (Rasi(0), Rasi(1), Rasi(2)));
    // JH as given: entered Gemini 05:12:22, exactly 3 min before ours (assumed typo).
    check(Planet::Jupiter, "09/04/1953 15:07:45", "30/08/1953 05:15:22");
}

#[test]
fn planet_returns() {
    use jyotish::time::{julday, DateTime};
    let c = chart();
    let off = c.birth.utc_offset();
    let fmt = |jd: f64| {
        let d = DateTime::from_jd_ut(jd, off);
        format!("{:02}/{:02}/{} {}", d.day, d.month, d.year, d.fmt_hms())
    };
    let now = julday(2026, 10, 13, 12.0);
    // JH: Mars returns either side of 13 Oct 2026. These depend on JH's
    // Delta T extrapolation (Swiss Ephemeris 2.02), ~12 s above today's.
    let r = jyotish::transit::planet_returns(&c, Planet::Mars, now).unwrap();
    assert_eq!(fmt(r.previous.unwrap()), "05/07/2026 03:47:08");
    assert_eq!(fmt(r.next.unwrap()), "14/06/2028 02:56:06");
}

#[test]
fn narayana_in_every_varga() {
    use jyotish::dasa::narayana::Narayana;
    let c = chart();
    for n in varga::VARGAS {
        let sys = Narayana::new(&c, n);
        // Every level down to pratyantardasas is defined over a lifetime.
        for years in [0.0, 30.0, 80.0] {
            let running = sys.running(c.jd_ut + years * 365.25, 3);
            assert_eq!(running.len(), 3, "D{n} at {years} years");
        }
    }
}

/// Narayana mahadasas of other vargas from JH (`Narayana_Blair_Checks_*.png`):
/// the 24 signs in order and the year each MD starts. Every MD lasts whole
/// (sidereal) years from the birth moment, so the years pin down the dates;
/// `narayana_dasa_dates` checks the time of day for D-1.
#[test]
fn narayana_other_vargas() {
    use jyotish::dasa::narayana::Narayana;
    #[rustfmt::skip]
    let jh: [(u32, &str, [i32; 24]); 13] = [
        (3, "Ta Ge Cn Le Vi Li Sc Sg Cp Aq Pi Ar", [1953, 1959, 1969, 1972, 1980, 1985, 1986, 1996, 2001, 2009, 2018, 2028,
            2033, 2039, 2041, 2050, 2054, 2061, 2072, 2074, 2081, 2085, 2088, 2090]),
        (4, "Ar Ta Ge Cn Le Vi Li Sc Sg Cp Aq Pi", [1953, 1957, 1960, 1970, 1982, 1991, 1996, 2006, 2017, 2022, 2029, 2039,
            2049, 2057, 2066, 2068, 2068, 2071, 2078, 2080, 2081, 2088, 2093, 2095]),
        (7, "Ar Pi Aq Cp Sg Sc Li Vi Le Cn Ge Ta", [1953, 1963, 1966, 1971, 1975, 1987, 1992, 1996, 2001, 2012, 2019, 2029,
            2038, 2040, 2049, 2056, 2064, 2064, 2071, 2079, 2086, 2087, 2092, 2094]),
        (9, "Vi Li Sc Sg Cp Aq Pi Ar Ta Ge Cn Le", [1953, 1958, 1961, 1966, 1968, 1972, 1981, 1982, 1994, 2002, 2012, 2013,
            2022, 2029, 2038, 2045, 2055, 2063, 2066, 2077, 2077, 2081, 2083, 2094]),
        (10, "Cn Le Vi Li Sc Sg Cp Aq Pi Ar Ta Ge", [1953, 1957, 1966, 1970, 1978, 1986, 1988, 1999, 2000, 2001, 2013, 2014,
            2025, 2033, 2036, 2044, 2048, 2052, 2062, 2063, 2074, 2085, 2085, 2096]),
        (12, "Vi Cp Ta Ge Li Aq Pi Cn Sc Sg Ar Le", [1953, 1957, 1962, 1968, 1979, 1980, 1986, 1995, 2006, 2008, 2016, 2021,
            2029, 2037, 2044, 2050, 2051, 2062, 2068, 2071, 2072, 2082, 2086, 2093]),
        (16, "Pi Ar Ta Ge Cn Le Vi Li Sc Sg Cp Aq", [1953, 1957, 1967, 1973, 1984, 1990, 1995, 1999, 2000, 2003, 2014, 2024,
            2027, 2035, 2037, 2043, 2044, 2050, 2057, 2065, 2076, 2085, 2086, 2088]),
        (20, "Pi Ar Ta Ge Cn Le Vi Li Sc Sg Cp Aq", [1953, 1965, 1967, 1972, 1984, 1987, 1989, 1992, 2004, 2011, 2014, 2024,
            2035, 2035, 2045, 2052, 2052, 2061, 2071, 2080, 2080, 2085, 2094, 2096]),
        (24, "Vi Cp Ta Ge Li Aq Pi Cn Sc Sg Ar Le", [1953, 1964, 1971, 1978, 1982, 1984, 1993, 1997, 2007, 2013, 2024, 2035,
            2042, 2043, 2048, 2053, 2061, 2071, 2074, 2082, 2084, 2090, 2091, 2092]),
        (27, "Sc Ge Cp Le Pi Li Ta Sg Cn Aq Vi Ar", [1953, 1958, 1970, 1974, 1983, 1986, 1996, 1999, 2011, 2018, 2023, 2026,
            2038, 2045, 2045, 2053, 2056, 2065, 2067, 2076, 2076, 2081, 2088, 2097]),
        // Somanatha drekkana (`Sommanatha_Blair_narayana_1.png`).
        (varga::D3_SOMANATHA, "Aq Cn Sg Ta Li Pi Le Cp Ge Sc Ar Vi", [1953, 1960, 1965, 1968, 1973, 1985, 1997, 1999,
            2005, 2015, 2018, 2028, 2033, 2038, 2045, 2054, 2061, 2061, 2061, 2071, 2077, 2079, 2088, 2090]),
        // Jagannatha drekkana (`JagannathaDrekkana_Blair2.png`).
        (varga::D3_JAGANNATHA, "Ta Sg Cn Aq Vi Ar Sc Ge Cp Le Pi Li", [1953, 1964, 1964, 1967, 1976, 1981, 1982, 1988,
            1998, 2002, 2010, 2011, 2017, 2018, 2030, 2039, 2042, 2049, 2060, 2066, 2068, 2076, 2080, 2091]),
        (60, "Cp Sg Sc Li Vi Le Cn Ge Ta Ar Pi Aq", [1953, 1959, 1963, 1966, 1978, 1989, 1997, 2003, 2007, 2012, 2022, 2033,
            2042, 2048, 2056, 2065, 2065, 2066, 2070, 2076, 2084, 2091, 2093, 2094]),
    ];
    const SIGNS: [&str; 12] = ["Ar", "Ta", "Ge", "Cn", "Le", "Vi", "Li", "Sc", "Sg", "Cp", "Aq", "Pi"];
    let c = chart();
    let year = c.settings.rasi_dasa_year_days;
    let mut failures = Vec::new();
    for (n, signs, starts) in jh {
        let ours = Narayana::new(&c, n).mahadasas();
        let signs: Vec<&str> = signs.split(' ').collect();
        let ours_signs: Vec<&str> = ours
            .iter()
            .map(|p| match p.lord() {
                jyotish::dasa::DasaLord::Rasi(r) => SIGNS[r.idx()],
                _ => "??",
            })
            .collect();
        let ours_years: Vec<i32> = ours.iter().map(|p| 1953 + ((p.start - c.jd_ut) / year).round() as i32).collect();
        let jh_signs: Vec<&str> = signs.iter().chain(signs.iter()).copied().collect();
        if ours_signs[..24] != jh_signs[..] || ours_years[..24] != starts[..] {
            failures.push(format!(
                "D{n}:\n  JH   {jh_signs:?}\n  ours {:?}\n  JH   {starts:?}\n  ours {:?}",
                &ours_signs[..24],
                &ours_years[..24]
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Antardasas of the D-9 Narayana Vi mahadasa (2022-2029) from JH
/// (`Narayana_Blair_Checks_12.png`), to the second.
#[test]
fn narayana_d9_antardasas() {
    use jyotish::dasa::narayana::Narayana;
    let c = chart();
    let n = Narayana::new(&c, 9);
    let mds = n.mahadasas();
    assert_eq!(mds[12].label(), "Vir");
    let start = (mds[12].start - jh_local((2022, 5, 6, 22, 42, 20))) * 86400.0;
    assert!(start.abs() <= 2.0, "Vi MD start {start:.1} s");
    #[rustfmt::skip]
    let ads: [(&str, Ymdhms); 12] = [
        ("Ari", (2022, 5, 6, 22, 42, 20)), ("Tau", (2022, 12, 6, 0, 17, 40)), ("Gem", (2023, 7, 7, 1, 53, 1)),
        ("Can", (2024, 2, 5, 3, 28, 22)), ("Leo", (2024, 9, 5, 5, 3, 43)), ("Vir", (2025, 4, 6, 6, 39, 3)),
        ("Lib", (2025, 11, 5, 8, 14, 24)), ("Sco", (2026, 6, 6, 9, 49, 45)), ("Sag", (2027, 1, 5, 11, 25, 6)),
        ("Cap", (2027, 8, 6, 13, 0, 26)), ("Aqu", (2028, 3, 6, 14, 35, 47)), ("Pis", (2028, 10, 5, 16, 11, 8)),
    ];
    let sub = n.subdivide(&mds[12]);
    for (i, (label, (y, m, d, h, mi, s))) in ads.iter().enumerate() {
        assert_eq!(sub[i].label(), format!("Vir-{label}"), "AD #{i}");
        let diff = (sub[i].start - jh_local((*y, *m, *d, *h, *mi, *s))) * 86400.0;
        assert!(diff.abs() <= 2.0, "AD {label}: {diff:.1} s");
    }
    let end = (sub[11].end - jh_local((2029, 5, 6, 17, 46, 29))) * 86400.0;
    assert!(end.abs() <= 2.0, "end {end:.1} s");
}

#[test]
fn narayana_stronger_lords() {
    use jyotish::dasa::narayana::Narayana;
    // Blair's D-3: Saturn (Aq) and Mars (Sc), per the user's JH reading.
    assert_eq!(Narayana::new(&chart(), 3).stronger_lords(), (Planet::Saturn, Planet::Mars));
}

/// Ashtottari dasa from JH (`Ashtottari_blair1.png`, `_blair2.png`):
/// the mahadasas and the antardasas of the Moon mahadasa.
#[test]
fn ashtottari_dasa_dates() {
    use jyotish::dasa::ashtottari::Ashtottari;
    let c = chart();
    let a = Ashtottari::from_moon(&c);
    let check = |p: &jyotish::dasa::Period, label: &str, t: Ymdhms, what: &str| {
        assert_eq!(p.label(), label, "{what}");
        let diff = (p.start - jh_local(t)) * 86400.0;
        assert!(diff.abs() <= 2.0, "{what} {label}: {diff:.1} s");
    };
    #[rustfmt::skip]
    let mds: [(&str, Ymdhms); 8] = [
        ("Sa", (1944, 8, 9, 15, 46, 16)), ("Ju", (1954, 8, 10, 5, 17, 54)), ("Ra", (1973, 8, 10, 2, 12, 2)),
        ("Ve", (1985, 8, 10, 4, 2, 0)), ("Su", (2006, 8, 10, 13, 14, 27)), ("Mo", (2012, 8, 10, 2, 9, 26)),
        ("Ma", (2027, 8, 10, 22, 26, 53)), ("Me", (2035, 8, 10, 23, 40, 12)),
    ];
    let ours = a.mahadasas();
    for (i, (label, t)) in mds.iter().enumerate() {
        check(&ours[i], label, *t, &format!("MD #{i}"));
    }
    let end = (ours[7].end - jh_local((2052, 8, 10, 8, 16, 0))) * 86400.0;
    assert!(end.abs() <= 2.0, "Me MD end {end:.1} s");

    #[rustfmt::skip]
    let ads: [(&str, Ymdhms); 8] = [
        ("Mo-Mo", (2012, 8, 10, 2, 9, 26)), ("Mo-Ma", (2014, 9, 10, 0, 58, 31)), ("Mo-Me", (2015, 10, 20, 21, 8, 42)),
        ("Mo-Sa", (2018, 3, 1, 7, 0, 20)), ("Mo-Ju", (2019, 7, 21, 14, 13, 4)), ("Mo-Ra", (2022, 3, 11, 11, 7, 15)),
        ("Mo-Ve", (2023, 11, 10, 5, 22, 32)), ("Mo-Su", (2026, 10, 10, 13, 19, 15)),
    ];
    let sub = a.subdivide(&ours[5]);
    for (i, (label, t)) in ads.iter().enumerate() {
        check(&sub[i], label, *t, &format!("AD #{i}"));
    }
}

/// Yogini dasa from JH (`Yogini_blair_check1.png`, `_check2.png`):
/// three cycles of mahadasas and the Sun mahadasa's antardasas.
#[test]
fn yogini_dasa_dates() {
    use jyotish::dasa::yogini::Yogini;
    let c = chart();
    let y = Yogini::from_moon(&c);
    let check = |p: &jyotish::dasa::Period, label: &str, t: Ymdhms, what: &str| {
        assert_eq!(p.label(), label, "{what}");
        let diff = (p.start - jh_local(t)) * 86400.0;
        assert!(diff.abs() <= 2.0, "{what} {label}: {diff:.1} s");
    };
    #[rustfmt::skip]
    let mds: [(&str, Ymdhms); 24] = [
        ("Mo", (1952, 9, 21, 6, 57, 12)), ("Su", (1953, 9, 21, 13, 6, 22)), ("Ju", (1955, 9, 22, 1, 24, 42)),
        ("Ma", (1958, 9, 21, 19, 52, 12)), ("Me", (1962, 9, 21, 20, 28, 51)), ("Sa", (1967, 9, 22, 3, 14, 40)),
        ("Ve", (1973, 9, 21, 16, 9, 39)), ("Ra", (1980, 9, 21, 11, 13, 48)),
        ("Mo", (1988, 9, 21, 12, 27, 7)), ("Su", (1989, 9, 21, 18, 36, 17)), ("Ju", (1991, 9, 22, 6, 54, 37)),
        ("Ma", (1994, 9, 22, 1, 22, 6)), ("Me", (1998, 9, 22, 1, 58, 46)), ("Sa", (2003, 9, 22, 8, 44, 35)),
        ("Ve", (2009, 9, 21, 21, 39, 34)), ("Ra", (2016, 9, 21, 16, 43, 43)),
        ("Mo", (2024, 9, 21, 17, 57, 2)), ("Su", (2025, 9, 22, 0, 6, 11)), ("Ju", (2027, 9, 22, 12, 24, 31)),
        ("Ma", (2030, 9, 22, 6, 52, 1)), ("Me", (2034, 9, 22, 7, 28, 40)), ("Sa", (2039, 9, 22, 14, 14, 29)),
        ("Ve", (2045, 9, 22, 3, 9, 28)), ("Ra", (2052, 9, 21, 22, 13, 37)),
    ];
    let ours = y.mahadasas();
    for (i, (label, t)) in mds.iter().enumerate() {
        check(&ours[i], label, *t, &format!("MD #{i}"));
    }
    let end = (ours[23].end - jh_local((2060, 9, 21, 23, 26, 56))) * 86400.0;
    assert!(end.abs() <= 2.0, "Ra MD end {end:.1} s");

    #[rustfmt::skip]
    let ads: [(&str, Ymdhms); 8] = [
        ("Su-Su", (2025, 9, 22, 0, 6, 11)), ("Su-Ju", (2025, 11, 1, 14, 7, 13)), ("Su-Ma", (2026, 1, 1, 11, 8, 44)),
        ("Su-Me", (2026, 3, 23, 15, 10, 46)), ("Su-Sa", (2026, 7, 3, 2, 13, 19)), ("Su-Ve", (2026, 11, 1, 20, 16, 22)),
        ("Su-Ra", (2027, 3, 23, 21, 19, 56)), ("Su-Mo", (2027, 9, 2, 5, 24, 1)),
    ];
    let sub = y.subdivide(&ours[17]);
    for (i, (label, t)) in ads.iter().enumerate() {
        check(&sub[i], label, *t, &format!("AD #{i}"));
    }
    assert_eq!(y.annotation(&sub[4]).as_deref(), Some("(Pingala-Ulka)"));
}

/// 22nd drekkana and 64th navamsa from the lagna and the Moon (user's values).
#[test]
fn drekkana_22_navamsa_64() {
    use jyotish::panchanga::{drekkana_22, navamsa_64};
    let c = chart();
    let (as_, mo) = (Body::Lagna, Body::Planet(Planet::Moon));
    assert_eq!((drekkana_22(&c, as_).name(), drekkana_22(&c, mo).name()), ("Aries", "Sagittarius"));
    assert_eq!((navamsa_64(&c, as_).name(), navamsa_64(&c, mo).name()), ("Cancer", "Virgo"));
}

/// Yogi point ~13°47' Taurus, yogi/duplicate yogi Moon/Venus, avayogi Mercury.
#[test]
fn yogi_and_avayogi() {
    use jyotish::panchanga::{yogi_avayogi, yogi_point};
    let c = chart();
    let p = yogi_point(&c);
    assert_eq!(Rasi::of(p), Rasi(1));
    assert_eq!(&fmt_dms(p - 30.0)[..5], "13:47");
    assert_eq!(yogi_avayogi(&c), (Planet::Moon, Planet::Venus, Planet::Mercury));
}

/// Birth panchanga from JH (`BirthPanchanga_sample1.txt` for Blair,
/// `_sample2.txt` for Trump, `tests/fixtures/dTrump.jhd`).
#[test]
fn birth_panchanga() {
    use jyotish::panchanga::panchanga;
    let pct = |x: f64| format!("{:.2}", x * 100.0);
    let trump = {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/dTrump.jhd");
        Chart::compute(&fileio::load(&p).unwrap(), Settings::default()).unwrap()
    };
    #[rustfmt::skip]
    let cases = [
        (chart(), ("Vijaya", "Adhika Vaisakha"), ("Krishna Ashtami", Planet::Rahu, "82.34"), ("Wednesday", Planet::Mercury),
         (Planet::Moon, "37.86"), ("Sukla", Planet::Moon, "71.62"), ("Balava", Planet::Moon, "64.68"),
         Planet::Mercury, "19:52:16", 23.0 + 12.0 / 60.0 + 19.37 / 3600.0, 1.8411),
        (trump, ("Vyaya", "Jyeshtha"), ("Pournimasya", Planet::Saturn, "14.37"), ("Friday", Planet::Venus),
         (Planet::Mercury, "14.25"), ("Subha", Planet::Sun, "65.57"), ("Bava", Planet::Sun, "28.74"),
         Planet::Mars, "03:27:56", 23.0 + 6.0 / 60.0 + 32.83 / 3600.0, 13.5623),
    ];
    for (c, ym, tithi, wd, nak, yoga, karana, hora, lst, ayan, ghatis) in cases {
        let p = panchanga(&c).unwrap();
        assert_eq!((p.year, p.month.as_str()), ym);
        assert_eq!((p.tithi.name.as_str(), p.tithi.lord, pct(p.tithi.left).as_str()), tithi);
        assert_eq!((p.weekday_name(), p.weekday_lord()), wd);
        assert_eq!((p.nakshatra.lord, pct(p.nakshatra.left).as_str()), nak);
        assert_eq!((p.yoga.name.as_str(), p.yoga.lord, pct(p.yoga.left).as_str()), yoga);
        assert_eq!((p.karana.name.as_str(), p.karana.lord, pct(p.karana.left).as_str()), karana);
        assert_eq!(p.hora_lord, Some(hora));
        assert_eq!(fmt_dms(p.sidereal_time), lst);
        assert!((p.ayanamsa - ayan).abs() * 3600.0 < 0.02, "ayanamsa {}", p.ayanamsa);
        // JH's sunrise is ~1-2 s off ours (see docs/VERIFICATION.md): 0.002 ghati.
        assert!((p.janma_ghatis.unwrap() - ghatis).abs() < 0.002, "ghatis {}", p.janma_ghatis.unwrap());
    }
}

/// Somanatha drekkana (D3-SN) longitudes from JH's "D-3 (Sn)" table
/// (`Sommanatha_Blair.png`).
#[test]
fn somanatha_drekkana() {
    let c = chart();
    let dms = |sign: u8, d: u32, m: u32, s: f64| (Rasi(sign), d as f64 + m as f64 / 60.0 + s / 3600.0);
    #[rustfmt::skip]
    let expected: [(Body, (Rasi, f64), f64); 13] = [
        (Body::Lagna, dms(10, 25, 1, 8.86), 0.1),
        (Body::Planet(Planet::Sun), dms(2, 6, 29, 53.83), 0.1),
        (Body::Planet(Planet::Moon), dms(10, 5, 8, 39.62), 0.1),
        (Body::Planet(Planet::Mars), dms(10, 29, 15, 31.19), 0.1),
        (Body::Planet(Planet::Mercury), dms(0, 9, 32, 23.57), 0.1),
        (Body::Planet(Planet::Jupiter), dms(11, 12, 1, 16.88), 0.1),
        (Body::Planet(Planet::Venus), dms(6, 24, 33, 19.80), 0.1),
        (Body::Planet(Planet::Saturn), dms(3, 2, 34, 56.43), 0.1),
        (Body::Planet(Planet::Rahu), dms(10, 17, 16, 50.00), 0.1),
        (Body::Planet(Planet::Ketu), dms(7, 17, 16, 50.00), 0.1),
        // JH's older planetary file differs by up to 0.05" in D-1 for these.
        (Body::Planet(Planet::Uranus), dms(5, 6, 13, 17.70), 0.3),
        (Body::Planet(Planet::Neptune), dms(3, 3, 55, 22.71), 0.3),
        (Body::Planet(Planet::Pluto), dms(6, 7, 13, 34.80), 0.3),
    ];
    for (b, (rasi, deg), tol) in expected {
        let lon = c.lon(b);
        assert_eq!(varga::varga_rasi(lon, varga::D3_SOMANATHA), rasi, "{b:?} D3-SN rasi");
        let d = (varga::varga_degree(lon, varga::D3_SOMANATHA) - deg).abs() * 3600.0;
        assert!(d <= tol, "{b:?}: D3-SN degree off by {d:.2}\"");
    }
}

/// Antardasas of the D3-SN Narayana Ar mahadasa (2018-2028) from JH
/// (`Sommanatha_Blair_narayana_2.png`), to the second.
#[test]
fn narayana_d3_somanatha_antardasas() {
    use jyotish::dasa::narayana::Narayana;
    let c = chart();
    let n = Narayana::new(&c, varga::D3_SOMANATHA);
    let mds = n.mahadasas();
    assert_eq!(mds[10].label(), "Ari");
    #[rustfmt::skip]
    let ads: [(&str, Ymdhms); 12] = [
        ("Aqu", (2018, 5, 6, 22, 5, 40)), ("Pis", (2019, 3, 7, 7, 13, 18)), ("Ari", (2020, 1, 5, 16, 20, 57)),
        ("Tau", (2020, 11, 5, 1, 28, 35)), ("Gem", (2021, 9, 5, 10, 36, 13)), ("Can", (2022, 7, 6, 19, 43, 51)),
        ("Leo", (2023, 5, 7, 4, 51, 29)), ("Vir", (2024, 3, 6, 13, 59, 8)), ("Lib", (2025, 1, 4, 23, 6, 46)),
        ("Sco", (2025, 11, 5, 8, 14, 24)), ("Sag", (2026, 9, 5, 17, 22, 2)), ("Cap", (2027, 7, 7, 2, 29, 41)),
    ];
    let sub = n.subdivide(&mds[10]);
    for (i, (label, (y, m, d, h, mi, s))) in ads.iter().enumerate() {
        assert_eq!(sub[i].label(), format!("Ari-{label}"), "AD #{i}");
        let diff = (sub[i].start - jh_local((*y, *m, *d, *h, *mi, *s))) * 86400.0;
        assert!(diff.abs() <= 2.0, "AD {label}: {diff:.1} s");
    }
}

/// Jagannatha drekkana (D3-JN) from JH: longitudes ("D-3 (Jn)",
/// `JagannathaDrekkana_Blair1.png`) and the Narayana Sg mahadasa's
/// antardasas (`_Blair3.png`).
#[test]
fn jagannatha_drekkana() {
    use jyotish::dasa::narayana::Narayana;
    let c = chart();
    let dms = |sign: u8, d: u32, m: u32, s: f64| (Rasi(sign), d as f64 + m as f64 / 60.0 + s / 3600.0);
    #[rustfmt::skip]
    let expected: [(Body, (Rasi, f64), f64); 13] = [
        (Body::Lagna, dms(1, 4, 58, 51.14), 0.1),
        (Body::Planet(Planet::Sun), dms(8, 6, 29, 53.83), 0.1),
        (Body::Planet(Planet::Moon), dms(1, 24, 51, 20.38), 0.1),
        (Body::Planet(Planet::Mars), dms(1, 0, 44, 28.81), 0.1),
        (Body::Planet(Planet::Mercury), dms(0, 9, 32, 23.57), 0.1),
        (Body::Planet(Planet::Jupiter), dms(9, 17, 58, 43.12), 0.1),
        (Body::Planet(Planet::Venus), dms(11, 5, 26, 40.20), 0.1),
        (Body::Planet(Planet::Saturn), dms(5, 27, 25, 3.57), 0.1),
        (Body::Planet(Planet::Rahu), dms(1, 12, 43, 10.00), 0.1),
        (Body::Planet(Planet::Ketu), dms(7, 12, 43, 10.00), 0.1),
        (Body::Planet(Planet::Uranus), dms(2, 6, 13, 17.70), 0.3),
        (Body::Planet(Planet::Neptune), dms(5, 26, 4, 37.29), 0.3),
        (Body::Planet(Planet::Pluto), dms(11, 22, 46, 25.20), 0.3),
    ];
    for (b, (rasi, deg), tol) in expected {
        let lon = c.lon(b);
        assert_eq!(varga::varga_rasi(lon, varga::D3_JAGANNATHA), rasi, "{b:?} D3-JN rasi");
        let d = (varga::varga_degree(lon, varga::D3_JAGANNATHA) - deg).abs() * 3600.0;
        assert!(d <= tol, "{b:?}: D3-JN degree off by {d:.2}\"");
    }

    let n = Narayana::new(&c, varga::D3_JAGANNATHA);
    let mds = n.mahadasas();
    assert_eq!(mds[13].label(), "Sag");
    #[rustfmt::skip]
    let ads: [(&str, Ymdhms); 12] = [
        ("Cap", (2018, 5, 6, 22, 5, 40)), ("Sag", (2019, 5, 7, 4, 14, 50)), ("Sco", (2020, 5, 6, 10, 24, 0)),
        ("Lib", (2021, 5, 6, 16, 33, 10)), ("Vir", (2022, 5, 6, 22, 42, 20)), ("Leo", (2023, 5, 7, 4, 51, 29)),
        ("Can", (2024, 5, 6, 11, 0, 39)), ("Gem", (2025, 5, 6, 17, 9, 49)), ("Tau", (2026, 5, 6, 23, 18, 59)),
        ("Ari", (2027, 5, 7, 5, 28, 9)), ("Pis", (2028, 5, 6, 11, 37, 19)), ("Aqu", (2029, 5, 6, 17, 46, 29)),
    ];
    let sub = n.subdivide(&mds[13]);
    for (i, (label, (y, m, d, h, mi, s))) in ads.iter().enumerate() {
        assert_eq!(sub[i].label(), format!("Sag-{label}"), "AD #{i}");
        let diff = (sub[i].start - jh_local((*y, *m, *d, *h, *mi, *s))) * 86400.0;
        assert!(diff.abs() <= 2.0, "AD {label}: {diff:.1} s");
    }
}

/// Tithi Ashtottari from JH (`TithiAshtottari_Blair1.png`,
/// `_Blair2.png`): mahadasas, and the Mercury MD's antardasas. All dates
/// are ~5 s earlier than JH's: Rahu's 12 years over a 12° tithi make 0.001"
/// of Moon-Sun elongation worth ~10 s, below the agreement of our positions
/// with JH's (0.002").
#[test]
fn tithi_ashtottari_dates() {
    use jyotish::dasa::ashtottari::Ashtottari;
    let c = chart();
    let a = Ashtottari::from_tithi(&c);
    let check = |p: &jyotish::dasa::Period, label: &str, t: Ymdhms, what: &str| {
        assert_eq!(p.label(), label, "{what}");
        let diff = (p.start - jh_local(t)) * 86400.0;
        assert!(diff.abs() <= 6.0, "{what} {label}: {diff:.1} s");
    };
    #[rustfmt::skip]
    let mds: [(&str, Ymdhms); 9] = [
        ("Ra", (1951, 3, 24, 5, 35, 25)), ("Ve", (1963, 3, 24, 7, 25, 23)), ("Su", (1984, 3, 23, 16, 37, 50)),
        ("Mo", (1990, 3, 24, 5, 32, 49)), ("Ma", (2005, 3, 24, 1, 50, 17)), ("Me", (2013, 3, 24, 3, 3, 35)),
        ("Sa", (2030, 3, 24, 11, 39, 23)), ("Ju", (2040, 3, 24, 1, 11, 1)), ("Ra", (2059, 3, 24, 22, 5, 9)),
    ];
    let ours = a.mahadasas();
    for (i, (label, t)) in mds.iter().enumerate() {
        check(&ours[i], label, *t, &format!("MD #{i}"));
    }
    #[rustfmt::skip]
    let ads: [(&str, Ymdhms); 8] = [
        ("Me-Sa", (2013, 3, 24, 3, 3, 35)), ("Me-Ju", (2014, 10, 20, 1, 38, 1)), ("Me-Ra", (2017, 10, 16, 10, 55, 25)),
        ("Me-Ve", (2019, 9, 6, 9, 12, 44)), ("Me-Su", (2022, 12, 26, 18, 13, 2)), ("Me-Mo", (2023, 12, 6, 17, 21, 41)),
        ("Me-Ma", (2026, 4, 17, 3, 13, 19)), ("Me-Me", (2027, 7, 21, 2, 4, 52)),
    ];
    let sub = a.subdivide(&ours[5]);
    for (i, (label, t)) in ads.iter().enumerate() {
        check(&sub[i], label, *t, &format!("AD #{i}"));
    }
}

/// The eight conditional dasas from JH (`*Check1.png` mahadasas,
/// `*Check2.png` one mahadasa's antardasas), and which apply to Blair.
#[test]
fn conditional_dasas() {
    use jyotish::dasa::conditional::{Conditional, ConditionalDasa};
    use Conditional::*;
    let c = chart();
    let check = |what: &str, p: &jyotish::dasa::Period, label: &str, t: Ymdhms| {
        assert_eq!(p.label(), label, "{what}");
        let diff = (p.start - jh_local(t)) * 86400.0;
        assert!(diff.abs() <= 2.0, "{what} {label}: {diff:.1} s");
    };
    /// Dasa, JH mahadasas, index of the mahadasa subdivided, its antardasas.
    type Case<'a> = (Conditional, Vec<(&'a str, Ymdhms)>, usize, Vec<(&'a str, Ymdhms)>);
    #[rustfmt::skip]
    let cases: [Case; 8] = [
        (Shodasottari,
         vec![("Me", (1942, 10, 12, 19, 32, 32)), ("Ve", (1959, 10, 13, 4, 8, 20)), ("Su", (1977, 10, 12, 18, 53, 17)),
              ("Ma", (1988, 10, 12, 14, 34, 5)), ("Ju", (2000, 10, 12, 16, 24, 3)), ("Sa", (2013, 10, 13, 0, 23, 11)),
              ("Ke", (2027, 10, 13, 14, 31, 29)), ("Mo", (2042, 10, 13, 10, 48, 57))],
         5,
         vec![("Sa-Sa", (2013, 10, 13, 0, 23, 11)), ("Sa-Ke", (2015, 6, 22, 4, 9, 43)), ("Sa-Mo", (2017, 4, 13, 9, 55, 16)),
              ("Sa-Me", (2019, 3, 19, 17, 39, 51)), ("Sa-Ve", (2021, 4, 7, 3, 23, 29)), ("Sa-Su", (2023, 6, 9, 15, 6, 9)),
              ("Sa-Ma", (2024, 10, 6, 12, 55, 34)), ("Sa-Ju", (2026, 3, 19, 12, 44, 0))]),
        (Dwadasottari,
         vec![("Ma", (1942, 10, 12, 19, 32, 32)), ("Sa", (1959, 10, 13, 4, 8, 20)), ("Mo", (1978, 10, 13, 1, 2, 27)),
              ("Su", (1999, 10, 13, 10, 14, 54)), ("Ju", (2006, 10, 13, 5, 19, 2)), ("Ke", (2015, 10, 13, 12, 41, 31)),
              ("Me", (2026, 10, 13, 8, 22, 19)), ("Ra", (2039, 10, 13, 16, 21, 28))],
         5,
         vec![("Ke-Ke", (2015, 10, 13, 12, 41, 31)), ("Ke-Me", (2016, 11, 11, 3, 16, 4)), ("Ke-Ra", (2018, 2, 20, 11, 45, 59)),
              ("Ke-Ma", (2019, 8, 12, 14, 11, 16)), ("Ke-Sa", (2021, 4, 13, 10, 31, 55)), ("Ke-Mo", (2023, 2, 24, 0, 47, 57)),
              ("Ke-Su", (2025, 3, 18, 8, 59, 21)), ("Ke-Ju", (2025, 11, 24, 11, 43, 9))]),
        (Panchottari,
         vec![("Mo", (1942, 10, 12, 19, 32, 32)), ("Ju", (1959, 10, 13, 4, 8, 20)), ("Su", (1977, 10, 12, 18, 53, 17)),
              ("Me", (1989, 10, 12, 20, 43, 15)), ("Sa", (2002, 10, 13, 4, 42, 23)), ("Ma", (2016, 10, 12, 18, 50, 41)),
              ("Ve", (2031, 10, 13, 15, 8, 9))],
         5,
         vec![("Ma-Ma", (2016, 10, 12, 18, 50, 41)), ("Ma-Ve", (2018, 12, 4, 11, 27, 28)), ("Ma-Mo", (2021, 3, 18, 8, 22, 42)),
              ("Ma-Ju", (2023, 8, 22, 9, 36, 23)), ("Ma-Su", (2026, 3, 18, 15, 8, 31)), ("Ma-Me", (2027, 12, 4, 18, 49, 56)),
              ("Ma-Sa", (2029, 10, 13, 2, 49, 49))]),
        (Satabdika,
         vec![("Mo", (1950, 3, 28, 10, 6, 2)), ("Ve", (1955, 3, 28, 16, 51, 52)), ("Me", (1965, 3, 28, 6, 23, 30)),
              ("Ju", (1975, 3, 28, 19, 55, 9)), ("Ma", (1995, 3, 28, 22, 58, 26)), ("Sa", (2015, 3, 29, 2, 1, 43)),
              ("Su", (2045, 3, 28, 18, 36, 38))],
         5,
         vec![("Sa-Sa", (2015, 3, 29, 2, 1, 43)), ("Sa-Su", (2024, 3, 28, 9, 24, 11)), ("Sa-Mo", (2025, 9, 27, 6, 37, 56)),
              ("Sa-Ve", (2027, 3, 29, 3, 51, 41)), ("Sa-Me", (2030, 3, 28, 22, 19, 10)), ("Sa-Ju", (2033, 3, 28, 16, 46, 40)),
              ("Sa-Ma", (2039, 3, 29, 5, 41, 39))]),
        (ChaturasitiSama,
         vec![("Su", (1945, 11, 20, 15, 36, 30)), ("Mo", (1957, 11, 20, 17, 26, 28)), ("Ma", (1969, 11, 20, 19, 16, 26)),
              ("Me", (1981, 11, 20, 21, 6, 24)), ("Ju", (1993, 11, 20, 22, 56, 23)), ("Ve", (2005, 11, 21, 0, 46, 21)),
              ("Sa", (2017, 11, 21, 2, 36, 19))],
         6,
         vec![("Sa-Sa", (2017, 11, 21, 2, 36, 19)), ("Sa-Su", (2019, 8, 9, 6, 17, 44)), ("Sa-Mo", (2021, 4, 26, 9, 59, 10)),
              ("Sa-Ma", (2023, 1, 12, 13, 40, 35)), ("Sa-Me", (2024, 9, 29, 17, 22, 1)), ("Sa-Ju", (2026, 6, 17, 21, 3, 26)),
              ("Sa-Ve", (2028, 3, 5, 0, 44, 52))]),
        (DwisaptatiSama,
         vec![("Me", (1947, 10, 2, 13, 14, 52)), ("Ju", (1956, 10, 1, 20, 37, 21)), ("Ve", (1965, 10, 2, 3, 59, 50)),
              ("Sa", (1974, 10, 2, 11, 22, 18)), ("Ra", (1983, 10, 2, 18, 44, 47)), ("Su", (1992, 10, 2, 2, 7, 16)),
              ("Mo", (2001, 10, 2, 9, 29, 44)), ("Ma", (2010, 10, 2, 16, 52, 13))],
         7,
         vec![("Ma-Ma", (2010, 10, 2, 16, 52, 13)), ("Ma-Me", (2011, 11, 17, 14, 47, 31)), ("Ma-Ju", (2013, 1, 1, 12, 42, 50)),
              ("Ma-Ve", (2014, 2, 16, 10, 38, 9)), ("Ma-Sa", (2015, 4, 3, 8, 33, 27)), ("Ma-Ra", (2016, 5, 18, 6, 28, 46)),
              ("Ma-Su", (2017, 7, 3, 4, 24, 4)), ("Ma-Mo", (2018, 8, 18, 2, 19, 23))]),
        (Shastihayani,
         vec![("Sa", (1951, 1, 8, 12, 9, 47)), ("Ra", (1957, 1, 8, 1, 4, 46)), ("Ju", (1963, 1, 8, 13, 59, 45)),
              ("Su", (1973, 1, 8, 3, 31, 23)), ("Ma", (1983, 1, 8, 17, 3, 2)), ("Mo", (1993, 1, 8, 6, 34, 40)),
              ("Me", (1999, 1, 8, 19, 29, 39)), ("Ve", (2005, 1, 8, 8, 24, 39))],
         7,
         vec![("Ve-Ve", (2005, 1, 8, 8, 24, 39)), ("Ve-Sa", (2005, 8, 15, 12, 6, 8)), ("Ve-Ra", (2006, 3, 22, 15, 47, 38)),
              ("Ve-Ju", (2006, 10, 27, 19, 29, 8)), ("Ve-Su", (2007, 10, 28, 1, 38, 18)), ("Ve-Ma", (2008, 10, 27, 7, 47, 28)),
              ("Ve-Mo", (2009, 10, 27, 13, 56, 38)), ("Ve-Me", (2010, 6, 3, 17, 38, 8))]),
        (ShattrimsaSama,
         vec![("Mo", (1952, 9, 21, 6, 57, 12)), ("Su", (1953, 9, 21, 13, 6, 22)), ("Ju", (1955, 9, 22, 1, 24, 42)),
              ("Ma", (1958, 9, 21, 19, 52, 12)), ("Me", (1962, 9, 21, 20, 28, 51)), ("Sa", (1967, 9, 22, 3, 14, 40)),
              ("Ve", (1973, 9, 21, 16, 9, 39)), ("Ra", (1980, 9, 21, 11, 13, 48)), ("Mo", (1988, 9, 21, 12, 27, 7))],
         17,
         vec![("Su-Su", (2025, 9, 22, 0, 6, 11)), ("Su-Ju", (2025, 11, 1, 14, 7, 13)), ("Su-Ma", (2026, 1, 1, 11, 8, 44)),
              ("Su-Me", (2026, 3, 23, 15, 10, 46)), ("Su-Sa", (2026, 7, 3, 2, 13, 19)), ("Su-Ve", (2026, 11, 1, 20, 16, 22)),
              ("Su-Ra", (2027, 3, 23, 21, 19, 56)), ("Su-Mo", (2027, 9, 2, 5, 24, 1))]),
    ];
    for (kind, mds, md, ads) in cases {
        let d = ConditionalDasa::new(&c, kind);
        let ours = d.mahadasas();
        for (i, (label, t)) in mds.iter().enumerate() {
            check(&format!("{} MD #{i}", kind.name()), &ours[i], label, *t);
        }
        let sub = d.subdivide(&ours[md]);
        for (i, (label, t)) in ads.iter().enumerate() {
            check(&format!("{} AD #{i}", kind.name()), &sub[i], label, *t);
        }
    }
    let applicable: Vec<_> = Conditional::ALL.into_iter().filter(|k| k.applies(&c)).collect();
    assert_eq!(applicable, [Shodasottari, DwisaptatiSama]);
}

/// Blair's Tithi Pravesha chart for 2026 from JH (`BlairTP2026.txt`).
#[test]
fn tithi_pravesha_2026() {
    let c = chart();
    let (tp, jd) = jyotish::tp::tp_chart(&c, 2026).unwrap();
    let diff = (jd - jh_local((2026, 5, 9, 14, 1, 41))) * 86400.0;
    assert!(diff.abs() <= 1.0, "TP moment {diff:.2} s");
    let dms = |sign: u8, d: u32, m: u32, s: f64| sign as f64 * 30.0 + d as f64 + m as f64 / 60.0 + s / 3600.0;
    #[rustfmt::skip]
    let expected = [
        (Body::Lagna, dms(4, 15, 37, 26.69), 2.0),
        (Body::Planet(Planet::Sun), dms(0, 24, 41, 37.09), 0.1),
        (Body::Planet(Planet::Moon), dms(9, 20, 48, 45.94), 0.1),
        (Body::Planet(Planet::Mars), dms(11, 28, 40, 1.93), 0.1),
        (Body::Planet(Planet::Mercury), dms(0, 18, 43, 24.09), 0.1),
        (Body::Planet(Planet::Jupiter), dms(2, 25, 56, 55.51), 0.1),
        (Body::Planet(Planet::Venus), dms(1, 24, 22, 26.76), 0.1),
        (Body::Planet(Planet::Saturn), dms(11, 15, 51, 26.67), 0.1),
        (Body::Planet(Planet::Rahu), dms(10, 11, 8, 13.91), 0.1),
    ];
    for (b, lon, tol) in expected {
        let d = ((tp.lon(b) - lon + 180.0).rem_euclid(360.0) - 180.0).abs() * 3600.0;
        eprintln!("{b:?} off {d:.2}\"");
        assert!(d <= tol, "{b:?}: {d:.2}\"");
    }
}

/// TP dasas from JH (`BlairTP2026.txt`): Narayana of the TP chart
/// (120 years = 12 lunar months) and Tithi Ashtottari (108 years), both
/// compressed into the TP year.
#[test]
fn tithi_pravesha_dasas_2026() {
    use jyotish::dasa::{ashtottari::Ashtottari, narayana::Narayana, DasaSystem};
    use jyotish::tp::Compressed;
    let c = chart();
    let (tp, _) = jyotish::tp::tp_chart(&c, 2026).unwrap();
    let y = tp.settings.dasa_year_days;
    let check = |sys: &dyn DasaSystem, jh: &[(&str, Ymdhms)]| {
        let ours = sys.mahadasas();
        for (i, (label, t)) in jh.iter().enumerate() {
            assert_eq!(ours[i].label(), *label, "{} MD #{i}", sys.name());
            let diff = (ours[i].start - jh_local(*t)) * 86400.0;
            assert!(diff.abs() <= 2.0, "{} MD #{i} {label}: {diff:.1} s", sys.name());
        }
    };
    let ta = Compressed::new(Box::new(Ashtottari::from_tithi(&tp)), &tp, 108.0, y).unwrap();
    #[rustfmt::skip]
    check(&ta, &[
        ("Ra", (2026, 5, 1, 21, 17, 53)), ("Ve", (2026, 6, 10, 22, 56, 45)), ("Su", (2026, 8, 17, 15, 16, 29)),
        ("Mo", (2026, 9, 6, 17, 25, 36)), ("Ma", (2026, 10, 26, 7, 37, 8)), ("Me", (2026, 11, 21, 19, 34, 19)),
        ("Sa", (2027, 1, 16, 19, 27, 18)), ("Ju", (2027, 2, 18, 5, 22, 8)), ("Ra", (2027, 4, 21, 2, 4, 55)),
    ]);
    let na = Compressed::new(Box::new(Narayana::new(&tp, 1)), &tp, 120.0, y).unwrap();
    #[rustfmt::skip]
    check(&na, &[
        ("Aqu", (2026, 5, 9, 14, 1, 41)), ("Can", (2026, 6, 11, 0, 20, 29)), ("Sag", (2026, 6, 28, 0, 53, 16)),
        ("Tau", (2026, 7, 15, 11, 2, 9)), ("Lib", (2026, 8, 19, 19, 23, 12)), ("Pis", (2026, 9, 9, 11, 53, 25)),
        ("Leo", (2026, 10, 6, 1, 34, 41)), ("Cap", (2026, 10, 21, 14, 6, 18)), ("Gem", (2026, 11, 20, 6, 56, 20)),
        ("Sco", (2026, 12, 19, 21, 37, 10)), ("Ari", (2026, 12, 30, 12, 17, 7)), ("Vir", (2027, 2, 1, 8, 50, 53)),
        ("Aqu", (2027, 2, 16, 19, 35, 55)), ("Can", (2027, 2, 19, 10, 24, 22)), ("Sag", (2027, 3, 9, 15, 29, 34)),
        ("Tau", (2027, 3, 26, 12, 33, 38)), ("Lib", (2027, 3, 26, 12, 33, 38)), ("Pis", (2027, 4, 10, 23, 3, 43)),
        ("Leo", (2027, 4, 19, 5, 37, 58)), ("Cap", (2027, 5, 10, 5, 39, 34)), ("Gem", (2027, 5, 15, 17, 49, 26)),
        ("Sco", (2027, 5, 21, 17, 20, 36)), ("Ari", (2027, 6, 14, 1, 53, 56)), ("Vir", (2027, 6, 17, 3, 15, 57)),
    ]);
    // Subdivision maps back to dasa time and forward again: the parts tile the parent.
    let md = &na.mahadasas()[0];
    let ads = na.subdivide(md);
    assert!((ads[0].start - md.start).abs() * 86400.0 < 0.5 && (ads[11].end - md.end).abs() * 86400.0 < 0.5);
}

/// Blair's TP 2001 from JH (`BlairTP2001.txt`): a TP year of 13
/// lunar months, with Vimshottari (120 years) and Yogini (36) as well.
///
/// JH's TP moment this year is 07:59:17.37 (its planets and lagna agree with
/// ours there to 0.03"), 0.93 s after the exact return of the natal Moon-Sun
/// angle (07:59:16.44, where JH's own positions also put it): JH's search
/// stops short. Dasas that start before the TP move with the Moon by up to
/// a minute for that, so they are checked on a TP chart cast at JH's moment.
#[test]
fn tithi_pravesha_2001() {
    use jyotish::dasa::DasaSystem;
    use jyotish::dasa::{ashtottari::Ashtottari, narayana::Narayana, vimshottari::Vimshottari, yogini::Yogini};
    use jyotish::tp::Compressed;
    let c = chart();
    let (_, jd) = jyotish::tp::tp_chart(&c, 2001).unwrap();
    let diff = (jd - jh_local((2001, 4, 15, 7, 59, 17))) * 86400.0;
    assert!(diff.abs() <= 1.0, "TP moment {diff:.2} s");
    let tp = c.at_jd_exact(jh_local((2001, 4, 15, 7, 59, 17)) + 0.37 / 86400.0).unwrap();
    let y = tp.settings.dasa_year_days;
    let check = |sys: &dyn DasaSystem, jh: &[(&str, Ymdhms)]| {
        let ours = sys.mahadasas();
        for (i, (label, t)) in jh.iter().enumerate() {
            assert_eq!(ours[i].label(), *label, "{} MD #{i}", sys.name());
            let diff = (ours[i].start - jh_local(*t)) * 86400.0;
            assert!(diff.abs() <= 2.0, "{} MD #{i} {label}: {diff:.1} s", sys.name());
        }
    };
    #[rustfmt::skip]
    check(&Compressed::new(Box::new(Ashtottari::from_tithi(&tp)), &tp, 108.0, y).unwrap(), &[
        ("Ra", (2001, 4, 7, 18, 8, 20)), ("Ve", (2001, 5, 21, 2, 27, 54)), ("Su", (2001, 8, 2, 20, 32, 26)),
        ("Mo", (2001, 8, 23, 19, 21, 4)), ("Ma", (2001, 10, 16, 10, 25, 49)), ("Me", (2001, 11, 13, 20, 51, 15)),
        ("Sa", (2002, 1, 13, 9, 28, 29)), ("Ju", (2002, 2, 18, 20, 42, 40)), ("Ra", (2002, 4, 26, 18, 10, 12)),
    ]);
    #[rustfmt::skip]
    check(&Compressed::new(Box::new(Narayana::new(&tp, 1)), &tp, 120.0, y).unwrap(), &[
        ("Tau", (2001, 4, 15, 7, 59, 17)), ("Gem", (2001, 5, 21, 4, 6, 16)), ("Can", (2001, 6, 15, 16, 56, 50)),
        ("Leo", (2001, 7, 7, 11, 34, 5)), ("Vir", (2001, 7, 23, 8, 29, 52)), ("Lib", (2001, 8, 8, 20, 58, 12)),
        ("Sco", (2001, 8, 27, 1, 41, 34)), ("Sag", (2001, 9, 3, 3, 22, 22)), ("Cap", (2001, 9, 18, 16, 34, 9)),
        ("Aqu", (2001, 10, 14, 15, 1, 7)), ("Pis", (2001, 11, 12, 7, 33, 10)), ("Ari", (2001, 12, 14, 2, 20, 57)),
        ("Tau", (2002, 1, 8, 17, 34, 38)), ("Gem", (2002, 1, 11, 23, 16, 13)), ("Can", (2002, 1, 25, 18, 32, 20)),
        ("Leo", (2002, 2, 9, 20, 30, 40)), ("Vir", (2002, 3, 4, 2, 45, 59)), ("Lib", (2002, 3, 27, 6, 45, 27)),
        ("Sco", (2002, 4, 15, 17, 21, 5)), ("Sag", (2002, 5, 17, 16, 30, 29)), ("Cap", (2002, 6, 8, 22, 5, 59)),
        ("Aqu", (2002, 6, 21, 3, 47, 34)), ("Pis", (2002, 6, 30, 18, 24, 50)), ("Ari", (2002, 7, 7, 17, 44, 18)),
    ]);
    #[rustfmt::skip]
    check(&Compressed::new(Box::new(Vimshottari::from_moon(&tp, 0)), &tp, 120.0, y).unwrap(), &[
        ("Su", (2001, 4, 13, 19, 44, 33)), ("Mo", (2001, 5, 3, 6, 37, 13)), ("Ma", (2001, 6, 3, 21, 44, 37)),
        ("Ra", (2001, 6, 26, 9, 29, 8)), ("Ju", (2001, 8, 22, 14, 29, 7)), ("Sa", (2001, 10, 13, 9, 59, 56)),
        ("Me", (2001, 12, 12, 18, 6, 52)), ("Ke", (2002, 2, 5, 2, 46, 42)), ("Ve", (2002, 2, 28, 1, 58, 17)),
    ]);
    #[rustfmt::skip]
    check(&Compressed::new(Box::new(Yogini::from_moon(&tp)), &tp, 36.0, y).unwrap(), &[
        ("Ra", (2001, 4, 9, 1, 38, 32)), ("Mo", (2001, 7, 3, 4, 43, 23)), ("Su", (2001, 7, 14, 19, 59, 44)),
        ("Ju", (2001, 8, 4, 10, 42, 41)), ("Ma", (2001, 9, 5, 19, 47, 3)), ("Me", (2001, 10, 17, 17, 4, 35)),
        ("Sa", (2001, 12, 10, 6, 55, 13)), ("Ve", (2002, 2, 12, 12, 26, 27)),
    ]);
}

/// The dasa panel steps from one period to the next by asking what runs just
/// after it ends. TP sub-periods must tile their parents exactly for that to
/// work across mahadasa boundaries (it used to stop part-way through a year).
#[test]
fn tp_dasa_periods_are_contiguous() {
    use jyotish::dasa::DasaSystem;
    use jyotish::dasa::{ashtottari::Ashtottari, narayana::Narayana, vimshottari::Vimshottari, yogini::Yogini};
    use jyotish::tp::Compressed;
    let c = chart();
    for year in [2001, 2026] {
        let (tp, _) = jyotish::tp::tp_chart(&c, year).unwrap();
        let y = tp.settings.dasa_year_days;
        let systems: Vec<Compressed> = vec![
            Compressed::new(Box::new(Ashtottari::from_tithi(&tp)), &tp, 108.0, y).unwrap(),
            Compressed::new(Box::new(Narayana::new(&tp, 1)), &tp, 120.0, y).unwrap(),
            Compressed::new(Box::new(Vimshottari::from_moon(&tp, 0)), &tp, 120.0, y).unwrap(),
            Compressed::new(Box::new(Yogini::from_moon(&tp)), &tp, 36.0, y).unwrap(),
        ];
        for sys in &systems {
            for level in [2, 3] {
                let mut p = sys.running(tp.jd_ut, level).into_iter().nth(level - 1).unwrap();
                // Step through the whole TP year and a bit.
                while p.end < tp.jd_ut + 400.0 {
                    let next = sys.running(p.end + 1e-7, level);
                    assert_eq!(next.len(), level, "{} {year} level {level}: stops after {}", sys.name(), p.label());
                    let n = next.into_iter().nth(level - 1).unwrap();
                    assert!((n.start - p.end).abs() < 1e-9, "{} {year}: gap after {}", sys.name(), p.label());
                    p = n;
                }
            }
        }
    }
}

/// Transit list against `tests/fixtures/SampleTransitDisplay.txt` (another
/// program's 2026 list, New York time): every line is found, with the same
/// wording, within a minute (the programs' ephemerides differ by up to ~1 s
/// of arc) and positions within 2".
#[test]
fn transit_list_sample_2026() {
    use jyotish::transits::{search, Aspect, Query};
    let q = Query {
        transiting: Planet::ALL.map(Into::into).to_vec(),
        eclipses: true,
        aspects: vec![Aspect::Conjunct, Aspect::Sextile, Aspect::Trine, Aspect::Square],
        to_transiting: Planet::ALL.map(Into::into).to_vec(),
        rasi_ingress: true,
        retro_direct: true,
        lunations: true,
        from: time::julday(2026, 1, 1, 0.0),
        until: time::julday(2026, 4, 3, 0.0),
        ..Default::default()
    };
    let events = search(Settings::default(), &q);
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/SampleTransitDisplay.txt");
    let sample = std::fs::read_to_string(path).unwrap();
    // Words only: positions are compared separately, to 2".
    let words = |s: &str| s.split_whitespace().filter(|w| !w.contains('°')).collect::<Vec<_>>().join(" ");
    let degrees = |s: &str| -> Vec<f64> {
        s.split_whitespace()
            .filter(|w| w.contains('°'))
            .map(|w| {
                let n: Vec<f64> = w
                    .split(|c: char| !c.is_ascii_digit())
                    .filter(|x| !x.is_empty())
                    .map(|x| x.parse().unwrap())
                    .collect();
                n[0] * 3600.0 + n[1] * 60.0 + n.get(2).copied().unwrap_or(0.0)
            })
            .collect()
    };
    for line in sample.lines().filter(|l| !l.trim().is_empty()) {
        let (d, rest) = line.split_at(16);
        let (day, month, year): (u32, u32, i32) =
            (d[0..2].parse().unwrap(), d[3..5].parse().unwrap(), d[6..10].parse().unwrap());
        let (h, m): (f64, f64) = (d[11..13].parse().unwrap(), d[14..16].parse().unwrap());
        // New York: EST until 8 March 2026, then EDT.
        let off = if (month, day) >= (3, 8) { -4.0 } else { -5.0 };
        let jd = time::julday(year, month, day, h + m / 60.0) - off / 24.0;
        let text = rest.trim();
        let hit = events.iter().find(|e| words(&e.text) == words(text) && (e.jd_ut - jd).abs() * 1440.0 <= 1.5);
        let Some(e) = hit else { panic!("not found: {line}") };
        for (a, b) in degrees(&e.text).iter().zip(degrees(text)) {
            assert!((a - b).abs() <= 2.0 || text.contains('′'), "{line}: {}", e.text);
        }
    }
}

/// Chara dasa (K.N. Rao) from JH (`CharaDasha_Blair1-3.png`): the
/// 12 mahadasas, the second-cycle Taurus, and two mahadasas' antardasas.
#[test]
fn chara_kn_rao_dates() {
    use jyotish::dasa::chara::CharaKnRao;
    use jyotish::dasa::DasaSystem;
    let c = chart();
    let d = CharaKnRao::new(&c);
    let check = |p: &jyotish::dasa::Period, label: &str, t: Ymdhms, what: &str| {
        assert_eq!(p.label(), label, "{what}");
        let diff = (p.start - jh_local(t)) * 86400.0;
        assert!(diff.abs() <= 2.0, "{what} {label}: {diff:.1} s");
    };
    #[rustfmt::skip]
    let mds: [(&str, Ymdhms); 13] = [
        ("Tau", (1953, 5, 6, 6, 10, 0)), ("Ari", (1963, 5, 6, 19, 41, 38)), ("Pis", (1964, 5, 6, 1, 50, 48)),
        ("Aqu", (1974, 5, 6, 15, 22, 27)), ("Cap", (1975, 5, 6, 21, 31, 37)), ("Sag", (1979, 5, 6, 22, 8, 16)),
        ("Sco", (1984, 5, 6, 4, 54, 5)), ("Lib", (1990, 5, 6, 17, 49, 4)), ("Vir", (1995, 5, 7, 0, 34, 54)),
        ("Leo", (2000, 5, 6, 7, 20, 43)), ("Can", (2004, 5, 6, 7, 57, 22)), ("Gem", (2010, 5, 6, 20, 52, 21)),
        ("Tau", (2020, 5, 6, 10, 24, 0)),
    ];
    let ours = d.mahadasas();
    for (i, (label, t)) in mds.iter().enumerate() {
        check(&ours[i], label, *t, &format!("MD #{i}"));
    }
    #[rustfmt::skip]
    let ge: [(&str, Ymdhms); 12] = [
        ("Gem-Tau", (2010, 5, 6, 20, 52, 21)), ("Gem-Ari", (2011, 3, 7, 6, 0, 0)), ("Gem-Pis", (2012, 1, 5, 15, 7, 38)),
        ("Gem-Aqu", (2012, 11, 5, 0, 15, 16)), ("Gem-Cap", (2013, 9, 5, 9, 22, 54)), ("Gem-Sag", (2014, 7, 6, 18, 30, 32)),
        ("Gem-Sco", (2015, 5, 7, 3, 38, 11)), ("Gem-Lib", (2016, 3, 6, 12, 45, 49)), ("Gem-Vir", (2017, 1, 4, 21, 53, 27)),
        ("Gem-Leo", (2017, 11, 5, 7, 1, 5)), ("Gem-Can", (2018, 9, 5, 16, 8, 44)), ("Gem-Gem", (2019, 7, 7, 1, 16, 22)),
    ];
    for (i, (label, t)) in ge.iter().enumerate() {
        check(&d.subdivide(&ours[11])[i], label, *t, &format!("Ge AD #{i}"));
    }
    #[rustfmt::skip]
    let ta: [(&str, Ymdhms); 12] = [
        ("Tau-Ari", (2020, 5, 6, 10, 24, 0)), ("Tau-Pis", (2021, 3, 6, 19, 31, 38)), ("Tau-Aqu", (2022, 1, 5, 4, 39, 16)),
        ("Tau-Cap", (2022, 11, 5, 13, 46, 55)), ("Tau-Sag", (2023, 9, 5, 22, 54, 33)), ("Tau-Sco", (2024, 7, 6, 8, 2, 11)),
        ("Tau-Lib", (2025, 5, 6, 17, 9, 49)), ("Tau-Vir", (2026, 3, 7, 2, 17, 27)), ("Tau-Leo", (2027, 1, 5, 11, 25, 6)),
        ("Tau-Can", (2027, 11, 5, 20, 32, 44)), ("Tau-Gem", (2028, 9, 5, 5, 40, 22)), ("Tau-Tau", (2029, 7, 6, 14, 48, 0)),
    ];
    for (i, (label, t)) in ta.iter().enumerate() {
        check(&d.subdivide(&ours[12])[i], label, *t, &format!("Ta AD #{i}"));
    }
}

/// Chara (K.N. Rao) on Blair's TP 2026 chart, compressed into the TP year
/// like the other TP dasas (`CharaCompressed1-2.png`).
#[test]
fn chara_kn_rao_tp_2026() {
    use jyotish::dasa::chara::CharaKnRao;
    use jyotish::dasa::DasaSystem;
    use jyotish::tp::Compressed;
    let c = chart();
    let (tp, _) = jyotish::tp::tp_chart(&c, 2026).unwrap();
    let d = Compressed::new(Box::new(CharaKnRao::new(&tp)), &tp, 120.0, tp.settings.rasi_dasa_year_days).unwrap();
    let check = |p: &jyotish::dasa::Period, label: &str, t: Ymdhms, what: &str| {
        assert_eq!(p.label(), label, "{what}");
        let diff = (p.start - jh_local(t)) * 86400.0;
        assert!(diff.abs() <= 2.0, "{what} {label}: {diff:.1} s");
    };
    #[rustfmt::skip]
    let mds: [(&str, Ymdhms); 12] = [
        ("Leo", (2026, 5, 9, 14, 1, 41)), ("Vir", (2026, 5, 20, 10, 20, 34)), ("Lib", (2026, 6, 4, 23, 36, 6)),
        ("Sco", (2026, 6, 24, 18, 16, 4)), ("Sag", (2026, 7, 7, 13, 1, 22)), ("Cap", (2026, 7, 24, 9, 21, 47)),
        ("Aqu", (2026, 8, 23, 2, 10, 8)), ("Pis", (2026, 9, 24, 23, 3, 47)), ("Ari", (2026, 10, 21, 14, 6, 18)),
        ("Tau", (2026, 11, 23, 1, 53, 7)), ("Gem", (2026, 12, 27, 16, 31, 5)), ("Can", (2027, 1, 26, 5, 26, 6)),
    ];
    let ours = d.mahadasas();
    for (i, (label, t)) in mds.iter().enumerate() {
        check(&ours[i], label, *t, &format!("MD #{i}"));
    }
    let end = (ours[11].end - jh_local((2027, 2, 14, 1, 38, 35))) * 86400.0;
    assert!(end.abs() <= 2.0, "Cn end {end:.1} s");
    #[rustfmt::skip]
    let pi: [(&str, Ymdhms); 12] = [
        ("Pis-Ari", (2026, 9, 24, 23, 3, 47)), ("Pis-Tau", (2026, 9, 27, 3, 32, 34)), ("Pis-Gem", (2026, 9, 29, 5, 36, 17)),
        ("Pis-Can", (2026, 10, 1, 6, 30, 9)), ("Pis-Leo", (2026, 10, 3, 7, 21, 0)), ("Pis-Vir", (2026, 10, 5, 8, 51, 31)),
        ("Pis-Lib", (2026, 10, 7, 11, 24, 36)), ("Pis-Sco", (2026, 10, 9, 15, 22, 34)), ("Pis-Sag", (2026, 10, 11, 21, 20, 47)),
        ("Pis-Cap", (2026, 10, 14, 5, 53, 44)), ("Pis-Aqu", (2026, 10, 16, 16, 49, 29)), ("Pis-Pis", (2026, 10, 19, 4, 26, 29)),
    ];
    let sub = d.subdivide(&ours[7]);
    for (i, (label, t)) in pi.iter().enumerate() {
        check(&sub[i], label, *t, &format!("Pi AD #{i}"));
    }
}

/// Arudha padas A1 (AL) … A12 (UL) with both rules on (JH's default) and both
/// off (`Arudha_bothOff.png`): without Rahu as co-lord of Aq, A10
/// uses Saturn (Vi) and lands in Ar; without the exception, A3 and A7 stay in
/// Cn and Sc.
#[test]
fn arudha_padas_with_and_without_rules() {
    use jyotish::arudha::{bhava_arudhas, ArudhaRules};
    use jyotish::strength::Positions;
    let c = chart();
    let pos = Positions::from_chart(&c, 1);
    let lagna = c.lagna_rasi();
    let names = |rules| bhava_arudhas(&pos, lagna, rules).map(|r| r.abbr());
    let off = ArudhaRules { nodes: false, exception: false };
    assert_eq!(names(off), ["Cp", "Aq", "Cn", "Sg", "Sc", "Le", "Sc", "Li", "Ta", "Ar", "Cn", "Ge"]);
    // Both on: A3 (Moon in Cp, 7th from Cn → Cn) and A7 (Mars in Ta → Sc)
    // move to the 10th (Ar, Le); A10 uses Rahu (Cp) → Sg.
    let on = ArudhaRules::default();
    assert_eq!(names(on), ["Cp", "Aq", "Ar", "Sg", "Sc", "Le", "Le", "Li", "Ta", "Sg", "Cn", "Ge"]);
    assert_eq!(on, ArudhaRules::of(&Settings::default()));
}

/// Arudha padas AL, A2 … A11, UL with both rules off and both on, read from
/// JH's charts (`padas_off/BothOff_*.png`, `BothOn_*.png`): D-1, D-9, D-10 and D-3 of Blair, Merkel and
/// Parton, with the lagna's sign first.
#[test]
fn arudha_padas_three_charts_vs_jh() {
    use jyotish::arudha::{bhava_arudhas, ArudhaRules};
    use jyotish::strength::Positions;
    #[rustfmt::skip]
    let cases = [
        // (file, varga, lagna, both off, both on)
        ("TonyBlair.jhd", 1, "Ta", "Cp Aq Cn Sg Sc Le Sc Li Ta Ar Cn Ge", "Cp Aq Ar Sg Sc Le Le Li Ta Sg Cn Ge"),
        ("TonyBlair.jhd", 9, "Ar", "Ar Vi Aq Ta Sg Sc Ar Vi Ar Ta Ar Cp", "Cp Vi Aq Ta Sg Sc Cp Vi Ar Ta Ta Cp"),
        ("TonyBlair.jhd", 10, "Ar", "Ar Cn Ar Sc Aq Cp Aq Vi Ar Pi Aq Cp", "Cp Cn Ar Sc Sc Cp Aq Pi Ar Pi Sg Cp"),
        ("TonyBlair.jhd", 3, "Vi", "Sc Sg Cn Li Vi Le Cn Aq Ta Aq Pi Ar", "Sc Sg Cn Li Vi Ta Cn Aq Aq Aq Pi Ar"),
        ("AMerkel.jhd", 1, "Sc", "Cp Sg Cn Ge Vi Le Sc Ge Cn Ge Pi Ge", "Cp Vi Ar Li Ge Le Le Pi Ar Ge Sg Ge"),
        ("AMerkel.jhd", 9, "Cp", "Sc Li Pi Ge Vi Li Cn Ge Cn Ar Sc Ge", "Sc Li Sg Ge Vi Li Ar Ge Cn Cp Le Pi"),
        ("AMerkel.jhd", 10, "Aq", "Sg Vi Li Ta Ar Cp Li Cp Sg Pi Sg Cp", "Sg Ge Cn Aq Ar Li Li Cp Sg Pi Vi Li"),
        ("AMerkel.jhd", 3, "Cn", "Sc Ge Sc Aq Cp Le Cn Ge Ta Le Cn Aq", "Sc Ge Sc Aq Cp Le Ar Ge Ta Le Cn Aq"),
        ("DollyParton.jhd", 1, "Le", "Ge Pi Ar Cp Le Sc Li Ta Le Vi Ge Vi", "Ge Sg Cp Cp Le Sc Li Ta Le Vi Pi Vi"),
        ("DollyParton.jhd", 9, "Li", "Ge Cp Li Sc Li Cn Le Sc Aq Ta Le Sc", "Ge Cp Li Sc Li Cn Le Le Aq Ta Ta Sc"),
        ("DollyParton.jhd", 10, "Pi", "Cn Aq Pi Le Cp Aq Ta Li Cn Li Ta Ar", "Cn Aq Pi Le Li Sc Ta Cn Cn Li Ta Sg"),
        ("DollyParton.jhd", 3, "Ar", "Sg Vi Li Vi Ge Cn Ar Ta Le Pi Aq Ta", "Sg Vi Li Vi Ge Cn Cp Aq Le Pi Li Ta"),
    ];
    let off = ArudhaRules { nodes: false, exception: false };
    for (file, n, lagna, both_off, both_on) in cases {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(file);
        let c = Chart::compute(&fileio::load(&path).unwrap(), Settings::default()).unwrap();
        let l = c.varga_rasi(Body::Lagna, n);
        assert_eq!(l.abbr(), lagna, "{file} D-{n} lagna");
        let pos = Positions::from_chart(&c, n);
        for (rules, padas) in [(off, both_off), (ArudhaRules::default(), both_on)] {
            let ours = bhava_arudhas(&pos, l, rules).map(|r| r.abbr()).join(" ");
            assert_eq!(ours, padas, "{file} D-{n} {rules:?}");
        }
    }
}

/// Starts of `periods` against JH's (labels such as "Tau" or "Cap-Vir").
fn check_starts(name: &str, periods: &[jyotish::dasa::Period], jh: &[(&str, Ymdhms)], tol: f64) {
    for (i, (label, t)) in jh.iter().enumerate() {
        let short = periods[i].label().rsplit('-').next().unwrap_or_default().to_string();
        assert_eq!(short, *label, "{name} #{i}");
        let diff = (periods[i].start - jh_local(*t)) * 86400.0;
        assert!(diff.abs() <= tol, "{name} #{i} {label}: {diff:.1} s");
    }
}

/// The "Other" dasas of the natal chart from JH (`more_dashas/*_1.png`
/// and `*_2.png`): first 12 mahadasas and one mahadasa's antardasas each.
#[test]
fn other_dasas_natal() {
    use jyotish::dasa::kalachakra::Kalachakra;
    use jyotish::dasa::rasi_dasas::{Kind, RasiDasa};
    use jyotish::dasa::DasaSystem;
    let c = chart();
    let nth = |sys: &dyn DasaSystem, label: &str, k: usize| {
        sys.mahadasas().into_iter().filter(|p| p.label() == label).nth(k).unwrap()
    };

    let lk = RasiDasa::new(&c, Kind::LagnaKendradi);
    #[rustfmt::skip]
    check_starts("Lagna Kendradi", &lk.mahadasas(), &[
        ("Tau", (1953, 5, 6, 6, 10, 0)), ("Aqu", (1964, 5, 6, 1, 50, 48)), ("Sco", (1965, 5, 6, 7, 59, 58)),
        ("Leo", (1971, 5, 6, 20, 54, 57)), ("Ari", (1976, 5, 6, 3, 40, 47)), ("Cap", (1977, 5, 6, 9, 49, 56)),
        ("Lib", (1981, 5, 6, 10, 26, 36)), ("Can", (1987, 5, 6, 23, 21, 35)), ("Pis", (1993, 5, 6, 12, 16, 34)),
        ("Sag", (2003, 5, 7, 1, 48, 12)), ("Vir", (2008, 5, 6, 8, 34, 2)), ("Gem", (2013, 5, 6, 15, 19, 51)),
        ("Tau", (2023, 5, 7, 4, 51, 29)), ("Aqu", (2024, 5, 6, 11, 0, 39)), ("Sco", (2035, 5, 7, 6, 41, 28)),
    ], 2.0);
    #[rustfmt::skip]
    check_starts("Lagna Kendradi Aq ADs", &lk.subdivide(&nth(&lk, "Aqu", 1)), &[
        ("Ari", (2024, 5, 6, 11, 0, 39)), ("Tau", (2025, 4, 6, 6, 39, 3)), ("Gem", (2026, 3, 7, 2, 17, 27)),
        ("Can", (2027, 2, 4, 21, 55, 51)), ("Pis", (2034, 6, 6, 11, 3, 4)),
    ][..4], 2.0);

    let dr = RasiDasa::new(&c, Kind::Drigdasa);
    #[rustfmt::skip]
    check_starts("Drigdasa", &dr.mahadasas(), &[
        ("Cap", (1953, 5, 6, 6, 10, 0)), ("Sco", (1957, 5, 6, 6, 46, 39)), ("Leo", (1963, 5, 6, 19, 41, 38)),
        ("Tau", (1968, 5, 6, 2, 27, 28)), ("Aqu", (1979, 5, 6, 22, 8, 16)), ("Lib", (1980, 5, 6, 4, 17, 26)),
        ("Can", (1986, 5, 6, 17, 12, 25)), ("Ari", (1992, 5, 6, 6, 7, 24)), ("Pis", (1993, 5, 6, 12, 16, 34)),
        ("Sag", (2003, 5, 7, 1, 48, 12)), ("Vir", (2008, 5, 6, 8, 34, 2)), ("Gem", (2013, 5, 6, 15, 19, 51)),
        ("Cap", (2023, 5, 7, 4, 51, 29)), ("Sco", (2031, 5, 7, 6, 4, 48)),
    ], 2.0);
    #[rustfmt::skip]
    check_starts("Drigdasa Cp ADs", &dr.subdivide(&nth(&dr, "Cap", 1)), &[
        ("Vir", (2023, 5, 7, 4, 51, 29)), ("Leo", (2024, 1, 5, 16, 57, 36)), ("Can", (2024, 9, 5, 5, 3, 43)),
        ("Gem", (2025, 5, 6, 17, 9, 49)), ("Tau", (2026, 1, 5, 5, 15, 56)), ("Ari", (2026, 9, 5, 17, 22, 2)),
        ("Pis", (2027, 5, 7, 5, 28, 9)), ("Aqu", (2028, 1, 5, 17, 34, 15)), ("Cap", (2028, 9, 5, 5, 40, 22)),
        ("Sag", (2029, 5, 6, 17, 46, 29)), ("Sco", (2030, 1, 5, 5, 52, 35)), ("Lib", (2030, 9, 5, 17, 58, 42)),
    ], 2.0);

    let ns = RasiDasa::new(&c, Kind::NiryaanaShoola);
    #[rustfmt::skip]
    check_starts("Niryaana Shoola", &ns.mahadasas(), &[
        ("Sag", (1953, 5, 6, 6, 10, 0)), ("Cap", (1962, 5, 6, 13, 32, 29)), ("Aqu", (1969, 5, 6, 8, 36, 38)),
        ("Pis", (1977, 5, 6, 9, 49, 56)), ("Ari", (1986, 5, 6, 17, 12, 25)), ("Tau", (1993, 5, 6, 12, 16, 34)),
        ("Gem", (2001, 5, 6, 13, 29, 53)), ("Can", (2010, 5, 6, 20, 52, 21)), ("Leo", (2017, 5, 6, 15, 56, 30)),
        ("Vir", (2025, 5, 6, 17, 9, 49)), ("Lib", (2034, 5, 7, 0, 32, 18)), ("Sco", (2041, 5, 6, 19, 36, 27)),
    ], 2.0);
    #[rustfmt::skip]
    check_starts("Niryaana Shoola Vi ADs", &ns.subdivide(&nth(&ns, "Vir", 0)), &[
        ("Tau", (2025, 5, 6, 17, 9, 49)), ("Ari", (2026, 2, 4, 15, 46, 42)), ("Pis", (2026, 11, 5, 14, 23, 34)),
        ("Aqu", (2027, 8, 6, 13, 0, 26)), ("Cap", (2028, 5, 6, 11, 37, 19)), ("Sag", (2029, 2, 4, 10, 14, 11)),
        ("Sco", (2029, 11, 5, 8, 51, 3)), ("Lib", (2030, 8, 6, 7, 27, 56)), ("Vir", (2031, 5, 7, 6, 4, 48)),
        ("Leo", (2032, 2, 5, 4, 41, 41)), ("Can", (2032, 11, 5, 3, 18, 33)), ("Gem", (2033, 8, 6, 1, 55, 25)),
    ], 2.0);

    let sh = RasiDasa::new(&c, Kind::Shoola);
    #[rustfmt::skip]
    check_starts("Shoola", &sh.mahadasas(), &[
        ("Tau", (1953, 5, 6, 6, 10, 0)), ("Gem", (1962, 5, 6, 13, 32, 29)), ("Can", (1971, 5, 6, 20, 54, 57)),
        ("Leo", (1980, 5, 6, 4, 17, 26)), ("Vir", (1989, 5, 6, 11, 39, 55)), ("Lib", (1998, 5, 6, 19, 2, 23)),
        ("Sco", (2007, 5, 7, 2, 24, 52)), ("Sag", (2016, 5, 6, 9, 47, 21)), ("Cap", (2025, 5, 6, 17, 9, 49)),
        ("Aqu", (2034, 5, 7, 0, 32, 18)), ("Pis", (2043, 5, 7, 7, 54, 46)), ("Ari", (2052, 5, 6, 15, 17, 15)),
    ], 2.0);
    #[rustfmt::skip]
    check_starts("Shoola Cp ADs", &sh.subdivide(&nth(&sh, "Cap", 0)), &[
        ("Cap", (2025, 5, 6, 17, 9, 49)), ("Aqu", (2026, 2, 4, 15, 46, 42)), ("Pis", (2026, 11, 5, 14, 23, 34)),
        ("Ari", (2027, 8, 6, 13, 0, 26)), ("Sag", (2033, 8, 6, 1, 55, 25)),
    ][..4], 2.0);

    // Kalachakra: Moon in Shravana 3 (apasavya); JH's paramayush 83.
    let kc = Kalachakra::new(&c);
    assert_eq!(kc.paramayush(), 83.0);
    // Shravana pada 3 (apasavya, Table 46: Vi … Aq): deha Aq, jeeva Vi, as JH.
    assert_eq!(kc.deha_jeeva(), (jyotish::Rasi(10), jyotish::Rasi(5)));
    let mds = kc.mahadasas();
    #[rustfmt::skip]
    check_starts("Kalachakra", &mds, &[
        ("Gem", (1948, 1, 16, 16, 5, 2)), ("Tau", (1957, 1, 15, 23, 27, 31)), ("Ari", (1973, 1, 16, 1, 54, 9)),
        ("Sag", (1980, 1, 16, 20, 58, 17)), ("Cap", (1990, 1, 16, 10, 29, 56)), ("Aqu", (1994, 1, 16, 11, 6, 35)),
        ("Pis", (1998, 1, 16, 11, 43, 15)), ("Ari", (2008, 1, 17, 1, 14, 53)), ("Tau", (2015, 1, 16, 20, 19, 2)),
    ], 6.0);
    let labels: Vec<String> = mds[..9].iter().map(|p| kc.annotation(p).unwrap()).collect();
    assert_eq!(labels, ["Hast3", "Hast2", "Hast1", "UPha4", "UPha3", "UPha2", "UPha1", "PPha4", "PPha3"]);
    let ads = kc.subdivide(&mds[8]);
    #[rustfmt::skip]
    check_starts("Kalachakra Ta ADs", &ads, &[
        ("Tau", (2015, 1, 16, 20, 19, 2)), ("Gem", (2017, 8, 8, 21, 40, 6)), ("Leo", (2019, 1, 16, 20, 55, 42)),
        ("Can", (2019, 11, 5, 1, 51, 1)), ("Vir", (2023, 3, 16, 8, 7, 25)), ("Lib", (2024, 8, 23, 7, 23, 1)),
        ("Sco", (2027, 3, 16, 8, 44, 4)), ("Pis", (2028, 4, 28, 10, 49, 32)), ("Ari", (2029, 12, 3, 20, 40, 12)),
    ], 6.0);
    assert_eq!(kc.annotation(&ads[7]).as_deref(), Some("UPha1"));
}

/// The same dasas of the Tithi Pravesha 2026 chart, compressed into its year
/// (`more_dashas/*_TP2026_*.png`).
#[test]
fn other_dasas_tp_2026() {
    use jyotish::dasa::kalachakra::Kalachakra;
    use jyotish::dasa::rasi_dasas::{Kind, RasiDasa};
    use jyotish::dasa::DasaSystem;
    use jyotish::tp::Compressed;
    let c = chart();
    let (tp, _) = jyotish::tp::tp_chart(&c, 2026).unwrap();
    let y = tp.settings.rasi_dasa_year_days;
    let rasi = |k: Kind| Compressed::new(Box::new(RasiDasa::new(&tp, k)), &tp, k.tp_cycle_years(), y).unwrap();
    let nth = |sys: &dyn DasaSystem, label: &str, k: usize| {
        sys.mahadasas().into_iter().filter(|p| p.label() == label).nth(k).unwrap()
    };

    let lk = rasi(Kind::LagnaKendradi);
    #[rustfmt::skip]
    check_starts("Lagna Kendradi TP", &lk.mahadasas(), &[
        ("Aqu", (2026, 5, 9, 14, 1, 41)), ("Tau", (2026, 6, 11, 0, 20, 29)), ("Leo", (2026, 7, 15, 11, 2, 9)),
        ("Sco", (2026, 7, 30, 21, 27, 32)), ("Pis", (2026, 8, 11, 4, 6, 13)), ("Gem", (2026, 9, 6, 18, 48, 8)),
        ("Vir", (2026, 10, 6, 1, 34, 41)), ("Sag", (2026, 10, 21, 14, 6, 18)), ("Ari", (2026, 11, 7, 10, 37, 52)),
        ("Can", (2026, 12, 10, 8, 57, 34)), ("Lib", (2026, 12, 27, 16, 31, 5)), ("Cap", (2027, 1, 18, 9, 46, 23)),
        ("Aqu", (2027, 2, 16, 19, 35, 55)), ("Tau", (2027, 2, 19, 10, 24, 22)), ("Leo", (2027, 2, 19, 10, 24, 22)),
    ], 2.0);
    #[rustfmt::skip]
    check_starts("Lagna Kendradi TP Cp ADs", &lk.subdivide(&nth(&lk, "Cap", 1)), &[
        ("Pis", (2027, 7, 2, 14, 34, 34)), ("Aqu", (2027, 7, 3, 0, 56, 25)), ("Cap", (2027, 7, 3, 11, 13, 20)),
    ], 2.0);

    let dr = rasi(Kind::Drigdasa);
    #[rustfmt::skip]
    check_starts("Drigdasa TP", &dr.mahadasas(), &[
        ("Ari", (2026, 5, 9, 14, 1, 41)), ("Leo", (2026, 6, 11, 0, 20, 29)), ("Sco", (2026, 6, 24, 18, 16, 4)),
        ("Aqu", (2026, 7, 7, 13, 1, 22)), ("Tau", (2026, 8, 8, 13, 14, 8)), ("Can", (2026, 9, 12, 7, 21, 46)),
        ("Lib", (2026, 9, 30, 14, 15, 24)), ("Cap", (2026, 10, 21, 14, 6, 18)), ("Gem", (2026, 11, 20, 6, 56, 20)),
        ("Vir", (2026, 12, 19, 21, 37, 10)), ("Sag", (2027, 1, 2, 14, 25, 9)), ("Pis", (2027, 1, 21, 0, 17, 37)),
    ], 2.0);
    #[rustfmt::skip]
    check_starts("Drigdasa TP Li ADs", &dr.subdivide(&nth(&dr, "Lib", 0)), &[
        ("Pis", (2026, 9, 30, 14, 15, 24)), ("Aqu", (2026, 10, 2, 4, 9, 59)), ("Cap", (2026, 10, 3, 18, 16, 41)),
        ("Sag", (2026, 10, 5, 8, 51, 31)),
    ], 2.0);

    // Saturn in Pi makes Niryaana Shoola dasa go forward from there.
    let ns = rasi(Kind::NiryaanaShoola);
    #[rustfmt::skip]
    check_starts("Niryaana Shoola TP", &ns.mahadasas(), &[
        ("Pis", (2026, 5, 9, 14, 1, 41)), ("Ari", (2026, 6, 11, 16, 32, 37)), ("Tau", (2026, 7, 7, 13, 1, 22)),
        ("Gem", (2026, 8, 5, 20, 9, 37)), ("Can", (2026, 9, 7, 10, 59, 19)), ("Leo", (2026, 10, 3, 7, 21, 0)),
        ("Vir", (2026, 11, 1, 14, 16, 34)), ("Lib", (2026, 12, 4, 17, 25, 21)), ("Sco", (2026, 12, 30, 12, 17, 7)),
        ("Sag", (2027, 1, 29, 3, 53, 56)), ("Cap", (2027, 3, 4, 0, 57, 14)), ("Aqu", (2027, 3, 29, 17, 20, 35)),
    ], 2.0);
    #[rustfmt::skip]
    check_starts("Niryaana Shoola TP Le ADs", &ns.subdivide(&nth(&ns, "Leo", 0)), &[
        ("Pis", (2026, 10, 3, 7, 21, 0)), ("Aqu", (2026, 10, 5, 14, 25, 6)), ("Cap", (2026, 10, 7, 22, 49, 7)),
    ], 2.0);

    let sh = rasi(Kind::Shoola);
    #[rustfmt::skip]
    check_starts("Shoola TP", &sh.mahadasas(), &[
        ("Aqu", (2026, 5, 9, 14, 1, 41)), ("Pis", (2026, 6, 8, 3, 12, 26)), ("Ari", (2026, 7, 7, 13, 1, 22)),
        ("Tau", (2026, 8, 5, 20, 9, 37)), ("Gem", (2026, 9, 4, 1, 47, 29)), ("Can", (2026, 10, 3, 7, 21, 0)),
        ("Leo", (2026, 11, 1, 14, 16, 34)), ("Vir", (2026, 11, 30, 23, 43, 23)), ("Lib", (2026, 12, 30, 12, 17, 7)),
        ("Sco", (2027, 1, 29, 3, 53, 56)), ("Sag", (2027, 2, 27, 21, 56, 18)), ("Cap", (2027, 3, 29, 17, 20, 35)),
    ], 2.0);
    #[rustfmt::skip]
    check_starts("Shoola TP Cn ADs", &sh.subdivide(&nth(&sh, "Can", 0)), &[
        ("Cap", (2026, 10, 3, 7, 21, 0)), ("Aqu", (2026, 10, 5, 14, 25, 6)), ("Pis", (2026, 10, 7, 22, 49, 7)),
    ], 2.0);

    // Sudasa keeps the natal Sree Lagna (its sign and balance). JH starts the
    // movable group from Cp where we start from Ar (Su and Me there against
    // the Moon in Cp); the other groups agree to the second.
    let su = Compressed::new(Box::new(RasiDasa::with_natal(&tp, &c, Kind::Sudasa)), &tp, 120.0, y).unwrap();
    let mds = su.mahadasas();
    #[rustfmt::skip]
    check_starts("Sudasa TP", &mds, &[
        ("Pis", (2026, 5, 9, 14, 1, 41)), ("Gem", (2026, 5, 13, 16, 45, 53)), ("Vir", (2026, 6, 12, 1, 33, 28)),
        ("Sag", (2026, 6, 26, 0, 51, 7)),
    ], 2.0);
    #[rustfmt::skip]
    check_starts("Sudasa TP apoklimas", &mds[8..], &[
        ("Aqu", (2026, 10, 22, 18, 45, 45)), ("Tau", (2026, 11, 24, 2, 31, 0)), ("Leo", (2026, 12, 28, 18, 16, 46)),
        ("Sco", (2027, 1, 13, 17, 22, 36)), ("Pis", (2027, 1, 24, 13, 51, 21)),
    ], 2.0);

    // Kalachakra: TP Moon in Shravana 4; the cycle is the paramayush, 97 years.
    let k = Kalachakra::new(&tp);
    assert_eq!(k.paramayush(), 97.0);
    let kc = Compressed::new(Box::new(k), &tp, 97.0, tp.settings.dasa_year_days).unwrap();
    let mds = kc.mahadasas();
    #[rustfmt::skip]
    check_starts("Kalachakra TP", &mds, &[
        ("Tau", (2026, 4, 24, 2, 17, 44)), ("Gem", (2026, 6, 21, 6, 42, 45)), ("Leo", (2026, 7, 24, 10, 44, 23)),
        ("Can", (2026, 8, 11, 16, 52, 43)), ("Vir", (2026, 10, 27, 17, 48, 34)), ("Lib", (2026, 11, 29, 2, 10, 19)),
        ("Sco", (2027, 1, 26, 12, 51, 2)), ("Pis", (2027, 2, 21, 10, 38, 49)), ("Aqu", (2027, 3, 30, 4, 32, 46)),
    ], 10.0);
    let labels: Vec<String> = mds[..9].iter().map(|p| kc.annotation(p).unwrap()).collect();
    assert_eq!(labels, ["PPha3", "PPha2", "PPha1", "Magh4", "Magh3", "Magh2", "Magh1", "Asre4", "Asre3"]);
    #[rustfmt::skip]
    check_starts("Kalachakra TP Cn ADs", &kc.subdivide(&mds[3]), &[
        ("Can", (2026, 8, 11, 16, 52, 43)), ("Vir", (2026, 8, 28, 9, 1, 21)), ("Lib", (2026, 9, 4, 1, 34, 56)),
        ("Sco", (2026, 9, 15, 19, 15, 42)), ("Pis", (2026, 9, 21, 17, 55, 36)), ("Ari", (2026, 9, 29, 10, 11, 56)),
        ("Tau", (2026, 10, 4, 8, 53, 19)), ("Gem", (2026, 10, 16, 20, 25, 42)), ("Leo", (2026, 10, 24, 5, 11, 13)),
    ], 10.0);
}

/// Sudasa from JH for Blair, Dolly Parton and Angela Merkel
/// (`more_dashas/Sudasa_*.png`, `sudasa/*.png`): JH's
/// order (groups by modality, each from its strongest sign), the first dasa's
/// balance and a second-cycle first dasa of 12 years minus it.
#[test]
fn sudasa_three_charts() {
    use jyotish::dasa::rasi_dasas::{Kind, RasiDasa};
    use jyotish::dasa::DasaSystem;
    let load = |f: &str| {
        let b = fileio::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(f)).unwrap();
        let zone = b.utc_offset();
        (Chart::compute(&b, Settings::default()).unwrap(), zone)
    };
    let at = |zone: f64, (y, m, d, h, mi, s): Ymdhms| {
        time::julday(y, m, d, h as f64 + mi as f64 / 60.0 + s as f64 / 3600.0) - zone / 24.0
    };
    let check = |name: &str, sys: &RasiDasa, zone: f64, tol: f64, jh: &[(&str, Ymdhms)]| {
        let ours = sys.mahadasas();
        for (i, (label, t)) in jh.iter().enumerate() {
            assert_eq!(ours[i].label(), *label, "{name} #{i}");
            let diff = (ours[i].start - at(zone, *t)) * 86400.0;
            assert!(diff.abs() <= tol, "{name} #{i} {label}: {diff:.1} s");
        }
    };

    let (c, z) = load("TonyBlair.jhd");
    let su = RasiDasa::new(&c, Kind::Sudasa);
    #[rustfmt::skip]
    check("Blair", &su, z, 6.0, &[
        ("Pis", (1953, 5, 6, 6, 10, 0)), ("Gem", (1954, 11, 22, 0, 50, 18)), ("Vir", (1964, 11, 21, 14, 21, 57)),
        ("Sag", (1969, 11, 21, 21, 7, 46)), ("Cap", (1974, 11, 22, 3, 53, 35)), ("Ari", (1978, 11, 22, 4, 30, 15)),
        ("Can", (1979, 11, 22, 10, 39, 25)), ("Lib", (1985, 11, 21, 23, 34, 24)), ("Tau", (1991, 11, 22, 12, 29, 23)),
        ("Leo", (2002, 11, 22, 8, 10, 11)), ("Sco", (2007, 11, 22, 14, 56, 0)), ("Aqu", (2013, 11, 22, 3, 51, 0)),
        ("Pis", (2014, 11, 22, 10, 0, 9)), ("Gem", (2025, 5, 6, 17, 9, 49)), ("Vir", (2027, 5, 7, 5, 28, 9)),
    ]);
    // Antardasas from the stronger of the dasa sign and its 7th (Sg for Ge).
    let ge = su.mahadasas().into_iter().filter(|p| p.label() == "Gem").nth(1).unwrap();
    let ads = su.subdivide(&ge);
    assert_eq!(ads[0].label(), "Gem-Sag");
    assert!((ads[1].start - at(z, (2025, 7, 6, 14, 11, 21))).abs() * 86400.0 <= 6.0);

    let (c, z) = load("DollyParton.jhd");
    let su = RasiDasa::new(&c, Kind::Sudasa);
    #[rustfmt::skip]
    // The first dasa's balance comes from SL's degree, and 1" of SL is ~30
    // minutes of a 6-year dasa: Parton's ends 169 s early, Merkel's 113 s
    // late, i.e. SL 0.1" and 0.03" apart (within the lagna's agreement with
    // JH). The rest of the first cycle shifts with it; from the second cycle
    // on (12 years minus the balance) the dates agree to the second.
    check("Parton", &su, z, 175.0, &[
        ("Gem", (1946, 1, 19, 20, 25, 0)), ("Pis", (1947, 3, 31, 18, 51, 22)), ("Sag", (1952, 3, 31, 1, 37, 11)),
        ("Vir", (1962, 3, 31, 15, 8, 50)), ("Cap", (1971, 3, 31, 22, 31, 18)), ("Lib", (1978, 3, 31, 17, 35, 27)),
        ("Can", (1981, 3, 31, 12, 2, 57)), ("Ari", (1992, 3, 31, 7, 43, 45)), ("Leo", (1994, 3, 31, 20, 2, 5)),
        ("Tau", (2001, 3, 31, 15, 6, 14)), ("Aqu", (2009, 3, 31, 16, 19, 33)), ("Sco", (2018, 3, 31, 23, 42, 1)),
        ("Gem", (2025, 3, 31, 18, 46, 10)), ("Pis", (2036, 1, 20, 22, 9, 46)), ("Sag", (2043, 1, 20, 17, 13, 55)),
    ]);
    let ge = su.mahadasas().into_iter().filter(|p| p.label() == "Gem").nth(1).unwrap();
    let ads = su.subdivide(&ge);
    let labels: Vec<String> = ads.iter().map(|p| p.label()).collect();
    assert_eq!(labels[..3], ["Gem-Gem", "Gem-Can", "Gem-Leo"]);
    assert!((ads[1].start - at(z, (2026, 2, 23, 17, 3, 8))).abs() * 86400.0 <= 175.0);

    let (c, z) = load("AMerkel.jhd");
    let su = RasiDasa::new(&c, Kind::Sudasa);
    #[rustfmt::skip]
    check("Merkel", &su, z, 175.0, &[
        ("Lib", (1954, 7, 17, 17, 54, 0)), ("Cap", (1957, 8, 11, 17, 36, 4)), ("Ari", (1961, 8, 11, 18, 12, 43)),
        ("Can", (1969, 8, 11, 19, 26, 2)), ("Leo", (1975, 8, 12, 8, 21, 1)), ("Sco", (1976, 8, 11, 14, 30, 11)),
        ("Aqu", (1982, 8, 12, 3, 25, 10)), ("Tau", (1983, 8, 12, 9, 34, 20)), ("Gem", (1986, 8, 12, 4, 1, 49)),
        ("Vir", (1998, 8, 12, 5, 51, 48)), ("Sag", (2001, 8, 12, 0, 19, 17)), ("Pis", (2007, 8, 12, 13, 14, 16)),
        ("Lib", (2016, 8, 11, 20, 36, 45)), ("Cap", (2025, 7, 17, 22, 44, 39)), ("Ari", (2033, 7, 17, 23, 57, 58)),
    ]);
    let cp = su.mahadasas().into_iter().filter(|p| p.label() == "Cap").nth(1).unwrap();
    let ads = su.subdivide(&cp);
    let labels: Vec<String> = ads.iter().map(|p| p.label()).collect();
    assert_eq!(labels[..3], ["Cap-Cap", "Cap-Sag", "Cap-Sco"]);
    assert!((ads[1].start - at(z, (2026, 3, 18, 10, 50, 46))).abs() * 86400.0 <= 175.0);
}

/// Varshaphala 2026 from JH (`tests/varshaphala_blair_2026.txt`): the annual
/// chart, muntha, the 36 sahams of the annual and natal charts and the three
/// annual dasas. Our solar return is 0.03 s earlier than JH's (we keep the
/// exact moment), so the annual lagna is 0.43" behind JH's; sahams with the
/// lagna in them follow it, and Patyayini's lagna dasa ends 2.3 minutes early.
#[test]
fn varshaphala_2026() {
    use jyotish::dasa::{narayana::Narayana, patyayini::Patyayini, DasaSystem, Period};
    use jyotish::tajaka;
    use jyotish::tp::Compressed;
    let text = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/varshaphala_blair_2026.txt"),
    )
    .unwrap();
    let lines: Vec<&str> = text.lines().collect();
    const SIGNS: [&str; 12] = ["Ar", "Ta", "Ge", "Cn", "Le", "Vi", "Li", "Sc", "Sg", "Cp", "Aq", "Pi"];
    // "16 Sc 54' 02.56\"" → longitude
    let lon = |s: &str| {
        let p: Vec<&str> = s.split_whitespace().collect();
        let sign = SIGNS.iter().position(|x| *x == p[1]).unwrap() as f64;
        let m: f64 = p[2].trim_end_matches('\'').parse().unwrap();
        let sec: f64 = p[3].trim_end_matches('"').parse().unwrap();
        sign * 30.0 + p[0].parse::<f64>().unwrap() + m / 60.0 + sec / 3600.0
    };
    let off = |a: f64, b: f64| ((a - b + 180.0).rem_euclid(360.0) - 180.0).abs() * 3600.0;
    // "2026-05-06 (23:19:43)" → JD UT (zone +1)
    let at = |s: &str| {
        let s = s.trim();
        let (d, t) = s.split_once(" (").unwrap();
        let d: Vec<i32> = d.split('-').map(|x| x.parse().unwrap()).collect();
        let t: Vec<u32> = t.trim_end_matches(')').split(':').map(|x| x.parse().unwrap()).collect();
        jh_local((d[0], d[1] as u32, d[2] as u32, t[0], t[1], t[2]))
    };

    let c = chart();
    let (a, jd) = tajaka::annual_chart(&c, 2026).unwrap();
    assert!((jd - jh_local((2026, 5, 6, 23, 19, 43))).abs() * 86400.0 < 1.0);
    assert!(!a.is_day_birth() && c.is_day_birth());
    // Table rows: name, then the longitude from column 24.
    let row = |name: &str| lines.iter().find(|l| l.starts_with(name) && l.contains('"')).unwrap()[24..].to_string();
    assert!(off(a.lagna, lon(&row("Lagna"))) < 0.6);
    for (p, name) in [(Planet::Sun, "Sun"), (Planet::Moon, "Moon"), (Planet::Mars, "Mars"), (Planet::Saturn, "Saturn")]
    {
        assert!(off(a.pos(p).lon, lon(&row(name)[..])) < 0.1, "{name}");
    }
    assert!(off(tajaka::muntha(&c, 2026), lon(&row("Muntha"))) < 0.01);

    // Sahams: the annual list, then the natal one.
    let first = lines.iter().position(|l| l.starts_with("Punya Sahama")).unwrap();
    let natal_first = lines.iter().rposition(|l| l.starts_with("Punya Sahama")).unwrap();
    for (start, chart, tol) in [(first, &a, 0.9), (natal_first, &c, 0.05)] {
        for (i, s) in tajaka::sahams(chart).iter().enumerate() {
            let l = lines[start + i];
            assert!(l.starts_with(s.name), "{} vs {l}", s.name);
            let d = off(s.longitude, lon(&l[19..38]));
            assert!(d < tol, "{}: {d:.2}\"", s.name);
        }
    }

    // A dasa listing in the file: "Name: start - end" lines after `header`.
    let section = |header: &str, skip: usize| -> Vec<(String, f64)> {
        let h = lines.iter().enumerate().filter(|(_, l)| l.contains(header)).nth(skip).unwrap().0;
        lines[h + 1..]
            .iter()
            .skip_while(|l| {
                !l.trim_start().starts_with(|c: char| c.is_ascii_uppercase()) || l.contains("Dasas") || l.contains("MD")
            })
            .take_while(|l| l.contains(" - "))
            .map(|l| {
                let (name, rest) = l.trim().split_once(": ").unwrap();
                (name.to_string(), at(rest.split(" - ").next().unwrap()))
            })
            .collect()
    };
    let check = |ours: &[Period], jh: &[(String, f64)], tol: &dyn Fn(usize) -> f64| {
        assert!(!jh.is_empty());
        for (i, (name, t)) in jh.iter().enumerate() {
            let label = match ours[i].lord() {
                jyotish::dasa::DasaLord::Rasi(r) => r.abbr(),
                l => l.label(),
            };
            assert!(name.starts_with(label) || (name == "Asc" && label == "As"), "#{i} {name} vs {label}");
            let d = (ours[i].start - t) * 86400.0;
            assert!(d.abs() <= tol(i), "#{i} {name}: {d:.1} s");
        }
    };

    // Patyayini: 0.01" in a krisamsa moves a boundary ~3 s; the lagna's dasa
    // (#3 starts at its end) follows the lagna.
    let py = Compressed::with_map(
        Box::new(Patyayini::new(&a)),
        tajaka::sun_compression(&a, 1.0).unwrap(),
        a.settings.dasa_year_days,
        "Varsha",
    );
    let mds = py.mahadasas();
    check(&mds, &section("Patyayini Dasa", 0), &|i| if i == 3 { 150.0 } else { 10.0 });
    check(&py.subdivide(&mds[3]), &section("Patyayini Dasa", 1), &|_| 150.0);

    let sun120 = tajaka::sun_compression(&a, 120.0).unwrap();
    let md = Compressed::with_map(
        Box::new(tajaka::mudda(&c, &a, 2026)),
        sun120.clone(),
        a.settings.dasa_year_days,
        "Varsha",
    );
    let mds = md.mahadasas();
    check(&mds, &section("Mudda/Vimsottari", 0), &|_| 2.0);
    check(&md.subdivide(&mds[4]), &section("Mudda/Vimsottari", 1), &|_| 2.0);

    let muntha = Rasi::of(tajaka::muntha(&c, 2026));
    let na = Compressed::with_map(
        Box::new(Narayana::with_lagna(&a, 1, muntha)),
        sun120,
        a.settings.rasi_dasa_year_days,
        "Varsha",
    );
    let mds = na.mahadasas();
    check(&mds, &section("Narayana Dasa", 0), &|_| 2.0);
    check(&na.subdivide(&mds[8]), &section("Narayana Dasa", 1), &|_| 2.0);
}

/// Mandooka dasa (K.N. Rao) from JH (`tests/mandooka_check.txt`): the
/// mahadasas and one mahadasa's antardasas, natal and Tithi Pravesha 2026,
/// for Blair and Merkel (it does not apply to either, but computes the same).
#[test]
fn mandooka_vs_jh() {
    use jyotish::dasa::rasi_dasas::{mandooka_applies, Kind, RasiDasa};
    use jyotish::dasa::{DasaSystem, Period};
    use jyotish::tp::Compressed;
    let text =
        std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/mandooka_check.txt"))
            .unwrap();
    const SIGNS: [&str; 12] = ["Ar", "Ta", "Ge", "Cn", "Le", "Vi", "Li", "Sc", "Sg", "Cp", "Aq", "Pi"];
    const LONG: [&str; 12] = ["Ari", "Tau", "Gem", "Can", "Leo", "Vir", "Lib", "Sco", "Sag", "Cap", "Aqu", "Pis"];
    // " Sc: 1953-05-06 (6:10:00) - ..." → (sign, local start)
    let row = |l: &str| -> Option<(&str, Ymdhms)> {
        let (sign, rest) = l.trim().split_once(": ")?;
        let i = SIGNS.iter().position(|s| *s == sign)?;
        let (date, rest) = rest.split_once(" (")?;
        let time = rest.split(')').next()?;
        let d: Vec<i32> = date.split('-').map(|x| x.parse().unwrap()).collect();
        let t: Vec<u32> = time.split(':').map(|x| x.parse().unwrap()).collect();
        Some((LONG[i], (d[0], d[1] as u32, d[2] as u32, t[0], t[1], t[2])))
    };
    // Blair's second and third cycles (and the antardasas of the second's
    // first mahadasa) follow "---\nCycles".
    let (text, cycles) = text.split_once("\n---\nCycles").expect("the Cycles section");
    let blocks: Vec<&str> = text.split("\n--").collect();
    assert_eq!(blocks.len(), 4);
    let load = |f: &str| {
        let b = fileio::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(f)).unwrap();
        let zone = b.utc_offset();
        (Chart::compute(&b, Settings::default()).unwrap(), zone)
    };
    let check = |name: &str, sys: &dyn DasaSystem, zone: f64, block: &str| {
        let rows: Vec<(&str, Ymdhms)> = block.lines().filter_map(row).collect();
        assert_eq!(rows.len(), 24, "{name}");
        let at = |(y, m, d, h, mi, s): Ymdhms| {
            time::julday(y, m, d, h as f64 + mi as f64 / 60.0 + s as f64 / 3600.0) - zone / 24.0
        };
        let cmp = |what: &str, ours: &[Period], jh: &[(&str, Ymdhms)]| {
            assert_eq!(ours.len(), 12, "{name} {what}");
            for (i, (p, (label, t))) in ours.iter().zip(jh).enumerate() {
                let short = p.label().rsplit('-').next().unwrap_or_default().to_string();
                assert_eq!(short, *label, "{name} {what} #{i}");
                let diff = (p.start - at(*t)) * 86400.0;
                assert!(diff.abs() <= 2.0, "{name} {what} #{i} {label}: {diff:.1} s");
            }
        };
        // JH's first cycle; later cycles follow it in the same order.
        let mds = sys.mahadasas();
        assert!(mds.len() > 12 && mds[12].lord() == mds[0].lord(), "{name} keeps cycling");
        cmp("MDs", &mds[..12], &rows[..12]);
        let md = mds.iter().find(|p| p.label() == rows[12].0).unwrap();
        cmp("ADs", &sys.subdivide(md), &rows[12..]);
    };
    {
        let (c, zone) = load("TonyBlair.jhd");
        let sys = RasiDasa::new(&c, Kind::Mandooka);
        let at = |(y, m, d, h, mi, s): Ymdhms| {
            time::julday(y, m, d, h as f64 + mi as f64 / 60.0 + s as f64 / 3600.0) - zone / 24.0
        };
        let rows: Vec<(&str, Ymdhms)> = cycles.lines().filter_map(row).collect();
        assert_eq!(rows.len(), 36, "two cycles and an MD's antardasas");
        let mds = sys.mahadasas();
        // JH's cycles 2 and 3 are our mahadasas 13 to 36.
        for (i, (p, (label, t))) in mds[12..36].iter().zip(&rows[..24]).enumerate() {
            assert_eq!(p.label(), *label, "cycle MD #{i}");
            let diff = (p.start - at(*t)) * 86400.0;
            assert!(diff.abs() <= 2.0, "cycle MD #{i} {label}: {diff:.1} s");
        }
        let ads = sys.subdivide(&mds[12]);
        for (i, (p, (label, t))) in ads.iter().zip(&rows[24..]).enumerate() {
            assert_eq!(p.label().rsplit('-').next(), Some(*label), "2040 Sc AD #{i}");
            let diff = (p.start - at(*t)) * 86400.0;
            assert!(diff.abs() <= 2.0, "2040 Sc AD #{i} {label}: {diff:.1} s");
        }
    }
    for (i, file) in ["TonyBlair.jhd", "AMerkel.jhd"].into_iter().enumerate() {
        let (c, zone) = load(file);
        assert!(!mandooka_applies(&c), "{file}");
        check(file, &RasiDasa::new(&c, Kind::Mandooka), zone, blocks[2 * i]);
        let (tp, _) = jyotish::tp::tp_chart(&c, 2026).unwrap();
        let inner = RasiDasa::with_natal(&tp, &c, Kind::Mandooka);
        let cycle = inner.cycle_years();
        let tp_dasa = Compressed::new(Box::new(inner), &tp, cycle, tp.settings.rasi_dasa_year_days).unwrap();
        check(&format!("{file} TP"), &tp_dasa, zone, blocks[2 * i + 1]);
    }
}

/// Navatara table from JH (`tests/nadi_nakshatras.txt`), from the Moon and
/// the lagna, for Blair and Merkel: every tara's lord and three nakshatras,
/// and the nadi nakshatras JH places where the book does (JH counts its
/// special taras over 28 nakshatras with Abhijit, and takes Vainasika as the
/// 22nd and Abhisheka as the 28th, so those can differ).
#[test]
fn navatara_vs_jh() {
    use jyotish::chart::Body;
    use jyotish::navatara::Table;
    const JH: [&str; 27] = [
        "Aswi", "Bhar", "Krit", "Rohi", "Mrig", "Ardr", "Puna", "Push", "Asre", "Magh", "PPha", "UPha", "Hast", "Chit",
        "Swat", "Visa", "Anu", "Jye", "Mool", "PSha", "USha", "Srav", "Dhan", "Sata", "PBha", "UBha", "Reva",
    ];
    let text =
        std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/nadi_nakshatras.txt"))
            .unwrap();
    let mut mismatches = Vec::new();
    for (block, file) in text.split("-----").zip(["TonyBlair.jhd", "AMerkel.jhd"]) {
        let b = fileio::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(file)).unwrap();
        let c = Chart::compute(&b, Settings::default()).unwrap();
        for (part, from) in block.split("Tara (").skip(1).zip([Body::Planet(Planet::Moon), Body::Lagna]) {
            let table = Table::new(&c, from);
            let lines: Vec<&str> = part.lines().filter(|l| !l.trim().is_empty()).collect();
            // Nine tara rows: the last four words are the lord and three nakshatras.
            for (t, l) in lines[1..10].iter().enumerate() {
                let w: Vec<&str> = l.split_whitespace().collect();
                let n = w.len();
                assert_eq!(table.lord(t).name(), w[n - 4], "{file} {from:?} tara {t}");
                for p in 0..3 {
                    assert_eq!(JH[table.rows[t][p].nakshatra], w[n - 3 + p], "{file} {from:?} tara {t} paryaya {p}");
                }
            }
            // Special taras: name, meaning, nakshatra, lord. JH counts them
            // over 28 nakshatras (Abhijit after USha); where that count does
            // not pass Abhijit, the book's nakshatra must be JH's.
            let janma28 = |i: usize| if i > 20 { i + 1 } else { i };
            let j = janma28(table.rows[0][0].nakshatra);
            let jh28 = |count: usize| {
                let i = (j + count - 1) % 28;
                if i == 21 {
                    "Abhi"
                } else {
                    JH[if i > 21 { i - 1 } else { i }]
                }
            };
            for l in &lines[11..] {
                let w: Vec<&str> = l.split_whitespace().collect();
                let (jh_count, book) = match w[0] {
                    "Janma" => (1, Some(1)),
                    "Karma" => (10, Some(10)),
                    "Samudayika" => (18, Some(18)),
                    "Sanghatika" => (16, Some(16)),
                    "Jaati" => (4, Some(4)),
                    "Naidhana" => (7, None),
                    "Desa" => (12, None),
                    "Abhisheka" => (28, Some(27)),
                    "Aadhaana" => (19, Some(19)),
                    "Vainasika" => (22, None),
                    "Maanasa" => (25, Some(25)),
                    x => panic!("{x}"),
                };
                assert_eq!(jh28(jh_count), w[2], "{file} {from:?} {} (JH's scheme)", w[0]);
                let Some(count) = book else { continue };
                let crosses = (1..=jh_count).any(|k| jh28(k) == "Abhi") && jh28(1) != "Abhi";
                let ours = JH[table.cell(count).nakshatra];
                if !crosses && ours != w[2] {
                    mismatches.push(format!("{file} {from:?} {}: ours {ours}, JH {}", w[0], w[2]));
                }
            }
        }
    }
    assert!(mismatches.is_empty(), "{mismatches:#?}");
}

/// Vighati, Varnada and Pranapada lagnas from JH's D-1 tables for Merkel,
/// Blair and Parton (`SpecialLagnas_check.txt`), Jobs, Trump, Loveless and
/// Russia Ancient (`VighatiChecks.txt`). Vighati and Pranapada move
/// 1° every 12 s, so JH's sunrise (1-2 s off ours) is taken out first, read
/// from its hora lagna (1° every 2 min).
#[test]
fn vighati_varnada_pranapada_vs_jh() {
    use jyotish::special::{self, SpecialPoint};
    let dms = |s: u32, d: f64, m: f64, sec: f64| s as f64 * 30.0 + d + m / 60.0 + sec / 3600.0;
    #[rustfmt::skip]
    let cases = [
        // (file, Sun, hora lagna, vighati, varnada, pranapada)
        ("AMerkel.jhd", dms(3, 1.0, 19.0, 52.45), dms(4, 18.0, 34.0, 11.32), dms(6, 28.0, 34.0, 42.45), dms(0, 22.0, 7.0, 43.66), dms(6, 29.0, 7.0, 7.05)),
        ("TonyBlair.jhd", dms(0, 22.0, 9.0, 57.94), dms(1, 14.0, 13.0, 46.39), dms(8, 3.0, 4.0, 4.79), dms(2, 11.0, 39.0, 37.05), dms(8, 3.0, 5.0, 51.72)),
        ("DollyParton.jhd", dms(9, 6.0, 20.0, 9.33), dms(10, 24.0, 33.0, 57.44), dms(1, 13.0, 50.0, 6.17), dms(3, 21.0, 36.0, 39.73), dms(1, 14.0, 24.0, 45.70)),
        // `VighatiChecks.txt`: Sun in fixed signs (Jobs, Trump) and dual signs (Loveless, Russia Ancient).
        ("../../../tests/fixtures/SteveJobs.jhd", dms(10, 12.0, 30.0, 44.92), dms(10, 22.0, 53.0, 56.33), dms(2, 1.0, 2.0, 33.30), dms(3, 29.0, 3.0, 38.19), dms(10, 1.0, 33.0, 39.32)),
        ("../../../tests/fixtures/dTrump.jhd", dms(1, 29.0, 49.0, 26.69), dms(7, 12.0, 21.0, 22.25), dms(8, 7.0, 5.0, 14.70), dms(11, 6.0, 50.0, 59.05), dms(4, 7.0, 18.0, 11.64)),
        ("xml/Loveless Patty.xml", dms(8, 20.0, 30.0, 12.19), dms(4, 27.0, 10.0, 27.97), dms(7, 4.0, 57.0, 23.91), dms(0, 1.0, 18.0, 48.69), dms(11, 5.0, 49.0, 1.01)),
        ("RussiaAncient.xml", dms(5, 23.0, 15.0, 50.22), dms(11, 21.0, 44.0, 9.51), dms(5, 10.0, 11.0, 50.09), dms(6, 19.0, 36.0, 44.12), dms(9, 10.0, 26.0, 35.31)),
    ];
    let diff = |a: f64, b: f64| ((a - b + 180.0).rem_euclid(360.0) - 180.0) * 3600.0;
    for (file, sun, hl, vg, vl, pp) in cases {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(file);
        let c = Chart::compute(&fileio::load(&path).unwrap(), Settings::default()).unwrap();
        let lon = |sp| special::longitude(&c, sp).unwrap();
        // The three start from the Sun: JH's is up to 1.2" off ours (Russia
        // Ancient, 862 AD), worth ~10" in Vighati when read as sunrise time.
        let sun_ahead = diff(sun, c.pos(Planet::Sun).lon) / 3600.0;
        assert!(sun_ahead.abs() < 1.5 / 3600.0, "{file}: Sun {:.2}\"", sun_ahead * 3600.0);
        // JH's sunrise is this many minutes later than ours.
        let late = diff(lon(SpecialPoint::HoraLagna) + sun_ahead, hl) / 3600.0 / 0.5;
        assert!(late.abs() < 2.5 / 60.0, "{file}: JH sunrise {:.2} s off", late * 60.0);
        // Both move 5° a minute.
        let vg_off = diff(lon(SpecialPoint::VighatiLagna) + sun_ahead - late * 5.0, vg);
        let pp_off = diff(lon(SpecialPoint::PranapadaLagna) + sun_ahead - late * 5.0, pp);
        assert!(vg_off.abs() < 1.5, "{file} Vighati: {vg_off:.2}\"");
        assert!(pp_off.abs() < 1.5, "{file} Pranapada: {pp_off:.2}\"");
        // The lagna's degree: Russia Ancient's lagna is 0.4" off JH's.
        assert!(diff(lon(SpecialPoint::VarnadaLagna), vl).abs() < 1.0, "{file} Varnada");
    }
}

/// Kaala, Mrityu, Artha Prahara, Yama Ghantaka, Gulika and Maandi from the
/// JH tables of the test above (`SpecialLagnas_check.txt`,
/// `VighatiChecks.txt`), four day and three night births. Each is the lagna
/// at a moment set by sunrise and sunset, and JH's are 1-2 s off ours, so the
/// lagnas are turned back into times: JH's minus ours must run in a straight
/// line from one end of the day (or night) to the other.
#[test]
fn kaala_group_vs_jh() {
    use jyotish::special::{self, SpecialPoint::*};
    let dms = |s: u32, d: f64, m: f64, sec: f64| s as f64 * 30.0 + d + m / 60.0 + sec / 3600.0;
    let points = [Kaala, Mrityu, ArthaPrahara, YamaGhantaka, Gulika, Maandi];
    #[rustfmt::skip]
    let cases = [
        // (file, points in the order above)
        ("AMerkel.jhd", [dms(4, 23.0, 17.0, 49.28), dms(6, 5.0, 6.0, 30.59), dms(6, 25.0, 53.0, 24.17), dms(7, 17.0, 32.0, 36.69), dms(3, 0.0, 47.0, 58.81), dms(3, 11.0, 36.0, 55.93)]),
        ("TonyBlair.jhd", [dms(5, 4.0, 47.0, 41.75), dms(6, 13.0, 12.0, 30.73), dms(1, 16.0, 31.0, 34.25), dms(2, 15.0, 50.0, 37.68), dms(3, 16.0, 50.0, 56.17), dms(3, 26.0, 25.0, 47.14)]),
        ("DollyParton.jhd", [dms(7, 5.0, 22.0, 54.6), dms(8, 22.0, 21.0, 17.02), dms(3, 16.0, 56.0, 50.67), dms(4, 8.0, 28.0, 17.44), dms(5, 11.0, 14.0, 48.1), dms(5, 22.0, 11.0, 43.59)]),
        ("../../../tests/fixtures/SteveJobs.jhd", [dms(9, 25.0, 6.0, 4.71), dms(5, 12.0, 13.0, 15.86), dms(6, 2.0, 1.0, 36.02), dms(6, 21.0, 36.0, 40.15), dms(7, 21.0, 21.0, 47.75), dms(8, 1.0, 54.0, 29.33)]),
        ("../../../tests/fixtures/dTrump.jhd", [dms(4, 19.0, 46.0, 25.8), dms(6, 4.0, 6.0, 3.79), dms(6, 26.0, 0.0, 59.71), dms(7, 18.0, 20.0, 34.65), dms(2, 24.0, 27.0, 29.7), dms(3, 5.0, 47.0, 20.71)]),
        ("xml/Loveless Patty.xml", [dms(8, 7.0, 28.0, 14.27), dms(3, 23.0, 25.0, 51.03), dms(4, 15.0, 24.0, 47.8), dms(5, 7.0, 39.0, 43.22), dms(6, 10.0, 54.0, 26.96), dms(6, 21.0, 51.0, 26.7)]),
        ("RussiaAncient.xml", [dms(6, 0.0, 7.0, 58.25), dms(6, 28.0, 20.0, 3.33), dms(7, 12.0, 21.0, 23.6), dms(7, 26.0, 47.0, 0.98), dms(8, 22.0, 11.0, 31.18), dms(9, 3.0, 46.0, 47.36)]),
    ];
    let diff = |a: f64, b: f64| ((a - b + 180.0).rem_euclid(360.0) - 180.0) * 3600.0;
    for (file, want) in cases {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(file);
        let c = Chart::compute(&fileio::load(&path).unwrap(), Settings::default()).unwrap();
        let (sr, ss, nsr) = (c.sunrise.unwrap(), c.sunset.unwrap(), c.next_sunrise.unwrap());
        let (start, end) = if c.is_day_birth() { (sr, ss) } else { (ss, nsr) };
        // When the lagna was at `lon`, from a little before `start` on.
        let time_of = |lon: f64| {
            let from = start - 0.01;
            let asc = |t: f64| c.settings.ascendant(t, c.birth.latitude, c.birth.longitude).0;
            let first = asc(from);
            let (mut lo, mut hi) = (from, end + 0.01);
            for _ in 0..50 {
                let mid = (lo + hi) / 2.0;
                if (asc(mid) - first).rem_euclid(360.0) < (lon - first).rem_euclid(360.0) {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            lo
        };
        // (share of the day or night gone, seconds JH is later)
        let late: Vec<(f64, f64)> = points
            .into_iter()
            .zip(want)
            .map(|(sp, jh)| {
                let ours = special::longitude(&c, sp).unwrap();
                assert!(diff(ours, jh).abs() < 45.0, "{file} {}: {:.2}\"", sp.name(), diff(ours, jh));
                let t = time_of(ours);
                ((t - start) / (end - start), (time_of(jh) - t) * 86400.0)
            })
            .collect();
        // Least-squares line through them.
        let n = late.len() as f64;
        let (mx, my) = (late.iter().map(|l| l.0).sum::<f64>() / n, late.iter().map(|l| l.1).sum::<f64>() / n);
        let slope = late.iter().map(|l| (l.0 - mx) * (l.1 - my)).sum::<f64>()
            / late.iter().map(|l| (l.0 - mx).powi(2)).sum::<f64>();
        let at = |x: f64| my + slope * (x - mx);
        assert!(at(0.0).abs() < 2.5 && at(1.0).abs() < 2.5, "{file}: {:.2} s, {:.2} s", at(0.0), at(1.0));
        for (sp, (x, s)) in points.into_iter().zip(late) {
            assert!((s - at(x)).abs() < 0.01, "{file} {}: {:.3} s", sp.name(), s - at(x));
        }
    }
}

/// The varnadas of the twelve houses (research VarnadasCheck.txt): JH's
/// VL, V2 … V12 in D-1 (sign, and the lagna's degree) and their signs in its
/// navamsa column, which come from the D-9 lagna and hora lagna.
#[test]
fn varnadas_vs_jh() {
    use jyotish::special;
    #[rustfmt::skip]
    let cases: [(&str, [usize; 12], [usize; 12]); 3] = [
        // (file, D-1 signs, D-9 signs), Aries = 0.
        ("AMerkel.jhd", [0, 1, 8, 5, 4, 1, 0, 1, 4, 5, 8, 1], [2, 5, 6, 9, 10, 1, 2, 5, 6, 9, 10, 1]),
        ("TonyBlair.jhd", [2, 5, 6, 9, 10, 1, 2, 5, 6, 9, 10, 1], [9, 4, 5, 8, 1, 0, 1, 8, 5, 4, 9, 0]),
        ("xml/Loveless Patty.xml", [0, 1, 8, 5, 4, 1, 0, 1, 4, 5, 8, 1], [0, 1, 8, 5, 8, 1, 0, 1, 8, 5, 8, 1]),
    ];
    for (file, d1, d9) in cases {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(file);
        let c = Chart::compute(&fileio::load(&path).unwrap(), Settings::default()).unwrap();
        let (vs, _) = special::varga_varnadas(&c, 1).unwrap();
        let signs: Vec<usize> = vs.iter().map(|v| (v / 30.0) as usize).collect();
        assert_eq!(signs, d1, "{file} D-1");
        assert!(vs.iter().all(|v| (v.rem_euclid(30.0) - c.lagna.rem_euclid(30.0)).abs() < 1e-9), "{file} degrees");
        // VL here is JH's Varnada Lagna.
        assert!((vs[0] - special::longitude(&c, special::SpecialPoint::VarnadaLagna).unwrap()).abs() < 1e-9);
        let (vs9, _) = special::varga_varnadas(&c, 9).unwrap();
        let signs9: Vec<usize> = vs9.iter().map(|v| (v / 30.0) as usize).collect();
        assert_eq!(signs9, d9, "{file} D-9");
    }
}

/// The varnadas in D-9 with JH's D-9 longitudes (research
/// VarnadasD9_check.txt): VL, V2 … V12 keep the D-9 lagna's degree. The
/// D-1 Varnada lagna taken to D-9 would agree for Blair and Loveless but fall
/// in Li for Merkel, not JH's Ge.
#[test]
fn varnadas_d9_vs_jh() {
    use jyotish::special;
    let dms = |s: u32, d: f64, m: f64, sec: f64| s as f64 * 30.0 + d + m / 60.0 + sec / 3600.0;
    let cases = [
        ("AMerkel.jhd", dms(2, 19.0, 9.0, 32.93)),
        ("TonyBlair.jhd", dms(9, 14.0, 56.0, 33.42)),
        ("xml/Loveless Patty.xml", dms(0, 11.0, 49.0, 18.25)),
    ];
    for (file, vl) in cases {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(file);
        let c = Chart::compute(&fileio::load(&path).unwrap(), Settings::default()).unwrap();
        let (vs, _) = special::varga_varnadas(&c, 9).unwrap();
        let off = ((vs[0] - vl + 180.0).rem_euclid(360.0) - 180.0) * 3600.0;
        assert!(off.abs() < 1.0, "{file}: {off:.2}\"");
        // The Varnada lagna shown with the special lagnas in D-9 is the same.
        let shown = special::varga_longitude(&c, special::SpecialPoint::VarnadaLagna, 9).unwrap();
        assert!((shown - vs[0]).abs() < 1e-9, "{file}: special lagna VL");
    }
}

/// Bhrigu Bindu from the same JH tables: midway from Rahu forward to the
/// Moon (Trump's and Russia Ancient's Moon is over 180° from Rahu).
#[test]
fn bhrigu_bindu_vs_jh() {
    let dms = |s: u32, d: f64, m: f64, sec: f64| s as f64 * 30.0 + d + m / 60.0 + sec / 3600.0;
    let cases = [
        ("AMerkel.jhd", dms(9, 6.0, 36.0, 52.42)),
        ("TonyBlair.jhd", dms(9, 16.0, 15.0, 45.06)),
        ("DollyParton.jhd", dms(3, 6.0, 36.0, 56.17)),
        ("../../../tests/fixtures/SteveJobs.jhd", dms(9, 26.0, 53.0, 25.73)),
        ("../../../tests/fixtures/dTrump.jhd", dms(4, 27.0, 52.0, 33.24)),
        ("xml/Loveless Patty.xml", dms(8, 14.0, 49.0, 37.11)),
        ("RussiaAncient.xml", dms(10, 0.0, 20.0, 22.90)),
    ];
    for (file, bb) in cases {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(file);
        let c = Chart::compute(&fileio::load(&path).unwrap(), Settings::default()).unwrap();
        let d = ((jyotish::special::bhrigu_bindu(&c) - bb + 180.0).rem_euclid(360.0) - 180.0) * 3600.0;
        assert!(d.abs() < 1.0, "{file}: {d:.2}\"");
    }
}

/// Divisional deities from JH (`tests/deities_*.txt`): part, index and name
/// of every point we show (lagna, planets, special lagnas, upagrahas) in all
/// 15 charts with deities, for Blair and Merkel.
#[test]
fn deities_vs_jh() {
    use jyotish::chart::Body;
    use jyotish::deities::deity;
    use jyotish::special::{self, SpecialPoint};
    let mut checked = 0;
    let mut bad = Vec::new();
    for (file, jhd) in [("deities_blair.txt", "TonyBlair.jhd"), ("deities_merkel.txt", "AMerkel.jhd")] {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
        let c = Chart::compute(&fileio::load(&dir.join(jhd)).unwrap(), Settings::default()).unwrap();
        let mut lons: Vec<(String, f64)> = vec![("Lagna".into(), c.lon(Body::Lagna))];
        lons.extend(Planet::ALL.iter().map(|p| (p.name().to_string(), c.pos(*p).lon)));
        for sp in SpecialPoint::LAGNAS.iter().chain(SpecialPoint::UPAGRAHAS.iter()) {
            // Vighati and Pranapada move 5° a minute: JH's sunrise, 1-2 s off
            // ours, moves them across parts (vighati_varnada_pranapada_vs_jh).
            if matches!(sp, SpecialPoint::VighatiLagna | SpecialPoint::PranapadaLagna) {
                continue;
            }
            let name = match sp {
                SpecialPoint::Dhuma => "Dhooma".to_string(),
                SpecialPoint::Indrachapa => "Indra Chapa".to_string(),
                sp => sp.name().to_string(),
            };
            lons.push((name, special::longitude(&c, *sp).unwrap()));
        }
        let text = std::fs::read_to_string(dir.join(file)).unwrap();
        let mut n = 0;
        for line in text.lines() {
            if let Some(i) = line.find("amsa in D-") {
                n = line[i + 10..].split_whitespace().next().unwrap().parse().unwrap();
                continue;
            }
            // "Saturn (R)             9        2     Manushya"
            let Some((body, rest)) = line.split_once("  ") else { continue };
            let body = body.trim_end_matches(" (R)");
            let Some(&(_, lon)) = lons.iter().find(|l| l.0 == body) else { continue };
            let w: Vec<&str> = rest.split_whitespace().collect();
            let (part, index): (u32, usize) = (w[0].parse().unwrap(), w[1].parse().unwrap());
            let name = w[2..].join(" ");
            let d = deity(lon, n).unwrap();
            // D-2's names read "Devas  -  Sun" in JH.
            let same_name = n == 2 || d.name == name;
            // Blair's ghati lagna is 0.006° (a quarter of a second) from a D-45 boundary.
            let edge = jhd == "TonyBlair.jhd" && body == "Ghati Lagna" && n == 45;
            if !edge && (d.part != part || d.index != index || !same_name) {
                bad.push(format!(
                    "{jhd} D-{n} {body}: ours {} {} {}, JH {part} {index} {name}",
                    d.part, d.index, d.name
                ));
            }
            checked += 1;
        }
    }
    assert_eq!(checked, 2 * 15 * 29);
    assert!(bad.is_empty(), "{bad:#?}");
}

/// Dasas compressed into 4 years (JH, `tests/compression_blair_4y.txt`):
/// Vimshottari and Narayana (120-year cycles) and Yogini (36) scaled about
/// the birth moment by 4 / cycle.
#[test]
fn compression_4_years() {
    use jyotish::dasa::{narayana::Narayana, vimshottari::Vimshottari, yogini::Yogini, DasaSystem};
    use jyotish::tp::{Compressed, Linear};
    let c = chart();
    let text = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/compression_blair_4y.txt"),
    )
    .unwrap();
    let blocks: Vec<&str> = text.split("---").collect();
    let compress = |inner: Box<dyn DasaSystem>, cycle: f64, year_days: f64| {
        // The target years are tropical years, as in JH.
        let map = Linear { origin: c.jd_ut, days_per_year: jyotish::tp::TROPICAL_YEAR * 4.0 / cycle };
        Compressed::with_map(inner, std::sync::Arc::new(map), year_days, "")
    };
    // " Moon: 1953-02-19 (14:29:58) - …" → start
    let starts = |block: &str| -> Vec<Ymdhms> {
        block
            .lines()
            .filter_map(|l| {
                let (_, rest) = l.trim().split_once(": ")?;
                let (date, rest) = rest.split_once(" (")?;
                let time = rest.split(')').next()?;
                let d: Vec<i32> = date.split('-').map(|x| x.parse().ok()).collect::<Option<_>>()?;
                let t: Vec<u32> = time.split(':').map(|x| x.parse().ok()).collect::<Option<_>>()?;
                Some((d[0], d[1] as u32, d[2] as u32, t[0], t[1], t[2]))
            })
            .collect()
    };
    let s = c.settings;
    let systems: [(Box<dyn DasaSystem>, f64, f64); 3] = [
        (Box::new(Vimshottari::from_moon(&c, 0)), 120.0, s.dasa_year_days),
        (Box::new(Narayana::new(&c, 1)), 120.0, s.rasi_dasa_year_days),
        (Box::new(Yogini::from_moon(&c)), 36.0, s.dasa_year_days),
    ];
    for ((inner, cycle, days), block) in systems.into_iter().zip(&blocks) {
        let name = inner.name();
        let mds = compress(inner, cycle, days).mahadasas();
        let jh = starts(block);
        assert!(jh.len() >= 8, "{name}");
        let first = mds.iter().position(|p| (p.start - jh_local(jh[0])).abs() < 0.01).expect(&name);
        for (i, t) in jh.iter().enumerate() {
            let diff = (mds[first + i].start - jh_local(*t)) * 86400.0;
            assert!(diff.abs() <= 2.0, "{name} #{i}: {diff:.1} s");
        }
    }
}

/// Stepping the D-1 and D-9 lagna to the next and previous signs lands on
/// the first second of the neighbouring sign.
#[test]
fn lagna_steps() {
    let c = chart();
    for n in [1, 9] {
        let sign = |jd: f64| c.at_jd_exact(jd).unwrap().varga_rasi(jyotish::chart::Body::Lagna, n);
        let here = c.varga_rasi(jyotish::chart::Body::Lagna, n);
        let next = c.varga_lagna_step(n, true).unwrap();
        assert_eq!(sign(next), here.nth(2), "D-{n} next");
        assert_ne!(sign(next - 1.0 / 86400.0), here.nth(2), "D-{n} next is the first second");
        let prev = c.varga_lagna_step(n, false).unwrap();
        assert_eq!(sign(prev), here.nth(0), "D-{n} previous");
        assert_ne!(sign(prev - 1.0 / 86400.0), here.nth(0), "D-{n} previous is the first second");
    }
}

/// Next / Previous Ascendant on the TP 2026 and Varshaphala 2026 charts move
/// the birth time so the annual chart's lagna enters the neighbouring sign.
#[test]
fn annual_lagna_steps() {
    use jyotish::chart::Body;
    let c = chart();
    let tp = |x: &Chart| jyotish::tp::tp_chart(x, 2026).map(|r| r.0);
    let varsha = |x: &Chart| jyotish::tajaka::annual_chart(x, 2026).map(|r| r.0);
    type Annual<'a> = &'a dyn Fn(&Chart) -> Result<Chart, String>;
    let annuals: [Annual; 2] = [&tp, &varsha];
    for annual in annuals {
        for n in [1, 9] {
            let here = annual(&c).unwrap().varga_rasi(Body::Lagna, n);
            for forward in [true, false] {
                let birth = jyotish::tp::annual_lagna_step(&c, n, forward, annual).unwrap();
                let want = if forward { here.nth(2) } else { here.nth(0) };
                let moved = annual(&c.at_jd_exact(birth).unwrap()).unwrap();
                assert_eq!(moved.varga_rasi(Body::Lagna, n), want, "D-{n} forward {forward}");
                // Within a few seconds of the sign's start.
                let earlier = annual(&c.at_jd_exact(birth - 3.0 / 86400.0).unwrap()).unwrap();
                assert_ne!(earlier.varga_rasi(Body::Lagna, n), want, "D-{n} forward {forward}: near the start");
            }
        }
    }
}

/// JH Avasthas for `c`: (planet, age, alertness, moods, activity, intensities).
fn check_avasthas(c: &Chart, expected: [(&str, &str, &str, &str, &str, &str); 9]) {
    use jyotish::avastha::{avasthas, ACTIVITIES};
    let got = avasthas(c);
    for (a, (p, age, alert, moods, act, int)) in got.iter().zip(expected) {
        assert_eq!(a.planet.name(), p);
        assert_eq!(a.age.name(), age, "{p} age");
        assert_eq!(a.alertness.name(), alert, "{p} alertness");
        let m: Vec<&str> = a.moods.iter().map(|m| m.name().split(' ').next().unwrap()).collect();
        assert_eq!(m.join(", "), moods, "{p} mood");
        assert_eq!(ACTIVITIES[a.activity - 1].split(' ').next().unwrap(), act, "{p} activity");
        let i: String = a.intensity.iter().map(|i| &i.name()[..1]).collect();
        assert_eq!(i, int, "{p} intensity");
    }
}

/// JH Avasthas (AvasthasBlair.txt): age, alertness, mood,
/// activity and its intensity for the five sound groups.
#[test]
fn avasthas() {
    let c = chart();
    #[rustfmt::skip]
    let expected: [(&str, &str, &str, &str, &str, &str); 9] = [
        ("Sun", "Vriddha (old)", "Jaagrita (awake)", "Deepta, Mudita, Khala, Garvita", "Prakasana", "DCVDC"),
        ("Moon", "Kumara (adolescent)", "Swapna (dreaming)", "Duhkhita, Khala", "Upavesana", "DCVDC"),
        ("Mars", "Vriddha (old)", "Swapna (dreaming)", "Saanta", "Upavesana", "DCVDC"),
        ("Mercury", "Baala (infant)", "Swapna (dreaming)", "Saanta, Khala", "Aagamana", "DCVDC"),
        ("Jupiter", "Mrita (dead)", "Sushupta (asleep)", "Deena", "Aagama", "DCVDC"),
        ("Venus", "Kumara (adolescent)", "Jaagrita (awake)", "Deepta, Saanta, Garvita", "Aagama", "CVDCV"),
        ("Saturn", "Baala (infant)", "Swapna (dreaming)", "Deena", "Aagama", "CVDCV"),
        ("Rahu", "Yuva (young)", "Swapna (dreaming)", "Deena, Khala", "Aagamana", "CVDCV"),
        ("Ketu", "Yuva (young)", "Sushupta (asleep)", "Duhkhita", "Upavesana", "VDCVD"),
    ];
    check_avasthas(&c, expected);
}

/// JH Avasthas for a made-up 2020 chart (CombTest.jhd; Virgo lagna):
/// Venus combust and retrograde with the Sun, Saturn in its own Capricorn
/// with a debilitated Jupiter in the 5th, Rahu and Ketu exalted.
#[test]
fn avasthas_comb_test() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/CombTest.jhd");
    let c = Chart::compute(&fileio::load(&path).unwrap(), Settings::default()).unwrap();
    #[rustfmt::skip]
    let expected: [(&str, &str, &str, &str, &str, &str); 9] = [
        ("Sun", "Kumara (adolescent)", "Sushupta (asleep)", "Duhkhita", "Aagama", "DCVDC"),
        ("Moon", "Vriddha (old)", "Swapna (dreaming)", "Duhkhita", "Prakasana", "DCVDC"),
        ("Mars", "Vriddha (old)", "Swapna (dreaming)", "Saanta, Khala", "Gamana", "DCVDC"),
        ("Mercury", "Yuva (young)", "Jaagrita (awake)", "Swastha", "Aagama", "CVDCV"),
        ("Jupiter", "Mrita (dead)", "Swapna (dreaming)", "Duhkhita, Khala, Lajjita", "Gamana", "DCVDC"),
        ("Venus", "Kumara (adolescent)", "Jaagrita (awake)", "Swastha, Kopita", "Aagama", "CVDCV"),
        ("Saturn", "Vriddha (old)", "Jaagrita (awake)", "Swastha, Khala", "Gamana", "CVDCV"),
        ("Rahu", "Baala (infant)", "Jaagrita (awake)", "Deepta, Duhkhita, Garvita", "Prakasana", "VDCVD"),
        ("Ketu", "Baala (infant)", "Jaagrita (awake)", "Deepta, Saanta, Garvita", "Upavesana", "VDCVD"),
    ];
    check_avasthas(&c, expected);
}

/// The Iyer (cyclical) vargas against JH's "(Pv)" charts: lagna and planets
/// from `tests/iyer_blair.txt` (`Blair_Iyer_Check.txt`).
#[test]
fn iyer_vargas() {
    let c = chart();
    let text = include_str!("iyer_blair.txt");
    let bodies = [
        Body::Lagna,
        Body::Planet(Planet::Sun),
        Body::Planet(Planet::Moon),
        Body::Planet(Planet::Mars),
        Body::Planet(Planet::Mercury),
        Body::Planet(Planet::Jupiter),
        Body::Planet(Planet::Venus),
        Body::Planet(Planet::Saturn),
        Body::Planet(Planet::Rahu),
        Body::Planet(Planet::Ketu),
        Body::Planet(Planet::Uranus),
        Body::Planet(Planet::Neptune),
        Body::Planet(Planet::Pluto),
    ];
    // Sections in the file's order.
    let sections = [varga::D3_IYER, varga::D4_IYER, varga::D30_IYER, varga::D2_IYER];
    let mut blocks = text.split("\n\n").filter(|b| b.contains("Lagna "));
    for n in sections {
        let block = blocks.next().unwrap();
        let rows: Vec<&str> = block.lines().skip_while(|l| !l.starts_with("Lagna")).take(13).collect();
        for (b, row) in bodies.iter().zip(rows) {
            // "Sun - PK                 6 Ge 29' 53.83" ...": the longitude
            // follows the name (which may contain "(R)").
            let f: Vec<&str> = row.split_whitespace().collect();
            let at = f.iter().position(|w| RASI_ABBR.contains(w)).unwrap() - 1;
            let deg: f64 = f[at].parse().unwrap();
            let min: f64 = f[at + 2].trim_end_matches('\'').parse().unwrap();
            let sec: f64 = f[at + 3].trim_end_matches('"').parse().unwrap();
            let rasi = Rasi(RASI_ABBR.iter().position(|a| *a == f[at + 1]).unwrap() as u8);
            let lon = c.lon(*b);
            let name = varga::short_name(n);
            assert_eq!(varga::varga_rasi(lon, n), rasi, "{b:?} {name} rasi");
            let off = (varga::varga_degree(lon, n) - (deg + min / 60.0 + sec / 3600.0)).abs() * 3600.0;
            // JH's older planetary file differs by up to 0.05" in D-1 for
            // the outer planets; D-n multiplies it.
            let tol =
                if matches!(b, Body::Planet(p) if p.idx() >= 9) { 0.06 } else { 0.004 } * varga::divisions(n) as f64;
            assert!(off <= tol.max(0.02), "{b:?}: {name} degree off by {off:.2}\"");
        }
    }
}

/// D-5, D-6, D-8 and D-11 against Jagannatha Hora: lagna and planets of Blair,
/// Merkel and Parton (`vargas_5_6_8_11.txt`, from `D5_D6_D8_D11__check.txt`).
#[test]
fn vargas_5_6_8_11() {
    let mut checked = 0;
    for block in include_str!("vargas_5_6_8_11.txt").split("\n\n") {
        let mut lines = block.lines();
        let (who, n) = lines.next().unwrap().split_once(" D-").unwrap();
        let n: u32 = n.parse().unwrap();
        let file = match who {
            "Blair" => "TonyBlair.jhd",
            "Merkel" => "AMerkel.jhd",
            _ => "DollyParton.jhd",
        };
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(file);
        let c = Chart::compute(&fileio::load(&path).unwrap(), Settings::default()).unwrap();
        for row in lines {
            let f: Vec<&str> = row.split_whitespace().collect();
            let body = match f[0] {
                "Lagna" => Body::Lagna,
                name => Body::Planet(Planet::ALL.into_iter().find(|p| p.name() == name).unwrap()),
            };
            let at = f.iter().position(|w| RASI_ABBR.contains(w)).unwrap() - 1;
            let deg: f64 = f[at].parse().unwrap();
            let min: f64 = f[at + 2].trim_end_matches('\'').parse().unwrap();
            let sec: f64 = f[at + 3].trim_end_matches('"').parse().unwrap();
            let lon = c.lon(body);
            assert_eq!(
                varga::varga_rasi(lon, n).idx(),
                RASI_ABBR.iter().position(|a| *a == f[at + 1]).unwrap(),
                "{who} D-{n}: {row}"
            );
            let off = (varga::varga_degree(lon, n) - (deg + min / 60.0 + sec / 3600.0)).abs() * 3600.0;
            // In D-1 terms; the outer planets come from JH's older file.
            let tol = if matches!(body, Body::Planet(p) if p.idx() >= 9) { 0.08 } else { 0.005 } * n as f64;
            assert!(off <= tol, "{who} D-{n}: off by {off:.2}\": {row}");
            checked += 1;
        }
    }
    assert_eq!(checked, 3 * 4 * 13);
}

const RASI_ABBR: [&str; 12] = ["Ar", "Ta", "Ge", "Cn", "Le", "Vi", "Li", "Sc", "Sg", "Cp", "Aq", "Pi"];

/// The D24-Rev, D2-US, D2-KN and D2-SN variants against Jagannatha Hora (Lahiri):
/// lagna and planets of Blair and Merkel from `tests/variants_check.txt`
/// and `tests/variants_check_sn.txt` (`Variants/3_variants_check.txt`,
/// `D2_SN_check.txt`).
#[test]
fn variant_vargas() {
    let merkel = {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/AMerkel.jhd");
        Chart::compute(&fileio::load(&path).unwrap(), Settings::default()).unwrap()
    };
    let bodies = [
        Body::Lagna,
        Body::Planet(Planet::Sun),
        Body::Planet(Planet::Moon),
        Body::Planet(Planet::Mars),
        Body::Planet(Planet::Mercury),
        Body::Planet(Planet::Jupiter),
        Body::Planet(Planet::Venus),
        Body::Planet(Planet::Saturn),
        Body::Planet(Planet::Rahu),
        Body::Planet(Planet::Ketu),
        Body::Planet(Planet::Uranus),
        Body::Planet(Planet::Neptune),
        Body::Planet(Planet::Pluto),
    ];
    // Sections in the files' order (`D2_SN_check.txt`: D2-SN, Blair then Merkel).
    let text = [include_str!("variants_check.txt"), include_str!("variants_check_sn.txt")].join("\n\n");
    let sections = [
        (varga::D24_REV, "Blair"),
        (varga::D24_REV, "Merkel"),
        (varga::D2_US, "Blair"),
        (varga::D2_US, "Merkel"),
        (varga::D2_KN, "Blair"),
        (varga::D2_KN, "Merkel"),
        (varga::D2_SN, "Blair"),
        (varga::D2_SN, "Merkel"),
    ];
    let mut blocks = text.split("\n\n").filter(|b| b.contains("Lagna "));
    for (n, who) in sections {
        let c = if who == "Blair" { chart() } else { merkel.clone() };
        let block = blocks.next().unwrap();
        let rows: Vec<&str> = block.lines().skip_while(|l| !l.starts_with("Lagna")).take(13).collect();
        for (b, row) in bodies.iter().zip(rows) {
            let f: Vec<&str> = row.split_whitespace().collect();
            let at = f.iter().position(|w| RASI_ABBR.contains(w)).unwrap() - 1;
            let deg: f64 = f[at].parse().unwrap();
            let min: f64 = f[at + 2].trim_end_matches('\'').parse().unwrap();
            let sec: f64 = f[at + 3].trim_end_matches('"').parse().unwrap();
            let rasi = Rasi(RASI_ABBR.iter().position(|a| *a == f[at + 1]).unwrap() as u8);
            let lon = c.lon(*b);
            let name = varga::short_name(n);
            assert_eq!(varga::varga_rasi(lon, n), rasi, "{who} {b:?} {name} rasi");
            let off = (varga::varga_degree(lon, n) - (deg + min / 60.0 + sec / 3600.0)).abs() * 3600.0;
            let tol =
                if matches!(b, Body::Planet(p) if p.idx() >= 9) { 0.06 } else { 0.004 } * varga::divisions(n) as f64;
            assert!(off <= tol.max(0.02), "{who} {b:?}: {name} degree off by {off:.2}\"");
        }
    }
}

/// Bhava chalit houses against Jagannatha Hora's bhava tables (Porphyry and
/// Placidus, Lahiri): each house's start and middle (cusp), and the planets
/// in it (`tests/bhava_chalit_blair.txt`,
/// `Variants/BhavaChalit/BhavaChalit_Blair.txt`).
#[test]
fn bhava_chalit_blair() {
    use jyotish::western::{chalit, HouseSystem};
    let c = chart();
    let text = include_str!("bhava_chalit_blair.txt");
    let dms = |f: &[&str]| -> f64 {
        let deg: f64 = f[0].parse().unwrap();
        let r = RASI_ABBR.iter().position(|a| *a == f[1]).unwrap() as f64;
        let min: f64 = f[2].trim_end_matches('\'').parse().unwrap();
        let sec: f64 = f[3].trim_end_matches('"').parse().unwrap();
        30.0 * r + deg + min / 60.0 + sec / 3600.0
    };
    let abbr = |p: Planet| match p {
        Planet::Sun => "Su",
        Planet::Moon => "Mo",
        Planet::Mars => "Ma",
        Planet::Mercury => "Me",
        Planet::Jupiter => "Ju",
        Planet::Venus => "Ve",
        Planet::Saturn => "Sa",
        Planet::Rahu => "Ra",
        Planet::Ketu => "Ke",
        Planet::Uranus => "Ur",
        Planet::Neptune => "Ne",
        Planet::Pluto => "Pl",
    };
    for (system, block) in
        [HouseSystem::Porphyry, HouseSystem::Placidus].into_iter().zip(text.split("Blair - ").skip(1))
    {
        let ch = chalit(&c, system);
        let rows: Vec<&str> = block.lines().filter(|l| l.starts_with(|ch: char| ch.is_ascii_digit())).collect();
        assert_eq!(rows.len(), 12, "{system:?}");
        for (i, row) in rows.iter().enumerate() {
            let f: Vec<&str> = row.split_whitespace().collect();
            let (start, cusp) = (dms(&f[1..5]), dms(&f[5..9]));
            let off = |a: f64, b: f64| jyotish::wrap180(a - b).abs() * 3600.0;
            assert!(
                off(ch.starts[i], start) < 0.5,
                "{system:?} house {} start off {:.2}\"",
                i + 1,
                off(ch.starts[i], start)
            );
            assert!(
                off(ch.cusps[i], cusp) < 0.5,
                "{system:?} house {} cusp off {:.2}\"",
                i + 1,
                off(ch.cusps[i], cusp)
            );
            let listed: Vec<&str> = f[13..].iter().map(|w| w.trim_end_matches(',')).collect();
            let mut ours: Vec<&str> =
                Planet::ALL.into_iter().filter(|&p| ch.house_of(c.lon(Body::Planet(p))) == i + 1).map(abbr).collect();
            if i == 0 {
                ours.insert(0, "As");
            }
            let mut want = listed.clone();
            want.sort();
            ours.sort();
            assert_eq!(ours, want, "{system:?} house {}", i + 1);
        }
    }
}

/// The yogas in Blair's rasi chart: Taurus lagna with Mars and Jupiter, Sun
/// and Mercury in the 12th, Moon and Rahu in the 9th, Venus in the 11th,
/// Saturn in the 5th; the pairs of a conjunction count, and the source and
/// chapter follow each one's results. Saturn rules the 9th and 10th (a
/// yogakaraka); the 4th and 5th lords (Sun, Mercury) are joined and the 1st
/// and 9th (Venus, Saturn) in mutual aspect, two raja yogas; the 8th and 12th
/// lords (Jupiter, Mars) are joined, a Viparita yoga, but Venus, the 6th lord,
/// is not in it: its exchange with Jupiter is of the 1st and 11th signs, not
/// of a dusthana's; Rahu's aspect on the lagna does not count (only the seven
/// planets).
#[test]
fn saravali_and_garga_yogas_blair() {
    use jyotish::yogas::YogaSource;
    let found: Vec<(YogaSource, u32, String, String)> = jyotish::yogas::yogas(&chart(), 1)
        .into_iter()
        .map(|y| (y.source, y.chapter, y.name.to_string(), y.givers))
        .collect();
    let s = |ch: u32, name: &str, givers: &str| (YogaSource::Saravali, ch, name.to_string(), givers.to_string());
    let g = |ch: u32, name: &str, givers: &str| (YogaSource::Garga, ch, name.to_string(), givers.to_string());
    let m = |ch: u32, name: &str, givers: &str| (YogaSource::Main, ch, name.to_string(), givers.to_string());
    assert_eq!(
        found,
        vec![
            m(1, "Kendra–trikona raja yoga (BPHS)", "Su, Me; Ve, Sa"),
            m(1, "Yogakaraka (BPHS)", "Sa"),
            m(1, "Guru-Mangala yoga", "Ma, Ju"),
            m(3, "Viparita raja yoga", "Ma, Ju"),
            m(4, "Budha-Aditya (Nipuna) yoga", "Su, Me"),
            s(13, "Chandradhi (Moon in kendra from Sun)", "Su, Mo"),
            s(14, "Ubhayachari", "Ma, Ju, Ve"),
            s(14, "Veshi by Jupiter", "Su, Ju"),
            s(14, "Veshi by Mars", "Su, Ma"),
            s(14, "Vashi by Venus", "Su, Ve"),
            s(15, "Sun–Mercury Yoga", "Su, Me"),
            s(15, "Mars–Jupiter Yoga", "Ma, Ju"),
            s(21, "Sankhya group", "Su, Mo, Ma, Me, Ju, Ve, Sa"),
            s(21, "Pasha (noose)", "Su, Mo, Ma, Me, Ju, Ve, Sa"),
            s(22, "Sun in Aries", "Su"),
            s(22, "Sun in Mars Sign, Mercury's Aspect", "Su, Me"),
            s(23, "Moon in Capricorn", "Mo"),
            s(23, "Moon in Capricorn, Jupiter's Aspect", "Mo, Ju"),
            s(24, "Moon in Mercury D9, Jupiter's Aspect", "Mo, Ju"),
            s(25, "Mars in Taurus", "Ma"),
            s(26, "Mercury in Aries", "Me"),
            s(26, "Mercury in Mars Sign, Sun's Aspect", "Su, Me"),
            s(27, "Jupiter in Taurus", "Ju"),
            s(28, "Venus in Pisces", "Ve"),
            s(28, "Venus in Jupiter Sign, Saturn's Aspect", "Ve, Sa"),
            s(29, "Saturn in Virgo", "Sa"),
            s(29, "Saturn in Mercury Sign, Jupiter's Aspect", "Ju, Sa"),
            s(29, "Saturn in Mercury Sign, Venus's Aspect", "Ve, Sa"),
            s(30, "Sun in 12th House", "Su"),
            s(30, "Moon in 9th House", "Mo"),
            s(30, "Mars in 1st House", "Ma"),
            s(30, "Mercury in 12th House", "Me"),
            s(30, "Jupiter in 1st House", "Ju"),
            s(30, "Venus in 11th House", "Ve"),
            s(30, "Saturn in 5th House", "Sa"),
            s(31, "Mars–Jupiter in 1st", "Ma, Ju"),
            s(32, "Strong Aspect on the 9th", "Ju"),
            s(32, "9th without Mercury or Jupiter", "Mo, Ra"),
            s(33, "Aquarius in 10th", ""),
            s(34, "Unaspected Ascendant", ""),
            s(34, "Planets Occupying Ascendant", "Ma"),
            s(34, "Jupiter and the 11th", "Ju"),
            s(34, "Venus and the 11th", "Ve"),
            s(34, "Saturn and the 11th", "Sa"),
            s(34, "Loss through the 12th", "Su"),
            g(1, "Rahu in 9th or 10th", "Ra"),
            g(1, "Jupiter Protection", "Ju"),
            g(1, "Benefic in an Angle", "Ju"),
            g(1, "Jupiter Rising Auspicious Yoga", "Ju"),
            g(2, "Mars–Jupiter in 1st", "Ma, Ju"),
            g(13, "Sun–Mercury in 12th", "Su, Me"),
        ]
    );
    let y = jyotish::yogas::yogas(&chart(), 1).into_iter().find(|y| y.name == "Sun–Mercury Yoga").unwrap();
    assert_eq!((y.source.name(), y.chapter), ("Saravali", 15));
}

/// Saravali ch 24 (the Moon's navamsa and the aspects on the Moon): in D-1
/// the Moon's navamsa (Gemini) with the rasi chart's aspects (Jupiter's 9th
/// from Taurus on Capricorn); in D-9 the Moon in Gemini aspected by Jupiter
/// (5th from Aquarius) and Saturn (10th from Virgo); in no other chart.
#[test]
fn saravali_moon_navamsa_blair() {
    let ch24 = |n: u32| -> Vec<String> {
        jyotish::yogas::yogas(&chart(), n)
            .into_iter()
            .filter(|y| y.source == jyotish::yogas::YogaSource::Saravali && y.chapter == 24)
            .map(|y| y.name.to_string())
            .collect()
    };
    assert_eq!(ch24(1), ["Moon in Mercury D9, Jupiter's Aspect"]);
    assert_eq!(ch24(9), ["Moon in Mercury D9, Jupiter's Aspect", "Moon in Mercury D9, Saturn's Aspect"]);
    for n in [2, 3, 10] {
        assert!(ch24(n).is_empty(), "D-{n}");
    }
}

/// The malefic and benefic readings in Merkel's rasi chart (Scorpio lagna):
/// Mercury and Jupiter together in Gemini; Saturn, a malefic, in Libra, the
/// 10th from the Moon, aspected by Jupiter (Saravali 33 #350); malefics in
/// the 2nd (Mars, Rahu), 8th (Ketu) and 12th (Saturn).
#[test]
fn saravali_and_garga_malefics_benefics_merkel() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/AMerkel.jhd");
    let c = Chart::compute(&fileio::load(&path).unwrap(), Settings::default()).unwrap();
    let found: Vec<(String, String)> = jyotish::yogas::yogas(&c, 1)
        .into_iter()
        .filter(|y| ["malefic", "benefic"].iter().any(|w| y.definition.to_lowercase().contains(w)))
        .map(|y| (y.name.to_string(), y.givers))
        .collect();
    let want = [
        ("Benefic Conjunction", "Me, Ju"),
        ("Malefic in 10th from Moon with Benefic Aspect", "Ju, Sa"),
        ("Loss of Eyes", "Ma, Sa, Ra, Ke"),
    ];
    assert_eq!(found, want.map(|(a, b)| (a.to_string(), b.to_string())));
}

/// Tithi Ashtottari from the tithi of a divisional chart (the Moon-Sun angle
/// between their D-n longitudes), from JH (`TithiAshtottari_variant.txt`):
/// D-10 and D-3 of the natal chart and of the TP chart of 2026. The natal
/// dates are earlier than JH's by the ~4-5 s of the rasi chart's Tithi
/// Ashtottari (see [`tithi_ashtottari_dates`]) times the division, as D-n
/// multiplies the Moon-Sun angle by n: 60 s in D-10, 12 s in D-3.
#[test]
fn tithi_ashtottari_in_vargas() {
    use jyotish::dasa::{ashtottari::Ashtottari, DasaSystem};
    use jyotish::tp::Compressed;
    let c = chart();
    let check = |name: &str, sys: &dyn DasaSystem, jh: &[(&str, Ymdhms)], tol: f64| {
        let ours = sys.mahadasas();
        for (i, (label, t)) in jh.iter().enumerate() {
            assert_eq!(ours[i].label(), *label, "{name} MD #{i}");
            let diff = (ours[i].start - jh_local(*t)) * 86400.0;
            assert!(diff.abs() <= tol, "{name} MD #{i} {label}: {diff:.1} s");
        }
    };
    #[rustfmt::skip]
    check("natal D-10", &Ashtottari::from_tithi_in(&c, 10), &[
        ("Mo", (1949, 5, 10, 5, 23, 52)), ("Ma", (1964, 5, 10, 1, 41, 19)), ("Me", (1972, 5, 10, 2, 54, 38)),
        ("Sa", (1989, 5, 10, 11, 30, 26)), ("Ju", (1999, 5, 11, 1, 2, 4)), ("Ra", (2018, 5, 10, 21, 56, 11)),
        ("Ve", (2030, 5, 10, 23, 46, 9)), ("Su", (2051, 5, 11, 8, 58, 36)), ("Mo", (2057, 5, 10, 21, 53, 35)),
    ], 65.0);
    #[rustfmt::skip]
    check("natal D-3", &Ashtottari::from_tithi_in(&c, 3), &[
        ("Sa", (1953, 1, 17, 11, 29, 21)), ("Ju", (1963, 1, 18, 1, 1, 0)), ("Ra", (1982, 1, 17, 21, 55, 7)),
        ("Ve", (1994, 1, 17, 23, 45, 5)), ("Su", (2015, 1, 18, 8, 57, 32)), ("Mo", (2021, 1, 17, 21, 52, 31)),
        ("Ma", (2036, 1, 18, 18, 9, 59)), ("Me", (2044, 1, 18, 19, 23, 18)), ("Sa", (2061, 1, 18, 3, 59, 5)),
    ], 15.0);
    // D-1 is the usual Tithi Ashtottari.
    assert_eq!(Ashtottari::from_tithi_in(&c, 1).mahadasas(), Ashtottari::from_tithi(&c).mahadasas());
    let (tp, _) = jyotish::tp::tp_chart(&c, 2026).unwrap();
    let y = tp.settings.dasa_year_days;
    let compressed = |n| Compressed::new(Box::new(Ashtottari::from_tithi_in(&tp, n)), &tp, 108.0, y).unwrap();
    #[rustfmt::skip]
    check("TP D-10", &compressed(10), &[
        ("Mo", (2026, 4, 25, 11, 9, 48)), ("Ma", (2026, 6, 14, 5, 24, 51)), ("Me", (2026, 7, 10, 15, 22, 4)),
        ("Sa", (2026, 9, 4, 2, 35, 14)), ("Ju", (2026, 10, 6, 9, 52, 1)), ("Ra", (2026, 12, 7, 20, 35, 17)),
        ("Ve", (2027, 1, 17, 5, 15, 15)), ("Su", (2027, 3, 26, 5, 17, 26)), ("Mo", (2027, 4, 15, 6, 12, 32)),
    ], 2.0);
    #[rustfmt::skip]
    check("TP D-3", &compressed(3), &[
        ("Sa", (2026, 4, 21, 10, 36, 44)), ("Ju", (2026, 5, 23, 20, 25, 5)), ("Ra", (2026, 7, 25, 11, 55, 54)),
        ("Ve", (2026, 9, 3, 3, 59, 58)), ("Su", (2026, 11, 10, 14, 14, 11)), ("Mo", (2026, 11, 30, 1, 21, 26)),
        ("Ma", (2027, 1, 19, 7, 12, 0)), ("Me", (2027, 2, 14, 16, 51, 0)), ("Sa", (2027, 4, 11, 6, 33, 29)),
    ], 2.0);
}

/// The Main Yogas and Saravali's Moon, Sun, Nabhasa and Mahapurusha yogas in
/// Merkel's rasi chart (Scorpio lagna; Sun in Cancer, Moon in Capricorn, Mars
/// and Rahu in Sagittarius, Mercury, Jupiter and Ketu in Gemini, Venus in Leo,
/// Saturn in Libra). The 9th and 10th lords (Moon, Sun) and the 1st and 5th
/// lords (Mars, Jupiter) are in mutual aspect; the 11th and 5th lords
/// (Mercury, Jupiter) are joined; the 8th lord Mercury is in the 8th. The 6th
/// and 8th lords Mars and Mercury are in mutual aspect, but no Viparita yoga:
/// Jupiter, the 2nd and 5th lord, aspects Mars and joins Mercury. Mars alone
/// is 12th from the Moon (Rahu does not count); the seven planets are in six
/// signs.
#[test]
fn main_and_nabhasa_yogas_merkel() {
    use jyotish::yogas::YogaSource::*;
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/AMerkel.jhd");
    let c = Chart::compute(&fileio::load(&path).unwrap(), Settings::default()).unwrap();
    let found: Vec<(String, String)> = jyotish::yogas::yogas(&c, 1)
        .into_iter()
        .filter(|y| y.source == Main || y.source == Saravali && [13, 14, 21, 37].contains(&y.chapter))
        .map(|y| (y.name.to_string(), y.givers))
        .collect();
    let want = [
        ("Kendra–trikona raja yoga (BPHS)", "Su, Mo; Ma, Ju"),
        ("Dharma–Karmadhipati yoga (BPHS)", "Su, Mo"),
        ("Guru-Mangala yoga", "Ma, Ju"),
        ("Wealth-house lords (BPHS)", "Me, Ju"),
        ("Sarala yoga", "Me"),
        ("Anapha", "Ma"),
        ("Anapha by Mars", "Mo, Ma"),
        ("Chandradhi (Moon in kendra from Sun)", "Su, Mo"),
        ("Ubhayachari", "Me, Ju, Ve"),
        ("Veshi by Venus", "Su, Ve"),
        ("Vashi by Jupiter", "Su, Ju"),
        ("Vashi by Mercury", "Su, Me"),
        ("Sankhya group", "Su, Mo, Ma, Me, Ju, Ve, Sa"),
        ("Damini or Dama", "Su, Mo, Ma, Me, Ju, Ve, Sa"),
    ];
    assert_eq!(found, want.map(|(a, b)| (a.to_string(), b.to_string())));
}
