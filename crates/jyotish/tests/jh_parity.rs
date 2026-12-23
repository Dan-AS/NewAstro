//! JH parity off: the current Swiss Ephemeris as it is. A test program of its
//! own, as the setting is process-wide in the ephemeris.

use jyotish::chart::Body;
use jyotish::dasa::{vimshottari::Vimshottari, DasaSystem};
use jyotish::*;

fn blair(jh_parity: bool) -> Chart {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/TonyBlair.jhd");
    Chart::compute(&fileio::load(&path).unwrap(), Settings { jh_parity, ..Settings::default() }).unwrap()
}

#[test]
fn parity_off_and_back() {
    let on = blair(true);
    let off = blair(false);
    let again = blair(true);
    let bodies: Vec<Body> = std::iter::once(Body::Lagna).chain(Planet::ALL.into_iter().map(Body::Planet)).collect();
    for &b in &bodies {
        // Switching back gives exactly the JH values again (no saved positions mixed in).
        assert_eq!(on.lon(b), again.lon(b), "{b:?}");
        // Off, positions move by fractions of an arcsecond (the lagna by the
        // nutation too, up to ~17").
        let d = (on.lon(b) - off.lon(b)).abs() * 3600.0;
        let max = if b == Body::Lagna { 20.0 } else { 1.0 };
        assert!(d < max, "{b:?} moved {d:.3}\"");
    }
    assert_ne!(on.lon(Body::Planet(Planet::Moon)), off.lon(Body::Planet(Planet::Moon)));
    // The ayanamsa gains the precession offset (0.13") and loses the trim.
    let da = (off.ayanamsa - on.ayanamsa) * 3600.0;
    assert!(da.abs() > 0.05 && da.abs() < 0.3, "ayanamsa moved {da:.3}\"");
    assert_eq!(fmt_dms(on.ayanamsa), "23:12:32");
    // Vimshottari dates move by seconds to minutes.
    let (v_on, v_off) = (Vimshottari::from_moon(&on, 0).mahadasas(), Vimshottari::from_moon(&off, 0).mahadasas());
    let dt = (v_on[1].start - v_off[1].start).abs() * 86400.0;
    assert!(dt > 1.0 && dt < 3600.0, "Vimshottari moved {dt:.0} s");
}
