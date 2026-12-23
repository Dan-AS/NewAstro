//! Tropical signs: longitudes in the tropical zodiac, nakshatras sidereal.
//! Blair's tropical positions from Astro-Databank (tests/fixtures/Clipboard_sample1.txt):
//! Sun 15°22' Taurus, Moon 11°30' Aquarius, Asc 04°50' Gemini.

use jyotish::chart::Body;
use jyotish::dasa::{narayana::Narayana, vimshottari::Vimshottari, DasaSystem};
use jyotish::nakshatra::NakshatraInfo;
use jyotish::*;

fn blair(tropical: bool) -> Chart {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/TonyBlair.jhd");
    let settings = Settings { tropical, ..Settings::default() };
    Chart::compute(&fileio::load(&path).unwrap(), settings).unwrap()
}

/// Degrees and minutes within the sign, rounded to the minute as
/// Astro-Databank shows them.
fn sign_dm(lon: f64) -> (Rasi, u32, u32) {
    let m = (lon.rem_euclid(30.0) * 60.0).round() as u32;
    (Rasi::of(lon), m / 60, m % 60)
}

#[test]
fn tropical_positions_match_astro_databank() {
    let t = blair(true);
    assert_eq!(sign_dm(t.pos(Planet::Sun).lon), (Rasi(1), 15, 22));
    assert_eq!(sign_dm(t.pos(Planet::Moon).lon), (Rasi(10), 11, 30));
    // 4°52': JH's sidereal lagna (11°39'37" Taurus) plus the ayanamsa;
    // Astro-Databank's own ascendant is 2' (8 s of time) earlier.
    let asc = t.lagna - 60.0;
    assert!((asc - (4.0 + 50.0 / 60.0)).abs() < 3.0 / 60.0, "Asc {:?}", sign_dm(t.lagna));
    let s = blair(false);
    assert!((t.lagna - s.lagna - s.ayanamsa).abs() < 20.0 / 3600.0, "lagna shift is the ayanamsa");
    assert_eq!(t.lagna_rasi(), Rasi(2)); // Gemini rising, Taurus sidereally
}

#[test]
fn nakshatras_stay_sidereal() {
    let (s, t) = (blair(false), blair(true));
    for b in std::iter::once(Body::Lagna).chain(Planet::ALL.into_iter().map(Body::Planet)) {
        assert!((s.lon(b) - t.nak_lon(b)).abs() < 1e-9, "{b:?}");
        let (a, c) = (NakshatraInfo::of(t.nak_lon(b)), NakshatraInfo::of(s.lon(b)));
        assert_eq!((a.index, a.pada), (c.index, c.pada), "{b:?}");
    }
    assert_eq!(NakshatraInfo::of(t.nak_lon(Body::Planet(Planet::Moon))).name(), "Shravana");
    // Nakshatra dasas are the same; rasi dasas follow the tropical signs.
    assert_eq!(Vimshottari::from_moon(&t, 0).mahadasas(), Vimshottari::from_moon(&s, 0).mahadasas());
    assert_ne!(Narayana::new(&t, 1).mahadasas()[0].lord(), Narayana::new(&s, 1).mahadasas()[0].lord());
    // The panchanga's nakshatra and yoga are the sidereal ones.
    let (ps, pt) = (panchanga::panchanga(&s).unwrap(), panchanga::panchanga(&t).unwrap());
    assert_eq!((ps.nakshatra.name, ps.yoga.name), (pt.nakshatra.name, pt.yoga.name));
}

/// JH with tropical signs: "Sree Lagna 15 Li 12' 20.61" Hast 4" (the
/// nakshatra from the sidereal position).
#[test]
fn sree_lagna_like_jh() {
    let t = blair(true);
    let sl = special::longitude(&t, special::SpecialPoint::SreeLagna).unwrap();
    let jh = 180.0 + 15.0 + 12.0 / 60.0 + 20.61 / 3600.0;
    assert!((sl - jh).abs() * 3600.0 < 1.0, "{} vs {jh}", fmt_dms(sl));
    let nak = NakshatraInfo::of(t.nak_point(sl, 1));
    assert_eq!((nak.name(), nak.pada), ("Hasta", 4));
}
