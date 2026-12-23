//! The default place: where the "Transit" chart the app opens with is cast
//! (Greenwich, on GMT, until File ▸ Set default place takes the current
//! chart's place).

use jyotish::time::DateTime;
use jyotish::BirthData;

/// The name of the chart the app opens with.
pub const TRANSIT_NAME: &str = "Transit";

#[derive(Clone, Debug, PartialEq)]
pub struct DefaultPlace {
    pub city: String,
    pub country: String,
    /// Degrees, north and east positive.
    pub latitude: f64,
    pub longitude: f64,
    /// Metres.
    pub altitude: f64,
    /// Standard time zone, hours east of UT: used when there is no `tz_id`.
    pub tz_hours: f64,
    /// IANA time zone (e.g. `Europe/London`), for the daylight saving in
    /// force at the moment the chart is cast.
    pub tz_id: Option<String>,
}

impl Default for DefaultPlace {
    /// Greenwich, on GMT all year.
    fn default() -> Self {
        DefaultPlace {
            city: "Greenwich".into(),
            country: "United Kingdom".into(),
            latitude: 51.0 + 28.0 / 60.0 + 40.0 / 3600.0,
            longitude: -5.0 / 3600.0,
            altitude: 0.0,
            tz_hours: 0.0,
            tz_id: None,
        }
    }
}

impl DefaultPlace {
    /// The place of a chart; its time zone is the one of the nearest city
    /// known (within 100 km), else the chart's standard zone.
    pub fn of(b: &BirthData) -> DefaultPlace {
        DefaultPlace {
            city: b.city.clone(),
            country: b.country.clone(),
            latitude: b.latitude,
            longitude: b.longitude,
            altitude: b.altitude,
            tz_hours: b.tz_hours,
            tz_id: places::nearest(b.latitude, b.longitude, 100.0).map(|p| p.timezone.clone()),
        }
    }

    /// "Edinburgh, United Kingdom", or the coordinates if the place has no name.
    pub fn label(&self) -> String {
        let parts: Vec<&str> =
            [self.city.as_str(), self.country.as_str()].into_iter().filter(|s| !s.is_empty()).collect();
        if parts.is_empty() {
            format!("{:.4}, {:.4}", self.latitude, self.longitude)
        } else {
            parts.join(", ")
        }
    }

    /// A chart named "Transit" for the moment `jd_ut` at this place, in its
    /// time zone (with the daylight saving then in force).
    pub fn chart_at(&self, jd_ut: f64) -> BirthData {
        let (tz, dst) = self.zone_at(jd_ut);
        BirthData {
            name: TRANSIT_NAME.into(),
            datetime: DateTime::from_jd_ut(jd_ut, tz + dst),
            tz_hours: tz,
            dst_hours: dst,
            latitude: self.latitude,
            longitude: self.longitude,
            altitude: self.altitude,
            city: self.city.clone(),
            country: self.country.clone(),
            ..Default::default()
        }
    }

    /// Standard offset and daylight saving (hours) at the moment `jd_ut`.
    fn zone_at(&self, jd_ut: f64) -> (f64, f64) {
        let Some(id) = &self.tz_id else { return (self.tz_hours, 0.0) };
        let unix = ((jd_ut - 2440587.5) * 86400.0).round() as i64;
        let Some(total) = places::offset_at_instant(id, unix) else { return (self.tz_hours, 0.0) };
        let local = DateTime::from_jd_ut(jd_ut, total);
        let sec = local.second as u32;
        match places::zone_at(id, local.year, local.month, local.day, local.hour, local.minute, sec) {
            Some(z) => (z.standard_hours, z.dst_hours),
            None => (total, 0.0),
        }
    }

    /// Stored as `lat;lon;alt;tz;tz_id;city;country` (`;` is kept out of the names).
    pub fn to_pref(&self) -> String {
        let clean = |s: &str| s.replace(';', ",");
        format!(
            "{};{};{};{};{};{};{}",
            self.latitude,
            self.longitude,
            self.altitude,
            self.tz_hours,
            self.tz_id.as_deref().unwrap_or(""),
            clean(&self.city),
            clean(&self.country)
        )
    }

    pub fn from_pref(s: &str) -> Option<DefaultPlace> {
        let f: Vec<&str> = s.splitn(7, ';').collect();
        let [lat, lon, alt, tz, id, city, country] = f.as_slice() else { return None };
        Some(DefaultPlace {
            latitude: lat.parse().ok()?,
            longitude: lon.parse().ok()?,
            altitude: alt.parse().ok()?,
            tz_hours: tz.parse().ok()?,
            tz_id: Some(id.to_string()).filter(|s| !s.is_empty()),
            city: city.to_string(),
            country: country.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jd(y: i32, m: u32, d: u32, h: u32) -> f64 {
        DateTime { year: y, month: m, day: d, hour: h, minute: 0, second: 0.0 }.to_jd_ut(0.0)
    }

    #[test]
    fn greenwich_stays_on_gmt() {
        let b = DefaultPlace::default().chart_at(jd(2026, 7, 1, 12));
        assert_eq!(b.name, "Transit");
        assert_eq!((b.tz_hours, b.dst_hours), (0.0, 0.0));
        assert_eq!((b.datetime.month, b.datetime.hour), (7, 12));
    }

    #[test]
    fn a_place_keeps_its_daylight_saving() {
        let mut b = BirthData { latitude: 55.95, longitude: -3.2, city: "Edinburgh".into(), ..Default::default() };
        b.country = "United Kingdom".into();
        let place = DefaultPlace::of(&b);
        assert_eq!(place.tz_id.as_deref(), Some("Europe/London"));
        let summer = place.chart_at(jd(2026, 7, 1, 12));
        assert_eq!((summer.tz_hours, summer.dst_hours, summer.datetime.hour), (0.0, 1.0, 13));
        let winter = place.chart_at(jd(2026, 12, 1, 12));
        assert_eq!((winter.dst_hours, winter.datetime.hour), (0.0, 12));
        assert_eq!(DefaultPlace::from_pref(&place.to_pref()), Some(place));
        assert_eq!(DefaultPlace::from_pref(&DefaultPlace::default().to_pref()), Some(DefaultPlace::default()));
    }
}
