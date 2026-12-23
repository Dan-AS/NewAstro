//! Western readings: the texts for natal aspects, transits to natal points
//! and transiting planets in the natal houses (`assets/readings/*.md`, one
//! `### Title` section each, closed by a `**Keywords:**` line). A section's
//! paragraphs may open with a bold label (`**Challenges:** …`) and may
//! hold a bullet list (`- …`).

use std::collections::HashMap;

use jyotish::western::{Aspect, Asteroid, Point};
use jyotish::Planet;

use crate::i18n::{title_line, Document};

/// One reading: its title ("Sun Square Moon"), text and keywords.
#[derive(Debug)]
pub struct Reading {
    pub title: String,
    /// Paragraphs separated by a blank line; a bullet list is one paragraph
    /// of "• " lines, and a labelled paragraph keeps its `**Label:**`.
    pub text: String,
    pub keywords: Option<String>,
}

/// The sections of a readings file, and of its translations over them, by
/// their lower-case English title.
fn parse(texts: &[&str]) -> HashMap<String, Reading> {
    let mut out = HashMap::new();
    texts.iter().for_each(|text| lay(text, &mut out));
    out
}

fn lay(text: &str, out: &mut HashMap<String, Reading>) {
    let mut current: Option<(String, Vec<&str>)> = None;
    let finish = |cur: Option<(String, Vec<&str>)>, out: &mut HashMap<String, Reading>| {
        let Some((title, lines)) = cur else { return };
        let mut shown = title.clone();
        let mut keywords = None;
        let mut paras: Vec<String> = Vec::new();
        let mut in_list = false;
        for l in lines {
            let l = l.trim();
            if let Some(t) = title_line(l) {
                shown = t.to_string();
            } else if let Some(k) = l.strip_prefix("**Keywords:**") {
                keywords = Some(k.trim().to_string());
                in_list = false;
            } else if let Some(item) = l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")) {
                // Consecutive items make one paragraph.
                match paras.last_mut() {
                    Some(p) if in_list => {
                        p.push_str("\n• ");
                        p.push_str(item.trim());
                    }
                    _ => paras.push(format!("• {}", item.trim())),
                }
                in_list = true;
            } else if !l.is_empty() && l != "---" {
                paras.push(l.to_string());
                in_list = false;
            }
        }
        // A heading alone: not translated yet.
        if paras.is_empty() {
            return;
        }
        let reading = Reading { title: shown, text: paras.join("\n\n"), keywords };
        out.insert(title.to_lowercase(), reading);
    };
    for line in text.lines() {
        if let Some(title) = line.strip_prefix("### ") {
            finish(current.take(), out);
            current = Some((title.trim().to_string(), Vec::new()));
        } else if line.starts_with('#') {
            // A new group ("# …", "## …"): its introduction is not part of
            // any reading.
            finish(current.take(), out);
        } else if let Some((_, lines)) = &mut current {
            lines.push(line);
        }
    }
    finish(current, out);
}

fn natal_texts() -> &'static HashMap<String, Reading> {
    static T: Document<HashMap<String, Reading>> =
        Document::new("natal_aspects.md", include_str!("../../../assets/readings/natal_aspects.md"), parse);
    T.get()
}

fn transit_texts() -> &'static HashMap<String, Reading> {
    static T: Document<HashMap<String, Reading>> =
        Document::new("transit_aspects.md", include_str!("../../../assets/readings/transit_aspects.md"), parse);
    T.get()
}

fn house_texts() -> &'static HashMap<String, Reading> {
    static T: Document<HashMap<String, Reading>> =
        Document::new("house_transits.md", include_str!("../../../assets/readings/house_transits.md"), parse);
    T.get()
}

/// A point's name in the readings (planets, Chiron, the north node and the
/// two angles).
fn name(p: Point) -> Option<&'static str> {
    match p {
        Point::Planet(Planet::Rahu) => Some("North Node"),
        Point::Planet(Planet::Ketu) => None,
        Point::Planet(q) => Some(q.name()),
        Point::Asteroid(Asteroid::Chiron) => Some("Chiron"),
        Point::Asc => Some("Ascendant"),
        Point::Mc => Some("Midheaven"),
        _ => None,
    }
}

/// The natal reading of `a` and `b` in aspect (either way round).
pub fn natal(a: Point, aspect: Aspect, b: Point) -> Option<&'static Reading> {
    let word = match aspect {
        Aspect::Conjunction => "Conjunct",
        Aspect::Sextile => "Sextile",
        Aspect::Square => "Square",
        Aspect::Trine => "Trine",
        Aspect::Opposition => "Opposite",
        Aspect::Quincunx => "Quincunx",
        _ => return None,
    };
    let (a, b) = (name(a)?, name(b)?);
    let texts = natal_texts();
    texts
        .get(&format!("{a} {word} {b}").to_lowercase())
        .or_else(|| texts.get(&format!("{b} {word} {a}").to_lowercase()))
}

/// The reading of `transiting` (a planet of the outer chart) in aspect to
/// `natal` (a planet or angle of the inner chart).
pub fn transit(transiting: Point, aspect: Aspect, natal: Point) -> Option<&'static Reading> {
    let word = match aspect {
        Aspect::Conjunction => "Conjunct",
        Aspect::Sextile => "Sextile",
        Aspect::Square => "Square",
        Aspect::Trine => "Trine",
        Aspect::Opposition => "Opposite",
        Aspect::Quincunx => "Quincunx",
        _ => return None,
    };
    let (Point::Planet(_) | Point::Asteroid(_)) = transiting else { return None };
    let (t, n) = (name(transiting)?, name(natal)?);
    transit_texts().get(&format!("Transiting {t} {word} Natal {n}").to_lowercase())
}

/// The reading of a transiting planet in natal house `house` (1-12).
pub fn house(transiting: Point, house: usize) -> Option<&'static Reading> {
    const ORD: [&str; 12] = [
        "First", "Second", "Third", "Fourth", "Fifth", "Sixth", "Seventh", "Eighth", "Ninth", "Tenth", "Eleventh",
        "Twelfth",
    ];
    let (Point::Planet(_) | Point::Asteroid(_)) = transiting else { return None };
    let t = name(transiting)?;
    house_texts().get(&format!("{t} in the {} House", ORD.get(house.checked_sub(1)?)?).to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;
    use jyotish::Planet::*;

    #[test]
    fn translations_over_english() {
        let r = parse(&[
            "### Sun Sextile Moon\nText\n**Keywords:** ease\n### Sun Square Moon\nTension",
            "### Sun Sextile Moon\n**Title:** Sol em sextil com Lua\nTexto\n**Keywords:** leveza\n### Sun Square Moon",
        ]);
        let sextile = &r["sun sextile moon"];
        assert_eq!((sextile.title.as_str(), sextile.text.as_str()), ("Sol em sextil com Lua", "Texto"));
        assert_eq!(sextile.keywords.as_deref(), Some("leveza"));
        assert_eq!(r["sun square moon"].text, "Tension");
    }

    #[test]
    fn every_reading_is_found() {
        assert_eq!(natal_texts().len(), 526);
        assert_eq!(transit_texts().len(), 1008);
        assert_eq!(house_texts().len(), 144);
        let r = natal(Point::Planet(Moon), Aspect::Square, Point::Planet(Sun)).unwrap();
        assert_eq!(r.title, "Sun Square Moon");
        assert!(r.text.starts_with("There is tension between"));
        assert!(r.keywords.as_deref().unwrap().starts_with("inner conflict"));
        assert!(natal(Point::Planet(Venus), Aspect::Quincunx, Point::Asc).is_some());
        assert!(natal(Point::Planet(Venus), Aspect::Semisquare, Point::Planet(Jupiter)).is_none());
        assert_eq!(
            natal(Point::Planet(Rahu), Aspect::Conjunction, Point::Planet(Sun)).unwrap().title,
            "Sun Conjunct North Node"
        );
        assert!(natal(Point::Planet(Ketu), Aspect::Conjunction, Point::Planet(Sun)).is_none());
        let chiron = Point::Asteroid(Asteroid::Chiron);
        assert!(natal(chiron, Aspect::Square, Point::Planet(Moon)).is_some());
        assert!(natal(Point::Asteroid(Asteroid::Ceres), Aspect::Square, Point::Planet(Moon)).is_none());
        let t = transit(Point::Planet(Saturn), Aspect::Opposition, Point::Mc).unwrap();
        assert_eq!(t.title, "Transiting Saturn Opposite Natal Midheaven");
        assert!(transit(chiron, Aspect::Quincunx, Point::Planet(Rahu)).is_some());
        assert!(transit(Point::Planet(Rahu), Aspect::Trine, Point::Asc).is_some());
        assert!(transit(Point::Asc, Aspect::Conjunction, Point::Planet(Sun)).is_none());
        assert_eq!(house(Point::Planet(Sun), 1).unwrap().title, "Sun in the First House");
        assert!(house(Point::Planet(Pluto), 12).is_some());
        assert!(house(chiron, 7).is_some());
        assert!(house(Point::Planet(Rahu), 7).is_some());
        assert!(house(Point::Planet(Ketu), 7).is_none());
        // Labelled paragraphs and one bullet list per house reading.
        let h = house(Point::Planet(Sun), 1).unwrap();
        assert!(h.text.contains("\n\n**Challenges:** "));
        let list: Vec<&str> = h.text.split("\n\n").filter(|p| p.starts_with("• ")).collect();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].lines().count(), 4);
        assert!(h.keywords.as_deref().unwrap().starts_with("personal new year"));
        // A planet's last house stops before the next planet's introduction.
        for (p, next) in [(Saturn, "Uranus"), (Uranus, "Neptune"), (Sun, "Moon")] {
            let r = house(Point::Planet(p), 12).unwrap();
            assert!(!r.text.contains("How to read it") && !r.text.contains(next), "{p:?}: {}", r.text);
        }
        for r in natal_texts().values().chain(transit_texts().values()).chain(house_texts().values()) {
            assert!(!r.text.contains("How to read it") && !r.text.contains('#'), "{}", r.title);
        }
        // Every planet pair and angle the files promise is there.
        let aspects =
            [Aspect::Conjunction, Aspect::Sextile, Aspect::Square, Aspect::Trine, Aspect::Opposition, Aspect::Quincunx];
        let planets = Planet::SEVEN.into_iter().chain([Uranus, Neptune, Pluto]).map(Point::Planet).chain([chiron]);
        let movers = planets.clone().chain([Point::Planet(Rahu)]);
        let all_points = || movers.clone().chain([Point::Asc, Point::Mc]);
        for t in movers.clone() {
            for n in movers.clone().chain([Point::Asc, Point::Mc]) {
                for a in aspects {
                    assert!(transit(t, a, n).is_some(), "{t:?} {a:?} {n:?}");
                }
            }
        }
        for t in movers.clone() {
            for h in 1..=12 {
                assert!(house(t, h).is_some(), "{t:?} {h}");
            }
        }
        // Every natal title names two points the program can look up.
        let names: Vec<&str> = all_points().filter_map(name).collect();
        for r in natal_texts().values() {
            let words = ["Conjunct", "Sextile", "Square", "Trine", "Opposite", "Quincunx"];
            let parts = words.iter().find_map(|w| r.title.split_once(&format!(" {w} ")));
            let (a, b) = parts.unwrap_or_else(|| panic!("{}", r.title));
            assert!(names.contains(&a) && names.contains(&b), "{}", r.title);
        }
    }
}
