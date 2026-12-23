//! A computed natal (or event) chart: sidereal positions of the planets and
//! lagna, plus the sunrise data needed for special lagnas and upagrahas.

use crate::birth::BirthData;
use crate::ephemeris::{self, Ayanamsa, NodeType, SunriseMode};
use crate::types::{Planet, Rasi};
use crate::varga;

/// Conventions for Gulika and Maandi (chapter 4.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GulikaMaandi {
    /// Jagannatha Hora: Gulika at the start of Saturn's part, Maandi at its middle.
    Jh,
    /// The book: Gulika at the middle of Saturn's part, Maandi at its start.
    Book,
}

/// Sidereal year in days, as used by Jagannatha Hora for dasas (fitted to its
/// Vimshottari and Narayana dates over 120+ years).
pub const SIDEREAL_YEAR: f64 = 365.256364;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub ayanamsa: Ayanamsa,
    pub node: NodeType,
    /// Sunrise definition. JH uses Hindu rising (disc centre, no refraction);
    /// the book recommends the upper limb.
    pub sunrise: SunriseMode,
    /// Which of Gulika/Maandi rises at the start of Saturn's part.
    pub gulika_maandi: GulikaMaandi,
    /// Year length in days for nakshatra dasas such as Vimshottari. Jagannatha
    /// Hora uses the sidereal year; the book uses the savana year (360 days).
    pub dasa_year_days: f64,
    /// Year length in days for rasi dasas such as Narayana (JH: sidereal year).
    pub rasi_dasa_year_days: f64,
    /// Arudha padas of Sc and Aq: use Rahu / Ketu as their lord when stronger
    /// than Saturn / Mars (JH and the book); otherwise always Saturn / Mars.
    pub arudha_nodes: bool,
    /// Arudha padas: the 1st/7th exception (book 9.2 step 5, p.90).
    pub arudha_exception: bool,
    /// Tropical signs: longitudes, and so signs, houses, vargas and what
    /// follows from them, are tropical; nakshatras (and the dasas, tables and
    /// transits that depend on them) stay sidereal, by `ayanamsa`.
    pub tropical: bool,
    /// Imitate the Swiss Ephemeris build Jagannatha Hora ships (see
    /// `ephemeris::set_jh_parity`); off, the current library as it is.
    pub jh_parity: bool,
    /// With one of Ernst Wilhelm's ayanamsas
    /// ([`Ayanamsa::has_dhruva_equatorial`]), nakshatras (and so the dasas) from the Dhruva equatorial longitude, as Ernst Wilhelm's
    /// Kala offers: right ascension, with the galactic centre's in the
    /// middle of Mula (246°40'). Signs and degrees do not change.
    pub dhruva_equatorial: bool,
    /// Padanadhamsa dasa years, method 2 (Bhardwaj's book): the plain count,
    /// 1 year with the lord in the sign and 7 with it in the 7th. Method 1
    /// (off, as the reference tables of `tests/jaimini_kala/`): 12 and 10.
    pub padanadhamsa_method2: bool,
    /// Padanadhamsa's arudha lagna: for Scorpio and Aquarius the stronger of
    /// Mars/Ketu and Saturn/Rahu (as [`Settings::arudha_nodes`] does for the
    /// arudhas shown). Off (as the reference tables): Mars and Saturn.
    pub padanadhamsa_al_nodes: bool,
    /// Shadbala by method 2 (`shadbala2.rs`, fitted to another program)
    /// instead of Jagannatha Hora's.
    pub shadbala_method2: bool,
    /// With method 2, count yuddha bala in kala bala and the total (method 1
    /// always does); off, it is only shown, as in the program it was fitted to.
    pub shadbala2_yuddha: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            ayanamsa: Ayanamsa::Lahiri,
            node: NodeType::Mean,
            sunrise: SunriseMode::HinduRising,
            gulika_maandi: GulikaMaandi::Jh,
            dasa_year_days: SIDEREAL_YEAR,
            rasi_dasa_year_days: SIDEREAL_YEAR,
            arudha_nodes: true,
            arudha_exception: true,
            tropical: false,
            jh_parity: true,
            dhruva_equatorial: false,
            padanadhamsa_method2: false,
            padanadhamsa_al_nodes: false,
            shadbala_method2: false,
            shadbala2_yuddha: false,
        }
    }
}

impl Settings {
    /// Position of `p` at `jd_ut` in the chart's zodiac: sidereal, or
    /// tropical with [`Settings::tropical`].
    pub fn planet(&self, jd_ut: f64, p: Planet) -> Result<ephemeris::BodyPosition, String> {
        ephemeris::set_jh_parity(self.jh_parity);
        let mut pos = ephemeris::planet(jd_ut, p, self.ayanamsa, self.node)?;
        pos.longitude = crate::norm360(pos.longitude + self.planet_shift(jd_ut));
        Ok(pos)
    }

    /// Sidereal position of `p` at `jd_ut` (for nakshatras), whatever the zodiac.
    pub fn sidereal_planet(&self, jd_ut: f64, p: Planet) -> Result<ephemeris::BodyPosition, String> {
        ephemeris::set_jh_parity(self.jh_parity);
        ephemeris::planet(jd_ut, p, self.ayanamsa, self.node)
    }

    /// Chiron at `jd_ut`, in the chart's zodiac; an error outside 1800–2400
    /// (the years of the asteroid file).
    pub fn chiron(&self, jd_ut: f64) -> Result<ephemeris::BodyPosition, String> {
        let mut pos = self.sidereal_chiron(jd_ut)?;
        pos.longitude = crate::norm360(pos.longitude + self.planet_shift(jd_ut));
        Ok(pos)
    }

    /// Chiron's sidereal position (for nakshatras), whatever the zodiac.
    pub fn sidereal_chiron(&self, jd_ut: f64) -> Result<ephemeris::BodyPosition, String> {
        ephemeris::set_jh_parity(self.jh_parity);
        ephemeris::body(jd_ut, swisseph_sys::SE_CHIRON, self.ayanamsa)
    }

    /// Ascendant and MC at `jd_ut` in the chart's zodiac.
    pub fn ascendant(&self, jd_ut: f64, lat: f64, lon: f64) -> (f64, f64) {
        ephemeris::set_jh_parity(self.jh_parity);
        let (asc, mc) = ephemeris::ascendant(jd_ut, lat, lon, self.ayanamsa);
        let shift = self.lagna_shift(jd_ut);
        (crate::norm360(asc + shift), crate::norm360(mc + shift))
    }

    /// Tropical minus sidereal planet longitudes (0 when sidereal).
    pub(crate) fn planet_shift(&self, jd_ut: f64) -> f64 {
        if self.tropical {
            ephemeris::ayanamsa(jd_ut, self.ayanamsa)
        } else {
            0.0
        }
    }

    /// Tropical minus sidereal lagna (the ayanamsa the sidereal lagna is
    /// computed with: the mean one with JH parity; 0 when sidereal).
    fn lagna_shift(&self, jd_ut: f64) -> f64 {
        if self.tropical && self.jh_parity {
            ephemeris::mean_ayanamsa_value(jd_ut, self.ayanamsa)
        } else if self.tropical {
            ephemeris::ayanamsa(jd_ut, self.ayanamsa)
        } else {
            0.0
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PlanetPos {
    /// Sidereal longitude.
    pub lon: f64,
    pub lat: f64,
    /// Degrees per day.
    pub speed: f64,
}

impl PlanetPos {
    pub fn rasi(&self) -> Rasi {
        Rasi::of(self.lon)
    }
    pub fn deg_in_rasi(&self) -> f64 {
        self.lon.rem_euclid(30.0)
    }
    pub fn retrograde(&self) -> bool {
        self.speed < 0.0
    }
}

/// Something that can be placed in a chart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Body {
    Lagna,
    Planet(Planet),
}

impl Body {
    pub fn abbr(self) -> &'static str {
        match self {
            Body::Lagna => "As",
            Body::Planet(p) => p.abbr(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Chart {
    pub birth: BirthData,
    pub settings: Settings,
    pub jd_ut: f64,
    pub ayanamsa: f64,
    /// Ascendant (sidereal, or tropical with tropical signs).
    pub lagna: f64,
    pub mc: f64,
    /// Indexed by `Planet as usize`.
    pub planets: [PlanetPos; 12],
    /// Sunrise starting the Vedic day of birth, sunset of that day and the next sunrise.
    pub sunrise: Option<f64>,
    pub sunset: Option<f64>,
    pub next_sunrise: Option<f64>,
    /// Tropical minus sidereal longitude of the planets and of the lagna
    /// (0 unless [`Settings::tropical`]); [`Chart::nak_lon`] takes them off.
    pub planet_shift: f64,
    pub lagna_shift: f64,
    /// Dhruva equatorial longitudes, when the settings ask for them.
    pub dhruva_eq: Option<DhruvaEquatorial>,
    /// The right ascension of the MC (degrees) the angles and house cusps
    /// come from, when they are not those of the chart's moment and place
    /// (a secondary progression's, directed by solar arc); `None` otherwise.
    pub armc: Option<f64>,
}

/// Nakshatra longitudes measured along the equator (Ernst Wilhelm's Dhruva
/// equatorial longitude): right ascension minus the galactic centre's, plus
/// 246°40'.
#[derive(Clone, Copy, Debug)]
pub struct DhruvaEquatorial {
    /// The planets (by `Planet as usize`), then the lagna.
    pub lons: [f64; 13],
    /// The galactic centre's right ascension and the obliquity, for points
    /// on the ecliptic.
    pub gc_ra: f64,
    pub eps: f64,
}

impl DhruvaEquatorial {
    /// The longitude of a body with right ascension `ra`.
    pub fn of_ra(&self, ra: f64) -> f64 {
        crate::norm360(ra - self.gc_ra + DHRUVA_GC)
    }
}

/// Where the galactic centre is put: the middle of Mula.
const DHRUVA_GC: f64 = 246.0 + 40.0 / 60.0;

impl Chart {
    pub fn compute(birth: &BirthData, settings: Settings) -> Result<Chart, String> {
        let mut chart = Chart::compute_positions(birth, settings)?;
        let jd_ut = chart.jd_ut;
        let sun_event = |from: f64, rise: bool| {
            ephemeris::next_sun_event(
                from,
                birth.latitude,
                birth.longitude,
                birth.altitude,
                birth.pressure,
                birth.temperature,
                settings.sunrise,
                rise,
            )
        };
        // The Vedic day runs from sunrise to sunrise: find the last sunrise at or before birth.
        // The sunrise after it is the first one found past the birth.
        let mut sunrise = sun_event(jd_ut - 1.2, true);
        let mut next_sunrise = None;
        while let Some(sr) = sunrise {
            match sun_event(sr + 0.001, true) {
                Some(next) if next <= jd_ut => sunrise = Some(next),
                next => {
                    next_sunrise = next;
                    break;
                }
            }
        }
        chart.sunset = sunrise.and_then(|sr| sun_event(sr, false));
        chart.sunrise = sunrise;
        chart.next_sunrise = next_sunrise;
        Ok(chart)
    }

    /// The positions only (planets, lagna, MC, Dhruva longitudes), without
    /// the sunrise and sunset, which take most of [`Chart::compute`]'s time:
    /// for scanning many charts. `sunrise`, `sunset` and `next_sunrise` are
    /// `None`, so day/night and what follows from it are not to be trusted.
    pub fn compute_positions(birth: &BirthData, settings: Settings) -> Result<Chart, String> {
        let jd_ut = birth.jd_ut();
        ephemeris::set_jh_parity(settings.jh_parity);
        let mut planets = [PlanetPos::default(); 12];
        let (planet_shift, lagna_shift) = (settings.planet_shift(jd_ut), settings.lagna_shift(jd_ut));
        for p in Planet::ALL {
            let pos = ephemeris::planet(jd_ut, p, settings.ayanamsa, settings.node)?;
            let lon = crate::norm360(pos.longitude + planet_shift);
            planets[p.idx()] = PlanetPos { lon, lat: pos.latitude, speed: pos.speed };
        }
        let (lagna, mc) = settings.ascendant(jd_ut, birth.latitude, birth.longitude);
        let ayanamsa = ephemeris::ayanamsa(jd_ut, settings.ayanamsa);
        let dhruva_eq = if settings.dhruva_equatorial && settings.ayanamsa.has_dhruva_equatorial() {
            let (gc_ra, eps) = ephemeris::galactic_centre_ra(jd_ut)?;
            let mut lons = [0.0; 13];
            for p in Planet::ALL {
                let ra = ephemeris::planet_ra(jd_ut, p, settings.node)?;
                lons[p.idx()] = crate::norm360(ra - gc_ra + DHRUVA_GC);
            }
            let (_, asc, _, _) = ephemeris::houses_tropical(jd_ut, birth.latitude, birth.longitude, b'P');
            lons[12] = crate::norm360(ephemeris::ecliptic_to_ra(asc, 0.0, eps) - gc_ra + DHRUVA_GC);
            Some(DhruvaEquatorial { lons, gc_ra, eps })
        } else {
            None
        };
        Ok(Chart {
            dhruva_eq,
            armc: None,
            birth: birth.clone(),
            settings,
            jd_ut,
            ayanamsa,
            lagna,
            mc,
            planets,
            sunrise: None,
            sunset: None,
            next_sunrise: None,
            planet_shift,
            lagna_shift,
        })
    }

    pub fn pos(&self, p: Planet) -> &PlanetPos {
        &self.planets[p.idx()]
    }

    /// Sidereal longitude, for nakshatras: the same as [`Chart::lon`] unless
    /// the chart has tropical signs.
    pub fn nak_lon(&self, b: Body) -> f64 {
        if let Some(eq) = &self.dhruva_eq {
            return match b {
                Body::Lagna => eq.lons[12],
                Body::Planet(p) => eq.lons[p.idx()],
            };
        }
        match b {
            Body::Lagna => crate::norm360(self.lagna - self.lagna_shift),
            Body::Planet(p) => crate::norm360(self.planets[p.idx()].lon - self.planet_shift),
        }
    }

    /// Sidereal longitude in D-`n` (sign and degree), for nakshatras of a
    /// divisional chart.
    pub fn nak_varga_lon(&self, b: Body, n: u32) -> f64 {
        let lon = self.nak_lon(b);
        varga::varga_rasi(lon, n).0 as f64 * 30.0 + varga::varga_degree(lon, n)
    }

    /// The sidereal longitude, for its nakshatra, of a point at `lon` in the
    /// chart's zodiac (an upagraha, saham…), in D-`n`.
    pub fn nak_point(&self, lon: f64, n: u32) -> f64 {
        let mut lon = crate::norm360(lon - self.planet_shift);
        if let Some(eq) = &self.dhruva_eq {
            // A point on the ecliptic: its right ascension.
            let tropical = lon + self.ayanamsa;
            lon = crate::norm360(ephemeris::ecliptic_to_ra(tropical, 0.0, eq.eps) - eq.gc_ra + DHRUVA_GC);
        }
        varga::varga_rasi(lon, n).0 as f64 * 30.0 + varga::varga_degree(lon, n)
    }

    pub fn lon(&self, b: Body) -> f64 {
        match b {
            Body::Lagna => self.lagna,
            Body::Planet(p) => self.planets[p.idx()].lon,
        }
    }

    pub fn rasi(&self, p: Planet) -> Rasi {
        self.pos(p).rasi()
    }

    pub fn lagna_rasi(&self) -> Rasi {
        Rasi::of(self.lagna)
    }

    /// Rasi occupied by a body in divisional chart D-`n`.
    pub fn varga_rasi(&self, b: Body, n: u32) -> Rasi {
        varga::varga_rasi(self.lon(b), n)
    }

    /// House (1-12) of a rasi counted from lagna.
    pub fn house_of(&self, r: Rasi) -> i32 {
        self.lagna_rasi().count_to(r)
    }

    /// True when born between sunrise and sunset.
    pub fn is_day_birth(&self) -> bool {
        match (self.sunrise, self.sunset) {
            (Some(sr), Some(ss)) => self.jd_ut >= sr && self.jd_ut < ss,
            _ => true,
        }
    }

    /// Vedic weekday (0 = Sunday), which changes at sunrise rather than midnight.
    pub fn vedic_weekday(&self) -> usize {
        let jd = self.sunrise.unwrap_or(self.jd_ut);
        crate::time::weekday_of_jd(jd + self.birth.utc_offset() / 24.0)
    }

    /// A chart's planets in rasi chart terms: the 9 grahas with their rasi.
    pub fn graha_rasis(&self) -> [(Planet, Rasi); 9] {
        Planet::GRAHAS.map(|p| (p, self.rasi(p)))
    }

    /// Planets (grahas only, no outer planets) occupying rasi `r` in D-1.
    pub fn grahas_in(&self, r: Rasi) -> Vec<Planet> {
        Planet::GRAHAS.iter().copied().filter(|p| self.rasi(*p) == r).collect()
    }

    /// Recompute this chart for a different moment (same place and settings).
    pub fn at_jd(&self, jd_ut: f64) -> Result<Chart, String> {
        let mut b = self.birth.clone();
        b.datetime = crate::time::DateTime::from_jd_ut(jd_ut, b.utc_offset());
        Chart::compute(&b, self.settings)
    }

    /// Recompute this chart for exactly `jd_ut` (seconds not rounded), e.g. for
    /// event charts whose moment is computed, not entered.
    pub fn at_jd_exact(&self, jd_ut: f64) -> Result<Chart, String> {
        let mut b = self.birth.clone();
        let off = b.utc_offset();
        let mut dt = crate::time::DateTime::from_jd_ut(jd_ut, off);
        // from_jd_ut rounds to the second; put the exact fraction back.
        dt.second += (jd_ut - dt.to_jd_ut(off)) * 86400.0;
        b.datetime = dt;
        Chart::compute(&b, self.settings)
    }

    /// The first whole second (UT JD) of the next sign of the D-`n` lagna
    /// (`forward`), or of the previous one: for stepping a chart from one
    /// ascendant to the next.
    pub fn varga_lagna_step(&self, n: u32, forward: bool) -> Result<f64, String> {
        let second = 1.0 / 86400.0;
        let (start, end) = self.varga_lagna_window(n);
        if forward {
            return Ok((end * 86400.0).floor() / 86400.0 + second);
        }
        // Just before this sign rose, then back to when that sign rose.
        let before = self.at_jd_exact((start * 86400.0).floor() / 86400.0 - second)?;
        let (prev_start, _) = before.varga_lagna_window(n);
        Ok((prev_start * 86400.0).ceil() / 86400.0)
    }

    /// Local time window (UT JDs) around birth during which the lagna of D-`n`
    /// stays in the same rasi. Returns `(start, end)`.
    pub fn varga_lagna_window(&self, n: u32) -> (f64, f64) {
        let b = &self.birth;
        let sign_at = |jd: f64| {
            let (asc, _) = self.settings.ascendant(jd, b.latitude, b.longitude);
            varga::varga_rasi(asc, n)
        };
        let target = sign_at(self.jd_ut);
        let edge = |dir: f64| {
            // Walk in 30 s steps (the lagna moves ~0.25°/min, a D-60 part is 0.5°),
            // then bisect to well under a second.
            let step = 30.0 / 86400.0;
            let mut inside = self.jd_ut;
            let mut outside = None;
            // Up to 12 hours: at high latitudes a sign of long ascension can
            // take well over 3 hours to rise (Libra at Edinburgh ~3.4 h).
            for i in 1..=(12 * 3600 / 30) {
                let t = self.jd_ut + dir * step * i as f64;
                if sign_at(t) != target {
                    outside = Some(t);
                    break;
                }
                inside = t;
            }
            let Some(mut out) = outside else { return inside };
            for _ in 0..20 {
                let mid = 0.5 * (inside + out);
                if sign_at(mid) == target {
                    inside = mid
                } else {
                    out = mid
                }
            }
            inside
        };
        (edge(-1.0), edge(1.0))
    }
}
