//! Birth data pasted from the clipboard, as copied from an Astro-Databank
//! (astro.com) entry:
//!
//! ```text
//! Name
//! Blair, Tony     Gender: M
//! born on         6 May 1953 at 06:10 (= 06:10 AM )
//! Place           Edinburgh, Scotland, 55n57, 3w12
//! Timezone        GDT h1e (is daylight saving time)
//! ```
//!
//! Lines are `label <tab> value`; the name sits on the line after "Name".
//!
//! A single line also works, the name first and the place last, e.g.
//! "Steve Jobs, born at 7:15pm (+8:00 PST) on 24 February 1955, San
//! Francisco, CA, USA" or "Jennifer Aniston, 11 Feb 1969, 22:22, PST +8.00
//! Sherman Oaks, CA, USA".
//!
//! Or as books print it under a chart, over a few lines: "September 7, 1822,
//! 4:35 p.m. LMT, Ypiranga, 23S30, 46W30", "April 21, 1960, 9:45 a.m. BZ2
//! 47W53, 15S27", "November 7, 1917, 10:00 a.m. EEDT/LMT, 6:59 a.m. GMT; St.
//! Petersburg". Dates before the Gregorian reform (15 October 1582) are
//! taken as Julian, as are dates marked "O.S.".
//!
//! Or as Indian books caption their charts: "Chart 3. Male, born 6-8-1906 at
//! 12-38 p.m. (LMT) at 17 N 46, 83 E 17.", also with "June 9, 1961", "6h.
//! 00m.", a place ("at Delhi") or the zone in hours ("5h.30m. E").
//!
//! Or as the app itself writes birth data, copied out of its PDF report: the
//! report's table ("NameSteve Jobs", "DateThu 24-02-1955", "Time zone-8 (DST
//! 0)", labels run into the values), the South Indian chart's centre (name,
//! date, time, city, country, "Timezone: -8 DST: 0", "Latitude: 37N46'30")
//! or the Western wheel's caption (name, chart kind, date, "19:15:00 (UTC
//! -8)", "San Francisco,USA", "37N46'30, 122W25'10").

/// Whatever could be read; anything missing stays `None`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClipChart {
    pub name: Option<String>,
    /// Year, month, day.
    pub date: Option<(i32, u32, u32)>,
    /// Hour, minute, second (24-hour clock).
    pub time: Option<(u32, u32, u32)>,
    pub city: Option<String>,
    /// The rest of the place before the coordinates (state, country).
    pub region: Option<String>,
    /// Degrees, north positive.
    pub latitude: Option<f64>,
    /// Degrees, east positive.
    pub longitude: Option<f64>,
    /// Hours east of UT in force at birth, daylight saving included.
    pub utc_offset: Option<f64>,
    /// The time zone line says daylight saving was in force.
    pub dst: bool,
    /// The daylight saving hours, when given as a number (the app's own
    /// "DST 1"); otherwise `dst` means one hour.
    pub dst_hours: Option<f64>,
    /// Local mean time (no zone): the offset follows the longitude.
    pub local_mean_time: bool,
    /// The date as given in the Julian calendar, when `date` was converted
    /// from it.
    pub julian: Option<(i32, u32, u32)>,
    /// Rodden rating code ("Rodden Rating AA" = 1).
    pub rodden: Option<u8>,
    /// "Gender: M" / "F" beside the name (Astro-Databank).
    pub gender: Option<jyotish::birth::Gender>,
    /// Astro-Databank's tropical Sun, Moon and ascendant ("Astrology data"),
    /// in degrees, to check the chart against.
    pub checks: Vec<(jyotish::chart::Body, f64)>,
    /// What the user should know about how it was read, for the form.
    pub notes: Vec<String>,
}

impl ClipChart {
    /// True when at least a date was found (otherwise it is not birth data).
    pub fn is_useful(&self) -> bool {
        self.date.is_some()
    }
}

const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

/// "25 April 1500"
pub fn date_text((y, m, d): (i32, u32, u32)) -> String {
    let month = MONTHS[(m as usize).clamp(1, 12) - 1];
    format!("{d} {}{} {y}", month[..1].to_uppercase(), &month[1..])
}

pub fn parse(text: &str) -> ClipChart {
    let mut out = ClipChart::default();
    let lines: Vec<&str> = text.lines().map(|l| l.trim_end_matches('\r')).collect();
    if let Some(c) = parse_report(&lines) {
        return c;
    }
    if let Some(c) = parse_captions(&lines) {
        return c;
    }
    for (i, line) in lines.iter().enumerate() {
        // "Blair, Tony <tab> Gender: M" (Astro-Databank).
        if let Some((_, g)) = line.split_once("Gender:") {
            use jyotish::birth::Gender;
            out.gender = match g.trim().to_lowercase().as_str() {
                "m" | "male" => Some(Gender::Male),
                "f" | "female" => Some(Gender::Female),
                _ => None,
            };
        }
        // "Rodden Rating AA" (Astro-Databank, no tab).
        let lower = line.trim().to_lowercase();
        if let Some(r) = lower.strip_prefix("rodden rating") {
            out.rodden =
                r.trim_start_matches([':', ' ', '\t']).split_whitespace().next().and_then(jyotish::birth::rodden_code);
            continue;
        }
        let (label, value) = split_label(line);
        match label.to_lowercase().as_str() {
            "name" => {
                // Astro-Databank puts the name on the next line, before "Gender".
                let raw = if value.is_empty() {
                    lines.get(i + 1).map(|l| l.split('\t').next().unwrap_or("")).unwrap_or("")
                } else {
                    value
                };
                out.name = clean_name(raw);
            }
            "born on" | "born" | "birth" | "date" | "date of birth" => parse_born(value, &mut out),
            "place" | "birthplace" | "place of birth" => parse_place(value, &mut out),
            "timezone" | "time zone" => parse_zone(value, &mut out),
            "astrology data" => out.checks = parse_positions(value),
            _ => {}
        }
    }
    if !out.is_useful() {
        let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let one = parse_line(&line);
        if one.is_useful() {
            out = one;
        }
    }
    // Without coordinates the offset waits for the place lookup.
    if out.local_mean_time {
        out.utc_offset = out.longitude.map(|lon| lon / 15.0);
    }
    out
}

/// "Thu 24-02-1955" (the app's dates, weekday first) as (year, month, day).
fn weekday_date(s: &str) -> Option<(i32, u32, u32)> {
    let (wd, date) = s.trim().split_once(' ')?;
    if !jyotish::time::WEEKDAYS.contains(&wd) {
        return None;
    }
    let mut it = date.trim().split('-');
    let (d, m, y) = (it.next()?, it.next()?, it.next()?);
    if it.next().is_some() || d.len() != 2 || m.len() != 2 || y.len() < 4 {
        return None;
    }
    let (d, m, y): (u32, u32, i32) = (d.parse().ok()?, m.parse().ok()?, y.parse().ok()?);
    ((1..=31).contains(&d) && (1..=12).contains(&m)).then_some((y, m, d))
}

/// "-8", "5:30", "-3:30", "+1", "0" as hours.
fn offset_hours(s: &str) -> Option<f64> {
    let s = s.trim();
    let (neg, s) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s.trim_start_matches('+')),
    };
    let (h, m) = s.split_once(':').unwrap_or((s, "0"));
    let (h, m): (f64, f64) = (h.trim().parse().ok()?, m.trim().parse().ok()?);
    (m < 60.0).then_some(if neg { -(h + m / 60.0) } else { h + m / 60.0 })
}

/// "19:15:00" or "19:15:00 (UTC -8)": the time, and the offset if given.
fn time_and_offset(s: &str) -> Option<((u32, u32, u32), Option<f64>)> {
    let (t, rest) = s.trim().split_once(' ').unwrap_or((s.trim(), ""));
    let parts: Vec<u32> = t.split(':').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let time = match parts.as_slice() {
        [h, m] if *h < 24 && *m < 60 => (*h, *m, 0),
        [h, m, sec] if *h < 24 && *m < 60 && *sec < 60 => (*h, *m, *sec),
        _ => return None,
    };
    let offset =
        rest.trim().trim_start_matches('(').trim_end_matches(')').trim().strip_prefix("UTC").and_then(offset_hours);
    Some((time, offset))
}

/// Birth data as the app writes it (see the module notes): found by a date
/// with its weekday ("Thu 24-02-1955"), maybe after a "Date" label; the name
/// is the line before ("Name…") or the first line, the time the line after,
/// then the place, zone and coordinates. Ayanamsa and house system lines
/// that follow are left out.
fn parse_report(lines: &[&str]) -> Option<ClipChart> {
    let lines: Vec<&str> = lines.iter().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
    let (d, date) = lines.iter().enumerate().find_map(|(i, l)| {
        let l = l.strip_prefix("Date").unwrap_or(l);
        weekday_date(l.trim_start_matches(':')).map(|date| (i, date))
    })?;
    let mut out = ClipChart { date: Some(date), ..Default::default() };
    let name = match lines[..d].last() {
        Some(l) if l.starts_with("Name") => Some(&l[4..]),
        _ => lines.first().filter(|_| d > 0).copied(),
    };
    out.name = name.and_then(|n| clean_name(n.trim_start_matches(':')));
    let after = &lines[d + 1..];
    let Some(first) = after.first() else { return Some(out) };
    let t = first.strip_prefix("Time").filter(|r| !r.trim_start().starts_with("zone")).unwrap_or(first);
    let mut rest = after;
    if let Some((time, offset)) = time_and_offset(t.trim_start_matches(':')) {
        out.time = Some(time);
        out.utc_offset = offset;
        rest = &after[1..];
    }
    let mut place = Vec::new();
    for line in rest {
        let lower = line.to_lowercase();
        let value = |label: &str| line[label.len()..].trim().trim_start_matches(':').trim();
        if lower.starts_with("ayan") || lower.starts_with("chart") {
            break;
        }
        if let Some(label) = ["timezone", "time zone"].into_iter().find(|l| lower.starts_with(l)) {
            // "-8 DST: 0" or "-8 (DST 0)".
            let v = value(label);
            let (zone, dst) = v.split_once("DST").unwrap_or((v, "0"));
            let zone = offset_hours(zone.trim().trim_end_matches('('));
            let dst = offset_hours(dst.trim().trim_start_matches(':').trim_end_matches(')')).unwrap_or(0.0);
            if let Some(z) = zone {
                out.utc_offset = Some(z + dst);
                out.dst = dst != 0.0;
                out.dst_hours = Some(dst);
            }
        } else if lower.starts_with("latitude") {
            out.latitude = coordinate(value("latitude"), 'n', 's');
        } else if lower.starts_with("longitude") {
            out.longitude = coordinate(value("longitude"), 'e', 'w');
        } else {
            let line = if lower.starts_with("place") { value("place") } else { line };
            // "37N46'30, 122W25'10" (the Western caption) or a place.
            let parts: Vec<&str> = line.split(',').map(str::trim).collect();
            let lat = parts.iter().find_map(|p| coordinate(p, 'n', 's'));
            let lon = parts.iter().find_map(|p| coordinate(p, 'e', 'w'));
            if let (Some(lat), Some(lon)) = (lat, lon) {
                (out.latitude, out.longitude) = (Some(lat), Some(lon));
            } else {
                place.extend(parts.into_iter().filter(|p| !p.is_empty()));
            }
        }
        if out.latitude.is_some() && out.longitude.is_some() {
            break;
        }
    }
    out.city = place.first().map(|s| s.to_string());
    if place.len() > 1 {
        out.region = Some(place[1..].join(", "));
    }
    Some(out)
}

/// Time zone abbreviations: hours east of UT in force, and whether that is
/// daylight saving (or war) time.
const ZONES: [(&str, f64, bool); 47] = [
    ("GMT", 0.0, false),
    ("UT", 0.0, false),
    ("UTC", 0.0, false),
    ("WET", 0.0, false),
    ("WEST", 1.0, true),
    ("BST", 1.0, true),
    ("CET", 1.0, false),
    ("CEST", 2.0, true),
    ("MET", 1.0, false),
    ("MEST", 2.0, true),
    ("EET", 2.0, false),
    ("EEST", 3.0, true),
    ("MSK", 3.0, false),
    ("IST", 5.5, false),
    ("PKT", 5.0, false),
    ("SGT", 8.0, false),
    ("HKT", 8.0, false),
    ("AWST", 8.0, false),
    ("JST", 9.0, false),
    ("KST", 9.0, false),
    ("ACST", 9.5, false),
    ("AEST", 10.0, false),
    ("AEDT", 11.0, true),
    ("NZST", 12.0, false),
    ("NZDT", 13.0, true),
    ("HST", -10.0, false),
    ("AKST", -9.0, false),
    ("AKDT", -8.0, true),
    ("PST", -8.0, false),
    ("PDT", -7.0, true),
    ("PWT", -7.0, true),
    ("MST", -7.0, false),
    ("MDT", -6.0, true),
    ("MWT", -6.0, true),
    ("CST", -6.0, false),
    ("CDT", -5.0, true),
    ("CWT", -5.0, true),
    ("EST", -5.0, false),
    ("EDT", -4.0, true),
    ("EWT", -4.0, true),
    ("AST", -4.0, false),
    // Brazil's zones as the ACS atlas names them (BZ2 is Brasília time).
    ("BZ1", -2.0, false),
    ("BZ2", -3.0, false),
    ("BZ3", -4.0, false),
    ("BZ4", -5.0, false),
    ("BRT", -3.0, false),
    ("BRST", -2.0, true),
];

/// Words around the data that are neither name nor place.
const FILLER: [&str; 11] = ["born", "b.", "at", "on", "in", "time", "zone", "date", "a.d.", "a.d", "ad"];

/// Calendar marks after a date: Old Style (Julian) and New Style (Gregorian).
const OLD_STYLE: [&str; 4] = ["o.s.", "o.s", "os", "jul.cal."];
const NEW_STYLE: [&str; 4] = ["n.s.", "n.s", "ns", "greg."];

/// A single line: "Name, [born] [at] time (zone) [on] date, …, City, Region".
/// The date, time, zone and coordinates are found wherever they are; the
/// name is the first part (between commas) and the place the parts after
/// the last one holding the date, time or zone (or the words left in that
/// part, as in "PST +8.00 Sherman Oaks"), coordinates left out.
fn parse_line(line: &str) -> ClipChart {
    let mut out = ClipChart::default();
    // Words, each with its comma-separated part.
    let mut words: Vec<(usize, String)> = Vec::new();
    for (k, part) in line.split(',').enumerate() {
        for w in part.split_whitespace() {
            let w = w.trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | ';'));
            // "EEDT/LMT": two names for the zone.
            let pieces: Vec<&str> =
                if w.chars().any(|c| c.is_ascii_digit()) { vec![w] } else { w.split('/').collect() };
            words.extend(pieces.into_iter().filter(|p| !p.is_empty()).map(|p| (k, p.to_string())));
        }
    }
    let mut used = vec![false; words.len()];
    let lower: Vec<String> = words.iter().map(|(_, w)| w.to_lowercase()).collect();
    // Coordinates first ("23S30", "39W 05", "46°30'W"), so that "45N" is not
    // read as a day. They are left out of the place, not taken as its end.
    let mut coord = vec![false; words.len()];
    for i in 0..words.len() {
        if used[i] {
            continue;
        }
        // "43°12' W": the hemisphere apart.
        let letter = (i + 1 < words.len() && words[i + 1].0 == words[i].0 && lower[i].contains('°'))
            .then(|| lower[i + 1].as_str())
            .filter(|n| matches!(*n, "n" | "s" | "e" | "w"));
        let word = format!("{}{}", lower[i], letter.unwrap_or(""));
        let Some((mut v, is_lat, whole_degrees)) = coordinate_word(&word) else { continue };
        used[i] = true;
        coord[i] = true;
        let i = if letter.is_some() {
            used[i + 1] = true;
            coord[i + 1] = true;
            i + 1
        } else {
            i
        };
        let next = (i + 1 < words.len() && words[i + 1].0 == words[i].0).then(|| lower[i + 1].as_str());
        let minutes = next.filter(|n| n.len() <= 2).and_then(|n| n.parse::<f64>().ok()).filter(|m| *m < 60.0);
        if let (true, Some(m)) = (whole_degrees, minutes) {
            v += v.signum() * m / 60.0;
            used[i + 1] = true;
            coord[i + 1] = true;
        }
        if is_lat {
            out.latitude = Some(v);
        } else {
            out.longitude = Some(v);
        }
    }
    let month_of = |w: &str| {
        let w = w.trim_end_matches('.');
        MONTHS.iter().position(|m| w.len() >= 3 && m.starts_with(w)).map(|m| m as u32 + 1)
    };
    let number = |j: usize| -> Option<(usize, u32)> {
        let w = lower.get(j).filter(|_| !used[j])?;
        let w = w.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '.');
        if w.is_empty() || !w.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        Some((j, w.parse().ok()?))
    };
    // The date: "24 February 1955", "Feb 24 1955", or "1955-02-24".
    let mut date_end = None;
    for (i, w) in lower.iter().enumerate() {
        if let Some(month) = month_of(w) {
            let before = i.checked_sub(1).and_then(number);
            let (after, after2) = (number(i + 1), number(i + 2));
            let (day, year) = match (before, after, after2) {
                (Some((j, d)), Some((k, y)), _) if d <= 31 && y > 31 => ((j, d), (k, y)),
                (_, Some((j, d)), Some((k, y))) if d <= 31 && y > 31 => ((j, d), (k, y)),
                _ => continue,
            };
            out.date = Some((year.1 as i32, month, day.1));
            for j in [day.0, i, year.0] {
                used[j] = true;
            }
            date_end = Some(year.0.max(i));
            break;
        }
        let iso: Vec<&str> = w.split('-').collect();
        if let [y, m, d] = iso.as_slice() {
            if let (Ok(y), Ok(m), Ok(d)) = (y.parse::<i32>(), m.parse::<u32>(), d.parse::<u32>()) {
                if y > 31 && (1..=12).contains(&m) && (1..=31).contains(&d) {
                    out.date = Some((y, m, d));
                    used[i] = true;
                    date_end = Some(i);
                    break;
                }
            }
        }
    }
    // The calendar: "O.S." / "N.S." after the date, or else Julian before
    // the Gregorian reform. Charts are cast in the Gregorian calendar.
    if let Some((y, m, d)) = out.date {
        let mark = date_end.map(|i| i + 1).filter(|&i| i < words.len());
        let style = mark.and_then(|i| {
            let w = lower[i].as_str();
            (OLD_STYLE.contains(&w) || NEW_STYLE.contains(&w)).then(|| (i, OLD_STYLE.contains(&w)))
        });
        if let Some((i, _)) = style {
            used[i] = true;
        }
        let julian = style.map_or((y, m, d) < (1582, 10, 15), |(_, old)| old);
        if julian {
            out.julian = Some((y, m, d));
            out.date = Some(jyotish::time::julian_to_gregorian(y, m, d));
        }
    }
    // The time: "7:15pm", "7:15 pm", "22:22", "17:50:30" (not a signed offset),
    // with the number of words it takes.
    let time_at = |i: usize| -> Option<((u32, u32, u32), usize)> {
        let w = &lower[i];
        if used[i] || w.starts_with(['+', '-']) {
            return None;
        }
        let (digits, suffix) =
            w.split_at(w.find(|c: char| !(c.is_ascii_digit() || c == ':' || c == '.')).unwrap_or(w.len()));
        let next_ampm =
            lower.get(i + 1).map(|n| n.trim_end_matches('.').replace('.', "")).filter(|n| n == "am" || n == "pm");
        let ampm = match suffix.replace('.', "").as_str() {
            "am" | "pm" => Some(suffix.replace('.', "")),
            "" => next_ampm.clone(),
            _ => return None,
        };
        // Colons, or dots with am/pm ("7.15pm").
        let sep = if digits.contains(':') {
            ':'
        } else if ampm.is_some() && digits.contains('.') {
            '.'
        } else {
            return None;
        };
        let parts: Vec<u32> = digits.split(sep).map_while(|p| p.parse().ok()).collect();
        let [h, m, rest @ ..] = parts.as_slice() else { return None };
        let mut h = *h;
        match ampm.as_deref() {
            Some("pm") if h < 12 => h += 12,
            Some("am") if h == 12 => h = 0,
            _ => {}
        }
        let taken = if suffix.is_empty() && next_ampm.is_some() { 2 } else { 1 };
        (h < 24 && *m < 60).then(|| ((h, *m, rest.first().copied().filter(|s| *s < 60).unwrap_or(0)), taken))
    };
    // The local time, and the same moment in UT when also given ("10:00
    // a.m. EEDT, 6:59 a.m. GMT"): their difference is the zone.
    let is_ut = |w: &str| matches!(w.trim_end_matches('.'), "gmt" | "ut" | "utc" | "u.t");
    let (mut local, mut universal) = (None, None);
    let mut i = 0;
    while i < words.len() {
        let Some((t, n)) = time_at(i) else {
            i += 1;
            continue;
        };
        if universal.is_none() && lower.get(i + n).is_some_and(|w| is_ut(w)) {
            universal = Some((t, i, n + 1));
        } else if local.is_none() {
            local = Some((t, i, n));
        }
        i += n;
    }
    let secs = |(h, m, s): (u32, u32, u32)| (h * 3600 + m * 60 + s) as f64;
    match (local, universal) {
        (Some((t, i, n)), Some((u, j, m))) => {
            out.time = Some(t);
            let off = (secs(t) - secs(u)) / 3600.0;
            out.utc_offset = Some(if off > 14.0 {
                off - 24.0
            } else if off <= -12.0 {
                off + 24.0
            } else {
                off
            });
            used[i..i + n].fill(true);
            used[j..j + m].fill(true);
        }
        // A time in UT alone: the zone word after it gives the offset.
        (Some((t, i, n)), None) | (None, Some((t, i, n))) => {
            out.time = Some(t);
            used[i..i + n].fill(true);
        }
        (None, None) => {}
    }
    let explicit = out.utc_offset.is_some();
    // The zone: an abbreviation (its offset; a number with it, "+8:00 PST",
    // follows the old west-positive habit, so the abbreviation decides),
    // "UTC+5" / "GMT-3:30" (east positive), or LMT (from the longitude).
    let offset_of = |w: &str| -> Option<f64> {
        let sign = match w.chars().next()? {
            '+' => 1.0,
            '-' => -1.0,
            _ => return None,
        };
        let (h, m) = w[1..].split_once([':', '.']).unwrap_or((&w[1..], "0"));
        Some(sign * (h.parse::<f64>().ok()? + m.parse::<f64>().ok()? / 60.0))
    };
    for (i, (_, w)) in words.iter().enumerate() {
        if used[i] {
            continue;
        }
        let up = w.to_uppercase();
        if up == "LMT" {
            out.local_mean_time |= !explicit;
            used[i] = true;
        } else if let Some(&(_, hours, dst)) = ZONES.iter().find(|(z, ..)| *z == up) {
            out.utc_offset.get_or_insert(hours);
            out.dst |= dst && out.utc_offset == Some(hours) && !explicit;
            used[i] = true;
        } else if let Some(rest) = up.strip_prefix("UTC").or_else(|| up.strip_prefix("GMT")) {
            if let Some(h) = offset_of(rest) {
                if !explicit {
                    out.utc_offset = Some(h);
                }
                used[i] = true;
            }
        } else if offset_of(w).is_some() {
            used[i] = true;
        }
    }
    for (i, w) in lower.iter().enumerate() {
        if FILLER.contains(&w.as_str()) {
            used[i] = true;
        }
    }
    // The name: the first part, when it holds no data.
    let data_parts: Vec<usize> =
        words.iter().enumerate().filter(|&(i, (k, _))| used[i] && !coord[i] && *k > 0).map(|(_, (k, _))| *k).collect();
    let left = |k: usize| -> String {
        let free: Vec<&str> =
            words.iter().zip(&used).filter(|((part, _), u)| *part == k && !**u).map(|((_, w), _)| w.as_str()).collect();
        free.join(" ")
    };
    if !words.iter().zip(&used).any(|((k, _), u)| *k == 0 && *u) {
        out.name = Some(left(0)).filter(|n| !n.is_empty());
    }
    // The place: after the last part with data (or what that part has left).
    let parts = line.split(',').count();
    let last = data_parts.iter().max().copied().unwrap_or(0);
    let mut place: Vec<String> = Vec::new();
    let rest = left(last);
    if last > 0 && !rest.is_empty() {
        place.push(rest);
    }
    place.extend((last + 1..parts).map(left).filter(|p| !p.is_empty()));
    out.city = place.first().cloned();
    if place.len() > 1 {
        out.region = Some(place[1..].join(", "));
    }
    out
}

/// "Chart 3." at the start of a book's caption: the words after it.
fn after_chart_number(line: &str) -> Option<&str> {
    let rest = line.trim_start().strip_prefix("Chart ")?.trim_start();
    let (number, rest) = rest.split_once([' ', '\t'])?;
    let digits = number.trim_end_matches(['.', ':']);
    // "l" and "I" are a "1" misread when the book was scanned.
    let ok = !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit() || matches!(c, 'l' | 'I'));
    (ok && digits.len() < number.len()).then_some(rest)
}

fn has_born(line: &str) -> bool {
    line.split_whitespace().any(|w| w.trim_end_matches([':', ',']).eq_ignore_ascii_case("born"))
}

/// Captions as Indian books print them, "Chart 3. Male, born 6-8-1906 at
/// 12-38 p.m. (LMT) at 17 N 46, 83 E 17." (see the module notes). Of several
/// the first is read, and a note says so.
fn parse_captions(lines: &[&str]) -> Option<ClipChart> {
    // A caption may run over a few lines.
    let mut entries: Vec<Vec<&str>> = Vec::new();
    for line in lines.iter().filter(|l| !l.trim().is_empty()) {
        let next = after_chart_number(line).is_some()
            || (has_born(line) && entries.last().is_some_and(|e| e.iter().any(|l| has_born(l))));
        match entries.last_mut() {
            Some(e) if !next => e.push(line),
            _ => entries.push(vec![line]),
        }
    }
    let mut charts = entries.iter().filter_map(|e| parse_caption(e));
    let mut first = charts.next()?;
    let others = charts.count();
    if others > 0 {
        first.notes.push(trf!("The clipboard has {n} charts: only the first was read.", n = others + 1));
    }
    Some(first)
}

fn parse_caption(lines: &[&str]) -> Option<ClipChart> {
    let numbered = after_chart_number(lines.first()?);
    let first = numbered.unwrap_or(lines[0]);
    let text = std::iter::once(first).chain(lines[1..].iter().copied()).collect::<Vec<_>>().join(" ");
    let text = text.replace(['(', ')', '[', ']'], " ").replace(['–', '—'], "-").replace([',', ';'], " , ");
    let words: Vec<&str> = text.split_whitespace().map(|w| w.trim_end_matches(':')).filter(|w| !w.is_empty()).collect();
    let born = words.iter().position(|w| w.eq_ignore_ascii_case("born"))?;
    let mut out = ClipChart::default();

    // "Male", "Female" or a name.
    use jyotish::birth::Gender;
    let who = words[..born].join(" ").replace(" ,", ",");
    let who = who.trim().trim_end_matches(',');
    out.gender = Gender::ALL.into_iter().find(|g| g.label().eq_ignore_ascii_case(who));
    if out.gender.is_none() {
        out.name = clean_name(who);
    }

    // The date: "6-8-1906", "May 7, 1861" or "16th August 1992"; "29/30" is
    // the night between two days.
    let mut at = born + 1;
    if words.get(at).is_some_and(|w| w.eq_ignore_ascii_case("on")) {
        at += 1;
    }
    let (date, night, numeric, after) = caption_date(&words, at)?;
    // Without a chart number, only what no other format here looks like.
    if numbered.is_none() && !(has_born(first) && (numeric || out.gender.is_some())) {
        return None;
    }

    let words = &words[after..];
    let lower: Vec<String> = words.iter().map(|w| w.trim_end_matches('.').to_lowercase()).collect();
    let word = |i: usize| lower.get(i).map_or("", |w| w.as_str());
    let mut place = String::new();
    let mut time_end = None;
    let mut i = 0;
    while i < words.len() {
        if out.time.is_none() {
            if let Some((time, n)) = caption_time(&lower[i..]) {
                out.time = Some(time);
                i += n;
                time_end = Some(i);
                continue;
            }
        } else if let Some((offset, n)) = zone_hours(&lower[i..]) {
            out.utc_offset = Some(offset);
            i += n;
            continue;
        }
        if let Some((v, is_lat, n)) = caption_coordinate(&lower[i..]) {
            if is_lat {
                out.latitude = Some(v);
            } else {
                out.longitude = Some(v);
            }
            i += n;
            continue;
        }
        let w = words[i].trim_end_matches('.');
        // IST, misread when the book was scanned.
        let up = if matches!(w, "1ST" | "lST") { "IST" } else { w };
        if up == "LMT" {
            out.local_mean_time = true;
        } else if let Some(&(_, hours, dst)) = ZONES.iter().find(|(z, ..)| *z == up) {
            out.utc_offset.get_or_insert(hours);
            out.dst = dst;
        } else if time_end == Some(i) && (2..=4).contains(&w.len()) && w.chars().all(|c| c.is_ascii_uppercase()) {
            // A zone not in the list ("ZST"): left to the place.
        } else if words[i] == "," {
            place.push(',');
        } else if !matches!(word(i), "at" | "on" | "about" | "approximately" | "time" | "zone" | "war" | "")
            // Text after the coordinates is no longer the caption's.
            && (out.latitude.is_none() || out.longitude.is_none())
        {
            place.push(' ');
            place.push_str(words[i]);
        }
        i += 1;
    }
    if out.local_mean_time {
        out.utc_offset = out.longitude.map(|lon| lon / 15.0);
    }

    // The night of 29/30: after midnight it is the 30th.
    let (mut y, mut m, mut d) = date;
    let julian = date < (1582, 10, 15);
    if julian {
        (y, m, d) = jyotish::time::julian_to_gregorian(y, m, d);
        out.julian = Some(date);
    }
    if night {
        if out.time.is_some_and(|t| t.0 < 12) {
            (y, m, d, _) = jyotish::time::revjul(jyotish::time::julday(y, m, d, 12.0) + 1.0);
            out.julian = None;
        }
        out.notes.push(trf!(
            "The date is given as a night between two days: {date} was taken, from the time.",
            date = date_text((y, m, d))
        ));
    }
    out.date = Some((y, m, d));

    let mut parts: Vec<String> =
        place.split(',').map(|p| p.trim().trim_end_matches('.').to_string()).filter(|p| !p.is_empty()).collect();
    // "San Diego CA": the state apart.
    if let Some((city, state)) = parts.first().and_then(|p| p.rsplit_once(' ')) {
        if state.len() == 2 && state.chars().all(|c| c.is_ascii_uppercase()) {
            let (city, state) = (city.to_string(), state.to_string());
            parts.splice(..1, [city, state]);
        }
    }
    out.city = parts.first().cloned();
    if parts.len() > 1 {
        out.region = Some(parts[1..].join(", "));
    }
    Some(out)
}

/// A caption's date at word `at`: year, month and day, whether it is a night
/// between two days (then the first), whether it is all in numbers, and the
/// word after it.
#[allow(clippy::type_complexity)]
fn caption_date(words: &[&str], at: usize) -> Option<((i32, u32, u32), bool, bool, usize)> {
    // "12", "12th", "29/30".
    let day = |w: &str| -> Option<(u32, bool)> {
        let (a, b) = w.split_once('/').map_or((w, None), |(a, b)| (a, Some(b)));
        let number = |s: &str| {
            let s = s.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '.');
            s.parse::<u32>().ok().filter(|d| (1..=31).contains(d))
        };
        let night = match b {
            Some(b) => number(b).map(|_| true)?,
            None => false,
        };
        Some((number(a)?, night))
    };
    let valid = |y: i32, m: u32, d: u32| {
        ((1..=12).contains(&m) && d <= jyotish::time::days_in_month(y, m)).then_some((y, m, d))
    };
    let first = words.get(at)?.trim_end_matches('.');
    for sep in ['-', '/', '.'] {
        let parts: Vec<&str> = first.split(sep).collect();
        let [a, b, y] = parts.as_slice() else { continue };
        let y: i32 = y.parse().ok().filter(|_| y.len() == 4)?;
        let ((d, night), m) = (day(a)?, b.parse::<u32>().ok()?);
        // Day first; month first only when it can be nothing else.
        let date = valid(y, m, d).or_else(|| valid(y, d, m))?;
        return Some((date, night, true, at + 1));
    }
    let (mut month, mut date_day, mut year) = (None, None, None);
    let mut i = at;
    while month.is_none() || date_day.is_none() || year.is_none() {
        let w = words.get(i)?.trim_end_matches('.').to_lowercase();
        i += 1;
        if w == "," {
            continue;
        }
        if let Some(m) = MONTHS.iter().position(|m| w.len() >= 3 && m.starts_with(&w)).filter(|_| month.is_none()) {
            month = Some(m as u32 + 1);
        } else if let Some(d) = day(&w).filter(|_| date_day.is_none()) {
            date_day = Some(d);
        } else {
            year = Some(w.parse::<i32>().ok().filter(|_| year.is_none())?);
        }
    }
    let (d, night) = date_day?;
    Some((valid(year?, month?, d)?, night, false, i))
}

/// "12-38 p.m.", "12:21 p.m.", "1-03.48a.m.", "18:00", "7h.30m", "2h. 51m":
/// the time and the number of words (lower case, no final dot) it takes.
fn caption_time(words: &[String]) -> Option<((u32, u32, u32), usize)> {
    let first = words.first()?;
    if !first.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let ampm = |w: &str| match w.replace('.', "").as_str() {
        "am" => Some(false),
        "pm" => Some(true),
        _ => None,
    };
    let mut n = 1;
    // Hours and minutes with letters: gather "2h." "51m", also "21 h. 30m".
    let mut hm = first.clone();
    if words.get(1).is_some_and(|w| w.starts_with('h')) && hm.chars().all(|c| c.is_ascii_digit()) {
        hm += &words[1];
        n = 2;
    }
    if let Some((h, rest)) = hm.split_once('h') {
        let h: u32 = h.parse().ok()?;
        let minutes = |s: &str| s.trim_matches('.').trim_end_matches(['m', '.']).parse::<u32>().ok();
        let m = match rest.trim_matches('.') {
            "" => {
                let m = words.get(n).and_then(|w| minutes(w));
                // "21h" alone, on the hour, unless a zone ("5h W").
                n += m.is_some() as usize;
                m.unwrap_or(0)
            }
            rest => minutes(rest)?,
        };
        return (h < 24 && m < 60).then_some(((h, m, 0), n));
    }
    let at = first.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(first.len());
    let (digits, suffix) = first.split_at(at);
    let mut pm = ampm(suffix);
    if pm.is_none() {
        if !suffix.is_empty() {
            return None;
        }
        pm = words.get(1).and_then(|w| ampm(w));
        n += pm.is_some() as usize;
    }
    let parts: Vec<u32> = digits.split([':', '-', '.']).map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let (h, m, s) = match parts.as_slice() {
        [h] if pm.is_some() => (*h, 0, 0),
        [h, m] => (*h, *m, 0),
        [h, m, s] => (*h, *m, *s),
        _ => return None,
    };
    let h = match pm {
        Some(true) if h < 12 => h + 12,
        Some(false) if h == 12 => 0,
        _ => h,
    };
    (h < 24 && m < 60 && s < 60).then_some(((h, m, s), n))
}

/// A zone in hours: "5h.w", "4hw", "5h.30m. e", "6h. 00m. west" (words in
/// lower case, no final dot). Hours east, and the number of words it takes.
fn zone_hours(words: &[String]) -> Option<(f64, usize)> {
    let mut joined = String::new();
    for (k, w) in words.iter().take(3).enumerate() {
        joined += &w.replace('.', "");
        let (h, rest) = joined.split_once('h')?;
        let h: f64 = h.parse().ok()?;
        let (m, side) = rest.split_once('m').unwrap_or(("0", rest));
        let sign = match side.split('-').next()? {
            "e" | "east" => 1.0,
            "w" | "west" => -1.0,
            _ => continue,
        };
        return Some((sign * (h + m.parse::<f64>().ok()? / 60.0), k + 1));
    }
    None
}

/// "17 n 46", "13 n", "18n", "50n43", "8e 40", "2 w00" (words in lower case,
/// no final dot): degrees, whether it is a latitude, and the number of words.
fn caption_coordinate(words: &[String]) -> Option<(f64, bool, usize)> {
    let mut w = words.first()?.clone();
    let mut n = 1;
    let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    if digits(&w) {
        let next = words.get(1)?;
        let side = next.strip_prefix(['n', 's', 'e', 'w'])?;
        if !side.is_empty() && !digits(side) {
            return None;
        }
        w += next;
        n = 2;
    }
    let (_, is_lat, whole) = coordinate_word(&w)?;
    // The minutes in the next word, unless it starts the other coordinate.
    if let Some(m) = words.get(n).filter(|m| whole && digits(m) && (m.len() <= 2 || m.len() == 4)) {
        if !words.get(n + 1).is_some_and(|s| matches!(s.as_str(), "n" | "s" | "e" | "w")) {
            w += m;
            n += 1;
        }
    }
    Some((coordinate_word(&w)?.0, is_lat, n))
}

/// A coordinate written as one word, as books print them: "23s30", "46w30'",
/// "55n57'30", "39w" (whole degrees, the minutes maybe in the next word) or
/// "46°30'w". Gives the degrees (north and east positive), whether it is a
/// latitude, and whether it was whole degrees.
fn coordinate_word(w: &str) -> Option<(f64, bool, bool)> {
    if !w.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let numeric = |s: &str| s.chars().all(|c| c.is_ascii_digit() || matches!(c, '°' | '\'' | '"' | '′' | '″'));
    // The hemisphere letter after the degrees, or at the end.
    let at = w.find(|c: char| !c.is_ascii_digit())?;
    let (letter_at, deg_text, rest) = match w[at..].chars().next()? {
        c @ ('n' | 's' | 'e' | 'w') => (c, &w[..at], &w[at + 1..]),
        _ => {
            let c = w.chars().last().filter(|c| matches!(c, 'n' | 's' | 'e' | 'w'))?;
            let body = &w[..w.len() - 1];
            if !body.contains('°') {
                return None;
            }
            let (d, r) = body.split_once('°')?;
            (c, d, r)
        }
    };
    if !numeric(rest) {
        return None;
    }
    let deg: f64 = deg_text.parse().ok()?;
    let groups: Vec<&str> = rest.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).collect();
    let (min, sec): (f64, f64) = match groups.as_slice() {
        [] => (0.0, 0.0),
        [ms] if ms.len() == 4 => (ms[..2].parse().ok()?, ms[2..].parse().ok()?),
        [m] => (m.parse().ok()?, 0.0),
        [m, s, ..] => (m.parse().ok()?, s.parse().ok()?),
    };
    let is_lat = matches!(letter_at, 'n' | 's');
    if min >= 60.0 || sec >= 60.0 || deg > if is_lat { 90.0 } else { 180.0 } {
        return None;
    }
    let v = deg + min / 60.0 + sec / 3600.0;
    Some((if matches!(letter_at, 's' | 'w') { -v } else { v }, is_lat, groups.is_empty()))
}

/// `label <tab> value`, or `label: value`.
fn split_label(line: &str) -> (&str, &str) {
    if let Some((l, v)) = line.split_once('\t') {
        return (l.trim(), v.trim());
    }
    if let Some((l, v)) = line.split_once(':') {
        if !l.trim().is_empty() && !l.trim().chars().any(|c| c.is_ascii_digit()) {
            return (l.trim(), v.trim());
        }
    }
    (line.trim(), "")
}

/// "Blair, Tony" → "Tony Blair".
fn clean_name(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    Some(match raw.split_once(',') {
        Some((last, first)) if !first.contains(',') && !first.trim().is_empty() => {
            format!("{} {}", first.trim(), last.trim())
        }
        _ => raw.to_string(),
    })
}

/// "6 May 1953 at 06:10 (= 06:10 AM )"
fn parse_born(value: &str, out: &mut ClipChart) {
    let (date, time) = match value.split_once(" at ") {
        Some((d, t)) => (d, Some(t)),
        None => (value, None),
    };
    // Astro-Databank gives old dates in both calendars: "11 November 1744
    // Jul.Cal. (22 Nov 1744 greg.)". Charts are Gregorian, so take the
    // Gregorian one, or convert a Julian date given alone.
    let lower = date.to_lowercase();
    let gregorian = lower
        .find('(')
        .zip(lower.find("greg"))
        .filter(|(open, greg)| open < greg)
        .map(|(open, greg)| &date[open + 1..greg]);
    let julian = gregorian.is_none() && (lower.contains("jul.cal") || lower.contains("julian"));
    if let Some((y, m, d)) = day_month_year(gregorian.unwrap_or(date)) {
        out.date = Some(if julian { jyotish::time::julian_to_gregorian(y, m, d) } else { (y, m, d) });
        out.julian = julian.then_some((y, m, d));
    }
    if let Some(t) = time.and_then(|t| t.split_whitespace().next()) {
        let parts: Vec<u32> = t.split(':').map_while(|p| p.parse().ok()).collect();
        if let [h, m, rest @ ..] = parts.as_slice() {
            if *h < 24 && *m < 60 {
                out.time = Some((*h, *m, rest.first().copied().filter(|s| *s < 60).unwrap_or(0)));
            }
        }
    }
}

/// "6 May 1953" (the first three words) as (year, month, day).
fn day_month_year(date: &str) -> Option<(i32, u32, u32)> {
    let words: Vec<&str> = date.split_whitespace().collect();
    let [d, m, y, ..] = words.as_slice() else { return None };
    let m = m.trim_end_matches('.').to_lowercase();
    let month = MONTHS.iter().position(|name| m.len() >= 3 && name.starts_with(&m))?;
    Some((y.parse().ok()?, month as u32 + 1, d.parse().ok()?))
}

/// "s_su.18.svg s_taucol.18.svg 15°22' s_mo.18.svg s_aqucol.18.svg 11°30
/// Asc.s_gemcol.18.svg 04°50'": each body's sign (an icon name) and degree.
/// A body given two signs ("… or s_gemcol…", no birth time) is left out.
fn parse_positions(value: &str) -> Vec<(jyotish::chart::Body, f64)> {
    use jyotish::chart::Body;
    const SIGNS: [&str; 12] = ["ari", "tau", "gem", "can", "leo", "vir", "lib", "sco", "sag", "cap", "aqu", "pis"];
    let mut out = Vec::new();
    let (mut body, mut sign, mut doubtful) = (None, None, false);
    for token in value.split_whitespace() {
        let t = token.to_lowercase();
        if t.starts_with("s_su.") {
            (body, sign, doubtful) = (Some(Body::Planet(jyotish::Planet::Sun)), None, false);
        } else if t.starts_with("s_mo.") {
            (body, sign, doubtful) = (Some(Body::Planet(jyotish::Planet::Moon)), None, false);
        } else if t.starts_with("asc.") {
            (body, sign, doubtful) = (Some(Body::Lagna), None, false);
        }
        if t == "or" {
            doubtful = true;
        }
        if let Some(i) = t.find("col.") {
            sign = SIGNS.iter().position(|s| t[..i].ends_with(s));
        }
        if let Some((d, m)) = t.split_once('°') {
            let m: String = m.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let (Some(b), Some(r), Ok(d), Ok(m), false) = (body, sign, d.parse::<f64>(), m.parse::<f64>(), doubtful)
            {
                if d < 30.0 && m < 60.0 {
                    out.push((b, r as f64 * 30.0 + d + m / 60.0));
                }
            }
            body = None;
        }
    }
    out
}

/// The `checks` that a chart (tropical longitudes from `lon`) does not
/// match, as "Moon 12°08' Sc (chart 14°20' Sc)". Astro-Databank gives whole
/// minutes and its ascendant can differ by a couple of minutes, so small
/// differences are allowed; a wrong time or zone moves the Moon and the
/// ascendant by far more.
pub fn check_positions(
    checks: &[(jyotish::chart::Body, f64)],
    lon: impl Fn(jyotish::chart::Body) -> f64,
) -> Vec<String> {
    use jyotish::chart::Body;
    let fmt = |v: f64| {
        let r = jyotish::Rasi::of(v);
        let m = ((v - r.0 as f64 * 30.0) * 60.0).floor() as i64;
        format!("{}°{:02}' {}", m / 60, m % 60, r.abbr())
    };
    checks
        .iter()
        .filter_map(|&(b, want)| {
            let got = jyotish::norm360(lon(b));
            let off = ((got - want + 540.0).rem_euclid(360.0) - 180.0).abs() * 60.0;
            let (name, tol) = match b {
                Body::Lagna => ("Ascendant", 6.0),
                Body::Planet(jyotish::Planet::Moon) => ("Moon", 4.0),
                Body::Planet(p) => (p.name(), 3.0),
            };
            (off > tol).then(|| format!("{name} {} (chart {})", fmt(want), fmt(got)))
        })
        .collect()
}

/// "Edinburgh, Scotland, 55n57, 3w12"
fn parse_place(value: &str, out: &mut ClipChart) {
    let mut names = Vec::new();
    for part in value.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        if let Some(v) = coordinate(part, 'n', 's') {
            out.latitude = Some(v);
        } else if let Some(v) = coordinate(part, 'e', 'w') {
            out.longitude = Some(v);
        } else {
            names.push(part);
        }
    }
    out.city = names.first().map(|s| s.to_string());
    if names.len() > 1 {
        out.region = Some(names[1..].join(", "));
    }
}

/// "55n57", "73w4859" (degrees, hemisphere letter, then minutes and
/// optionally seconds, run together or separated as in 55n57'30).
fn coordinate(s: &str, pos: char, neg: char) -> Option<f64> {
    let lower = s.to_lowercase();
    let (i, c) = lower.char_indices().find(|(_, c)| *c == pos || *c == neg)?;
    let deg: f64 = lower[..i].trim().parse().ok()?;
    let rest = &lower[i + c.len_utf8()..];
    let groups: Vec<&str> = rest.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).collect();
    let (min, sec): (f64, f64) = match groups.as_slice() {
        [] => (0.0, 0.0),
        // Astro-Databank writes 73°48'59" as 73w4859.
        [ms] if ms.len() == 4 => (ms[..2].parse().ok()?, ms[2..].parse().ok()?),
        [m] => (m.parse().ok()?, 0.0),
        [m, s, ..] => (m.parse().ok()?, s.parse().ok()?),
    };
    if min >= 60.0 || sec >= 60.0 {
        return None;
    }
    let v = deg + min / 60.0 + sec / 3600.0;
    Some(if c == neg { -v } else { v })
}

/// "GDT h1e (is daylight saving time)", "IST h5:30e", "LMT m0w12".
fn parse_zone(value: &str, out: &mut ClipChart) {
    let lower = value.to_lowercase();
    out.dst = lower.contains("daylight saving") || lower.contains("summer time");
    if lower.split_whitespace().next() == Some("lmt") {
        out.local_mean_time = true;
        return;
    }
    for word in lower.split_whitespace() {
        let Some(rest) = word.strip_prefix('h') else { continue };
        let Some(dir) = rest.chars().last().filter(|c| *c == 'e' || *c == 'w') else { continue };
        let num = &rest[..rest.len() - 1];
        let (h, m) = num.split_once(':').unwrap_or((num, "0"));
        if let (Ok(h), Ok(m)) = (h.parse::<f64>(), m.parse::<f64>()) {
            let hours = h + m / 60.0;
            out.utc_offset = Some(if dir == 'w' { -hours } else { hours });
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(n: u32) -> String {
        sample_named(&format!("Clipboard_sample{n}"))
    }

    fn sample_named(name: &str) -> String {
        let p = format!("{}/../../tests/fixtures/{name}.txt", env!("CARGO_MANIFEST_DIR"));
        std::fs::read_to_string(p).unwrap()
    }

    /// Astro-Databank's old dates in both calendars: the Gregorian one is used
    /// (`tests/fixtures/JulianDateSample.txt`).
    /// The tropical positions under "Astrology data".
    #[test]
    fn astrology_data() {
        use jyotish::chart::Body;
        use jyotish::Planet;
        let c = parse(&sample(1));
        let want = [
            (Body::Planet(Planet::Sun), 30.0 + 15.0 + 22.0 / 60.0),
            (Body::Planet(Planet::Moon), 300.0 + 11.0 + 30.0 / 60.0),
            (Body::Lagna, 60.0 + 4.0 + 50.0 / 60.0),
        ];
        assert_eq!(c.checks.len(), 3);
        for ((b, v), (wb, wv)) in c.checks.iter().zip(want) {
            assert_eq!(*b, wb);
            assert!((v - wv).abs() < 1e-9, "{b:?} {v}");
        }
        // No birth time: the Moon is in one of two signs and there is no
        // ascendant; only the Sun is kept.
        let c =
            parse("Astrology data \ts_su.18.svg s_sagcol.18.svg 00°48' s_mo.18.svg s_cancol.18.svg or s_gemcol.18.svg");
        assert_eq!(c.checks, vec![(Body::Planet(Planet::Sun), 240.0 + 0.8)]);
    }

    /// Every sample with a birth time agrees with Astro-Databank's tropical
    /// Sun, Moon and ascendant (so it is cast without the form), and a wrong
    /// hour is caught.
    #[test]
    fn positions_check_samples() {
        use jyotish::time::DateTime;
        let mut texts: Vec<String> = sample_named("ClipSamples2").split("---").map(str::to_string).collect();
        texts.push(sample(1));
        texts.extend(sample_named("JulianDateSample").split("---").skip(1).map(str::to_string));
        let settings = jyotish::Settings { tropical: true, ..Default::default() };
        let chart = |c: &ClipChart, shift: u32| {
            let ((y, mo, d), (h, mi, sec)) = (c.date.unwrap(), c.time.unwrap());
            let birth = jyotish::BirthData {
                datetime: DateTime { year: y, month: mo, day: d, hour: h + shift, minute: mi, second: sec as f64 },
                tz_hours: c.utc_offset.unwrap(),
                dst_hours: 0.0,
                latitude: c.latitude.unwrap(),
                longitude: c.longitude.unwrap(),
                ..Default::default()
            };
            jyotish::Chart::compute(&birth, settings).unwrap()
        };
        for text in &texts {
            let c = parse(text);
            let name = c.name.clone().unwrap();
            assert_eq!(c.checks.len(), 3, "{name}");
            let good = chart(&c, 0);
            let differ = check_positions(&c.checks, |b| good.lon(b));
            assert!(differ.is_empty(), "{name}: {differ:?}");
            let wrong = chart(&c, 1);
            assert!(!check_positions(&c.checks, |b| wrong.lon(b)).is_empty(), "{name} an hour off");
        }
        assert_eq!(texts.len(), 7);
    }

    /// One-line birth data: the name, date, time, zone and place found
    /// wherever they are.
    #[test]
    fn single_line() {
        let c = parse("Steve Jobs, born at 7:15pm (+8:00 PST) on 24 February 1955, San Francisco, CA, USA");
        assert_eq!(c.name.as_deref(), Some("Steve Jobs"));
        assert_eq!((c.date, c.time), (Some((1955, 2, 24)), Some((19, 15, 0))));
        assert_eq!((c.utc_offset, c.dst), (Some(-8.0), false));
        assert_eq!(c.city.as_deref(), Some("San Francisco"));
        assert_eq!(c.region.as_deref(), Some("CA, USA"));
        let c = parse("Jennifer Aniston, 11 Feb 1969, 22:22, PST +8.00 Sherman Oaks, CA, USA");
        assert_eq!(c.name.as_deref(), Some("Jennifer Aniston"));
        assert_eq!((c.date, c.time), (Some((1969, 2, 11)), Some((22, 22, 0))));
        assert_eq!((c.utc_offset, c.dst), (Some(-8.0), false));
        assert_eq!(c.city.as_deref(), Some("Sherman Oaks"));
        assert_eq!(c.region.as_deref(), Some("CA, USA"));
        // Month first, a daylight zone, am/pm apart, UTC offsets east positive.
        let c = parse("John Doe, February 24, 1955, 7:05 am EDT, Boston, MA, USA");
        assert_eq!((c.date, c.time), (Some((1955, 2, 24)), Some((7, 5, 0))));
        assert_eq!((c.utc_offset, c.dst), (Some(-4.0), true));
        assert_eq!(c.city.as_deref(), Some("Boston"));
        let c = parse("Ann, 1990-06-01, 12:30, UTC+5:30, Mumbai, India");
        assert_eq!((c.date, c.time, c.utc_offset), (Some((1990, 6, 1)), Some((12, 30, 0)), Some(5.5)));
        assert_eq!((c.city.as_deref(), c.region.as_deref()), (Some("Mumbai"), Some("India")));
        // A bare offset says nothing sure about its sign: left to the place.
        let c = parse("Bo, 3 Mar 2001, 10:00, +8:00, Perth, Australia");
        assert_eq!((c.utc_offset, c.city.as_deref()), (None, Some("Perth")));
        assert_eq!(parse("12:00 nothing else").date, None);
    }

    /// Book captions: coordinates ("23S30", "39W 05", "46°30'W"), LMT, Brazil
    /// zones, the time also in GMT, and Julian dates before 1582.
    #[test]
    fn book_captions() {
        let c = parse("September 7,1822,\n4:35 p.m. LMT,\nYpiranga, 23S30, 46W30");
        assert_eq!((c.date, c.time, c.julian), (Some((1822, 9, 7)), Some((16, 35, 0)), None));
        assert_eq!((c.latitude, c.longitude), (Some(-23.5), Some(-46.5)));
        assert_eq!((c.city.as_deref(), c.region.as_deref(), c.name.as_deref()), (Some("Ypiranga"), None, None));
        assert!(c.local_mean_time && (c.utc_offset.unwrap() + 3.1).abs() < 1e-9);
        let c = parse("April 21, 1960, 9:45 a.m. BZ2\n47W53,15S27");
        assert_eq!((c.utc_offset, c.city.as_deref()), (Some(-3.0), None));
        assert!((c.longitude.unwrap() + 47.0 + 53.0 / 60.0).abs() < 1e-9);
        let c = parse("April 25,1500, 39W 05,16S26,\n10:30 a.m. LMT");
        assert_eq!((c.date, c.julian), (Some((1500, 5, 5)), Some((1500, 4, 25))));
        assert!((c.longitude.unwrap() + 39.0 + 5.0 / 60.0).abs() < 1e-9);
        assert_eq!(c.city, None);
        // No coordinates: LMT waits for the place.
        let c = parse("September 20, 862 A.D., 11:52 a.m. LMT, Novgorod");
        assert_eq!((c.date, c.time), (Some((862, 9, 24)), Some((11, 52, 0))));
        assert_eq!((c.local_mean_time, c.utc_offset, c.city.as_deref()), (true, None, Some("Novgorod")));
        // Local time and GMT: the zone is their difference.
        let c = parse("November 7,1917,10:00 a.m. EEDT/LMT, 6:59 a.m. GMT; St. Petersburg\n");
        assert_eq!((c.time, c.city.as_deref(), c.local_mean_time), (Some((10, 0, 0)), Some("St. Petersburg"), false));
        assert!((c.utc_offset.unwrap() - (3.0 + 1.0 / 60.0)).abs() < 1e-9);
        // Old and New Style marks, degree signs, ordinals that are not coordinates.
        assert_eq!(parse("X, Apr 25 1500 N.S., 10:30").date, Some((1500, 4, 25)));
        assert_eq!(parse("X, Feb 1 1700 O.S., 10:30").date, Some((1700, 2, 11)));
        let c = parse("X, 1st May 1950, 10:30 GMT, Rio, 22°54'S, 43°12' W");
        assert_eq!((c.date, c.city.as_deref()), (Some((1950, 5, 1)), Some("Rio")));
        assert!((c.latitude.unwrap() + 22.9).abs() < 1e-9 && (c.longitude.unwrap() + 43.2).abs() < 1e-9);
    }

    /// Captions of an Indian book (`tests/fixtures/clipboard/bookCaptions.txt`)
    /// and the other ways the same book writes them.
    #[test]
    fn indian_book_captions() {
        use jyotish::birth::Gender::{Female, Male};
        let text = sample_named("clipboard/bookCaptions");
        let dm = |d: f64, m: f64| Some(d + m / 60.0);
        let lines: Vec<ClipChart> = text.lines().filter(|l| !l.trim().is_empty()).map(parse).collect();
        // Date, time, latitude, longitude, zone (LMT: none).
        type Want = ((i32, u32, u32), (u32, u32, u32), Option<f64>, Option<f64>, Option<f64>);
        let want: [Want; 8] = [
            ((1906, 8, 6), (12, 38, 0), dm(17.0, 46.0), dm(83.0, 17.0), None),
            ((1953, 4, 10), (11, 32, 0), None, None, None),
            ((1948, 4, 29), (9, 48, 0), dm(12.0, 52.0), dm(74.0, 53.0), Some(5.5)),
            ((1972, 11, 2), (20, 0, 0), dm(16.0, 15.0), dm(81.0, 12.0), None),
            ((1864, 6, 29), (3, 55, 0), dm(22.0, 35.0), dm(88.0, 0.0), None),
            ((1893, 12, 17), (8, 2, 0), dm(13.0, 0.0), dm(77.0, 35.0), None),
            ((1856, 2, 12), (12, 21, 0), dm(18.0, 0.0), dm(84.0, 0.0), None),
            ((1887, 1, 31), (23, 1, 0), dm(50.0, 43.0), dm(-2.0, -25.0), Some(0.0)),
        ];
        assert_eq!(lines.len(), want.len());
        for (i, (c, (date, time, lat, lon, zone))) in lines.iter().zip(want).enumerate() {
            assert_eq!((c.date, c.time), (Some(date), Some(time)), "{i}");
            assert_eq!((c.latitude, c.longitude), (lat, lon), "{i}");
            assert_eq!(c.local_mean_time, zone.is_none() && lon.is_some(), "{i}");
            assert_eq!(c.utc_offset, zone.or(lon.map(|l| l / 15.0)), "{i}");
            assert_eq!(c.city.as_deref(), (i == 1).then_some("Delhi"), "{i}");
            let name =
                [None, None, None, None, Some("Ashutosh Mukherjee"), None, Some("Prof. B. Suryanarain Rao"), None];
            assert_eq!((c.name.as_deref(), c.gender), (name[i], name[i].is_none().then_some(Male)), "{i}");
            assert!(c.notes.is_empty(), "{i}");
        }
        // All at once: the first, with a note.
        let all = parse(&text);
        assert_eq!((all.date, all.notes.len()), (lines[0].date, 1));

        // Month names, hours with letters, coordinates the other way round.
        let c = parse("Chart 3. Male, born October 29, 1974 at 8h. 00m. (IST) at 80 E 22, 19 N 32.");
        assert_eq!((c.date, c.time, c.utc_offset), (Some((1974, 10, 29)), Some((8, 0, 0)), Some(5.5)));
        assert_eq!((c.latitude, c.longitude), (dm(19.0, 32.0), dm(80.0, 22.0)));
        // A place with its state, over two lines; the zone in hours.
        let c = parse("Chart 1. Female, born June 3, 1979 at 11h. 47m. EDT (4hW) at Tampa\nFL, USA at 27N56, 82W27.");
        assert_eq!((c.gender, c.time, c.utc_offset, c.dst), (Some(Female), Some((11, 47, 0)), Some(-4.0), true));
        assert_eq!((c.city.as_deref(), c.region.as_deref()), (Some("Tampa"), Some("FL, USA")));
        let c = parse(
            "Chart 4. Male, born May 9, 1979 at 21h. 27m. 1ST at Guntur, (80 E 27, 16 N 18. Time Zone 5h.30m. E).",
        );
        assert_eq!((c.city.as_deref(), c.region, c.utc_offset), (Some("Guntur"), None, Some(5.5)));
        // A zone we do not know is not taken for the place.
        let c = parse(
            "Chart 11. Cath, born March 7, 1955 at 04h. 30m. (ZST) at Otorohanga, New Zealand (38 S 11, 175 E 12).",
        );
        assert_eq!(
            (c.utc_offset, c.city.as_deref(), c.region.as_deref()),
            (None, Some("Otorohanga"), Some("New Zealand"))
        );
        // The night between two days: after midnight, the second.
        let c = parse("Chart 1. Ramana Maharshi, born 29/30-12-1879 at 1-00 a.m. (LMT) at 9 N 50, 78 E 15.");
        assert_eq!((c.date, c.notes.len()), (Some((1879, 12, 30)), 1));
        let c = parse("Chart 6. Male, born 13/14-1-1915 at 2-30 p.m. LMT at 17 N 58, 79 E 40.");
        assert_eq!(c.date, Some((1915, 1, 13)));
        // Before the Gregorian reform; no chart number.
        let c = parse("Sri Chaitanya, born 18-2-1486 at 8-46 p.m. at 23 N 23, 88 E 25.");
        assert_eq!((c.julian, c.date), (Some((1486, 2, 18)), Some((1486, 2, 27))));
        assert_eq!(c.name.as_deref(), Some("Sri Chaitanya"));
    }

    #[test]
    fn julian_dates() {
        let c = parse("born on \t30 December 1740 Jul.Cal. (10 Jan 1741 greg.) at 07:30 (= 07:30 AM )");
        assert_eq!((c.date, c.time), (Some((1741, 1, 10)), Some((7, 30, 0))));
        let c = parse("born on \t11 November 1744 Jul.Cal. (22 Nov 1744 greg.)");
        assert_eq!(c.date, Some((1744, 11, 22)));
        let c = parse("born on \t9 January 1741 Jul.Cal. (20 Jan 1741 greg.) at 23:59 (= 11:59 PM )");
        assert_eq!((c.date, c.time), (Some((1741, 1, 20)), Some((23, 59, 0))));
        // A Julian date alone is converted.
        let c = parse("born on \t30 December 1740 Jul.Cal. at 07:30");
        assert_eq!(c.date, Some((1741, 1, 10)));
        assert_eq!(jyotish::time::julian_to_gregorian(1582, 10, 4), (1582, 10, 14));
    }

    #[test]
    fn astro_databank_blair() {
        let c = parse(&sample(1));
        assert_eq!(c.name.as_deref(), Some("Tony Blair"));
        assert_eq!(c.rodden, Some(1)); // "Rodden Rating AA"
        assert_eq!(c.gender, Some(jyotish::birth::Gender::Male)); // "Gender: M"
        assert_eq!(parse("Name\t\nDion, Celine \tGender: F").gender, Some(jyotish::birth::Gender::Female));
        assert_eq!(parse("Name\t\nX, Y \tGender: N/A").gender, None);
        assert_eq!(parse("Rodden Rating: DD").rodden, Some(5));
        assert_eq!(c.date, Some((1953, 5, 6)));
        assert_eq!(c.time, Some((6, 10, 0)));
        assert_eq!(c.city.as_deref(), Some("Edinburgh"));
        assert_eq!(c.region.as_deref(), Some("Scotland"));
        assert!((c.latitude.unwrap() - (55.0 + 57.0 / 60.0)).abs() < 1e-9);
        assert!((c.longitude.unwrap() + (3.0 + 12.0 / 60.0)).abs() < 1e-9);
        assert_eq!((c.utc_offset, c.dst), (Some(1.0), true));
    }

    #[test]
    fn without_time_zone_line() {
        let c = parse(&sample(2));
        assert_eq!(c.name.as_deref(), Some("Tony Blair"));
        assert_eq!((c.date, c.time), (Some((1953, 5, 6)), Some((6, 10, 0))));
        assert_eq!((c.utc_offset, c.dst), (None, false));
    }

    #[test]
    fn other_zones_and_coordinates() {
        let c = parse("Place\tMumbai, India, 18n58, 72e50\nTimezone\tIST h5:30e\nborn on\t1 Jan 1970 at 17:50:30");
        assert_eq!(c.utc_offset, Some(5.5));
        assert_eq!(c.time, Some((17, 50, 30)));
        assert!(c.longitude.unwrap() > 72.0);
        let c = parse("Place\tSpringfield, IL, 39n48, 89w39\nTimezone\tLMT m89w39");
        assert!((c.utc_offset.unwrap() + (89.0 + 39.0 / 60.0) / 15.0).abs() < 1e-9);
        // Minutes and seconds run together.
        let c = parse(&sample_named("Clipboard_debug1"));
        assert_eq!(c.name.as_deref(), Some("Donald Trump"));
        assert_eq!(c.city.as_deref(), Some("Jamaica Hospital Queens (Queens County)"));
        assert_eq!(c.region.as_deref(), Some("New York"));
        assert!((c.longitude.unwrap() + (73.0 + 48.0 / 60.0 + 59.0 / 3600.0)).abs() < 1e-9);
        assert!((c.latitude.unwrap() - 40.7).abs() < 1e-9);
        assert_eq!((c.utc_offset, c.dst), (Some(-4.0), true));
        let c = parse("Place\tSpringfield, IL, 39n48, 89w39\nTimezone\tLMT m89w39");
        assert!((c.utc_offset.unwrap() + (89.0 + 39.0 / 60.0) / 15.0).abs() < 1e-9);
        assert!(parse("just some text").date.is_none());
    }

    /// The app's own birth data, copied from its PDF report
    /// (`tests/fixtures/clipboard/clipboardReportsExample.txt`): the chart's
    /// centre, the birth table (labels run into the values) and the Western
    /// wheel's caption.
    #[test]
    fn own_report() {
        let text = sample_named("clipboard/clipboardReportsExample");
        let blocks: Vec<&str> = text.split("\n\n").filter(|b| !b.trim().is_empty()).collect();
        assert_eq!(blocks.len(), 3);
        for b in blocks {
            let c = parse(b);
            assert_eq!(c.name.as_deref(), Some("Steve Jobs"), "{b}");
            assert_eq!((c.date, c.time), (Some((1955, 2, 24)), Some((19, 15, 0))), "{b}");
            assert_eq!((c.city.as_deref(), c.region.as_deref()), (Some("San Francisco"), Some("USA")), "{b}");
            assert!((c.latitude.unwrap() - (37.0 + 46.0 / 60.0 + 30.0 / 3600.0)).abs() < 1e-9, "{b}");
            assert!((c.longitude.unwrap() + (122.0 + 25.0 / 60.0 + 10.0 / 3600.0)).abs() < 1e-9, "{b}");
            assert_eq!((c.utc_offset, c.dst), (Some(-8.0), false), "{b}");
        }
        // Half-hour zones, daylight saving, no country.
        let c = parse(
            "Ann\nSun 01-07-1990\n06:05:09\nAdelaide\nTimezone: 9:30 DST: 1\nLatitude: 34S55'00\nLongitude: 138E36'00",
        );
        assert_eq!((c.utc_offset, c.dst, c.dst_hours), (Some(10.5), true, Some(1.0)));
        assert_eq!((c.city.as_deref(), c.region), (Some("Adelaide"), None));
        assert!(c.latitude.unwrap() < -34.9 && c.longitude.unwrap() > 138.5);
        let c = parse("NameAnn\nDateSun 01-07-1990\nTime06:05:09\nTime zone5:30 (DST 0)\nPlaceMumbai,India");
        assert_eq!((c.utc_offset, c.time, c.city.as_deref()), (Some(5.5), Some((6, 5, 9)), Some("Mumbai")));
        let c = parse("Ann\nTransit\nSun 01-07-1990\n06:05:09 (UTC +5:30)\nMumbai,India\n18N58'00, 72E50'00\nLahiri");
        assert_eq!((c.name.as_deref(), c.utc_offset), (Some("Ann"), Some(5.5)));
    }
}
