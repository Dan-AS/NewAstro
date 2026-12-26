//! Shadbala method 2 against the tables of the program it was fitted to
//! (`shadbala_method2.txt`): Blair, Merkel and Parton, and Blair's time and
//! place on the same day of the next twelve months and on three dates with
//! only the waning Moon in Mercury's sign.

use jyotish::shadbala::{shadbala, wars, Shadbala};
use jyotish::*;

#[test]
fn matches_the_other_program() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let text = std::fs::read_to_string(dir.join("shadbala_method2.txt")).unwrap();
    let mut sb: Option<[Shadbala; 7]> = None;
    let mut chart_name = String::new();
    let mut charts = 0;
    let (mut worst, mut sum) = (0.0f64, 0.0);
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let w: Vec<&str> = line.split_whitespace().collect();
        if w[0] == "chart" {
            let settings = Settings { shadbala_method2: true, ..Settings::default() };
            let birth = Chart::compute(&fileio::load(&dir.join(w[1])).unwrap(), settings).unwrap();
            // `at_jd` keeps the birth data's zone, so the weekdays are right.
            let c = if w[2] == "0" { birth } else { birth.at_jd(birth.jd_ut + w[2].parse::<f64>().unwrap()).unwrap() };
            sb = Some(shadbala(&c));
            chart_name = format!("{} +{}", w[1], w[2]);
            charts += 1;
            continue;
        }
        let sb = sb.as_ref().unwrap();
        for (i, s) in sb.iter().enumerate() {
            let want: f64 = w[i + 1].parse().unwrap();
            let p = Planet::SEVEN[i];
            let five = i >= 2;
            // The Moon in the exaltation part of Taurus (0°-3°), its
            // moolatrikona sign: the program gives no points for the rasi
            // where a friend's sign has 15. Not followed.
            let taurus = if chart_name == "TonyBlair.jhd +335" && p == Planet::Moon { 15.0 } else { 0.0 };
            // Chesta of the five: the program's conjunctions and oppositions
            // are slightly displaced from the true ones.
            let chesta = match p {
                _ if !five => 0.011,
                // Days from its superior conjunction on this one.
                Planet::Mercury if chart_name == "TonyBlair.jhd +1866" => 3.0,
                Planet::Mercury => 1.7,
                _ => 0.7,
            };
            let (got, tolerance) = match w[0] {
                "sthana" => (s.sthana() - taurus, 0.011),
                "dig" => (s.dig, 0.011),
                "nata" => (s.nathonnatha, 0.025),
                "paksha" => (s.paksha, 0.011),
                "tribhaga" => (s.tribhaga, 0.001),
                "abda" => (s.abda, 0.001),
                "masa" => (s.masa, 0.001),
                "vara" => (s.vara, 0.001),
                "hora" => (s.hora, 0.001),
                "ayana" => (s.ayana, 0.011),
                // The difference of two totals.
                "yuddha" => (s.yuddha, 2.0),
                "kala" => (s.kala(), 0.035),
                "chesta" => {
                    if five {
                        worst = worst.max((s.chesta - want).abs());
                        sum += (s.chesta - want).abs();
                    }
                    (s.chesta, chesta)
                }
                "drik" => (s.drik, 0.011),
                "total" => (s.total() - taurus, chesta + 0.05),
                "ishta" => (s.ishta_phala(), chesta / 2.0 + 0.011),
                other => panic!("{other}"),
            };
            assert!((got - want).abs() <= tolerance, "{chart_name} {p} {}: {got:.3}, not {want}", w[0]);
        }
    }
    assert_eq!(charts, 18);
    println!("chesta of the five: mean {:.2} and at most {worst:.2} off", sum / 90.0);
}

/// The path stays within 0…60 and moves without jumps through the turning
/// points and stations.
#[test]
fn chesta_is_continuous() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/TonyBlair.jhd");
    let settings = Settings { shadbala_method2: true, ..Settings::default() };
    let birth = Chart::compute(&fileio::load(&path).unwrap(), settings).unwrap();
    let mut last: Option<[Shadbala; 7]> = None;
    for day in 0..800 {
        let sb = shadbala(&birth.at_jd(birth.jd_ut + day as f64).unwrap());
        for i in 2..7 {
            assert!((0.0..=60.0).contains(&sb[i].chesta));
            if let Some(l) = &last {
                let step = (sb[i].chesta - l[i].chesta).abs();
                assert!(step < 3.5, "{} on day {day}: {step:.2}", Planet::SEVEN[i]);
            }
        }
        last = Some(sb);
    }
}

/// "Consider Yuddha": the war of Mars and Saturn in Parton's chart goes into
/// kala bala and the total, and changes nothing else.
#[test]
fn yuddha_is_counted_when_asked() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/DollyParton.jhd");
    let birth = fileio::load(&path).unwrap();
    let [off, on] = [false, true].map(|shadbala2_yuddha| {
        let settings = Settings { shadbala_method2: true, shadbala2_yuddha, ..Settings::default() };
        shadbala(&Chart::compute(&birth, settings).unwrap())
    });
    for (a, b) in off.iter().zip(&on) {
        let p = a.planet.unwrap();
        assert_eq!(a.yuddha != 0.0, matches!(p, Planet::Mars | Planet::Saturn), "{p}");
        assert_eq!(a.yuddha, b.yuddha, "{p}");
        assert!((b.kala() - a.kala() - a.yuddha).abs() < 1e-9, "{p}");
        assert!((b.total() - a.total() - a.yuddha).abs() < 1e-9, "{p}");
    }
    assert!(off[Planet::Mars.idx()].yuddha > 0.0);
}

/// The wars' winners gain yuddha bala and the losers lose it, by either method,
/// counted or not; Blair has no war.
#[test]
fn wars_agree_with_yuddha_bala() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    for (file, count) in [("DollyParton.jhd", 1), ("../../../tests/fixtures/TonyBlair.jhd", 0)] {
        let birth = fileio::load(&dir.join(file)).unwrap();
        for (shadbala_method2, shadbala2_yuddha) in [(false, false), (true, false), (true, true)] {
            let c = Chart::compute(&birth, Settings { shadbala_method2, shadbala2_yuddha, ..Settings::default() });
            let c = c.unwrap();
            let sb = shadbala(&c);
            let wars = wars(&c, &sb);
            assert_eq!(wars.len(), count, "{file}");
            for (won, lost) in wars {
                assert!(sb[won.idx()].yuddha > 0.0 && sb[lost.idx()].yuddha < 0.0, "{won} {lost}");
                if shadbala_method2 {
                    assert_eq!((won, lost), (Planet::Mars, Planet::Saturn));
                }
            }
        }
    }
}
