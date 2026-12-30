//! Offline place lookup and historical time zones.
//!
//! * Cities with 1000+ inhabitants from GeoNames (CC BY 4.0), built by
//!   `tools/build_places.py` into `data/places.tsv.gz`.
//! * Time zone and daylight saving in force at a given local date and time,
//!   from the IANA time zone database compiled in by `chrono-tz`.

use std::io::Read;
use std::sync::OnceLock;

use chrono::{LocalResult, NaiveDate, TimeZone};
use chrono_tz::{OffsetComponents, OffsetName, Tz};

const PLACES_GZ: &[u8] = include_bytes!("../../../data/places.tsv.gz");
const COUNTRIES: &str = include_str!("../../../data/countries.tsv");

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub name: String,
    /// Two-letter ISO country code.
    pub country_code: String,
    pub country: String,
    /// State / province / region.
    pub admin1: String,
    pub latitude: f64,
    /// East positive.
    pub longitude: f64,
    pub population: u64,
    /// IANA time zone name, e.g. `Europe/London`.
    pub timezone: String,
    /// Normalized city, country and region names used for matching.
    key: String,
    country_key: String,
    admin1_key: String,
}

impl Place {
    /// `Edinburgh, Scotland, United Kingdom`
    pub fn label(&self) -> String {
        let mut parts = vec![self.name.as_str()];
        if !self.admin1.is_empty() && self.admin1 != self.name {
            parts.push(&self.admin1);
        }
        parts.push(&self.country);
        parts.join(", ")
    }
}

/// Lower-case and strip diacritics from common Latin letters, so that "sao paulo"
/// matches "São Paulo" and "zurich" matches "Zürich".
pub fn normalize(s: &str) -> String {
    s.chars()
        .flat_map(|c| c.to_lowercase())
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
            'ç' | 'ć' | 'č' => 'c',
            'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' => 'e',
            'ì' | 'í' | 'î' | 'ï' | 'ī' | 'ı' => 'i',
            'ñ' | 'ń' | 'ň' => 'n',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => 'o',
            'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => 'u',
            'ý' | 'ÿ' => 'y',
            'ś' | 'š' | 'ş' => 's',
            'ź' | 'ż' | 'ž' => 'z',
            'ł' => 'l',
            'ř' => 'r',
            'ť' | 'ţ' => 't',
            'ď' => 'd',
            'ğ' => 'g',
            other => other,
        })
        .collect()
}

fn countries() -> &'static Vec<(String, String)> {
    static C: OnceLock<Vec<(String, String)>> = OnceLock::new();
    C.get_or_init(|| {
        COUNTRIES
            .lines()
            .filter_map(|l| l.split_once('\t'))
            .map(|(code, name)| (code.to_string(), name.to_string()))
            .collect()
    })
}

/// All places, largest population first. Decompressed and parsed on first use.
pub fn places() -> &'static [Place] {
    static P: OnceLock<Vec<Place>> = OnceLock::new();
    P.get_or_init(|| {
        let mut text = String::new();
        if flate2::read::GzDecoder::new(PLACES_GZ).read_to_string(&mut text).is_err() {
            return Vec::new();
        }
        let names: std::collections::HashMap<&str, &str> =
            countries().iter().map(|(c, n)| (c.as_str(), n.as_str())).collect();
        text.lines()
            .filter_map(|line| {
                let f: Vec<&str> = line.split('\t').collect();
                if f.len() < 8 {
                    return None;
                }
                let country = names.get(f[2]).copied().unwrap_or(f[2]).to_string();
                Some(Place {
                    name: f[0].to_string(),
                    key: normalize(f[1]),
                    country_key: normalize(&country),
                    admin1_key: normalize(f[3]),
                    country_code: f[2].to_string(),
                    country,
                    admin1: f[3].to_string(),
                    latitude: f[4].parse().ok()?,
                    longitude: f[5].parse().ok()?,
                    population: f[6].parse().unwrap_or(0),
                    timezone: f[7].to_string(),
                })
            })
            .collect()
    })
}

/// The place nearest to a point (degrees, east and north positive), within
/// `max_km`, e.g. to find the time zone of coordinates with no known place name.
pub fn nearest(latitude: f64, longitude: f64, max_km: f64) -> Option<&'static Place> {
    nearest_km(latitude, longitude, max_km).map(|(_, p)| p)
}

/// [`nearest`], with the distance in km.
pub fn nearest_km(latitude: f64, longitude: f64, max_km: f64) -> Option<(f64, &'static Place)> {
    let (lat, lon) = (latitude.to_radians(), longitude.to_radians());
    let km = |p: &Place| {
        // Haversine distance on a 6371 km sphere.
        let (plat, plon) = (p.latitude.to_radians(), p.longitude.to_radians());
        let a = ((plat - lat) / 2.0).sin().powi(2) + lat.cos() * plat.cos() * ((plon - lon) / 2.0).sin().powi(2);
        2.0 * 6371.0 * a.sqrt().asin()
    };
    places().iter().map(|p| (km(p), p)).filter(|(d, _)| *d <= max_km).min_by(|a, b| a.0.total_cmp(&b.0))
}

/// Search cities by name, optionally restricted to a country (matched against the
/// country name, its ISO code or the state/region). Prefix matches come first;
/// within each group larger cities rank higher. "St." and "Saint" (and "Ste."
/// and "Sainte") find each other: "St. Petersburg" finds Saint Petersburg.
pub fn search(city: &str, country: &str, limit: usize) -> Vec<&'static Place> {
    let q = normalize(city.trim());
    if q.is_empty() {
        return Vec::new();
    }
    let alt = saint_variants(&q);
    let alt = alt.as_ref().map(|(a, b)| [a.as_str(), b.as_str()]);
    let Some(alts) = alt else { return search_key(&q, country, limit) };
    // Merge, each group keeping the larger places first.
    let mut groups: [Vec<&'static Place>; 3] = Default::default();
    for key in std::iter::once(q.as_str()).chain(alts) {
        for (g, list) in search_groups(key, country, limit).into_iter().enumerate() {
            for p in list {
                if !groups.iter().any(|l| l.iter().any(|x| std::ptr::eq(*x, p))) {
                    groups[g].push(p);
                }
            }
        }
    }
    for g in &mut groups {
        g.sort_by_key(|p| std::cmp::Reverse(p.population));
    }
    groups.into_iter().flatten().take(limit).collect()
}

/// A name to compare: normalized, with "St." and "Ste." spelled "saint" and
/// "sainte" ("St. Petersburg" and "Saint Petersburg" are the same).
pub fn name_key(name: &str) -> String {
    let q = normalize(name.trim());
    for (long, short) in [("sainte ", ["ste. ", "ste "]), ("saint ", ["st. ", "st "])] {
        if let Some(rest) = short.iter().find_map(|f| q.strip_prefix(f)) {
            return format!("{long}{rest}");
        }
    }
    q
}

/// "st. louis" → the same name with "saint" and with "st" ("st." when
/// typed with a dot), so that each spelling finds the others.
fn saint_variants(q: &str) -> Option<(String, String)> {
    for forms in [["sainte ", "ste. ", "ste "], ["saint ", "st. ", "st "]] {
        if let Some((i, rest)) = forms.iter().enumerate().find_map(|(i, f)| q.strip_prefix(f).map(|r| (i, r))) {
            let others: Vec<String> =
                forms.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, f)| format!("{f}{rest}")).collect();
            return Some((others[0].clone(), others[1].clone()));
        }
    }
    None
}

fn search_key(q: &str, country: &str, limit: usize) -> Vec<&'static Place> {
    search_groups(q, country, limit).into_iter().flatten().take(limit).collect()
}

/// Exact, prefix and substring matches of the normalized name `q`.
fn search_groups(q: &str, country: &str, limit: usize) -> [Vec<&'static Place>; 3] {
    let c = normalize(country.trim());
    let country_ok = |p: &Place| {
        c.is_empty()
            || p.country_key.starts_with(&c)
            || p.country_code.eq_ignore_ascii_case(&c)
            || p.admin1_key.starts_with(&c)
    };
    let mut exact = Vec::new();
    let mut prefix = Vec::new();
    let mut contains = Vec::new();
    for p in places() {
        if !country_ok(p) {
            continue;
        }
        if p.key == q {
            exact.push(p);
        } else if p.key.starts_with(q) {
            prefix.push(p);
        } else if q.len() >= 3 && p.key.contains(q) {
            contains.push(p);
        }
        if exact.len() >= limit {
            break;
        }
    }
    [exact, prefix, contains]
}

/// Time zone offsets in force at a local civil date and time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoneInfo {
    /// Standard offset from UT in hours, east positive (local mean time before
    /// standard time was adopted).
    pub standard_hours: f64,
    /// Daylight saving in hours (0 when not in effect).
    pub dst_hours: f64,
    /// Before any standard time: `standard_hours` is the local mean time of
    /// the zone's own city (New York for all of `America/New_York`).
    pub local_mean_time: bool,
    pub status: ZoneStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoneStatus {
    Normal,
    /// The local time occurred twice (clocks went back); the earlier one is used.
    Ambiguous,
    /// The local time never occurred (clocks went forward); offsets just after the gap are used.
    Skipped,
}

/// Total offset from UT (hours, east positive, DST included) in IANA zone
/// `tz` at the instant `unix_seconds`.
pub fn offset_at_instant(tz: &str, unix_seconds: i64) -> Option<f64> {
    let tz: Tz = tz.parse().ok()?;
    let dt = chrono::DateTime::from_timestamp(unix_seconds, 0)?.with_timezone(&tz);
    use chrono::Offset;
    Some(dt.offset().fix().local_minus_utc() as f64 / 3600.0)
}

/// Offsets in force in IANA zone `tz` at the given local civil time.
pub fn zone_at(tz: &str, year: i32, month: u32, day: u32, hour: u32, minute: u32, second: u32) -> Option<ZoneInfo> {
    let tz: Tz = tz.parse().ok()?;
    let naive = NaiveDate::from_ymd_opt(year, month, day)?.and_hms_opt(hour, minute, second)?;
    let (dt, status) = match tz.from_local_datetime(&naive) {
        LocalResult::Single(dt) => (dt, ZoneStatus::Normal),
        LocalResult::Ambiguous(early, _) => (early, ZoneStatus::Ambiguous),
        LocalResult::None => {
            // Inside a spring-forward gap: use the offsets an hour later.
            let later = naive + chrono::Duration::hours(1);
            (tz.from_local_datetime(&later).earliest()?, ZoneStatus::Skipped)
        }
    };
    let off = dt.offset();
    Some(ZoneInfo {
        standard_hours: off.base_utc_offset().num_seconds() as f64 / 3600.0,
        dst_hours: off.dst_offset().num_seconds() as f64 / 3600.0,
        local_mean_time: off.abbreviation() == Some("LMT"),
        status,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_edinburgh_first() {
        let r = search("edinburgh", "", 5);
        assert_eq!(r[0].label(), "Edinburgh, Scotland, United Kingdom");
        assert_eq!(r[0].timezone, "Europe/London");
        assert!((r[0].latitude - 55.95).abs() < 0.01);
    }

    #[test]
    fn accents_and_country_filter() {
        let r = search("belem", "brazil", 3);
        assert_eq!(r[0].name, "Belém");
        assert_eq!(r[0].admin1, "Pará");
        assert!(search("sao paulo", "BR", 1)[0].name.starts_with("São Paulo"));
    }

    /// "St." and "Saint" find each other, the larger place first.
    #[test]
    fn saint_spellings() {
        let r = search("St. Petersburg", "", 5);
        assert_eq!((r[0].name.as_str(), r[0].country.as_str()), ("Saint Petersburg", "Russia"));
        assert!(r.iter().any(|p| p.name == "St. Petersburg" && p.country_code == "US"));
        assert!(search("Saint Petersburg", "", 5).iter().any(|p| p.name == "St. Petersburg"));
        assert_eq!(name_key("St. Louis"), name_key("Saint Louis"));
        assert_eq!(name_key("Ste. Foy"), "sainte foy");
    }

    #[test]
    fn historical_dst() {
        // British Summer Time was in force on 6 May 1953.
        let z = zone_at("Europe/London", 1953, 5, 6, 6, 10, 0).unwrap();
        assert_eq!((z.standard_hours, z.dst_hours), (0.0, 1.0));
        // British Double Summer Time in May 1942.
        let z = zone_at("Europe/London", 1942, 5, 6, 12, 0, 0).unwrap();
        assert_eq!((z.standard_hours, z.dst_hours), (0.0, 2.0));
        // Belém has had no DST since 1988.
        let z = zone_at("America/Belem", 2010, 6, 1, 12, 0, 0).unwrap();
        assert_eq!((z.standard_hours, z.dst_hours), (-3.0, 0.0));
        // India Standard Time.
        let z = zone_at("Asia/Kolkata", 1970, 4, 4, 17, 50, 0).unwrap();
        assert_eq!((z.standard_hours, z.dst_hours), (5.5, 0.0));
    }

    #[test]
    fn local_mean_time_before_standard_time() {
        assert!(zone_at("America/New_York", 1850, 1, 1, 12, 0, 0).unwrap().local_mean_time);
        assert!(!zone_at("America/New_York", 1900, 1, 1, 12, 0, 0).unwrap().local_mean_time);
    }

    #[test]
    fn dst_gap_and_overlap() {
        // 2021-03-28 01:30 did not exist in London; 2021-10-31 01:30 happened twice.
        assert_eq!(zone_at("Europe/London", 2021, 3, 28, 1, 30, 0).unwrap().status, ZoneStatus::Skipped);
        let z = zone_at("Europe/London", 2021, 10, 31, 1, 30, 0).unwrap();
        assert_eq!(z.status, ZoneStatus::Ambiguous);
        assert_eq!(z.dst_hours, 1.0);
    }

    #[test]
    fn nearest_place_to_coordinates() {
        // Jamaica Hospital, Queens: a New York place, in the New York zone.
        let p = super::nearest(40.7, -73.8164, 50.0).unwrap();
        assert_eq!(p.timezone, "America/New_York");
        assert!(super::nearest(0.0, -30.0, 50.0).is_none(), "mid-Atlantic");
    }
}
