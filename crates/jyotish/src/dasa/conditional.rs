//! Conditional nakshatra dasas (Sanjay Rath, *Vimsottari & Udu Dasas*,
//! chapters 8-15): each applies to charts meeting its condition, but can be
//! computed for any chart.

use super::{DasaLord, DasaSystem, Period};
use crate::chart::{Body, Chart};
use crate::nakshatra::NakshatraInfo;
use crate::types::{Planet, Rasi};

use Planet::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Conditional {
    Shodasottari,
    Dwadasottari,
    Panchottari,
    Satabdika,
    ChaturasitiSama,
    DwisaptatiSama,
    Shastihayani,
    ShattrimsaSama,
}

/// How the first dasa is found from the janma nakshatra (0 = Ashwini).
#[derive(Clone, Copy)]
enum Start {
    /// Count from this nakshatra to the janma nakshatra.
    From(usize),
    /// Count from the janma nakshatra to this one (Dwadasottari: to Revati).
    To(usize),
    /// Arcs of the 28-nakshatra scheme with Abhijit (Shastihayani).
    Arcs,
}

impl Conditional {
    pub const ALL: [Conditional; 8] = [
        Conditional::Shodasottari,
        Conditional::Dwadasottari,
        Conditional::Panchottari,
        Conditional::Satabdika,
        Conditional::ChaturasitiSama,
        Conditional::DwisaptatiSama,
        Conditional::Shastihayani,
        Conditional::ShattrimsaSama,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Conditional::Shodasottari => "Shodashottari",
            Conditional::Dwadasottari => "Dwadashottari",
            Conditional::Panchottari => "Panchottari",
            Conditional::Satabdika => "Satabdika",
            Conditional::ChaturasitiSama => "Chaturasiti Sama",
            Conditional::DwisaptatiSama => "Dwisaptati Sama",
            Conditional::Shastihayani => "Shastyhayani",
            Conditional::ShattrimsaSama => "Shattrimsa Sama",
        }
    }

    // i18n: translated where shown.
    /// The condition, as in the book.
    pub fn condition(self) -> &'static str {
        match self {
            Conditional::Shodasottari => {
                "Lagna in the Sun's hora in Sukla paksha, or in the Moon's hora in Krishna paksha"
            }
            Conditional::Dwadasottari => {
                "Lagna in the sign Venus occupies in the navamsa, or navamsa lagna in Taurus or Libra"
            }
            Conditional::Panchottari => "Lagna in Cancer in both rasi and dwadasamsa",
            Conditional::Satabdika => "Lagna vargottama (same sign in rasi and navamsa)",
            Conditional::ChaturasitiSama => "10th lord in the 10th house",
            Conditional::DwisaptatiSama => "Lagna lord in the 7th house, or 7th lord in the lagna",
            Conditional::Shastihayani => "Sun in the lagna",
            Conditional::ShattrimsaSama => "Day birth with lagna in the Sun's hora, or night birth in the Moon's hora",
        }
    }

    /// Dasa lords in order with their years (chapters 8.3, 9.3, 10.3, 11.2,
    /// 12.3, 13.2, 14.2, 15.2).
    pub fn lords(self) -> &'static [(Planet, f64)] {
        match self {
            Conditional::Shodasottari => &[
                (Sun, 11.0),
                (Mars, 12.0),
                (Jupiter, 13.0),
                (Saturn, 14.0),
                (Ketu, 15.0),
                (Moon, 16.0),
                (Mercury, 17.0),
                (Venus, 18.0),
            ],
            Conditional::Dwadasottari => &[
                (Sun, 7.0),
                (Jupiter, 9.0),
                (Ketu, 11.0),
                (Mercury, 13.0),
                (Rahu, 15.0),
                (Mars, 17.0),
                (Saturn, 19.0),
                (Moon, 21.0),
            ],
            Conditional::Panchottari => &[
                (Sun, 12.0),
                (Mercury, 13.0),
                (Saturn, 14.0),
                (Mars, 15.0),
                (Venus, 16.0),
                (Moon, 17.0),
                (Jupiter, 18.0),
            ],
            Conditional::Satabdika => &[
                (Sun, 5.0),
                (Moon, 5.0),
                (Venus, 10.0),
                (Mercury, 10.0),
                (Jupiter, 20.0),
                (Mars, 20.0),
                (Saturn, 30.0),
            ],
            Conditional::ChaturasitiSama => &[
                (Sun, 12.0),
                (Moon, 12.0),
                (Mars, 12.0),
                (Mercury, 12.0),
                (Jupiter, 12.0),
                (Venus, 12.0),
                (Saturn, 12.0),
            ],
            Conditional::DwisaptatiSama => &[
                (Sun, 9.0),
                (Moon, 9.0),
                (Mars, 9.0),
                (Mercury, 9.0),
                (Jupiter, 9.0),
                (Venus, 9.0),
                (Saturn, 9.0),
                (Rahu, 9.0),
            ],
            Conditional::Shastihayani => &[
                (Jupiter, 10.0),
                (Sun, 10.0),
                (Mars, 10.0),
                (Moon, 6.0),
                (Mercury, 6.0),
                (Venus, 6.0),
                (Saturn, 6.0),
                (Rahu, 6.0),
            ],
            Conditional::ShattrimsaSama => &[
                (Moon, 1.0),
                (Sun, 2.0),
                (Jupiter, 3.0),
                (Mars, 4.0),
                (Mercury, 5.0),
                (Saturn, 6.0),
                (Venus, 7.0),
                (Rahu, 8.0),
            ],
        }
    }

    fn start(self) -> Start {
        match self {
            Conditional::Shodasottari => Start::From(7),     // Pushya
            Conditional::Dwadasottari => Start::To(26),      // to Revati
            Conditional::Panchottari => Start::From(16),     // Anuradha
            Conditional::Satabdika => Start::From(26),       // Revati
            Conditional::ChaturasitiSama => Start::From(14), // Swati
            Conditional::DwisaptatiSama => Start::From(18),  // Moola
            Conditional::Shastihayani => Start::Arcs,
            Conditional::ShattrimsaSama => Start::From(21), // Sravana
        }
    }

    /// Whether the chart meets this dasa's condition.
    pub fn applies(self, chart: &Chart) -> bool {
        let lagna = chart.lagna_rasi();
        let lagna_in = |n: u32| chart.varga_rasi(Body::Lagna, n);
        // Parasara hora: the Sun's hora is Leo in D-2.
        let sun_hora = lagna_in(2) == Rasi(4);
        let house = |p: Planet| chart.house_of(chart.rasi(p));
        match self {
            Conditional::Shodasottari => {
                let (t, _) = crate::panchanga::birth_tithi(chart);
                let sukla = t < 15;
                sukla == sun_hora
            }
            // Rath's Sukramsa condition, or (as many astrologers extend it) the
            // navamsa lagna in a sign of Venus.
            Conditional::Dwadasottari => {
                chart.varga_rasi(Body::Planet(Venus), 9) == lagna || matches!(lagna_in(9), Rasi(1) | Rasi(6))
            }
            Conditional::Panchottari => lagna == Rasi(3) && lagna_in(12) == Rasi(3),
            Conditional::Satabdika => lagna_in(9) == lagna,
            Conditional::ChaturasitiSama => house(lagna.nth(10).lord()) == 10,
            Conditional::DwisaptatiSama => house(lagna.lord()) == 7 || house(lagna.nth(7).lord()) == 1,
            Conditional::Shastihayani => chart.rasi(Sun) == lagna,
            Conditional::ShattrimsaSama => chart.is_day_birth() == sun_hora,
        }
    }
}

/// Shastihayani arcs (14.2.2): groups of 3 and 4 nakshatras of the 28-fold
/// scheme from Ashwini, with Abhijit from 276°40' to 280°53'20" (end of
/// Uttarashadha and start of Sravana). Matches Jagannatha Hora's dates.
const SHASTIHAYANI_ARCS: [(f64, f64); 8] = [
    (0.0, 40.0),
    (40.0, 280.0 / 3.0),
    (280.0 / 3.0, 400.0 / 3.0),
    (400.0 / 3.0, 560.0 / 3.0),
    (560.0 / 3.0, 680.0 / 3.0),
    (680.0 / 3.0, 830.0 / 3.0),
    (830.0 / 3.0, 920.0 / 3.0),
    (920.0 / 3.0, 360.0),
];

#[derive(Clone, Debug)]
pub struct ConditionalDasa {
    pub kind: Conditional,
    /// Index into the lords of the first mahadasa, and its (virtual) start.
    pub first: usize,
    pub first_start: f64,
    pub year_days: f64,
    pub count: usize,
}

impl ConditionalDasa {
    pub fn new(chart: &Chart, kind: Conditional) -> ConditionalDasa {
        // The Moon's nakshatra: sidereal, also with tropical signs.
        Self::from_longitude(chart, kind, chart.nak_lon(crate::chart::Body::Planet(Moon)))
    }

    /// The dasa from `start` (a body's star in a divisional chart, or a star
    /// counted from it) instead of the Moon.
    pub fn from_start(chart: &Chart, kind: Conditional, start: &super::NakStart) -> ConditionalDasa {
        Self::from_longitude(chart, kind, start.longitude(chart))
    }

    fn from_longitude(chart: &Chart, kind: Conditional, lon: f64) -> ConditionalDasa {
        let lords = kind.lords();
        let n = lords.len();
        let (first, elapsed) = match kind.start() {
            Start::Arcs => {
                let x = crate::norm360(lon);
                let i = SHASTIHAYANI_ARCS.iter().position(|(a, b)| x >= *a && x < *b).unwrap_or(7);
                let (a, b) = SHASTIHAYANI_ARCS[i];
                (i, (x - a) / (b - a))
            }
            Start::From(s) => {
                // Counts are inclusive; "expunge multiples" leaves 1..=n.
                let nak = NakshatraInfo::of(lon);
                let count = (nak.index as i32 - s as i32).rem_euclid(27) as usize + 1;
                ((count - 1) % n, nak.fraction)
            }
            Start::To(s) => {
                let nak = NakshatraInfo::of(lon);
                let count = (s as i32 - nak.index as i32).rem_euclid(27) as usize + 1;
                ((count - 1) % n, nak.fraction)
            }
        };
        let year_days = chart.settings.dasa_year_days;
        let total: f64 = lords.iter().map(|l| l.1).sum();
        // Enough cycles to cover 150 years from the start.
        let cycles = (150.0 / total).ceil() as usize;
        ConditionalDasa {
            kind,
            first,
            first_start: chart.jd_ut - elapsed * lords[first].1 * year_days,
            year_days,
            count: cycles * n,
        }
    }
}

impl DasaSystem for ConditionalDasa {
    fn name(&self) -> String {
        self.kind.name().into()
    }

    fn mahadasas(&self) -> Vec<Period> {
        let lords = self.kind.lords();
        super::repeating(self.first_start, self.year_days, self.count, |i| {
            let (p, years) = lords[(self.first + i) % lords.len()];
            (DasaLord::Planet(p), years)
        })
    }

    /// Antardasas from the period's own lord, in proportion to the dasa years.
    fn subdivide(&self, parent: &Period) -> Vec<Period> {
        let DasaLord::Planet(lord) = parent.lord() else { return vec![] };
        let lords = self.kind.lords();
        let total: f64 = lords.iter().map(|l| l.1).sum();
        let start = lords.iter().position(|l| l.0 == lord).unwrap_or(0);
        let len = parent.end - parent.start;
        let mut t = parent.start;
        (0..lords.len())
            .map(|i| {
                let (p, years) = lords[(start + i) % lords.len()];
                let end = t + len * years / total;
                let mut path = parent.path.clone();
                path.push(DasaLord::Planet(p));
                let period = Period { path, start: t, end };
                t = end;
                period
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Dwadasottari also applies with the navamsa lagna in Taurus or Libra.
    #[test]
    fn dwadasottari_venus_navamsa_lagna() {
        let b = crate::BirthData::default();
        let c = Chart::compute(&b, crate::Settings::default()).unwrap();
        let d9 = c.varga_rasi(Body::Lagna, 9);
        let venus_d9 = c.varga_rasi(Body::Planet(Venus), 9) == c.lagna_rasi();
        assert_eq!(Conditional::Dwadasottari.applies(&c), venus_d9 || d9 == Rasi(1) || d9 == Rasi(6));
        // Step the time until the navamsa lagna is in Taurus: it must apply.
        let mut jd = c.jd_ut;
        for _ in 0..(24 * 60) {
            jd += 1.0 / 1440.0;
            let c = c.at_jd(jd).unwrap();
            if c.varga_rasi(Body::Lagna, 9) == Rasi(1) {
                assert!(Conditional::Dwadasottari.applies(&c));
                return;
            }
        }
        panic!("no Taurus navamsa lagna within a day");
    }

    #[test]
    fn totals() {
        let totals: Vec<f64> = Conditional::ALL.iter().map(|c| c.lords().iter().map(|l| l.1).sum()).collect();
        assert_eq!(totals, [116.0, 112.0, 105.0, 100.0, 84.0, 72.0, 60.0, 36.0]);
        let arcs: f64 = SHASTIHAYANI_ARCS.iter().map(|(a, b)| b - a).sum();
        assert!((arcs - 360.0).abs() < 1e-9);
        // Saturn's arc starts with Abhijit at 276°40'.
        assert!((SHASTIHAYANI_ARCS[6].0 - (276.0 + 40.0 / 60.0)).abs() < 1e-9);
    }
}
