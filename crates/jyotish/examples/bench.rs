//! Rough timings of the calculations the app runs most often:
//! `cargo run --release -p jyotish --example bench`.

use jyotish::dasa::{kalachakra::Kalachakra, narayana::Narayana, vimshottari::Vimshottari, yogini::Yogini, DasaSystem};
use jyotish::special::{self, SpecialPoint};
use jyotish::*;
use std::time::Instant;

fn time<T>(name: &str, n: u32, mut f: impl FnMut() -> T) {
    let t = Instant::now();
    for _ in 0..n {
        std::hint::black_box(f());
    }
    println!("{name:40} {:>12.2} us", t.elapsed().as_secs_f64() * 1e6 / n as f64);
}

fn main() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/TonyBlair.jhd");
    let birth = fileio::load(&path).unwrap();
    let c = Chart::compute(&birth, Settings::default()).unwrap();
    let now = time::now_jd_ut();
    time("Chart::compute", 200, || Chart::compute(&birth, Settings::default()).unwrap());
    time("ephemeris::planet(Sun)", 2000, || {
        ephemeris::planet(c.jd_ut, Planet::Sun, c.settings.ayanamsa, c.settings.node)
    });
    time("ephemeris::planet(Moon)", 2000, || {
        ephemeris::planet(c.jd_ut + 1.0, Planet::Moon, c.settings.ayanamsa, c.settings.node)
    });
    time("ephemeris::ascendant", 2000, || ephemeris::ascendant(c.jd_ut, 55.0, -3.0, c.settings.ayanamsa));
    time("shadbala", 200, || shadbala::shadbala(&c));
    let c2 = Chart::compute(&birth, Settings { shadbala_method2: true, ..Settings::default() }).unwrap();
    time("shadbala, method 2", 200, || shadbala::shadbala(&c2));
    time("tp_year_at", 20, || tp::tp_year_at(&c, now));
    time("tajaka::year_at", 50, || tajaka::year_at(&c, now));
    time("tp_chart", 20, || tp::tp_chart(&c, 2026));
    time("varga_lagna_window(1)", 20, || c.varga_lagna_window(1));
    time("varga_lagna_window(9)", 20, || c.varga_lagna_window(9));
    time("varga_lagna_window(60)", 20, || c.varga_lagna_window(60));
    time("special lagnas x7", 500, || SpecialPoint::LAGNAS.map(|s| special::longitude(&c, s)));
    time("upagrahas x11", 500, || SpecialPoint::UPAGRAHAS.map(|s| special::longitude(&c, s)));
    time("yogas D1", 50, || yogas::yogas(&c, 1));
    time("panchanga", 50, || panchanga::panchanga(&c));
    time("vimsopaka x9", 200, || {
        Planet::GRAHAS.map(|p| vimsopaka::vimsopaka(&c, p, vimsopaka::VargaGroup::Shodasavarga))
    });
    time("vim build+running(5)", 2000, || Vimshottari::from_moon(&c, 0).running(now, 5));
    time("narayana build+running(5)", 2000, || Narayana::new(&c, 1).running(now, 5));
    time("kalachakra build+running(5)", 2000, || Kalachakra::new(&c).running(now, 5));
    time("yogini build+running(5)", 2000, || Yogini::from_moon(&c).running(now, 5));
    let (tpc, _) = tp::tp_chart(&c, 2026).unwrap();
    time("Compression::new", 5, || tp::Compression::new(&tpc, 120.0).map(|_| ()));
    let comp = tp::Compressed::new(Box::new(Vimshottari::from_moon(&tpc, 0)), &tpc, 120.0, 365.256364).unwrap();
    time("TP compressed running(5)", 500, || comp.running(now, 5));
    time("sun_compression", 20, || tajaka::sun_compression(&tpc, 120.0).map(|_| ()));
}
