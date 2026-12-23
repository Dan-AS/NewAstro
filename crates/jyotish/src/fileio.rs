//! Reading and writing birth data files.
//!
//! * `.jhd` — Jagannatha Hora's plain text format; the last line is the
//!   gender (0 not given, 1 male, 2 female). Angles and times are
//!   written as degrees (hours) plus minutes/100, the minutes with a decimal
//!   fraction for seconds (`73.489833` = 73°48.9833' = 73°48'59"); time zone and
//!   longitude are positive *west* of Greenwich.
//! * `.xml` — `<BirthData>` files (local Julian day, west-positive zone), in
//!   UTF-8 or UTF-16 with CRLF or LF line ends. They carry free-text notes
//!   (`<DetailedNotes>`). Saving one rewrites only the birth fields of
//!   `<BirthInfo>` and, when edited, the notes; events, family details, the
//!   encoding and the line ends are kept as they were.

use std::path::Path;

use crate::birth::{BirthData, Gender};
use crate::time::DateTime;

/// Parse a JH value (e.g. `3.12` = 3°12', `6.100000` = 6:10:00,
/// `73.489833` = 73°48'59").
fn parse_dms(s: &str) -> Result<f64, String> {
    let value: f64 = s.trim().parse().map_err(|_| format!("bad number '{}'", s.trim()))?;
    // JH writes values like 17.539999999999999 for 17.54 (17:54): round to the
    // 6 decimals it works with before splitting off the minutes.
    let text = format!("{:.6}", value.abs());
    let (int, frac) = text.split_once('.').unwrap_or((&text, "000000"));
    let d: f64 = int.parse().map_err(|_| format!("bad number '{s}'"))?;
    let m: f64 = format!("{}.{}", &frac[0..2], &frac[2..]).parse().map_err(|_| format!("bad number '{s}'"))?;
    let v = d + m / 60.0;
    Ok(if value < 0.0 { -v } else { v })
}

/// Format hours/degrees in JH notation, to the second.
fn format_dms(v: f64) -> String {
    let sign = if v < 0.0 { "-" } else { "" };
    let total = (v.abs() * 3600.0).round() as i64;
    let minutes = (total / 60) % 60;
    let seconds = total % 60;
    // Minutes and seconds as decimal minutes after the point: 48'59" -> 48.9833.
    let frac = ((minutes * 60 + seconds) as f64 / 60.0 * 1e4).round() as i64;
    format!("{sign}{}.{:06}", total / 3600, frac)
}

pub fn parse_jhd(text: &str, name: &str) -> Result<BirthData, String> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let get = |i: usize| lines.get(i).copied().ok_or_else(|| format!("JHD file too short (line {})", i + 1));
    let num = |i: usize| -> Result<f64, String> {
        get(i)?.parse::<f64>().map_err(|_| format!("bad value on line {}", i + 1))
    };

    let month = num(0)? as u32;
    let day = num(1)? as u32;
    let year = num(2)? as i32;
    let time = parse_dms(get(3)?)?;
    let total_offset_west = parse_dms(get(4)?)?;
    let lon_west = parse_dms(get(5)?)?;
    let lat = parse_dms(get(6)?)?;
    let altitude = num(7).unwrap_or(0.0);
    // Line 9 is the standard time zone (west positive); DST is the remainder.
    let total_offset = -total_offset_west + 0.0;
    // (+ 0.0 turns the -0.0 of a negated zero into 0.0 for display.)
    let tz = lines.get(8).and_then(|s| parse_dms(s).ok()).map(|v| -v + 0.0).unwrap_or(total_offset);
    let city = lines.get(12).map(|s| s.replace('^', " ")).unwrap_or_default();
    let country = lines.get(13).map(|s| s.replace('^', " ")).unwrap_or_default();
    let pressure = lines.get(15).and_then(|s| s.parse().ok()).unwrap_or(1013.25);
    let temperature = lines.get(16).and_then(|s| s.parse().ok()).unwrap_or(20.0);
    let gender = match lines.get(17).copied() {
        Some("1") => Some(Gender::Male),
        Some("2") => Some(Gender::Female),
        _ => None,
    };

    let total_secs = (time * 3600.0).round() as i64;
    let utc_offset = total_offset;
    Ok(BirthData {
        name: name.to_string(),
        datetime: DateTime {
            year,
            month,
            day,
            hour: (total_secs / 3600) as u32,
            minute: ((total_secs / 60) % 60) as u32,
            second: (total_secs % 60) as f64,
        },
        tz_hours: tz,
        dst_hours: utc_offset - tz,
        latitude: lat,
        longitude: -lon_west + 0.0,
        altitude,
        city,
        country,
        pressure,
        temperature,
        rodden: 0,
        gender,
    })
}

pub fn to_jhd(b: &BirthData) -> String {
    let dt = &b.datetime;
    let lines = [
        dt.month.to_string(),
        dt.day.to_string(),
        dt.year.to_string(),
        format_dms(dt.hours()),
        format_dms(-b.utc_offset()),
        format_dms(-b.longitude),
        format_dms(b.latitude),
        format!("{:.6}", b.altitude),
        format_dms(-b.tz_hours),
        "-1.000000".into(),
        "1".into(),
        "0".into(),
        b.city.replace(' ', "^"),
        b.country.replace(' ', "^"),
        "1".into(),
        format!("{:.6}", b.pressure),
        format!("{:.6}", b.temperature),
        match b.gender {
            Some(Gender::Male) => "1",
            Some(Gender::Female) => "2",
            _ => "0",
        }
        .into(),
    ];
    lines.join("\n") + "\n"
}

fn decode_text(bytes: &[u8]) -> String {
    if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xFE {
        let u: Vec<u16> = bytes[2..].as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
        String::from_utf16_lossy(&u)
    } else if bytes.len() >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF {
        let u: Vec<u16> = bytes[2..].as_chunks::<2>().0.iter().map(|c| u16::from_be_bytes(*c)).collect();
        String::from_utf16_lossy(&u)
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    }
}

/// `&lt;` etc. back to text.
fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn tag<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    let s = text.find(&open)? + open.len();
    let e = text[s..].find(&close)? + s;
    Some(text[s..e].trim())
}

pub fn parse_xml(text: &str) -> Result<BirthData, String> {
    let info = tag(text, "BirthInfo").ok_or("no <BirthInfo> element")?;
    let f = |n: &str| -> Result<f64, String> {
        tag(info, n).ok_or(format!("missing <{n}>"))?.parse::<f64>().map_err(|_| format!("bad <{n}>"))
    };
    let jd_local = f("BirthDate")?;
    let tz_west = f("TimeZone")?;
    let dst = f("DST").unwrap_or(0.0);
    let name = xml_name(info);
    let datetime = DateTime::from_jd_ut(jd_local, 0.0);
    Ok(BirthData {
        name,
        datetime,
        tz_hours: -tz_west,
        dst_hours: dst,
        latitude: f("Latitude")?,
        longitude: -f("Longitude")?,
        city: unescape(tag(info, "City").unwrap_or("")),
        country: unescape(tag(info, "Country").unwrap_or("")),
        // 0 male (also the default), 1 female; no other value.
        gender: tag(info, "Gender").map(|g| if g == "1" { Gender::Female } else { Gender::Male }),
        rodden: tag(info, "RoddenRating").and_then(|r| r.parse::<u8>().ok()).filter(|&r| r < 8).unwrap_or(0),
        ..BirthData::default()
    })
}

/// "First Last" from a `<BirthInfo>`.
fn xml_name(info: &str) -> String {
    let parts = [tag(info, "FirstName").unwrap_or(""), tag(info, "LastName").unwrap_or("")];
    unescape(&parts.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" "))
}

/// A new file's layout (no events), as the sample files have it; written
/// with CRLF line ends.
const XML_TEMPLATE: &str = "<!DOCTYPE BirthData>
<BirthData>
  <BirthInfo>
    <FirstName></FirstName>
    <LastName></LastName>
    <Sounds></Sounds>
    <Gender>0</Gender>
    <BirthDate></BirthDate>
    <Longitude></Longitude>
    <Latitude></Latitude>
    <TimeZone></TimeZone>
    <DST></DST>
    <City></City>
    <State></State>
    <Country></Country>
    <BDLookupMode>A</BDLookupMode>
    <RoddenRating>0</RoddenRating>
  </BirthInfo>
  <Events>
  </Events>
  <DetailedNotes></DetailedNotes>
  <BirthdataPicklist/>
  <AnimatedPicklist/>
  <MuhurtaPicklist/>
  <FamilyInfo>
    <GrandFather></GrandFather>
    <Father></Father>
    <Mother></Mother>
    <Caste></Caste>
    <Gotra></Gotra>
    <Address1></Address1>
    <Address2></Address2>
    <Address3></Address3>
    <Email></Email>
    <Phone></Phone>
    <Tags></Tags>
    <Unused1></Unused1>
    <Unused2></Unused2>
    <Unused3></Unused3>
  </FamilyInfo>
  <MuhurtaSessions/>
</BirthData>
";

/// Byte range of the content of element `name` in `text` (empty, at the
/// tag, for `<name/>`), and the range of the whole element.
fn element(text: &str, name: &str) -> Option<(std::ops::Range<usize>, std::ops::Range<usize>)> {
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    if let Some(s) = text.find(&open) {
        let e = text[s..].find(&close)? + s;
        return Some((s + open.len()..e, s..e + close.len()));
    }
    let empty = format!("<{name}/>");
    let s = text.find(&empty)?;
    Some((s..s, s..s + empty.len()))
}

/// Set element `name` in `text` to `value`, adding it before `before`'s
/// closing tag when missing.
fn set_element(text: &mut String, name: &str, value: &str, before: &str) {
    match element(text, name) {
        Some((inner, _)) if !inner.is_empty() || text[inner.start..].starts_with("</") => {
            text.replace_range(inner, value)
        }
        Some((_, whole)) => text.replace_range(whole, &format!("<{name}>{value}</{name}>")),
        None => {
            if let Some(at) = text.find(&format!("</{before}>")) {
                text.insert_str(at, &format!("  <{name}>{value}</{name}>\n  "));
            }
        }
    }
}

/// The notes (`<DetailedNotes>`) of an `.xml` file's text, with `\n` line ends.
pub fn xml_notes(text: &str) -> String {
    element(text, "DetailedNotes").map(|(inner, _)| unescape(&text[inner]).replace("\r\n", "\n")).unwrap_or_default()
}

/// `b` written into `template` (an `.xml` file's text, or a new layout when
/// None): the name, local Julian day, place and zone in `<BirthInfo>` are
/// replaced, and the notes when `notes` differs from the file's; everything
/// else is kept. The name splits at its last space unless it is unchanged.
pub fn to_xml(b: &BirthData, notes: Option<&str>, template: Option<&str>) -> Result<String, String> {
    let mut text = match template.filter(|t| t.contains("<BirthInfo>")) {
        Some(t) => t.to_string(),
        None => XML_TEMPLATE.replace('\n', "\r\n"),
    };
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let (inner, _) = element(&text, "BirthInfo").ok_or("no <BirthInfo> element")?;
    let mut info = text[inner.clone()].to_string();
    let (first, last) = if xml_name(&info) == b.name {
        (tag(&info, "FirstName").unwrap_or("").to_string(), tag(&info, "LastName").unwrap_or("").to_string())
    } else {
        let (f, l) = b.name.trim().rsplit_once(' ').unwrap_or((b.name.trim(), ""));
        (escape(f.trim()), escape(l))
    };
    let num = |v: f64| format!("{:.7}", v + 0.0);
    let fields = [
        ("FirstName", first),
        ("LastName", last),
        ("BirthDate", num(b.datetime.to_jd_ut(0.0))),
        ("Longitude", num(-b.longitude)),
        ("Latitude", num(b.latitude)),
        ("TimeZone", num(-b.tz_hours)),
        ("DST", num(b.dst_hours)),
        ("City", escape(&b.city)),
        ("Country", escape(&b.country)),
        ("RoddenRating", b.rodden.to_string()),
        // Not given is written as the format's default, male.
        ("Gender", if b.gender == Some(Gender::Female) { "1" } else { "0" }.to_string()),
    ];
    for (name, value) in fields {
        // Within <BirthInfo> (its closing tag is outside `info`).
        info.push_str("</BirthInfo>");
        set_element(&mut info, name, &value, "BirthInfo");
        info.truncate(info.len() - "</BirthInfo>".len());
    }
    text.replace_range(inner, &info);
    if let Some(n) = notes.filter(|n| *n != xml_notes(&text)) {
        set_element(&mut text, "DetailedNotes", &escape(n).replace('\n', eol), "BirthData");
    }
    Ok(text)
}

/// `text` encoded as the file it came from was: UTF-16 LE or BE when that
/// had the byte order mark, else UTF-8 (a UTF-8 mark stays in `text`).
fn encode_like(text: &str, original: Option<&[u8]>) -> Vec<u8> {
    match original {
        Some([0xFF, 0xFE, ..]) => {
            [0xFF, 0xFE].into_iter().chain(text.encode_utf16().flat_map(u16::to_le_bytes)).collect()
        }
        Some([0xFE, 0xFF, ..]) => {
            [0xFE, 0xFF].into_iter().chain(text.encode_utf16().flat_map(u16::to_be_bytes)).collect()
        }
        _ => text.as_bytes().to_vec(),
    }
}

/// Save `b` (and `notes`, when given) as `.xml`, keeping the rest of the
/// file at `path`, or of `template` (the file the chart was opened from),
/// in its encoding and line ends. A new file is UTF-8 with CRLF.
pub fn save_xml(path: &Path, b: &BirthData, notes: Option<&str>, template: Option<&Path>) -> Result<(), String> {
    let old = template.or(Some(path)).and_then(|p| std::fs::read(p).ok());
    let text = to_xml(b, notes, old.as_deref().map(decode_text).as_deref())?;
    std::fs::write(path, encode_like(&text, old.as_deref())).map_err(|e| format!("{}: {e}", path.display()))
}

/// Load a `.jhd` or `.xml` birth data file.
pub fn load(path: &Path) -> Result<BirthData, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let text = decode_text(&bytes);
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    if text.contains("<BirthData") {
        parse_xml(&text)
    } else {
        parse_jhd(&text, &stem)
    }
}

/// The notes of an `.xml` birth data file; None for other files (`.jhd`
/// has no place for them).
pub fn load_notes(path: &Path) -> Option<String> {
    let text = decode_text(&std::fs::read(path).ok()?);
    text.contains("<BirthData").then(|| xml_notes(&text))
}

pub fn save_jhd(path: &Path, b: &BirthData) -> Result<(), String> {
    std::fs::write(path, to_jhd(b)).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLAIR: &str = "5\n6\n1953\n6.100000000000000\n-1.000000\n3.120000\n55.570000\n0.000000\n0.000000\n-1.000000\n1\n235\nEdinburgh\nUnited^Kingdom\n1\n1013.250000\n20.000000\n1\n";

    #[test]
    fn parse_blair_jhd() {
        let b = parse_jhd(BLAIR, "TonyBlair").unwrap();
        assert_eq!(b.datetime, DateTime { year: 1953, month: 5, day: 6, hour: 6, minute: 10, second: 0.0 });
        assert_eq!(b.tz_hours, 0.0);
        assert!(b.tz_hours.is_sign_positive(), "zone must not be -0.0");
        assert_eq!(b.dst_hours, 1.0);
        assert!((b.longitude + 3.2).abs() < 1e-9);
        assert!((b.latitude - 55.95).abs() < 1e-9);
        assert_eq!(b.fmt_latitude(), "55N57'00");
        assert_eq!(b.fmt_longitude(), "03W12'00");
        assert_eq!(b.city, "Edinburgh");
        assert_eq!(b.country, "United Kingdom");
    }

    #[test]
    fn standard_zone_without_dst() {
        // Angela Merkel: Hamburg, 17 July 1954, 17:54 CET (UTC+1, no DST).
        let text = "7\n17\n1954\n17.539999999999999\n-1.000000\n-10.000000\n53.330000\n0.000000\n-1.000000\n-1.000000\n1\n86\nHamburg\nGermany\n1\n1013.250000\n20.000000\n2\n";
        let b = parse_jhd(text, "Merkel").unwrap();
        assert_eq!((b.tz_hours, b.dst_hours), (1.0, 0.0));
        assert_eq!(b.datetime, DateTime { year: 1954, month: 7, day: 17, hour: 17, minute: 54, second: 0.0 });
        assert!((b.longitude - 10.0).abs() < 1e-9 && (b.latitude - 53.55).abs() < 1e-9);
    }

    /// JH writes seconds as a decimal fraction of the minutes: Trump's
    /// longitude 73°48'59" W is `73.489833` (`tests/fixtures/dTrump.jhd`).
    #[test]
    fn seconds_as_decimal_minutes() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/dTrump.jhd");
        let b = load(&path).unwrap();
        let lon = -(73.0 + 48.0 / 60.0 + 59.0 / 3600.0);
        assert!((b.longitude - lon).abs() * 3600.0 < 0.01, "{}", b.longitude);
        assert!((b.latitude - (40.0 + 42.0 / 60.0)).abs() < 1e-9);
        assert_eq!(format_dms(-lon), "73.489833");
        assert_eq!(format_dms(6.0 + 10.0 / 60.0), "6.100000");
        assert_eq!(format_dms(17.0 + 54.0 / 60.0 + 30.0 / 3600.0), "17.545000");
        assert!((parse_dms("17.545000").unwrap() - (17.0 + 54.5 / 60.0)).abs() < 1e-9);
    }

    /// Times use the same notation: JH saved 10:54:30 as `10.545000`
    /// (`tests/fixtures/dTrump2.jhd`, the time entered in JH confirmed by the user).
    #[test]
    fn time_seconds_as_decimal_minutes() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/dTrump2.jhd");
        let b = load(&path).unwrap();
        assert_eq!((b.datetime.hour, b.datetime.minute, b.datetime.second), (10, 54, 30.0));
        assert!(to_jhd(&b).lines().nth(3) == Some("10.545000"), "{}", to_jhd(&b));
    }

    /// Saving an `.xml` changes only the birth fields: events and the
    /// rest survive, and the file reads back as the edited chart.
    #[test]
    fn xml_edit_roundtrip() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/xml/Blair Tony.xml");
        let original = decode_text(&std::fs::read(&path).unwrap());
        let b = parse_xml(&original).unwrap();
        assert_eq!(b.name, "Tony Blair");
        // Unchanged data writes back the same file.
        assert_eq!(to_xml(&b, None, Some(&original)).unwrap(), original);
        let mut e = b.clone();
        e.name = "Anthony Charles Blair".into();
        e.datetime.minute = 25;
        e.city = "Leith & Edinburgh".into();
        e.dst_hours = 0.0;
        let text = to_xml(&e, None, Some(&original)).unwrap();
        let back = parse_xml(&text).unwrap();
        assert_eq!(back.name, e.name);
        assert_eq!(back.datetime, e.datetime);
        assert_eq!((back.city.as_str(), back.dst_hours), ("Leith & Edinburgh", 0.0));
        assert_eq!((back.latitude, back.longitude, back.tz_hours), (b.latitude, b.longitude, b.tz_hours));
        assert!(text.contains("<FirstName>Anthony Charles</FirstName>") && text.contains("<LastName>Blair</LastName>"));
        assert!(text.contains("<City>Leith &amp; Edinburgh</City>"));
        assert!(
            text.contains("<Name>Elected Prime Minister </Name>")
                && text.contains("<State>UNITED KINGDOM (General)</State>")
        );
        assert_eq!(text.matches("<Event Id=").count(), 10);
        // A new file from the layout.
        let fresh = parse_xml(&to_xml(&e, None, None).unwrap()).unwrap();
        assert_eq!((fresh.name, fresh.datetime), (e.name.clone(), e.datetime));
        assert_eq!(encode_like("<a", Some(&[0xFF, 0xFE])), [0xFF, 0xFE, b'<', 0, b'a', 0]);
    }

    fn sample(name: &str) -> (Vec<u8>, String) {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/xml").join(name);
        let bytes = std::fs::read(&path).unwrap();
        let text = decode_text(&bytes);
        (bytes, text)
    }

    /// UTF-8, CRLF files with notes: they read, write back unchanged, and
    /// edited notes keep the file's CRLF line ends and escape `&`.
    #[test]
    fn xml_notes_roundtrip() {
        for name in ["Greenwald Glenn.xml", "Irwin Robert.xml", "McCurdy Jennette.xml", "Ritchie Rocco.xml"] {
            let (bytes, text) = sample(name);
            let b = parse_xml(&text).unwrap();
            let notes = xml_notes(&text);
            assert!(!notes.is_empty() && !notes.contains('\r'), "{name}");
            let again = to_xml(&b, Some(&notes), Some(&text)).unwrap();
            assert_eq!(encode_like(&again, Some(&bytes)), bytes, "{name} unchanged");
        }
        let (_, text) = sample("McCurdy Jennette.xml");
        assert!(xml_notes(&text).contains("Sam & Cat"));
        let (_, text) = sample("Ritchie Rocco.xml");
        assert!(xml_notes(&text).starts_with("\n---\nCurrently (2024) works as a painter"));
        let (_, text) = sample("Greenwald Glenn.xml");
        let b = parse_xml(&text).unwrap();
        assert_eq!((b.name.as_str(), b.rodden), ("Glenn Greenwald", 2));
        let mut aa = b.clone();
        aa.rodden = 1;
        let rated = to_xml(&aa, None, Some(&text)).unwrap();
        assert!(rated.contains("<RoddenRating>1</RoddenRating>"));
        assert_eq!(parse_xml(&rated).unwrap().rodden, 1);
        assert_eq!(crate::birth::rodden_code("dd"), Some(5));
        assert_eq!(
            crate::birth::RODDEN_RATINGS[parse_xml(&sample("McCurdy Jennette.xml").1).unwrap().rodden as usize],
            "AA"
        );
        let edited = to_xml(&b, Some("Line one & more\nLine <two>"), Some(&text)).unwrap();
        assert!(edited.contains("<DetailedNotes>Line one &amp; more\r\nLine &lt;two&gt;</DetailedNotes>"));
        assert_eq!(xml_notes(&edited), "Line one & more\nLine <two>");
        assert_eq!(edited.matches("<Event Id=").count(), text.matches("<Event Id=").count());
        // A self-closed or missing notes element is filled in.
        let closed = text.replace(&text[element(&text, "DetailedNotes").unwrap().1], "<DetailedNotes/>");
        assert_eq!(xml_notes(&closed), "");
        assert_eq!(xml_notes(&to_xml(&b, Some("x"), Some(&closed)).unwrap()), "x");
        // A new file: CRLF, the notes in it.
        let fresh = to_xml(&b, Some("new\nnote"), None).unwrap();
        assert!(fresh.contains("<DetailedNotes>new\r\nnote</DetailedNotes>") && !fresh.contains("\r\r"));
        assert_eq!(parse_xml(&fresh).unwrap().datetime, b.datetime);
    }

    /// JH's last line is the gender (checked on JH files): 0 not given, 1 male, 2 female.
    #[test]
    fn jhd_gender() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gender");
        for (file, g) in [("Male.jhd", Some(Gender::Male)), ("Female.jhd", Some(Gender::Female)), ("unknown.jhd", None)]
        {
            let b = load(&dir.join(file)).unwrap();
            assert_eq!(b.gender, g, "{file}");
            assert_eq!(parse_jhd(&to_jhd(&b), "x").unwrap().gender, g, "{file} written back");
        }
    }

    /// `<Gender>`: 0 male, 1 female (Dion, Loveless and McCurdy are female).
    #[test]
    fn xml_gender() {
        for (name, g) in [
            ("Dion Celine.xml", Gender::Female),
            ("Loveless Patty.xml", Gender::Female),
            ("McCurdy Jennette.xml", Gender::Female),
            ("Greenwald Glenn.xml", Gender::Male),
            ("Irwin Robert.xml", Gender::Male),
        ] {
            let (bytes, text) = sample(name);
            let b = parse_xml(&text).unwrap();
            assert_eq!(b.gender, Some(g), "{name}");
            // Unchanged, the file is written back as it was.
            assert_eq!(encode_like(&to_xml(&b, None, Some(&text)).unwrap(), Some(&bytes)), bytes, "{name}");
            let flipped =
                BirthData { gender: Some(if g == Gender::Male { Gender::Female } else { Gender::Male }), ..b };
            let text = to_xml(&flipped, None, Some(&text)).unwrap();
            assert_eq!(parse_xml(&text).unwrap().gender, flipped.gender, "{name} flipped");
        }
    }

    #[test]
    fn jhd_roundtrip() {
        let b = parse_jhd(BLAIR, "x").unwrap();
        let again = parse_jhd(&to_jhd(&b), "x").unwrap();
        assert_eq!(b, again);
    }

    #[test]
    fn parse_blair_xml() {
        let xml = "<BirthData><BirthInfo><FirstName>Tony</FirstName><LastName>Blair</LastName>\
            <BirthDate>2434503.7569444</BirthDate><Longitude>3.2000000</Longitude>\
            <Latitude>55.9500000</Latitude><TimeZone>0.0000000</TimeZone><DST>1.0000000</DST>\
            <City>Edinburgh</City><Country>England</Country></BirthInfo></BirthData>";
        let b = parse_xml(xml).unwrap();
        assert_eq!(b.name, "Tony Blair");
        assert_eq!(b.datetime, DateTime { year: 1953, month: 5, day: 6, hour: 6, minute: 10, second: 0.0 });
        assert_eq!(b.utc_offset(), 1.0);
        assert!((b.longitude + 3.2).abs() < 1e-9);
    }
}
