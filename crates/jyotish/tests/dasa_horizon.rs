//! Dasas keep running into new cycles for charts born long ago: Gouverneur
//! Morris Jr. (1813, `tests/xml/1813_Example.xml`) used to run out of
//! Vimshottari in 2043 and of Narayana in 2026.

use jyotish::dasa::{
    ashtottari::Ashtottari, chara::CharaKnRao, conditional, kalachakra::Kalachakra, narayana::Narayana, rasi_dasas,
    vimshottari::Vimshottari, yogini::Yogini, DasaSystem,
};
use jyotish::*;

fn chart() -> Chart {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/xml/1813_Example.xml");
    Chart::compute(&fileio::load(&path).unwrap(), Settings::default()).unwrap()
}

#[test]
fn old_charts_keep_running() {
    let c = chart();
    assert_eq!(time::revjul(c.jd_ut).0, 1813);
    let now = time::now_jd_ut();
    let mut systems: Vec<Box<dyn DasaSystem>> = vec![
        Box::new(Vimshottari::from_moon(&c, 0)),
        Box::new(Ashtottari::from_moon(&c)),
        Box::new(Ashtottari::from_tithi(&c)),
        Box::new(Yogini::from_moon(&c)),
        Box::new(CharaKnRao::new(&c)),
        Box::new(Kalachakra::new(&c)),
        Box::new(Narayana::new(&c, 1)),
        Box::new(Narayana::new(&c, 9)),
    ];
    for k in conditional::Conditional::ALL {
        systems.push(Box::new(conditional::ConditionalDasa::new(&c, k)));
    }
    use rasi_dasas::Kind;
    for k in [Kind::LagnaKendradi, Kind::Sudasa, Kind::Drigdasa, Kind::NiryaanaShoola, Kind::Shoola, Kind::Mandooka] {
        systems.push(Box::new(rasi_dasas::RasiDasa::new(&c, k)));
    }
    for k in jyotish::dasa::jaimini::Kind::ALL {
        systems.push(Box::new(jyotish::dasa::jaimini::JaiminiDasa::new(&c, k)));
    }
    for s in &systems {
        let mds = s.mahadasas();
        let end = mds.last().unwrap().end;
        assert!(end > now + 100.0 * 365.25, "{} ends {:?}", s.name(), time::revjul(end));
        // No gaps: each mahadasa starts where the one before ended.
        assert!(mds.windows(2).all(|w| (w[1].start - w[0].end).abs() < 1e-6), "{}", s.name());
        assert_eq!(s.running(now, 3).len(), 3, "{} has a running period today", s.name());
    }
}

/// The repeated cycles follow the same order: Vimshottari's 9 lords recur,
/// Narayana alternates its years and 12 minus them.
#[test]
fn new_cycles_repeat_the_order() {
    let c = chart();
    let v = Vimshottari::from_moon(&c, 0).mahadasas();
    assert!(v.len() > 18);
    assert!(v.iter().zip(v.iter().skip(9)).all(|(a, b)| a.lord() == b.lord()));
    let n = Narayana::new(&c, 1).mahadasas();
    assert!(n.len() > 36);
    let years = |p: &dasa::Period| ((p.end - p.start) / c.settings.rasi_dasa_year_days).round() as i64;
    for (a, b) in n.iter().zip(n.iter().skip(12)) {
        assert_eq!(a.lord(), b.lord());
        assert_eq!(years(a) + years(b), 12, "{} cycle pair", a.label());
    }
}
