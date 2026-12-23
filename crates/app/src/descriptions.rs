//! Descriptions of signs, houses, house lords and planet placements, from the
//! notes in `crates/app/descriptions/*.md` (built into the program).
//!
//! A sign or house's right-click menu opens Sign / House Description (one
//! window for both) and Lordship; a planet's or the lagna's opens Descriptions,
//! and Nakshatra (its nakshatra's attributes and meaning). The Western
//! wheel's planets, Chiron and ascendant open Descriptions on "Western": signs
//! as on the wheel, houses by the cusps of the Western house system.

use crate::i18n::{title_line, tr, Document};
use std::collections::HashMap;

use eframe::egui;
use jyotish::chart::Body;
use jyotish::western::{self, Asteroid, HouseSystem};
use jyotish::{varga, Chart, Planet, Rasi};

use crate::chart_view::{house_ordinal, ordinal, Rotation};
use crate::planet_info::Source;

const SIGNS: &str = include_str!("../descriptions/signs.md");
const HOUSES: &str = include_str!("../descriptions/houses.md");
const LORDS_IN_HOUSES: &str = include_str!("../descriptions/lords_in_houses.md");
const PLANETS_IN_SIGNS: &str = include_str!("../descriptions/planets_in_signs.md");
const PLANETS_IN_HOUSES: &str = include_str!("../descriptions/planets_in_houses.md");
const NAKSHATRAS: &str = include_str!("../descriptions/nakshatras.md");

/// The placements of one file, by sign or house ("Aries", "1st"): entries
/// headed "### Sun in the 1st house", "### Sun in Aries", "### Aries
/// Ascendant" or "### 1st-house ruler in the 2nd", each with a
/// `**Strengths:**` and a `**Challenges:**` line.
struct Table {
    /// The "How to read it" note at the top, if any.
    note: String,
    /// (section, row) → (strengths, challenges). The section is the planet
    /// ("Sun", "Rahu", "Ascendant") or "1st lord".
    rows: HashMap<(String, String), (String, String)>,
}

impl Table {
    fn parse(texts: &[&str]) -> Table {
        let mut table = Table { note: String::new(), rows: HashMap::new() };
        texts.iter().for_each(|md| table.lay(md));
        table
    }

    /// The entries of `md` over those there.
    fn lay(&mut self, md: &str) {
        let Table { note, rows } = self;
        // The "###" entry being read.
        let mut entry: Option<(String, String)> = None;
        for line in md.lines().map(str::trim) {
            if let Some(n) = line.strip_prefix("**How to read it:**") {
                *note = n.trim().to_string();
            } else if let Some(h) = line.strip_prefix("### ") {
                entry = Self::entry_key(h);
            } else if line.starts_with('#') {
                entry = None;
            } else if let (Some(k), Some(text)) = (&entry, line.strip_prefix("**Strengths:**")) {
                rows.entry(k.clone()).or_default().0 = text.trim().to_string();
            } else if let (Some(k), Some(text)) = (&entry, line.strip_prefix("**Challenges:**")) {
                rows.entry(k.clone()).or_default().1 = text.trim().to_string();
            }
        }
    }

    /// "Sun in the 1st house" → (Sun, 1st); "Sun in Aries" → (Sun, Aries);
    /// "Aries Ascendant" → (Ascendant, Aries); "1st-house ruler in the 2nd"
    /// → (1st lord, 2nd); "1st lord in the 1st (own house)" → (1st lord, 1st).
    fn entry_key(heading: &str) -> Option<(String, String)> {
        if let Some(sign) = heading.strip_suffix(" Ascendant") {
            return Some(("Ascendant".to_string(), sign.trim().to_string()));
        }
        let (who, place) = heading.split_once(" in ")?;
        let who = match who.trim().strip_suffix("-house ruler") {
            Some(h) => format!("{h} lord"),
            None => who.trim().to_string(),
        };
        // "1st lord in the 1st (own house)": the note in brackets is not the key.
        let place = place.split_once(" (").map_or(place, |(p, _)| p).trim();
        let place = place.strip_prefix("the ").unwrap_or(place);
        let place = place.strip_suffix(" house").unwrap_or(place);
        Some((who, place.trim().to_string()))
    }

    fn get(&self, section: &str, row: &str) -> Option<&(String, String)> {
        self.rows.get(&(section.to_string(), row.to_string()))
    }
}

/// One sign or house of `signs.md` / `houses.md`: a "## " heading, a line of
/// facts ("**Ruler:** Mars · **Element:** fire …") and its `**Field:** text`
/// paragraphs.
#[derive(Debug, Default, Clone)]
struct Entry {
    /// The English heading before its colon: "♈ Aries", "1st house".
    key: String,
    /// "♈ Aries: Mesha (the ram)", "1st house: Tanu Bhava (self and body)".
    title: String,
    /// The first paragraph, with its inline markup.
    facts: String,
    /// (field, text), file order.
    fields: Vec<(String, String)>,
}

/// The paragraphs before the first "## " (with their markup) and the entries.
fn parse_entries(md: &str) -> (Vec<String>, Vec<Entry>) {
    let mut intro = Vec::new();
    let mut entries: Vec<Entry> = Vec::new();
    for line in md.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(h) = line.strip_prefix("## ") {
            let key = h.split(':').next().unwrap_or(h).trim().to_string();
            entries.push(Entry { key, title: h.trim().to_string(), ..Default::default() });
        } else if line.starts_with('#') {
            continue;
        } else if let Some(e) = entries.last_mut() {
            if let Some(title) = title_line(line) {
                e.title = title.to_string();
                continue;
            }
            let field = line
                .strip_prefix("**")
                .and_then(|l| l.split_once(":**"))
                .filter(|(k, rest)| !k.contains('*') && !rest.contains("**"));
            match field {
                Some((k, text)) if !e.facts.is_empty() => e.fields.push((k.to_string(), text.trim().to_string())),
                _ if e.facts.is_empty() => e.facts = line.to_string(),
                _ => e.fields.push((String::new(), line.to_string())),
            }
        } else {
            intro.push(line.to_string());
        }
    }
    (intro, entries)
}

/// The English file and its translations over it, entry by entry.
fn lay_entries(texts: &[&str]) -> (Vec<String>, Vec<Entry>) {
    let mut out: (Vec<String>, Vec<Entry>) = Default::default();
    for (n, md) in texts.iter().enumerate() {
        let (intro, entries) = parse_entries(md);
        if n == 0 {
            out = (intro, entries);
            continue;
        }
        if !intro.is_empty() {
            out.0 = intro;
        }
        for e in entries.into_iter().filter(|e| !e.facts.is_empty()) {
            if let Some(old) = out.1.iter_mut().find(|o| o.key == e.key) {
                let title = if e.title.starts_with(&e.key) { std::mem::take(&mut old.title) } else { e.title };
                *old = Entry { title, ..e };
            }
        }
    }
    out
}

/// The notes in the language in use.
struct Data {
    /// By sign, Aries first.
    signs: &'static [Entry],
    /// By house, the 1st first.
    houses: &'static [Entry],
    /// The notes above them (sign qualities; house groups).
    sign_intro: &'static [String],
    house_intro: &'static [String],
    lords_in_houses: &'static Table,
    planets_in_signs: &'static Table,
    planets_in_houses: &'static Table,
}

fn data() -> Data {
    static SIGN_TEXTS: Document<(Vec<String>, Vec<Entry>)> = Document::new("signs.md", SIGNS, |texts| {
        let (intro, entries) = lay_entries(texts);
        // By the sign's name after its glyph ("♈ Aries").
        let named = |r: &Rasi| {
            let name = |e: &&Entry| e.key.trim_start_matches(|c: char| !c.is_ascii_alphabetic()) == r.name();
            entries.iter().find(name).cloned().unwrap_or_default()
        };
        (intro, Rasi::ALL.iter().map(named).collect())
    });
    static HOUSE_TEXTS: Document<(Vec<String>, Vec<Entry>)> = Document::new("houses.md", HOUSES, lay_entries);
    static LORD_TEXTS: Document<Table> = Document::new("lords_in_houses.md", LORDS_IN_HOUSES, Table::parse);
    static SIGN_TABLE: Document<Table> = Document::new("planets_in_signs.md", PLANETS_IN_SIGNS, Table::parse);
    static HOUSE_TABLE: Document<Table> = Document::new("planets_in_houses.md", PLANETS_IN_HOUSES, Table::parse);
    let (sign_intro, signs) = SIGN_TEXTS.get();
    let (house_intro, houses) = HOUSE_TEXTS.get();
    Data {
        signs,
        houses,
        sign_intro,
        house_intro,
        lords_in_houses: LORD_TEXTS.get(),
        planets_in_signs: SIGN_TABLE.get(),
        planets_in_houses: HOUSE_TABLE.get(),
    }
}

/// Whether the notes describe this planet's placements.
pub fn has_planet(p: Planet) -> bool {
    data().planets_in_houses.rows.keys().any(|(s, _)| s == p.name())
}

/// The chart choice that means the Western wheel: signs as on the wheel
/// (the rasi chart's), houses by the cusps of the Western house system.
pub const WESTERN: u32 = 0;

/// Chiron's longitude in the chart's zodiac, as on the Western wheel (None
/// outside the asteroid file's years, 1800–2400).
pub(crate) fn chiron_lon(chart: &Chart) -> Option<f64> {
    let extras = western::Extras { shown: [true, false, false, false, false], ..Default::default() };
    Some(western::Sky::new(chart, extras).lon(western::Point::Asteroid(Asteroid::Chiron))).filter(|l| l.is_finite())
}

/// What a window describes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Subject {
    /// A sign and the house it is.
    Place(Rasi),
    /// The lord of a sign's house, in the house it occupies.
    Lordship(Rasi),
    /// The lord of a house's cusp sign, on [`WESTERN`] (where a sign may
    /// hold two cusps, or none).
    HouseLord(i32),
    /// A planet in its house and sign.
    Planet(Planet),
    /// Chiron in its house and sign.
    Chiron,
    /// The ascendant's sign.
    Lagna,
}

impl Subject {
    // i18n: translated where shown.
    fn title(self) -> &'static str {
        match self {
            Subject::Place(_) => "Sign & House Description",
            Subject::Lordship(_) | Subject::HouseLord(_) => "Lordship",
            Subject::Planet(_) | Subject::Chiron | Subject::Lagna => "Descriptions",
        }
    }

    // i18n: translated where shown.
    /// In English, as the entries are looked up by it.
    fn name(self) -> &'static str {
        match self {
            Subject::Planet(p) => p.name(),
            Subject::Chiron => Asteroid::Chiron.name(),
            _ => "Ascendant",
        }
    }

    /// The heading colour of its sections.
    pub fn color(self) -> egui::Color32 {
        match self {
            Subject::Planet(p) => crate::theme::planet_color(p),
            Subject::Chiron => crate::western_view::point_color(western::Point::Asteroid(Asteroid::Chiron)),
            _ => crate::theme::pal().lagna,
        }
    }
}

/// One block of a description window.
#[derive(Debug, Default, PartialEq)]
pub struct Section {
    pub heading: String,
    pub color: Option<egui::Color32>,
    /// The facts line of a sign or house, with its inline markup.
    pub text: String,
    /// (field, text) paragraphs of a sign or house.
    pub fields: Vec<(String, String)>,
    /// The notes on all signs or all houses, with their inline markup.
    pub notes: Vec<String>,
    pub positive: String,
    pub negative: String,
}

/// What the positive and negative halves are called.
// i18n: translated where shown.
pub const LABELS: [&str; 2] = ["Strengths", "Challenges"];

/// A description window, kept open on its subject while the chart changes.
pub struct DescriptionTool {
    pub open: bool,
    pub subject: Subject,
    /// The divisional chart, or [`WESTERN`].
    pub varga: u32,
    pub source: Source,
    /// Houses counted from here (a rotated chart), else from the lagna.
    pub rotate_to: Option<Rotation>,
    /// Sign & House Description: the page shown, 0 the sign, 1 the house.
    pub page: usize,
}

impl DescriptionTool {
    fn new(subject: Subject) -> Self {
        DescriptionTool { open: false, subject, varga: 1, source: Source::Natal, rotate_to: None, page: 0 }
    }

    /// Opens on `subject`; Sign & House Description keeps its page.
    pub fn show(&mut self, subject: Subject, varga: u32, source: Source, rotate_to: Option<Rotation>) {
        *self = DescriptionTool { open: true, subject, varga, source, rotate_to, page: self.page };
    }
}

/// The three description windows (each opens on its own).
pub struct Descriptions {
    pub place: DescriptionTool,
    pub lordship: DescriptionTool,
    pub planet: DescriptionTool,
}

impl Default for Descriptions {
    fn default() -> Self {
        Descriptions {
            place: DescriptionTool::new(Subject::Place(Rasi(0))),
            lordship: DescriptionTool::new(Subject::Lordship(Rasi(0))),
            planet: DescriptionTool::new(Subject::Planet(Planet::Sun)),
        }
    }
}

impl Descriptions {
    /// Open the window for `subject`.
    pub fn show(&mut self, subject: Subject, varga: u32, source: Source, rotate_to: Option<Rotation>) {
        let tool = match subject {
            Subject::Place(_) => &mut self.place,
            Subject::Lordship(_) | Subject::HouseLord(_) => &mut self.lordship,
            Subject::Planet(_) | Subject::Chiron | Subject::Lagna => &mut self.planet,
        };
        tool.show(subject, varga, source, rotate_to);
    }

    pub fn tools(&mut self) -> [&mut DescriptionTool; 3] {
        [&mut self.place, &mut self.lordship, &mut self.planet]
    }
}

/// Heading, subtitle, sections and the note at the bottom for `tool` in `chart`.
/// The sign houses are counted from in `tool`'s chart.
fn first_house(tool: &DescriptionTool, chart: &Chart) -> Rasi {
    let n = tool.varga.max(1);
    tool.rotate_to.map_or(chart.varga_rasi(Body::Lagna, n), |rot| rot.first(chart, n))
}

/// A sign's modern co-ruler on [`WESTERN`]: Scorpio Pluto, Aquarius Uranus,
/// Pisces Neptune.
fn western_co_lord(r: Rasi) -> Option<Planet> {
    match r.0 {
        7 => Some(Planet::Pluto),
        10 => Some(Planet::Uranus),
        11 => Some(Planet::Neptune),
        _ => None,
    }
}

/// `houses` is the Western house system (for [`WESTERN`]).
pub fn content(tool: &DescriptionTool, chart: &Chart, houses: HouseSystem) -> (String, String, Vec<Section>, String) {
    let d = data();
    let n = tool.varga.max(1);
    let sign_of = |b: Body| chart.varga_rasi(b, n);
    let first = first_house(tool, chart);
    let house = |r: Rasi| first.count_to(r);
    let dn = varga::short_name(n).replacen('D', "D-", 1);
    let from = tool.rotate_to.map_or(tr("the lagna").to_string(), |rot| rot.name(chart, n));
    let sub = trf!("{dn} · houses from {from}", dn = dn, from = from);
    let placed = |t: &Table, section: &str, row: &str, heading: String, color: Option<egui::Color32>| {
        let (positive, negative) = t.get(section, row).cloned().unwrap_or_default();
        Section { heading, color, positive, negative, ..Default::default() }
    };
    match tool.subject {
        Subject::Place(r) => {
            let h = house(r);
            let heading = trf!("{sign} · {house} house", sign = tr(r.name()), house = house_ordinal(h));
            let page = |e: &Entry, notes: &[String]| Section {
                heading: e.title.clone(),
                text: e.facts.clone(),
                fields: e.fields.clone(),
                notes: notes.to_vec(),
                ..Default::default()
            };
            let sections =
                vec![page(&d.signs[r.idx()], d.sign_intro), page(&d.houses[(h - 1) as usize], d.house_intro)];
            (heading, sub, sections, String::new())
        }
        Subject::Lordship(_) | Subject::HouseLord(_) => {
            let h = match tool.subject {
                Subject::Lordship(r) => house(r),
                Subject::HouseLord(h) => h.clamp(1, 12),
                _ => unreachable!(),
            };
            // On Western the sign on the house's cusp, and the lords' houses
            // by the cusps; else whole signs from the first house.
            let cusps = (tool.varga == WESTERN).then(|| western::houses(chart, houses));
            let r = cusps.as_ref().map_or(first.nth(h), |c| Rasi::of(c.cusps[(h - 1) as usize]));
            let lord_house = |lord: Planet| match &cusps {
                Some(c) => c.house_of(chart.lon(Body::Planet(lord))) as i32,
                None => house(sign_of(Body::Planet(lord))),
            };
            let sub = match &cusps {
                Some(c) => trf!("Western · {system} houses", system = tr(c.system.name())),
                None => sub,
            };
            // Western co-rulers are the modern outer planets (Aquarius Uranus,
            // Scorpio Pluto, Pisces Neptune); else the nodes (Rahu, Ketu).
            let co_lord = match &cusps {
                Some(_) => western_co_lord(r),
                None => r.co_lord(),
            };
            let lords = std::iter::once(r.lord()).chain(co_lord);
            let sections = lords
                .map(|lord| {
                    let lh = lord_house(lord);
                    let co = if Some(lord) == co_lord { tr(" (co-lord)") } else { "" };
                    let heading = trf!(
                        "{house} lord {planet}{co} in the {in_house}",
                        house = house_ordinal(h),
                        planet = tr(lord.name()),
                        co = co,
                        in_house = house_ordinal(lh)
                    );
                    let section = format!("{} lord", ordinal(h));
                    let color = Some(crate::theme::planet_color(lord));
                    placed(d.lords_in_houses, &section, &ordinal(lh), heading, color)
                })
                .collect();
            let heading = trf!("{house} house lord ({sign})", house = house_ordinal(h), sign = tr(r.name()));
            (heading, sub, sections, d.lords_in_houses.note.clone())
        }
        Subject::Planet(_) | Subject::Chiron => {
            let (key, name) = (tool.subject.name(), tr(tool.subject.name()));
            let lon = match tool.subject {
                Subject::Planet(p) => Some(chart.lon(Body::Planet(p))),
                _ => chiron_lon(chart),
            };
            let (dn, sub) = if tool.varga == WESTERN {
                let hs = western::houses(chart, houses).system;
                (tr("Western").to_string(), trf!("Western · {system} houses", system = tr(hs.name())))
            } else {
                (dn, sub)
            };
            let Some(lon) = lon else {
                let heading = if jyotish::ephemeris::has_data_file(western::ASTEROID_FILE) {
                    trf!("{name}: no position (only 1800–2400 AD)", name = name)
                } else {
                    trf!("{name}: no position ({file} not found)", name = name, file = western::ASTEROID_FILE)
                };
                return (heading, dn, Vec::new(), String::new());
            };
            let (r, h) = if tool.varga == WESTERN {
                (Rasi::of(lon), western::houses(chart, houses).house_of(lon) as i32)
            } else {
                let r = varga::varga_rasi(lon, n);
                (r, house(r))
            };
            let color = Some(tool.subject.color());
            let sections = vec![
                placed(
                    d.planets_in_houses,
                    key,
                    &ordinal(h),
                    trf!("{name} in the {house}", name = name, house = house_ordinal(h)),
                    color,
                ),
                placed(
                    d.planets_in_signs,
                    key,
                    r.name(),
                    trf!("{name} in {sign}", name = name, sign = tr(r.name())),
                    color,
                ),
            ];
            let heading =
                trf!("{name} in the {house}, {sign}", name = name, house = house_ordinal(h), sign = tr(r.name()));
            (heading, sub, sections, d.planets_in_houses.note.clone())
        }
        Subject::Lagna => {
            let (r, dn) = if tool.varga == WESTERN {
                (Rasi::of(chart.lagna), tr("Western").to_string())
            } else {
                (sign_of(Body::Lagna), dn)
            };
            let sections = vec![placed(
                d.planets_in_signs,
                "Ascendant",
                r.name(),
                trf!("Ascendant in {sign}", sign = tr(r.name())),
                None,
            )];
            (trf!("Ascendant in {sign}", sign = tr(r.name())), dn.clone(), sections, String::new())
        }
    }
}

/// One nakshatra's notes.
#[derive(Debug, Default)]
struct Nakshatra {
    /// "10°00′ to 23°20′ Taurus".
    span: String,
    /// (attribute, value), table order.
    rows: Vec<(String, String)>,
    /// The "Meaning" paragraphs, with their inline `**bold**` and `*italics*`.
    meaning: Vec<String>,
}

fn nakshatras() -> &'static [Nakshatra] {
    static TEXTS: Document<Vec<Nakshatra>> = Document::new("nakshatras.md", NAKSHATRAS, lay_nakshatras);
    TEXTS.get()
}

/// The English notes and the translated ones over them, by the number their
/// headings open with ("1. Ashwini — 0°00′ to 13°20′ Aries").
fn lay_nakshatras(texts: &[&str]) -> Vec<Nakshatra> {
    let mut all: Vec<Nakshatra> = Vec::new();
    for md in texts {
        for (number, n) in parse_nakshatras(md) {
            let next = all.len() + 1;
            match all.get_mut(number.wrapping_sub(1)) {
                None if number == next => all.push(n),
                Some(old) => {
                    old.span = n.span;
                    if !n.rows.is_empty() {
                        old.rows = n.rows;
                    }
                    if !n.meaning.is_empty() {
                        old.meaning = n.meaning;
                    }
                }
                None => {}
            }
        }
    }
    all
}

/// Each section with its number.
fn parse_nakshatras(md: &str) -> Vec<(usize, Nakshatra)> {
    let span = |h: &str| h.split_once(" — ").map_or("", |(_, s)| s).to_string();
    let mut all: Vec<(usize, Nakshatra)> = Vec::new();
    for line in md.lines().map(str::trim) {
        if let Some(h) = line.strip_prefix("## ") {
            let number = h.split('.').next().and_then(|n| n.trim().parse().ok()).unwrap_or(0);
            all.push((number, Nakshatra { span: span(h), ..Default::default() }));
        } else if let Some((_, n)) = all.last_mut() {
            if let Some(cells) = line.strip_prefix('|') {
                if let Some((key, value)) = cells.trim_end_matches('|').split_once('|') {
                    let (key, value) = (key.trim(), value.trim());
                    // The table's head, up to its rule, is no attribute.
                    if key.starts_with("---") {
                        n.rows.clear();
                    } else {
                        n.rows.push((key.to_string(), value.to_string()));
                    }
                }
            } else if let Some(title) = title_line(line) {
                n.span = span(title);
            } else if !line.is_empty() && !line.starts_with('#') {
                n.meaning.push(line.to_string());
            }
        }
    }
    all
}

/// The Nakshatra window: a planet's or the lagna's nakshatra by its
/// longitude in the divisional chart it was opened from (sign and degree as
/// Planet Info shows them), kept open on it while the chart changes.
pub struct NakshatraTool {
    pub open: bool,
    pub body: Body,
    pub varga: u32,
    pub source: Source,
}

impl Default for NakshatraTool {
    fn default() -> Self {
        NakshatraTool { open: false, body: Body::Planet(Planet::Moon), varga: 1, source: Source::Natal }
    }
}

impl NakshatraTool {
    pub fn show(&mut self, body: Body, varga: u32, source: Source) {
        *self = NakshatraTool { open: true, body, varga, source };
    }
}

// i18n: translated where shown.
pub const NAKSHATRA_TITLE: &str = "Nakshatra Description";

/// Pieces of `text`: (piece, bold, italic), from `**bold**` and `*italics*`.
fn inline(text: &str) -> Vec<(&str, bool, bool)> {
    let mut out = Vec::new();
    let (mut bold, mut italic) = (false, false);
    let mut rest = text;
    while !rest.is_empty() {
        let next = rest.find('*').unwrap_or(rest.len());
        if next > 0 {
            out.push((&rest[..next], bold, italic));
        }
        rest = &rest[next..];
        if let Some(r) = rest.strip_prefix("**") {
            bold = !bold;
            rest = r;
        } else if let Some(r) = rest.strip_prefix('*') {
            italic = !italic;
            rest = r;
        }
    }
    out
}

fn plain(text: &str) -> String {
    inline(text).into_iter().map(|(t, _, _)| t).collect()
}

/// Heading, subtitle, (attribute, value) rows and the meaning paragraphs for
/// `body` in D-`varga` of `chart`. The Nama row marks its pada syllable in bold.
fn nakshatra_content(
    body: Body,
    varga: u32,
    chart: &Chart,
) -> (String, String, Vec<(String, String)>, &'static [String]) {
    let n = varga.max(1);
    // Nakshatras are sidereal, also with tropical signs.
    let info = jyotish::nakshatra::NakshatraInfo::of(chart.nak_varga_lon(body, n));
    let dn = varga::short_name(n).replacen('D', "D-", 1);
    let n = &nakshatras()[info.index];
    let name = jyotish::nakshatra::NAMES[info.index];
    let who = match body {
        Body::Lagna => tr("Ascendant"),
        Body::Planet(p) => tr(p.name()),
    };
    let heading = trf!("{who} in {name}, pada {pada}", who = who, name = name, pada = info.pada);
    let sub = format!("{dn} · {name}: {}", n.span);
    let rows = n
        .rows
        .iter()
        .map(|(k, v)| {
            if k.starts_with("Nama") {
                let marked: Vec<String> = jyotish::nakshatra::syllables(info.index)
                    .iter()
                    .enumerate()
                    .map(|(i, s)| if i + 1 == info.pada { format!("**{s}**") } else { s.to_string() })
                    .collect();
                (k.clone(), marked.join(", "))
            } else {
                (k.clone(), v.clone())
            }
        })
        .collect();
    (heading, sub, rows, &n.meaning)
}

/// `text` with its inline markup, wrapped.
fn rich(ui: &egui::Ui, text: &str, color: egui::Color32) -> egui::text::LayoutJob {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let strong = ui.visuals().strong_text_color();
    let mut job = egui::text::LayoutJob::default();
    for (piece, bold, italics) in inline(text) {
        let mut f = egui::TextFormat::simple(font.clone(), if bold { strong } else { color });
        f.italics = italics;
        job.append(piece, 0.0, f);
    }
    job
}

/// The Nakshatra window (on the chart it was opened from); `note` names a
/// TP or Varshaphala chart.
pub fn nakshatra_window(ctx: &egui::Context, tool: &mut NakshatraTool, chart: &Chart, note: &str) {
    let (heading, mut sub, rows, meaning) = nakshatra_content(tool.body, tool.varga, chart);
    if !note.is_empty() {
        sub = format!("{sub} · {note}");
    }
    let mut open = tool.open;
    let max_h = ctx.content_rect().height() * 0.85;
    crate::widgets::window(ctx, NAKSHATRA_TITLE).open(&mut open).resizable(false).vscroll(false).show(ctx, |ui| {
        let width = (ctx.content_rect().width() - 40.0).min(560.0);
        ui.set_width(width);
        let body = ui.style().text_styles.get(&egui::TextStyle::Body).map_or(14.0, |f| f.size);
        let color = match tool.body {
            Body::Lagna => crate::theme::pal().lagna,
            Body::Planet(p) => crate::theme::planet_color(p),
        };
        ui.label(egui::RichText::new(&heading).strong().size(body * 1.3).color(color));
        ui.label(egui::RichText::new(&sub).weak());
        ui.add_space(6.0);
        egui::ScrollArea::vertical().max_height(max_h * 0.75).show(ui, |ui| {
            let text = ui.visuals().text_color();
            let key_w = (width * 0.32).min(175.0);
            for (k, v) in &rows {
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(key_w, 0.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(key_w);
                            ui.add(egui::Label::new(egui::RichText::new(k).weak()).wrap());
                        },
                    );
                    ui.add(egui::Label::new(rich(ui, v, text)).wrap());
                });
                ui.add_space(2.0);
            }
            ui.add_space(8.0);
            ui.label(egui::RichText::new(tr("Meaning")).strong().size(body * 1.1));
            for p in meaning {
                ui.add(egui::Label::new(rich(ui, p, text)).wrap());
                ui.add_space(6.0);
            }
        });
        ui.add_space(6.0);
        if ui.button(tr("Copy")).on_hover_text(tr("Copy the description as text")).clicked() {
            let mut t = format!("{heading}\n{sub}\n\n");
            for (k, v) in &rows {
                t.push_str(&format!("{k}: {}\n", plain(v)));
            }
            t.push_str(&format!("\n{}\n", tr("Meaning")));
            for p in meaning {
                t.push_str(&format!("{}\n\n", plain(p)));
            }
            ui.ctx().copy_text(t.trim_end().to_string() + "\n");
        }
    });
    tool.open = open;
}

const POSITIVE: egui::Color32 = egui::Color32::from_rgb(0x4C, 0xA8, 0x5A);
const NEGATIVE: egui::Color32 = egui::Color32::from_rgb(0xD0, 0x5A, 0x48);

/// The window for `tool` (on the chart it was opened from); `note` names a
/// TP or Varshaphala chart.
pub fn description_window(
    ctx: &egui::Context,
    tool: &mut DescriptionTool,
    chart: &Chart,
    note: &str,
    houses: HouseSystem,
) {
    let (heading, mut sub, sections, footer) = content(tool, chart, houses);
    if !note.is_empty() {
        sub = format!("{sub} · {note}");
    }
    let mut open = tool.open;
    let max_h = ctx.content_rect().height() * 0.85;
    crate::widgets::window(ctx, tool.subject.title()).open(&mut open).resizable(false).vscroll(false).show(ctx, |ui| {
        let width = (ctx.content_rect().width() - 40.0).min(520.0);
        ui.set_width(width);
        // Sizes follow the text size setting.
        let body = ui.style().text_styles.get(&egui::TextStyle::Body).map_or(14.0, |f| f.size);
        if selectors(ui, tool, chart) {
            ui.ctx().request_repaint();
        }
        ui.label(egui::RichText::new(&heading).strong().size(body * 1.3));
        ui.label(egui::RichText::new(&sub).weak());
        ui.add_space(6.0);
        // Sign & House Description: one page at a time.
        let paged = matches!(tool.subject, Subject::Place(_)) && sections.len() == 2;
        let shown = if paged {
            tool.page = tool.page.min(1);
            pager(ui, &mut tool.page, &sections);
            &sections[tool.page..=tool.page]
        } else {
            &sections[..]
        };
        let scroll_id = if paged { tool.page } else { 0 };
        egui::ScrollArea::vertical().id_salt(("desc_scroll", scroll_id)).max_height(max_h * 0.75).show(ui, |ui| {
            if paged {
                place_page(ui, &shown[0], body);
                return;
            }
            for s in shown {
                let mut h = egui::RichText::new(&s.heading).strong().size(body * 1.1);
                if let Some(c) = s.color {
                    h = h.color(c);
                }
                ui.label(h);
                if !s.text.is_empty() {
                    ui.add(egui::Label::new(&s.text).wrap());
                }
                let [pos, neg] = LABELS;
                for (label, text, color) in [(pos, &s.positive, POSITIVE), (neg, &s.negative, NEGATIVE)] {
                    if !text.is_empty() {
                        ui.label(egui::RichText::new(tr(label)).strong().color(color));
                        ui.add(egui::Label::new(text).wrap());
                    }
                }
                ui.add_space(10.0);
            }
            if !footer.is_empty() {
                ui.separator();
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(trf!("How to read it: {footer}", footer = footer)).weak().small(),
                    )
                    .wrap(),
                );
            }
        });
        ui.add_space(6.0);
        let tip = if paged { tr("Copy this page as text") } else { tr("Copy the descriptions as text") };
        if ui.button(tr("Copy")).on_hover_text(tip).clicked() {
            ui.ctx().copy_text(copy_text(&heading, &sub, shown));
        }
    });
    tool.open = open;
}

/// The Sign / House tabs of Sign & House Description.
fn pager(ui: &mut egui::Ui, page: &mut usize, sections: &[Section]) {
    crate::widgets::wrapped_row(ui, |ui| {
        for (i, s) in sections.iter().enumerate() {
            // "♈ Aries", "2nd house": the heading before its colon.
            let name = s.heading.split(':').next().unwrap_or(&s.heading).trim();
            let label = egui::RichText::new(name).strong();
            if ui.selectable_label(*page == i, label).on_hover_text(&s.heading).clicked() {
                *page = i;
            }
        }
    });
    ui.separator();
}

/// One page of Sign & House Description: its title, facts, fields and notes.
fn place_page(ui: &mut egui::Ui, s: &Section, body: f32) {
    let text = ui.visuals().text_color();
    ui.label(egui::RichText::new(&s.heading).strong().size(body * 1.15));
    if !s.text.is_empty() {
        ui.add(egui::Label::new(rich(ui, &s.text, text)).wrap());
    }
    ui.add_space(8.0);
    let [pos, neg] = LABELS;
    for (k, v) in &s.fields {
        if !k.is_empty() {
            let mut label = egui::RichText::new(k).strong();
            // Its translation names them as the interface does.
            if k == pos || k == tr(pos) {
                label = label.color(POSITIVE);
            } else if k == neg || k == tr(neg) {
                label = label.color(NEGATIVE);
            }
            ui.label(label);
        }
        ui.add(egui::Label::new(rich(ui, v, text)).wrap());
        ui.add_space(8.0);
    }
    if !s.notes.is_empty() {
        ui.separator();
        let weak = ui.visuals().weak_text_color();
        for n in &s.notes {
            ui.add(egui::Label::new(rich(ui, n, weak)).wrap());
            ui.add_space(4.0);
        }
    }
}

/// The chart and house (Lordship) or planet (Descriptions) pickers; true
/// when one changed. Descriptions also offers the Western wheel.
fn selectors(ui: &mut egui::Ui, tool: &mut DescriptionTool, chart: &Chart) -> bool {
    let mut changed = false;
    let house = match tool.subject {
        Subject::Lordship(r) => Some(first_house(tool, chart).count_to(r)),
        Subject::HouseLord(h) => Some(h),
        Subject::Planet(_) | Subject::Chiron | Subject::Lagna => None,
        Subject::Place(_) => return false,
    };
    crate::widgets::wrapped_row(ui, |ui| {
        let name = |n: u32| match n {
            WESTERN => tr("Western").to_string(),
            1 => tr("D1 (rasi chart)").to_string(),
            _ => varga::varga_title(n),
        };
        let id = ui.id().with("desc_varga");
        egui::ComboBox::from_id_salt(id).selected_text(name(tool.varga)).show_ui(ui, |ui| {
            for n in varga::VARGAS {
                if ui.selectable_value(&mut tool.varga, n, name(n)).changed() {
                    changed = true;
                }
            }
            ui.separator();
            let tip = tr("Signs as on the Western wheel, houses by the cusps of its house system");
            if ui.selectable_value(&mut tool.varga, WESTERN, name(WESTERN)).on_hover_text(tip).changed() {
                changed = true;
            }
        });
        if let Some(h) = house {
            // The house stays when the chart changes; its sign follows (on
            // Western, the house is kept by number: its cusp gives the sign).
            let mut h = h;
            let id = ui.id().with("desc_house");
            egui::ComboBox::from_id_salt(id).selected_text(trf!("{house} house", house = house_ordinal(h))).show_ui(
                ui,
                |ui| {
                    for k in 1..=12 {
                        if ui.selectable_value(&mut h, k, trf!("{house} house", house = house_ordinal(k))).changed() {
                            changed = true;
                        }
                    }
                },
            );
            tool.subject = if tool.varga == WESTERN {
                Subject::HouseLord(h)
            } else {
                Subject::Lordship(first_house(tool, chart).nth(h))
            };
        } else {
            let id = ui.id().with("desc_planet");
            egui::ComboBox::from_id_salt(id).selected_text(tr(tool.subject.name())).show_ui(ui, |ui| {
                let planets = Planet::ALL.into_iter().filter(|&p| has_planet(p)).map(Subject::Planet);
                // Chiron when the asteroid file has its position.
                let chiron = chiron_lon(chart).map(|_| Subject::Chiron);
                for s in std::iter::once(Subject::Lagna).chain(planets).chain(chiron) {
                    if ui.selectable_value(&mut tool.subject, s, tr(s.name())).changed() {
                        changed = true;
                    }
                }
            });
        }
    });
    ui.add_space(4.0);
    changed
}

fn copy_text(heading: &str, sub: &str, sections: &[Section]) -> String {
    let mut t = format!("{heading}\n{sub}\n");
    for s in sections {
        t.push_str(&format!("\n{}\n", s.heading));
        if !s.text.is_empty() {
            t.push_str(&format!("{}\n", plain(&s.text)));
        }
        for (k, v) in &s.fields {
            match k.is_empty() {
                true => t.push_str(&format!("{}\n", plain(v))),
                false => t.push_str(&format!("{k}: {}\n", plain(v))),
            }
        }
        for n in &s.notes {
            t.push_str(&format!("\n{}\n", plain(n)));
        }
        for (label, text) in LABELS.into_iter().zip([&s.positive, &s.negative]) {
            if !text.is_empty() {
                t.push_str(&format!("{}: {text}\n", tr(label)));
            }
        }
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blair() -> Chart {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../jyotish/tests/TonyBlair.jhd");
        Chart::compute(&jyotish::fileio::load(&path).unwrap(), jyotish::Settings::default()).unwrap()
    }

    fn of(subject: Subject) -> (String, Vec<Section>) {
        let tool = DescriptionTool { open: true, subject, varga: 1, source: Source::Natal, rotate_to: None, page: 0 };
        let (heading, _, sections, _) = content(&tool, &blair(), HouseSystem::Placidus);
        (heading, sections)
    }

    /// Every sign, house and table row the windows can ask for is there.
    #[test]
    fn notes_are_complete() {
        let d = data();
        assert_eq!(d.houses.len(), 12);
        for (i, e) in d.signs.iter().enumerate() {
            let r = Rasi::ALL[i];
            assert!(e.title.contains(&format!("{}:", r.name())), "{}", e.title);
            assert!(e.facts.starts_with("**Ruler:**"), "{}", r.name());
            let names: Vec<&str> = e.fields.iter().map(|(k, _)| k.as_str()).collect();
            assert_eq!(names[..3], ["Nature", "Strengths", "Challenges"], "{}", r.name());
            assert!(e.fields.iter().all(|(k, v)| !k.is_empty() && v.len() > 100), "{}", r.name());
        }
        for (i, e) in d.houses.iter().enumerate() {
            assert!(e.title.starts_with(&format!("{} house:", ordinal(i as i32 + 1))), "{}", e.title);
            assert!(e.facts.starts_with("**Karaka:**"), "{}", e.title);
            assert!(e.fields.len() >= 6 && e.fields.iter().all(|(k, v)| !k.is_empty() && v.len() > 100), "{}", e.title);
            assert_eq!(e.fields.last().unwrap().0, "Classical associations");
        }
        assert_eq!(d.sign_intro.len(), 2);
        assert!(d.house_intro[0].starts_with("**House groups:**"));
        assert_eq!(d.houses[1].fields[0].0, "Wealth and finances");
        for h in 1..=12 {
            for lh in 1..=12 {
                assert!(d.lords_in_houses.get(&format!("{} lord", ordinal(h)), &ordinal(lh)).is_some());
            }
        }
        let described: Vec<Planet> = Planet::ALL.into_iter().filter(|&p| has_planet(p)).collect();
        assert_eq!(described.len(), 12);
        let filled = |e: Option<&(String, String)>| e.is_some_and(|(p, n)| !p.is_empty() && !n.is_empty());
        for p in described.into_iter().map(|p| p.name()).chain(["Chiron", "Ascendant"]) {
            for r in Rasi::ALL {
                assert!(filled(d.planets_in_signs.get(p, r.name())), "{p} in {}", r.name());
            }
            for h in 1..=12 {
                assert!(p == "Ascendant" || filled(d.planets_in_houses.get(p, &ordinal(h))), "{p} in the {h}");
            }
        }
        // Nothing else: 12 planets and Chiron in 12 houses, and the ascendant
        // too in 12 signs.
        assert_eq!(d.planets_in_houses.rows.len(), 156);
        assert_eq!(d.planets_in_signs.rows.len(), 168);
        assert_eq!(d.lords_in_houses.rows.len(), 144);
        let filled_lords = d.lords_in_houses.rows.values().all(|(p, n)| !p.is_empty() && !n.is_empty());
        assert!(filled_lords);
    }

    /// Translations lie over the English entry by entry, known by the English
    /// headings; what they lack stays English.
    #[test]
    fn translations_over_english() {
        let (intro, e) = lay_entries(&[
            "Notes\n## 1st house: Tanu\n**Karaka:** Sun\n**Self:** a\n## 2nd house: Dhana\n**Karaka:** Jupiter",
            "Notas\n## 1st house: Tanu\n**Title:** 1ª casa: Tanu\n**Karaka:** Sol\n**Eu:** b\n## 2nd house: Dhana",
        ]);
        assert_eq!(intro, ["Notas"]);
        assert_eq!((e[0].title.as_str(), e[0].facts.as_str()), ("1ª casa: Tanu", "**Karaka:** Sol"));
        assert_eq!(e[0].fields, [("Eu".to_string(), "b".to_string())]);
        assert_eq!((e[1].title.as_str(), e[1].facts.as_str()), ("2nd house: Dhana", "**Karaka:** Jupiter"));

        let english = "### Sun in Aries\n**Strengths:** brave\n**Challenges:** rash";
        let t = Table::parse(&[english, "### Sun in Aries\n**Strengths:** valente"]);
        assert_eq!(t.get("Sun", "Aries").unwrap(), &("valente".to_string(), "rash".to_string()));

        let n = lay_nakshatras(&[
            "## 1. Ashwini — 0° to 13° Aries\n| Attribute | Ashwini |\n| --- | --- |\n| Color | Red |\nText\n## 2. Bharani — x",
            "## 1. Ashwini — 0° to 13° Aries\n**Title:** 1. Ashwini — 0° a 13° de Áries\n| Atributo | Ashwini |\n\
             | --- | --- |\n| Cor | Vermelho |",
        ]);
        assert_eq!((n.len(), n[0].span.as_str()), (2, "0° a 13° de Áries"));
        assert_eq!(n[0].rows, [("Cor".to_string(), "Vermelho".to_string())]);
        assert_eq!(n[0].meaning, ["Text"]);
    }

    /// All 27 nakshatras have their 17 attributes and a meaning, and the
    /// Nama rows match the program's name syllables.
    #[test]
    fn nakshatras_are_complete() {
        let all = nakshatras();
        assert_eq!(all.len(), 27);
        for (i, n) in all.iter().enumerate() {
            assert_eq!(n.rows.len(), 17, "{}", jyotish::nakshatra::NAMES[i]);
            assert!(n.meaning.len() >= 6 && n.meaning[0].starts_with("**Nature.**"));
            let nama = n.rows.iter().find(|(k, _)| k == "Nama (sounds)").unwrap();
            assert_eq!(nama.1, jyotish::nakshatra::syllables(i).join(", "), "{}", jyotish::nakshatra::NAMES[i]);
        }
        assert_eq!(all[3].span, "10°00′ to 23°20′ Taurus");
    }

    #[test]
    fn inline_markup() {
        assert_eq!(
            inline("**Nature.** a *b* c"),
            vec![("Nature.", true, false), (" a ", false, false), ("b", false, true), (" c", false, false)]
        );
        assert_eq!(plain("*Shidhra vyapani* — x"), "Shidhra vyapani — x");
    }

    /// The heading and the bold Nama syllable follow the Moon's pada.
    #[test]
    fn blair_moon_nakshatra() {
        let chart = blair();
        let info = jyotish::nakshatra::NakshatraInfo::of(chart.lon(Body::Planet(Planet::Moon)));
        let (heading, sub, rows, meaning) = nakshatra_content(Body::Planet(Planet::Moon), 1, &chart);
        let name = jyotish::nakshatra::NAMES[info.index];
        assert_eq!(heading, format!("Moon in {name}, pada {}", info.pada));
        assert!(sub.starts_with(&format!("D-1 · {name}")));
        let nama = &rows.iter().find(|(k, _)| k.starts_with("Nama")).unwrap().1;
        assert!(nama.contains(&format!("**{}**", info.syllable())));
        assert!(!meaning.is_empty());
        let lagna = jyotish::nakshatra::NakshatraInfo::of(chart.lagna);
        let (heading, ..) = nakshatra_content(Body::Lagna, 1, &chart);
        assert_eq!(heading, format!("Ascendant in {}, pada {}", lagna.name(), lagna.pada));
        // Mars: Rohini in D-1 (10°14' Taurus), Ashwini in D-9 (2°08' Aries).
        let (d1, ..) = nakshatra_content(Body::Planet(Planet::Mars), 1, &chart);
        let (d9, sub, ..) = nakshatra_content(Body::Planet(Planet::Mars), 9, &chart);
        assert!(d1.starts_with("Mars in Rohini"), "{d1}");
        assert!(d9.starts_with("Mars in Ashwini"), "{d9}");
        assert!(sub.starts_with("D-9 · Ashwini: 0°00′ to 13°20′ Aries"), "{sub}");
    }

    /// Blair (Taurus lagna): Gemini is the 2nd house; the 1st lord Venus is in
    /// the 11th (Pisces); Mars is in the 1st, in Taurus.
    #[test]
    fn blair_descriptions() {
        let (heading, s) = of(Subject::Place(Rasi(2)));
        assert_eq!(heading, "Gemini · 2nd house");
        assert_eq!(s[0].heading, "♊ Gemini: Mithuna (the couple)");
        assert!(s[0].text.starts_with("**Ruler:** Mercury"));
        assert!(s[1].heading.starts_with("2nd house: Dhana Bhava"));

        let (_, s) = of(Subject::Lordship(Rasi(1)));
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].heading, "1st lord Venus in the 11th");
        assert!(s[0].positive.starts_with("steady gains, good income"));

        let (heading, s) = of(Subject::Planet(Planet::Mars));
        assert_eq!(heading, "Mars in the 1st, Taurus");
        assert_eq!([s[0].heading.as_str(), s[1].heading.as_str()], ["Mars in the 1st", "Mars in Taurus"]);
        assert!(s[0].positive.starts_with("energetic, courageous"));
        assert!(s[1].positive.starts_with("persistent, determined"));
        assert!(!s[1].negative.is_empty());

        // Aquarius (the 10th) has two lords: Saturn and Rahu.
        let (_, s) = of(Subject::Lordship(Rasi(10)));
        assert_eq!(s.len(), 2);
        assert!(s[0].heading.starts_with("10th lord Saturn in the "));
        assert!(s[1].heading.starts_with("10th lord Rahu (co-lord) in the "));

        let (heading, s) = of(Subject::Lagna);
        assert_eq!(heading, "Ascendant in Taurus");
        assert!(s[0].positive.starts_with("calm presence"));

        let (heading, s) = of(Subject::Planet(Planet::Uranus));
        assert!(heading.starts_with("Uranus in the "), "{heading}");
        assert!(s.iter().all(|s| !s.positive.is_empty() && !s.negative.is_empty()));
    }

    /// "Western": the wheel's signs, houses by the Placidus cusps; Chiron too.
    #[test]
    fn western_descriptions() {
        let chart = blair();
        let tool = |subject| DescriptionTool {
            open: true,
            subject,
            varga: WESTERN,
            source: Source::Natal,
            rotate_to: None,
            page: 0,
        };
        let houses = western::houses(&chart, HouseSystem::Placidus);
        for p in [Planet::Sun, Planet::Pluto] {
            let (heading, sub, s, _) = content(&tool(Subject::Planet(p)), &chart, HouseSystem::Placidus);
            let lon = chart.lon(Body::Planet(p));
            let h = ordinal(houses.house_of(lon) as i32);
            assert_eq!(heading, format!("{} in the {h}, {}", p.name(), Rasi::of(lon).name()));
            assert_eq!(sub, "Western · Placidus houses");
            assert!(!s[0].positive.is_empty() && !s[1].negative.is_empty());
        }
        let (heading, _, s, _) = content(&tool(Subject::Chiron), &chart, HouseSystem::Placidus);
        if let Some(lon) = chiron_lon(&chart) {
            assert!(heading.starts_with("Chiron in the ") && heading.ends_with(Rasi::of(lon).name()), "{heading}");
            assert!(!s[0].positive.is_empty() && !s[1].positive.is_empty());
        }
        // Lordship: the sign on each cusp, its lord in its Placidus house.
        for h in 1..=12 {
            let (heading, sub, s, _) = content(&tool(Subject::HouseLord(h)), &chart, HouseSystem::Placidus);
            let r = Rasi::of(houses.cusps[(h - 1) as usize]);
            assert_eq!(heading, format!("{} house lord ({})", ordinal(h), r.name()));
            assert_eq!(sub, "Western · Placidus houses");
            let lh = ordinal(houses.house_of(chart.lon(Body::Planet(r.lord()))) as i32);
            assert_eq!(s[0].heading, format!("{} lord {} in the {lh}", ordinal(h), r.lord().name()));
            assert!(!s[0].positive.is_empty());
            // The outer planets co-rule Scorpio, Aquarius and Pisces; no nodes.
            assert_eq!(s.len(), if matches!(r.0, 7 | 10 | 11) { 2 } else { 1 });
            if let Some(co) = western_co_lord(r) {
                let lh = ordinal(houses.house_of(chart.lon(Body::Planet(co))) as i32);
                assert_eq!(s[1].heading, format!("{} lord {} (co-lord) in the {lh}", ordinal(h), co.name()));
                assert!(!s[1].positive.is_empty());
            }
        }
        let (heading, sub, ..) = content(&tool(Subject::Lagna), &chart, HouseSystem::Placidus);
        assert_eq!((heading.as_str(), sub.as_str()), ("Ascendant in Taurus", "Western"));
    }
}
