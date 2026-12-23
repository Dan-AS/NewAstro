//! Jaimini dasas (Caranavamsa, Aya, Chatushtaya, Manduka, Niryana) against
//! Kala's antardasa tables (`tests/jaimini_kala/*.txt`, text of Kala's
//! PDFs), sidereal and, for six charts (`Tropical*`), with tropical signs.
//! Kala prints local times to the minute; times are compared from the birth
//! moment.
//!
//! The tables are from Kala 2018, except `Kala2013_*`: Chatushtaya from Kala
//! 2013 (dates month first). Kala 2018 starts Chatushtaya from the
//! karakamsa for Blair, Merkel and testChatus, which Kala 2013 does not; we
//! follow 2013 there.

use jyotish::dasa::jaimini::{JaiminiDasa, Kind};
use jyotish::dasa::{DasaLord, DasaSystem};
use jyotish::*;

fn chart(file: &str) -> Chart {
    chart_with(file, false)
}

fn chart_with(file: &str, tropical: bool) -> Chart {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(file);
    Chart::compute(&fileio::load(&path).unwrap(), Settings { tropical, ..Settings::default() }).unwrap()
}

/// Kala's antardasas: (mahadasa, antardasa, local JD), in time order.
/// Kala 2013 writes dates month first.
fn kala(file: &str) -> Vec<(String, String, f64)> {
    let month_first = file.starts_with("Kala2013_");
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/jaimini_kala").join(file);
    let text = std::fs::read_to_string(path).unwrap();
    let mut out = Vec::new();
    for line in text.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        for w in words.windows(3) {
            let Some((md, ad)) = w[0].split_once('/') else { continue };
            if md.len() != 2 || ad.len() != 2 {
                continue;
            }
            let d: Vec<u32> = w[1].split('/').map(|x| x.parse().unwrap()).collect();
            let t: Vec<f64> = w[2].split(':').map(|x| x.parse().unwrap()).collect();
            let (day, month) = if month_first { (d[1], d[0]) } else { (d[0], d[1]) };
            out.push((md.into(), ad.into(), time::julday(d[2] as i32, month, day, t[0] + t[1] / 60.0)));
        }
    }
    // Rows hold four mahadasas side by side: sort into time order.
    out.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap());
    assert_eq!(out.len(), 144, "{file}");
    out
}

fn abbr(l: DasaLord) -> &'static str {
    let DasaLord::Rasi(r) = l else { panic!() };
    r.abbr()
}

#[test]
fn matches_kala() {
    let charts = [
        ("Blair", "TonyBlair.jhd"),
        ("Merkel", "AMerkel.jhd"),
        ("Dolly", "DollyParton.jhd"),
        ("Alonso", "FernandoAlonso.jhd"),
        ("testChatus", "testChatus.jhd"),
        ("testChatus2", "testChatus2.jhd"),
        ("query1", "query1.jhd"),
        ("query2", "query2.jhd"),
        ("query3", "query3.jhd"),
        ("query4", "query4.jhd"),
        ("TropicalBlair", "TonyBlair.jhd"),
        ("TropicalMerkel", "AMerkel.jhd"),
        ("TropicalAlonso", "FernandoAlonso.jhd"),
        ("TropicalDolly", "DollyParton.jhd"),
        ("TropicaltestChatus", "testChatus.jhd"),
        ("TropicaltestChatus2", "testChatus2.jhd"),
    ];
    let mut errors = Vec::new();
    for (name, file) in charts {
        let c = chart_with(file, name.starts_with("Tropical"));
        // Padanadhamsa's tables are in another format: `padanadhamsa_matches_kala`.
        for k in Kind::ALL.into_iter().filter(|&k| k != Kind::Padanadhamsa) {
            let file = format!("{name}_{}.txt", k.name());
            let older = format!("Kala2013_{file}");
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/jaimini_kala");
            let table = kala(if dir.join(&older).exists() { &older } else { &file });
            let d = JaiminiDasa::new(&c, k);
            let ads: Vec<_> = d.mahadasas().into_iter().take(12).flat_map(|md| d.subdivide(&md)).collect();
            let birth_local = table[0].2;
            for (p, (md, ad, jd)) in ads.iter().zip(&table) {
                let got = (abbr(p.path[0]), abbr(p.path[1]));
                if got != (md.as_str(), ad.as_str()) {
                    errors.push(format!("{name} {}: {}/{} for Kala's {md}/{ad}", k.name(), got.0, got.1));
                    break;
                }
                // Kala truncates to the minute (Merkel's birth shows 17:53).
                let off = ((p.start - c.jd_ut) - (jd - birth_local)) * 1440.0;
                if off.abs() >= 2.5 {
                    errors.push(format!("{name} {} {md}/{ad} off by {off:.1} min", k.name()));
                    break;
                }
            }
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

/// Bhuktis follow the antardasa rule from the antardasa sign (2.4.34).
#[test]
fn third_level() {
    let c = chart("TonyBlair.jhd");
    let d = JaiminiDasa::new(&c, Kind::Niryana);
    let md = &d.mahadasas()[0];
    let ad = &d.subdivide(md)[1];
    let bh: Vec<_> = d.subdivide(ad).iter().map(|p| abbr(p.lord())).collect();
    assert_eq!(bh[..3], ["Li", "Sc", "Sg"]);
}

/// A date of the reference program: proleptic Gregorian, also for old
/// charts (its weekdays show it: Mon 25 Sep 947).
fn civil_jd(year: i32, month: u32, day: u32, hours: f64) -> f64 {
    time::julday(year, month, day, hours)
}

/// The first cycle in the reference program's "Padanadhamsa Dasha" table
/// (`<chart>_Padanadhamsa.txt`): (antardasa sign, start date as a JD at local
/// midnight), in time order. Each entry is "6 Vir 06-05-1953": the sign's
/// number, its name and the local date.
fn padanadhamsa_table(file: &str) -> Vec<(Rasi, f64)> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/jaimini_kala").join(file);
    let text = std::fs::read_to_string(path).unwrap();
    let mut out = Vec::new();
    for line in text.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        for w in words.windows(3) {
            let date = w[2].split('-').map(|x| x.parse::<u32>()).collect::<Result<Vec<_>, _>>();
            let (Ok(n), Ok(d)) = (w[0].parse::<u8>(), date) else { continue };
            if !(1..=12).contains(&n) || d.len() != 3 || w[1].len() != 3 {
                continue;
            }
            out.push((Rasi(n - 1), civil_jd(d[2] as i32, d[1], d[0], 0.0)));
        }
    }
    out.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
    assert_eq!(out.len(), 144, "{file}");
    out
}

/// The reference program's "Dashas" listings (`<chart>_Padanadhamsa_*.txt`,
/// any stretch of any cycle): (mahadasa, antardasa, local JD) from entries
/// such as "Tau-Cap Wed 5 Oct 2022 03:39". The weekday checks the calendar.
fn padanadhamsa_listing(file: &std::path::Path) -> Vec<(Rasi, Rasi, f64)> {
    let text = std::fs::read_to_string(file).unwrap();
    let sign = |s: &str| Rasi::ALL.into_iter().find(|r| r.name().starts_with(s));
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    let mut out = Vec::new();
    for line in text.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        for w in words.windows(6) {
            let Some((a, b)) = w[0].split_once('-') else { continue };
            let (Some(md), Some(ad)) = (sign(a), sign(b)) else { continue };
            let (Ok(day), Some(m), Ok(year)) =
                (w[2].parse::<u32>(), MONTHS.iter().position(|&m| m == w[3]), w[4].parse::<i32>())
            else {
                continue;
            };
            let t: Vec<f64> = w[5].split(':').map(|x| x.parse().unwrap()).collect();
            let jd = civil_jd(year, m as u32 + 1, day, t[0] + t[1] / 60.0);
            assert_eq!(DAYS[time::weekday_of_jd(jd)], w[1], "{}: {}", file.display(), w[..5].join(" "));
            out.push((md, ad, jd));
        }
    }
    assert!(out.len() >= 96, "{}", file.display());
    out
}

/// Against the reference program's tables: the first cycle's dates (from
/// `<chart>_Padanadhamsa.txt`) and, from its listings, the antardasas of any
/// cycle to the minute. Its tables use a tropical year of 365.2421875 days
/// (365 + 31/128: every start within the minute it prints, over 1,100 years
/// for Russia Ancient) and method 1 (12 years with the lord in the sign, Blair's Aries; 10 with it
/// in the 7th, Merkel's Scorpio).
#[test]
fn padanadhamsa_matches_reference() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut errors = Vec::new();
    let charts = [
        ("Blair", "TonyBlair.jhd"),
        ("Merkel", "AMerkel.jhd"),
        ("Russia", "Russia1917.xml"),
        ("RussiaAncient", "RussiaAncient.xml"),
        ("query3", "query3.jhd"),
    ];
    for (name, file) in charts {
        let settings = Settings { rasi_dasa_year_days: 365.2421875, ..Settings::default() };
        let c = Chart::compute(&fileio::load(&dir.join(file)).unwrap(), settings).unwrap();
        let d = JaiminiDasa::new(&c, Kind::Padanadhamsa);
        // Past the usual 120 years from now (Merkel's third cycle).
        let ads: Vec<_> = d.mahadasas_at_least(48).iter().flat_map(|md| d.subdivide(md)).collect();
        let offset = (c.birth.tz_hours + c.birth.dst_hours) / 24.0;
        let table = padanadhamsa_table(&format!("{name}_Padanadhamsa.txt"));
        for (i, (p, (r, jd))) in ads.iter().zip(&table).enumerate() {
            // The antardasas start with their mahadasa's sign.
            let md = table[i / 12 * 12].0;
            let got = (abbr(p.path[0]), abbr(p.path[1]));
            if got != (md.abbr(), r.abbr()) {
                errors.push(format!("{name}: {}/{} for {}/{}", got.0, got.1, md.abbr(), r.abbr()));
                break;
            }
            // Local dates: the start must fall on that day.
            let day = (p.start + offset - 0.5).floor() + 0.5;
            if day != *jd {
                errors.push(format!("{name} {}/{}: starts {} days from the table's date", got.0, got.1, day - jd));
            }
        }
        // The listings, to the minute (local times).
        let mut listings: Vec<_> = std::fs::read_dir(dir.join("jaimini_kala"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| {
                let f = p.file_name().unwrap().to_string_lossy();
                f.starts_with(&format!("{name}_Padanadhamsa_"))
            })
            .collect();
        listings.sort();
        assert!(!listings.is_empty(), "{name}");
        for file in listings {
            let short = file.file_name().unwrap().to_string_lossy().into_owned();
            for (md, ad, jd) in padanadhamsa_listing(&file) {
                let utc = jd - offset;
                let Some(p) = ads.iter().min_by(|a, b| (a.start - utc).abs().total_cmp(&(b.start - utc).abs())) else {
                    continue;
                };
                let got = (abbr(p.path[0]), abbr(p.path[1]));
                let off = (p.start - utc) * 1440.0;
                // The program truncates to the minute.
                if got != (md.abbr(), ad.abbr()) || !(-0.05..1.0).contains(&off) {
                    let (y, m, day, _) = time::revjul(jd);
                    errors.push(format!(
                        "{short} {y}-{m:02}-{day:02}: {}/{} ({off:.0} min) for {}/{}",
                        got.0,
                        got.1,
                        md.abbr(),
                        ad.abbr()
                    ));
                    break;
                }
            }
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

/// Method 2, as Bhardwaj's book: his first example, Harivansh Rai Bachchan
/// (27 Nov 1907, 5:23 IST, Allahabad), pp. 19-22. The arudha lagna is
/// Sagittarius, Jupiter in the navamsa in Capricorn starts the dasa, and
/// Scorpio, with Mars in it, gets 1 year.
#[test]
fn padanadhamsa_method2_matches_the_book() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/HRBachchan.jhd");
    let birth = fileio::load(&path).unwrap();
    let years = |method2| {
        let c = Chart::compute(&birth, Settings { padanadhamsa_method2: method2, ..Settings::default() }).unwrap();
        let d = JaiminiDasa::new(&c, Kind::Padanadhamsa);
        d.mahadasas()
            .iter()
            .take(12)
            .map(|p| (abbr(p.lord()), (p.end - p.start) / c.settings.rasi_dasa_year_days))
            .map(|(r, y)| format!("{r} {}", y.round()))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let book = "Cp 8, Sg 2, Sc 1, Li 6, Vi 6, Le 3, Cn 5, Ge 11, Ta 3, Ar 8, Pi 3, Aq 5";
    assert_eq!(years(true), book);
    assert_eq!(years(false), book.replace("Sc 1", "Sc 12"));
}

/// The arudha lagna's lord for a Scorpio or Aquarius lagna: Mars and Saturn
/// (the default, as the reference tables), or the stronger, Rahu and Ketu
/// included. Russia Ancient (Scorpio lagna, Ketu stronger): Mars puts the
/// arudha in Aquarius (Saturn in the Cancer navamsa), Ketu in Cancer (the
/// Moon in the Gemini navamsa).
#[test]
fn padanadhamsa_arudha_lord() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/RussiaAncient.xml");
    let birth = fileio::load(&path).unwrap();
    let first = |nodes| {
        let c = Chart::compute(&birth, Settings { padanadhamsa_al_nodes: nodes, ..Settings::default() }).unwrap();
        JaiminiDasa::new(&c, Kind::Padanadhamsa).first.abbr()
    };
    assert_eq!(first(false), "Cn");
    assert_eq!(first(true), "Ge");
}
