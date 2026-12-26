//! File ▸ Print: a PDF report of the current chart. The pages are drawn with
//! the app's own painters (charts, the table, the Western wheel) in an
//! offscreen egui context, in the light palette and [`SCALE`] times the
//! paper's size, and written by [`crate::pdf`].

use crate::i18n::tr;
use std::ops::Range;
use std::rc::Rc;

use eframe::egui::{Color32, CornerRadius, Stroke, StrokeKind};
use jyotish::dasa::{DasaLord, Period};
use jyotish::western as jw;

use super::*;
use crate::dasa_view::Annual;
use crate::western_view;

/// Egui points per paper point: pages are laid out this much bigger, so
/// the panels and text keep the screen's proportions on paper.
const SCALE: f32 = 1.6;
/// Text sizes (egui points) of tables, headings and notes.
const BODY: f32 = 15.0;
const HEADING: f32 = 22.0;
const NOTE: f32 = 13.5;
/// Space between panels on a page.
const GAP: f32 = 16.0;

/// The standard sixteen divisional charts (Shodasa Vargas).
const SHODASA: [u32; 16] = [1, 2, 3, 4, 7, 9, 10, 12, 16, 20, 24, 27, 30, 40, 45, 60];

/// What a report can hold; each is one page or more.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Item {
    /// The Birth Chart and Navamsha, the table and the running Vimshottari dasas.
    Default,
    BirthInfo,
    Shadbala,
    BhavaBala,
    Ashtakavarga,
    Vimsopaka,
    Shodasa,
    Variants,
    Dasa(DasaChoice),
    Western,
    WesternReadings,
    Yogas,
    Avasthas,
    Upagrahas,
    Deities,
    Sahams,
    NakshatraTable,
    PlanetInfo,
    HouseLords,
    PlanetDescriptions,
}

impl Item {
    /// Every item but the dasas (which can be added more than once), in
    /// their default order.
    const FIXED: [Item; 19] = [
        Item::Default,
        Item::BirthInfo,
        Item::Shadbala,
        Item::BhavaBala,
        Item::Ashtakavarga,
        Item::Vimsopaka,
        Item::Shodasa,
        Item::Variants,
        Item::Western,
        Item::WesternReadings,
        Item::Yogas,
        Item::Avasthas,
        Item::Upagrahas,
        Item::Deities,
        Item::Sahams,
        Item::NakshatraTable,
        Item::PlanetInfo,
        Item::HouseLords,
        Item::PlanetDescriptions,
    ];

    fn name(self) -> String {
        match self {
            Item::Default => tr("Main page").into(),
            Item::BirthInfo => tr("Birth Info").into(),
            Item::Shadbala => "Shadbala".into(),
            Item::BhavaBala => "Bhava Bala".into(),
            Item::Ashtakavarga => "Ashtakavarga".into(),
            Item::Vimsopaka => "Vimsopaka Bala".into(),
            Item::Shodasa => "Shodasa Vargas".into(),
            Item::Variants => tr("Variants").into(),
            Item::Dasa(c) => trf!("{dasa} Dasa", dasa = c.title()),
            Item::Western => tr("Western chart").into(),
            Item::WesternReadings => tr("Western readings").into(),
            Item::Yogas => "Yogas".into(),
            Item::Avasthas => "Avasthas".into(),
            Item::Upagrahas => "Upagrahas".into(),
            Item::Deities => tr("Chart Deities").into(),
            Item::Sahams => "Sahams".into(),
            Item::NakshatraTable => tr("Nakshatra Table").into(),
            Item::PlanetInfo => tr("Planet Info").into(),
            Item::HouseLords => tr("House Lords").into(),
            Item::PlanetDescriptions => tr("Planet Descriptions").into(),
        }
    }

    // i18n: translated where shown.
    fn group(self) -> &'static str {
        match self {
            Item::Default | Item::BirthInfo => "Main",
            Item::Shadbala | Item::BhavaBala | Item::Ashtakavarga | Item::Vimsopaka => "Strengths",
            Item::Shodasa | Item::Variants => "Charts",
            Item::Dasa(_) => "Dashas",
            Item::Western | Item::WesternReadings => "Western",
            _ => "Tools",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Item::Default => tr("Birth Chart and Navamsha, the planet table and the running Vimshottari dasas"),
            Item::BirthInfo => tr("Birth data and the birth panchanga"),
            Item::Shadbala => tr("The Shadbala table, on a page of its own"),
            Item::BhavaBala => tr("The strength of the twelve houses"),
            Item::Ashtakavarga => tr("The bhinna and sarva ashtakavarga charts and bindus"),
            Item::Vimsopaka => tr("Vimsopaka bala in the four groups of vargas"),
            Item::Shodasa => tr("The 16 standard divisional charts, 8 to a page"),
            Item::Variants => tr("Every variant divisional chart (Iyer, Somanatha, Jagannatha…)"),
            Item::Dasa(_) => tr("Mahadasas with their antardasas, a box each"),
            Item::Western => tr("The Western wheel (as on the Western page), its aspect table and positions"),
            Item::WesternReadings => {
                tr("The readings of the Western chart's aspects (with a bi-wheel: the transits and the transiting planets' houses)")
            }
            Item::Yogas => tr("The yogas present in the rasi chart"),
            Item::Avasthas => tr("Planetary states (age, alertness, mood, activity)"),
            Item::Upagrahas => tr("The upagrahas' positions in the rasi chart"),
            Item::Deities => tr("The deities ruling each point: in the Chart Deities tool's varga, or in all of them"),
            Item::Sahams => tr("The Tajaka sahams"),
            Item::NakshatraTable => tr("Navatara and nadi nakshatras from two charts (Moon and Lagna), two to a page"),
            Item::PlanetInfo => tr("Lagna Info and every planet's Planet Info in the rasi chart"),
            Item::HouseLords => tr("The Lordship texts of the twelve house lords, in the rasi chart or the vargas chosen"),
            Item::PlanetDescriptions => {
                tr("The Descriptions of the ascendant and each planet in its house and sign, in the rasi chart or the vargas chosen")
            }
        }
    }

    fn key(self) -> String {
        match self {
            Item::Default => "main".into(),
            Item::BirthInfo => "birth".into(),
            Item::Shadbala => "shadbala".into(),
            Item::BhavaBala => "bhavabala".into(),
            Item::Ashtakavarga => "ashtakavarga".into(),
            Item::Vimsopaka => "vimsopaka".into(),
            Item::Shodasa => "shodasa".into(),
            Item::Variants => "variants".into(),
            Item::Dasa(c) => format!("dasa:{}", c.title()),
            Item::Western => "western".into(),
            Item::WesternReadings => "western_readings".into(),
            Item::Yogas => "yogas".into(),
            Item::Avasthas => "avasthas".into(),
            Item::Upagrahas => "upagrahas".into(),
            Item::Deities => "deities".into(),
            Item::Sahams => "sahams".into(),
            Item::NakshatraTable => "nakshatras".into(),
            Item::PlanetInfo => "planet_info".into(),
            Item::HouseLords => "house_lords".into(),
            Item::PlanetDescriptions => "planet_descriptions".into(),
        }
    }

    fn from_key(k: &str) -> Option<Item> {
        if let Some(title) = k.strip_prefix("dasa:") {
            return DasaChoice::all().into_iter().find(|c| c.title() == title).map(Item::Dasa);
        }
        Item::FIXED.into_iter().find(|i| i.key() == k)
    }
}

fn default_items() -> Vec<(Item, bool)> {
    let on = [Item::Default, Item::BirthInfo, Item::Shadbala, Item::Ashtakavarga, Item::Vimsopaka, Item::Shodasa];
    let mut items: Vec<(Item, bool)> = Item::FIXED.iter().map(|&i| (i, on.contains(&i))).collect();
    // The dasa after the charts.
    let at = items.iter().position(|(i, _)| *i == Item::Western).unwrap_or(items.len());
    items.insert(at, (Item::Dasa(DasaChoice::Vimshottari), true));
    items
}

/// "main,birth,-variants": the items in order, unticked ones marked "-".
fn items_to_pref(items: &[(Item, bool)]) -> String {
    items.iter().map(|(i, on)| format!("{}{}", if *on { "" } else { "-" }, i.key())).collect::<Vec<_>>().join(",")
}

/// Items from a preference; any item it lacks is added, unticked.
fn items_from_pref(v: &str) -> Vec<(Item, bool)> {
    let mut items: Vec<(Item, bool)> = Vec::new();
    for k in v.split(',').filter(|k| !k.is_empty()) {
        let (on, k) = match k.strip_prefix('-') {
            Some(k) => (false, k),
            None => (true, k),
        };
        if let Some(i) = Item::from_key(k).filter(|i| !items.iter().any(|(j, _)| j == i)) {
            items.push((i, on));
        }
    }
    // A page added since: after the one before it in the standard order.
    for (k, i) in Item::FIXED.into_iter().enumerate() {
        if !items.iter().any(|(j, _)| *j == i) {
            let after = k.checked_sub(1).and_then(|k| items.iter().position(|(j, _)| *j == Item::FIXED[k]));
            items.insert(after.map_or(items.len(), |a| a + 1), (i, false));
        }
    }
    items
}

/// File ▸ Print: what to print, and how.
pub(super) struct PrintTool {
    pub open: bool,
    /// The pages in the report's order, and whether each is printed.
    items: Vec<(Item, bool)>,
    /// The natal chart, or the tab's TP or Varshaphala chart.
    source: Source,
    /// Black and white instead of color.
    mono: bool,
    /// US Letter instead of A4.
    letter: bool,
    /// Saved selections: a name and the ticked pages in order.
    presets: Vec<(String, Vec<Item>)>,
    preset_name: String,
    /// The dasa "Add" puts in the list.
    add_dasa: DasaChoice,
    /// Open the PDF once saved (desktop).
    open_after: bool,
    /// The Nakshatra Table is counted from these (two to a page; the second optional).
    nak_from: [Option<Body>; 2],
    /// Chart Deities in every divisional chart, not only the tool's current one.
    deities_all: bool,
    /// The charts House Lords is printed for (the rasi chart by default).
    lord_vargas: Vec<u32>,
    /// The charts Planet Descriptions is printed for (the rasi chart by default).
    planet_vargas: Vec<u32>,
}

impl Default for PrintTool {
    fn default() -> Self {
        PrintTool {
            open: false,
            items: default_items(),
            source: Source::Natal,
            mono: false,
            letter: false,
            presets: Vec::new(),
            preset_name: String::new(),
            add_dasa: DasaChoice::Narayana(1),
            open_after: true,
            nak_from: [Some(Body::Planet(Planet::Moon)), Some(Body::Lagna)],
            deities_all: false,
            lord_vargas: vec![1],
            planet_vargas: vec![1],
        }
    }
}

pub(super) const PREF_PRINT_ITEMS: &str = "print_items";
pub(super) const PREF_PRINT_PRESETS: &str = "print_presets";
pub(super) const PREF_PRINT_OPTIONS: &str = "print_options";

impl PrintTool {
    pub(super) fn load(storage: Option<&dyn eframe::Storage>) -> PrintTool {
        let mut t = PrintTool::default();
        let Some(st) = storage else { return t };
        if let Some(v) = st.get_string(PREF_PRINT_ITEMS) {
            t.items = items_from_pref(&v);
        }
        if let Some(v) = st.get_string(PREF_PRINT_PRESETS) {
            t.presets = v
                .split('|')
                .filter_map(|p| {
                    let (name, items) = p.split_once('>')?;
                    let items: Vec<Item> = items.split(',').filter_map(Item::from_key).collect();
                    (!name.is_empty()).then(|| (name.to_string(), items))
                })
                .collect();
        }
        if let Some(v) = st.get_string(PREF_PRINT_OPTIONS) {
            let flags: Vec<&str> = v.split(',').collect();
            t.mono = flags.contains(&"mono");
            t.letter = flags.contains(&"letter");
            t.open_after = !flags.contains(&"no-open");
            t.deities_all = flags.contains(&"deities-all");
            // "lords:1;9;10", "planets:1;9".
            let vargas = |key: &str| {
                let v = flags.iter().find_map(|f| f.strip_prefix(key))?;
                let mut vargas: Vec<u32> =
                    v.split(';').filter_map(|n| n.parse().ok()).filter(|n| varga::VARGAS.contains(n)).collect();
                vargas.sort_by_key(|n| varga::VARGAS.iter().position(|v| v == n));
                vargas.dedup();
                (!vargas.is_empty()).then_some(vargas)
            };
            if let Some(v) = vargas("lords:") {
                t.lord_vargas = v;
            }
            if let Some(v) = vargas("planets:") {
                t.planet_vargas = v;
            }
            // "nak:Moon:Lagna", or "nak:Moon:-" for one table.
            if let Some(v) = flags.iter().find_map(|f| f.strip_prefix("nak:")) {
                let mut from =
                    v.split(':').map(|n| nak_choices().into_iter().find(|b| crate::tools::body_name(*b) == n));
                if let (Some(Some(a)), Some(b)) = (from.next(), from.next()) {
                    t.nak_from = [Some(a), b];
                }
            }
        }
        t
    }

    pub(super) fn save(&self, storage: &mut dyn eframe::Storage) {
        storage.set_string(PREF_PRINT_ITEMS, items_to_pref(&self.items));
        let presets: Vec<String> = self
            .presets
            .iter()
            .map(|(name, items)| format!("{name}>{}", items.iter().map(|i| i.key()).collect::<Vec<_>>().join(",")))
            .collect();
        storage.set_string(PREF_PRINT_PRESETS, presets.join("|"));
        let mut flags = Vec::new();
        if self.mono {
            flags.push("mono");
        }
        if self.letter {
            flags.push("letter");
        }
        if !self.open_after {
            flags.push("no-open");
        }
        if self.deities_all {
            flags.push("deities-all");
        }
        let name = |b: Option<Body>| b.map_or("-", crate::tools::body_name);
        let nak = format!("nak:{}:{}", name(self.nak_from[0]), name(self.nak_from[1]));
        flags.push(&nak);
        let list = |v: &[u32]| v.iter().map(u32::to_string).collect::<Vec<_>>().join(";");
        let lords = format!("lords:{}", list(&self.lord_vargas));
        flags.push(&lords);
        let planets = format!("planets:{}", list(&self.planet_vargas));
        flags.push(&planets);
        storage.set_string(PREF_PRINT_OPTIONS, flags.join(","));
    }

    /// Tick every page (screenshots).
    #[cfg(feature = "screenshot")]
    pub(super) fn tick_all(&mut self) {
        self.items.iter_mut().for_each(|(_, on)| *on = true);
    }

    /// Tick a preset's pages, in its order, and untick the rest.
    fn apply_preset(&mut self, items: &[Item]) {
        let mut list: Vec<(Item, bool)> = items.iter().map(|&i| (i, true)).collect();
        for (i, _) in self.items.iter().filter(|(i, _)| !matches!(i, Item::Dasa(_))) {
            if !items.contains(i) {
                list.push((*i, false));
            }
        }
        self.items = list;
    }
}

/// Draws a page's body in the given rectangle.
type DrawPage<'a> = Box<dyn Fn(&mut egui::Ui, Rect) + 'a>;

/// One page of the report: the name in its header and how to draw its body.
struct PageSpec<'a> {
    title: String,
    draw: DrawPage<'a>,
}

/// `dir/stem.pdf`, or `dir/stem (2).pdf`, `(3)`… if that is taken (the
/// automatic save on Android must not overwrite an earlier report).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn free_path(dir: &std::path::Path, stem: &str) -> std::path::PathBuf {
    let first = dir.join(format!("{stem}.pdf"));
    if !first.exists() {
        return first;
    }
    (2..).map(|n| dir.join(format!("{stem} ({n}).pdf"))).find(|p| !p.exists()).expect("a free name")
}

impl NewAstroApp {
    /// The Print window.
    pub(super) fn print_window(&mut self, ctx: &egui::Context) {
        let Some(tab) = self.tabs.get(self.current) else {
            self.print.open = false;
            return;
        };
        let (tp_year, varsha_year) = (tab.doc.tp_year, tab.doc.varsha_year);
        let mut open = self.print.open;
        let mut print = false;
        let narrow = widgets::narrow(ctx);
        // The page list gets the height the rest of the window leaves (as
        // measured last frame), so the window never runs off the screen.
        let rest_id = egui::Id::new("print_window_rest_h");
        let rest_h = ctx.data(|d| d.get_temp::<f32>(rest_id)).unwrap_or(420.0);
        let title_h = 2.0 * ctx.global_style().spacing.interact_size.y + 16.0;
        let max_h = (ctx.content_rect().height() - title_h - 40.0 - rest_h).max(90.0);
        let deity_varga = self.deity_varga();
        let t = &mut self.print;
        widgets::window(ctx, "Print").open(&mut open).resizable(false).vscroll(false).show(ctx, |ui| {
            if narrow {
                ui.set_width(ctx.content_rect().width() - 48.0);
            } else {
                ui.set_min_width(620.0);
            }
            widgets::wrapped_row(ui, |ui| {
                ui.label(tr("Chart:"));
                ui.selectable_value(&mut t.source, Source::Natal, tr("Natal"));
                ui.selectable_value(&mut t.source, Source::Tp, format!("Tithi Pravesha {tp_year}"))
                    .on_hover_text(tr("Print the TP chart of the TP year (Time ▸ TP Year)"));
                ui.selectable_value(&mut t.source, Source::Varsha, format!("Varshaphala {varsha_year}"))
                    .on_hover_text(tr("Print the Varshaphala chart of the year (Time ▸ Varshaphala Year)"));
            });
            widgets::wrapped_row(ui, |ui| {
                ui.radio_value(&mut t.mono, false, tr("Color"));
                ui.radio_value(&mut t.mono, true, tr("Black & white"));
                ui.separator();
                ui.radio_value(&mut t.letter, false, "A4");
                ui.radio_value(&mut t.letter, true, tr("Letter"));
            });
            ui.separator();
            ui.label(tr("Pages, in print order:"));
            let mut moved: Option<(usize, usize)> = None;
            let mut remove = None;
            let n = t.items.len();
            let list_top = ui.cursor().top();
            egui::ScrollArea::vertical().max_height(max_h).show(ui, |ui| {
                egui::Grid::new("print_items").num_columns(3).striped(true).spacing([12.0, 2.0]).show(ui, |ui| {
                    for (i, (item, on)) in t.items.iter_mut().enumerate() {
                        ui.checkbox(on, item.name()).on_hover_text(item.hint());
                        ui.weak(tr(item.group()));
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(i > 0, egui::Button::new("↑").small())
                                .on_hover_text(tr("Earlier"))
                                .clicked()
                            {
                                moved = Some((i, i - 1));
                            }
                            if ui
                                .add_enabled(i + 1 < n, egui::Button::new("↓").small())
                                .on_hover_text(tr("Later"))
                                .clicked()
                            {
                                moved = Some((i, i + 1));
                            }
                            if matches!(item, Item::Dasa(_))
                                && ui.small_button("✕").on_hover_text(tr("Take this dasha off the list")).clicked()
                            {
                                remove = Some(i);
                            }
                        });
                        ui.end_row();
                    }
                });
            });
            let list_h = ui.cursor().top() - list_top;
            if let Some((a, b)) = moved {
                t.items.swap(a, b);
            }
            if let Some(i) = remove {
                t.items.remove(i);
            }
            widgets::wrapped_row(ui, |ui| {
                ui.label("Dasha:");
                egui::ComboBox::from_id_salt("print_add_dasa").selected_text(t.add_dasa.title()).height(420.0).show_ui(
                    ui,
                    |ui| {
                        for c in DasaChoice::all() {
                            ui.selectable_value(&mut t.add_dasa, c, c.title());
                        }
                    },
                );
                let item = Item::Dasa(t.add_dasa);
                let listed = t.items.iter().any(|(i, _)| *i == item);
                if ui
                    .add_enabled(!listed, egui::Button::new(tr("Add")))
                    .on_hover_text(tr("Add this dasha to the pages"))
                    .clicked()
                {
                    t.items.push((item, true));
                }
            });
            widgets::wrapped_row(ui, |ui| {
                if ui.button(tr("All")).on_hover_text(tr("Tick every page")).clicked() {
                    t.items.iter_mut().for_each(|(_, on)| *on = true);
                }
                if ui.button(tr("None")).clicked() {
                    t.items.iter_mut().for_each(|(_, on)| *on = false);
                }
                if ui
                    .button(tr("Strengths"))
                    .on_hover_text(tr("Tick Shadbala, Bhava Bala, Ashtakavarga and Vimsopaka Bala"))
                    .clicked()
                {
                    t.items.iter_mut().filter(|(i, _)| i.group() == "Strengths").for_each(|(_, on)| *on = true);
                }
                if ui.button(tr("Reset")).on_hover_text(tr("The default pages and order")).clicked() {
                    t.items = default_items();
                }
            });
            ui.separator();
            widgets::wrapped_row(ui, |ui| {
                ui.label(tr("Preset:"));
                let mut load = None;
                egui::ComboBox::from_id_salt("print_presets")
                    .selected_text(if t.presets.is_empty() { tr("None saved") } else { tr("Load…") })
                    .show_ui(ui, |ui| {
                        for (k, (name, _)) in t.presets.iter().enumerate() {
                            if ui.selectable_label(false, name).clicked() {
                                load = Some(k);
                            }
                        }
                    });
                if let Some(k) = load {
                    let (name, items) = t.presets[k].clone();
                    t.apply_preset(&items);
                    t.preset_name = name;
                }
                ui.add(
                    egui::TextEdit::singleline(&mut t.preset_name).hint_text(tr("Preset name")).desired_width(150.0),
                );
                let name: String = t.preset_name.chars().filter(|c| !"|>,\n\r".contains(*c)).collect();
                let name = name.trim().to_string();
                let existing = t.presets.iter().position(|(n, _)| *n == name);
                let tip = tr("Save the ticked pages, in this order, under this name");
                if ui.add_enabled(!name.is_empty(), egui::Button::new(tr("Save"))).on_hover_text(tip).clicked() {
                    let items: Vec<Item> = t.items.iter().filter(|(_, on)| *on).map(|(i, _)| *i).collect();
                    match existing {
                        Some(k) => t.presets[k].1 = items,
                        None => t.presets.push((name.clone(), items)),
                    }
                }
                if ui.add_enabled(existing.is_some(), egui::Button::new(tr("Delete"))).clicked() {
                    if let Some(k) = existing {
                        t.presets.remove(k);
                    }
                }
            });
            // Options of the ticked pages that have any.
            let ticked = |t: &PrintTool, item: Item| t.items.iter().any(|(i, on)| *on && *i == item);
            if ticked(t, Item::NakshatraTable) {
                widgets::wrapped_row(ui, |ui| {
                    ui.label(tr("Nakshatra Table from:"));
                    let combo = |ui: &mut egui::Ui, id: &str, from: &mut Option<Body>, optional: bool| {
                        let text = from.map_or(tr("None"), |b| tr(crate::tools::body_name(b)));
                        egui::ComboBox::from_id_salt(id).selected_text(text).show_ui(ui, |ui| {
                            if optional {
                                ui.selectable_value(from, None, tr("None"));
                            }
                            for b in nak_choices() {
                                ui.selectable_value(from, Some(b), tr(crate::tools::body_name(b)));
                            }
                        });
                    };
                    combo(ui, "print_nak_a", &mut t.nak_from[0], false);
                    ui.label("and");
                    combo(ui, "print_nak_b", &mut t.nak_from[1], true);
                });
            }
            if ticked(t, Item::HouseLords) {
                varga_picker(ui, tr("House Lords in:"), "print_lord_vargas", &mut t.lord_vargas);
            }
            if ticked(t, Item::PlanetDescriptions) {
                varga_picker(ui, tr("Planet Descriptions in:"), "print_planet_vargas", &mut t.planet_vargas);
            }
            if ticked(t, Item::Deities) {
                widgets::wrapped_row(ui, |ui| {
                    ui.label(tr("Chart Deities:"));
                    let current = varga::short_name(deity_varga).replacen('D', "D-", 1);
                    ui.radio_value(&mut t.deities_all, false, trf!("{current} (the tool's chart)", current = current));
                    ui.radio_value(&mut t.deities_all, true, tr("All divisional charts"));
                });
            }
            ui.separator();
            widgets::wrapped_row(ui, |ui| {
                let any = t.items.iter().any(|(_, on)| *on);
                let label = if cfg!(target_os = "android") { tr("Save PDF") } else { tr("Print to PDF…") };
                if ui.add_enabled(any, egui::Button::new(egui::RichText::new(label).strong())).clicked() {
                    print = true;
                }
                if !cfg!(target_os = "android") {
                    ui.checkbox(&mut t.open_after, tr("Open when saved"));
                }
            });
            let rest = ui.min_rect().height() - list_h;
            if (rest - rest_h).abs() > 0.5 {
                ui.ctx().data_mut(|d| d.insert_temp(rest_id, rest));
                ui.ctx().request_repaint();
            }
        });
        self.print.open = open;
        if print {
            self.print_pdf();
        }
    }

    /// Render the report and save it (a file dialog on the desktop, the
    /// charts folder's Reports on Android).
    fn print_pdf(&mut self) {
        let source = self.print.source;
        let Some(tab) = self.tabs.get_mut(self.current) else { return };
        if tab.doc.refresh(source) != source {
            self.error = Some(trf!("The {chart} chart could not be computed.", chart = tab.doc.source_note(source)));
            return;
        }
        if self.print.items.iter().any(|(i, on)| *on && matches!(i, Item::Western | Item::WesternReadings)) {
            self.refresh_outer();
        }
        let Some(tab) = self.tabs.get(self.current) else { return };
        let mut name = tab.doc.display_name();
        if source != Source::Natal {
            name = format!("{name} - {}", tab.doc.source_note(source));
        }
        let stem = name.replace(['/', '\\', ':'], "-");
        #[cfg(not(target_os = "android"))]
        let path = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).set_file_name(format!("{stem}.pdf")).save_file();
        #[cfg(target_os = "android")]
        let path = crate::platform::charts_dir().map(|d| d.join("Reports")).and_then(|d| {
            std::fs::create_dir_all(&d).ok()?;
            Some(free_path(&d, &stem))
        });
        let Some(path) = path else { return };
        let bytes = self.render_pdf(&name);
        match std::fs::write(&path, bytes) {
            Ok(()) => {
                if cfg!(target_os = "android") {
                    self.message = Some(trf!("Saved {path}", path = path.display()));
                } else if self.print.open_after {
                    open_file(&path);
                }
            }
            Err(e) => self.error = Some(trf!("Could not save {path}: {e}", path = path.display(), e = e)),
        }
    }

    /// The report as a PDF file. `title` names the document.
    fn render_pdf(&self, title: &str) -> Vec<u8> {
        let paper = if self.print.letter { Vec2::new(612.0, 792.0) } else { Vec2::new(595.28, 841.89) };
        let screen = Rect::from_min_size(Pos2::ZERO, paper * SCALE);
        let fonts = theme::font_definitions();
        let shapes = theme::with_light(|| {
            let ctx = egui::Context::default();
            ctx.set_fonts(fonts.clone());
            ctx.set_theme(egui::Theme::Light);
            let input = || {
                let mut raw =
                    egui::RawInput { screen_rect: Some(screen), max_texture_side: Some(8192), ..Default::default() };
                if let Some(v) = raw.viewports.get_mut(&egui::ViewportId::ROOT) {
                    v.native_pixels_per_point = Some(2.0);
                }
                raw
            };
            // A pass's shapes (its font texture updates are not wanted).
            let pass = |f: &mut dyn FnMut(&mut egui::Ui)| {
                let mut out = ctx.run_ui(input(), f);
                out.textures_delta.clear();
                out.shapes
            };
            // The first pass loads the fonts.
            pass(&mut |_| {});
            let frame = page_frame(screen);
            let mut pages: Vec<PageSpec> = Vec::new();
            pass(&mut |ui| pages = self.build_pages(ui, frame.body));
            let header = self.header_text();
            let printed = printed_date();
            let total = pages.len();
            pages
                .iter()
                .enumerate()
                .map(|(i, page)| {
                    pass(&mut |ui| {
                        draw_frame(ui, &frame, &header, &page.title, i + 1, total, &printed);
                        (page.draw)(ui, frame.body);
                    })
                })
                .collect::<Vec<_>>()
        });
        let doc = crate::pdf::Document {
            size: paper,
            scale: SCALE,
            grayscale: self.print.mono,
            title: title.to_string(),
            producer: format!("NewAstro {}", env!("CARGO_PKG_VERSION")),
            fonts: &fonts,
        };
        crate::pdf::write(&doc, &shapes)
    }

    /// "Tony Blair  6 May 1953  06:10:00  Edinburgh,UK", as under the tab bar.
    fn header_text(&self) -> String {
        let Some(tab) = self.tabs.get(self.current) else { return String::new() };
        let b = &tab.doc.chart.birth;
        format!("{}  {}  {}  {}", tab.doc.display_name(), b.datetime.fmt_date_title(), b.datetime.fmt_hms(), b.place())
    }

    /// The pages of the ticked items, in order.
    fn build_pages<'a>(&'a self, ui: &egui::Ui, body: Rect) -> Vec<PageSpec<'a>> {
        let Some(tab) = self.tabs.get(self.current) else { return Vec::new() };
        let source = self.print.source;
        let note = tab.doc.source_note(source);
        let titled = |t: &str| if note.is_empty() { t.to_string() } else { format!("{t} · {note}") };
        let mut pages = Vec::new();
        for (item, _) in self.print.items.iter().filter(|(_, on)| *on) {
            let title = titled(&item.name());
            match *item {
                Item::Default => pages.push(self.main_page(tab, source, title)),
                Item::BirthInfo => pages.extend(flow_pages(ui, body, &title, self.birth_blocks(tab, source))),
                Item::Shadbala => pages.extend(flow_pages(ui, body, &title, shadbala_blocks(tab.doc.of(source)))),
                Item::BhavaBala => pages.extend(flow_pages(ui, body, &title, bhavabala_blocks(tab.doc.of(source)))),
                Item::Ashtakavarga => {
                    pages.push(ashtakavarga_page(&tab.doc.of(source).chart, title, self.prefs.chart_layout))
                }
                Item::Vimsopaka => {
                    pages.extend(flow_pages(ui, body, &title, vimsopaka_blocks(&tab.doc.of(source).chart)))
                }
                Item::Shodasa => pages.extend(self.chart_pages(tab, source, &SHODASA, &title)),
                Item::Variants => {
                    let variants: Vec<u32> = varga::VARGAS.into_iter().filter(|&n| varga::base_of(n) != n).collect();
                    pages.extend(self.chart_pages(tab, source, &variants, &title));
                }
                Item::Dasa(choice) => pages.extend(self.dasa_pages(tab, source, choice, &title)),
                Item::Western => pages.extend(self.western_pages(ui, body)),
                Item::WesternReadings => pages.extend(flow_pages(ui, body, &title, self.western_reading_blocks())),
                Item::Yogas => {
                    let chart = &tab.doc.of(source).chart;
                    pages.extend(flow_pages(ui, body, &title, yoga_blocks(chart)));
                }
                Item::Avasthas => pages.extend(flow_pages(ui, body, &title, avastha_blocks(&tab.doc.of(source).chart))),
                Item::Upagrahas => {
                    pages.extend(flow_pages(ui, body, &title, upagraha_blocks(&tab.doc.of(source).chart)))
                }
                Item::Deities => {
                    let chart = &tab.doc.of(source).chart;
                    let blocks = if self.print.deities_all {
                        all_deity_blocks(chart)
                    } else {
                        deity_blocks(chart, self.deity_varga())
                    };
                    pages.extend(flow_pages(ui, body, &title, blocks));
                }
                Item::Sahams => pages.extend(flow_pages(ui, body, &title, saham_blocks(&tab.doc.of(source).chart))),
                Item::NakshatraTable => {
                    let chart = &tab.doc.of(source).chart;
                    let mut blocks = Vec::new();
                    for from in self.print.nak_from.into_iter().flatten() {
                        blocks.extend(nakshatra_blocks(chart, from));
                    }
                    pages.extend(flow_pages(ui, body, &title, blocks));
                }
                Item::PlanetInfo => {
                    let doc = tab.doc.of(source);
                    let info = crate::planet_info::InfoChart {
                        chart: &doc.chart,
                        shadbala: &doc.shadbala,
                        karakas: if self.prefs.karakas8 { &doc.karakas8 } else { &doc.karakas7 },
                        note: tab.doc.source_note(source),
                    };
                    let shown = |p: &Planet| self.prefs.show_outer || !p.is_outer();
                    let planets: Vec<Planet> = Planet::ALL.into_iter().filter(shown).collect();
                    pages.extend(flow_pages(ui, body, &title, planet_info_blocks(&info, &planets, source)));
                }
                Item::HouseLords => {
                    let chart = &tab.doc.of(source).chart;
                    for &n in &self.print.lord_vargas {
                        let page_title =
                            if n == 1 { title.clone() } else { format!("{title} · {}", varga::short_name(n)) };
                        pages.extend(flow_pages(ui, body, &page_title, house_lord_blocks(chart, n)));
                    }
                }
                Item::PlanetDescriptions => {
                    let chart = &tab.doc.of(source).chart;
                    let shown = |p: &Planet| self.prefs.show_outer || !p.is_outer();
                    let planets: Vec<Planet> = Planet::ALL.into_iter().filter(shown).collect();
                    for &n in &self.print.planet_vargas {
                        let page_title =
                            if n == 1 { title.clone() } else { format!("{title} · {}", varga::short_name(n)) };
                        pages.extend(flow_pages(ui, body, &page_title, planet_description_blocks(chart, n, &planets)));
                    }
                }
            }
        }
        pages
    }

    /// Chart options for a printed chart: the View menu's toggles, nothing
    /// highlighted or rotated.
    fn print_options(&self, n: u32, style: ChartStyle, source: Source) -> ChartOptions {
        ChartOptions {
            show_outer: self.prefs.show_outer,
            show_arudhas: self.prefs.show_arudhas,
            tp: source == Source::Tp,
            varsha: source == Source::Varsha,
            ..ChartOptions::new(n, style)
        }
    }

    /// A chart in a panel, its title as on screen.
    fn draw_chart(&self, ui: &mut egui::Ui, rect: Rect, tab: &Tab, source: Source, opts: &ChartOptions) {
        let doc = tab.doc.of(source);
        let mut title = varga_label(opts.varga);
        if source != Source::Natal {
            title = format!("{title} · {}", tab.doc.source_note(source));
        }
        let resp = widgets::panel(ui, rect, &format!("print_chart{}", opts.varga), &title, &[]);
        let layout = self.prefs.chart_layout;
        let center = if opts.show_birth_data && layout == chart_view::Layout::South {
            let name = match source {
                Source::Natal => doc.display_name(),
                Source::Tp => format!("{} – TP {}", doc.display_name(), tab.doc.tp_year),
                Source::Varsha => format!("{} – Varsha {}", doc.display_name(), tab.doc.varsha_year),
            };
            panels::chart_center(doc, name)
        } else {
            Vec::new()
        };
        let karakas = if self.prefs.karakas8 { &doc.karakas8 } else { &doc.karakas7 };
        let muntha = (source == Source::Varsha).then(|| tab.doc.muntha());
        chart_view::draw(ui, resp.body, &doc.chart, opts, karakas, &center, layout, muntha);
    }

    /// The main page: Birth Chart and Navamsha side by side, the table, and
    /// the running Vimshottari mahadasa with the next two.
    fn main_page<'a>(&'a self, tab: &'a Tab, source: Source, title: String) -> PageSpec<'a> {
        let draw = move |ui: &mut egui::Ui, body: Rect| {
            let w = (body.width() - GAP) / 2.0;
            let chart_h = w + widgets::HEADER_H + 6.0;
            for (k, n) in [1, 9].into_iter().enumerate() {
                let rect = Rect::from_min_size(body.min + Vec2::new(k as f32 * (w + GAP), 0.0), Vec2::new(w, chart_h));
                self.draw_chart(ui, rect, tab, source, &self.print_options(n, ChartStyle::Detailed, source));
            }
            // The table, a line per body (and its header).
            let doc = tab.doc.of(source);
            let data = TableData {
                chart: &doc.chart,
                karakas: if self.prefs.karakas8 { &doc.karakas8 } else { &doc.karakas7 },
                av: &doc.av,
                shadbala: &doc.shadbala,
                show_outer: self.prefs.show_outer,
            };
            let lines = if self.prefs.show_outer { 14.0 } else { 11.0 };
            let table_top = body.top() + chart_h + GAP;
            let table = Rect::from_min_size(Pos2::new(body.left(), table_top), Vec2::new(body.width(), lines * 25.0));
            crate::table::draw(ui, table, &data, &self.table_opts);
            // The running Vimshottari periods.
            let top = table.bottom() + GAP;
            let rest = Rect::from_min_max(Pos2::new(body.left(), top), body.max);
            let annual = annual_for(tab, source, DasaChoice::Vimshottari);
            let sys = DasaChoice::Vimshottari.build_for(&tab.doc.chart, annual);
            let now = jyotish::time::now_jd_ut();
            let running = sys.running(now, 3);
            let mds = sys.mahadasas();
            let first = running.first().and_then(|md| mds.iter().position(|p| p.start == md.start)).unwrap_or(0);
            let p = ui.painter();
            let mut caption = String::from(tr("Vimshottari dasa"));
            if !running.is_empty() {
                let chain: Vec<&str> = running.iter().map(|p| p.lord().label()).collect();
                let off = tab.doc.chart.birth.utc_offset();
                let end = running.last().map_or(now, |p| p.end);
                caption = trf!(
                    "{caption} · now running {dasa} (until {date})",
                    caption = caption,
                    dasa = chain.join("/"),
                    date = dasa_date(end, off)
                );
            }
            let r = p.text(rest.left_top(), Align2::LEFT_TOP, caption, theme::serif(HEADING * 0.9), theme::pal().text);
            let boxes = Rect::from_min_max(Pos2::new(rest.left(), r.bottom() + 8.0), rest.max);
            let bw = (boxes.width() - 2.0 * GAP) / 3.0;
            let periods: Vec<&Period> = mds.iter().skip(first).take(3).collect();
            let rows: Vec<Vec<BoxRow>> = periods.iter().map(|md| sub_rows(&*sys, md, &tab.doc.chart, now)).collect();
            let size = box_text_size(ui, &rows, bw);
            for (k, md) in periods.iter().enumerate() {
                let rect = Rect::from_min_size(
                    Pos2::new(boxes.left() + k as f32 * (bw + GAP), boxes.top()),
                    Vec2::new(bw, boxes.height()),
                );
                dasa_box(ui, rect, &md_title(md, &tab.doc.chart, annual), &rows[k], size);
            }
        };
        PageSpec { title, draw: Box::new(draw) }
    }

    /// Divisional charts, 8 to a page (two columns of four).
    fn chart_pages<'a>(&'a self, tab: &'a Tab, source: Source, vargas: &[u32], title: &str) -> Vec<PageSpec<'a>> {
        vargas
            .chunks(8)
            .map(|chunk| {
                let chunk = chunk.to_vec();
                let draw = move |ui: &mut egui::Ui, body: Rect| {
                    let cell = Vec2::new((body.width() - GAP) / 2.0, (body.height() - 3.0 * GAP) / 4.0);
                    // As square as the cell allows (a little wider than tall).
                    let side = (cell.y - widgets::HEADER_H - 6.0).min(cell.x);
                    let w = (side * 1.25).min(cell.x);
                    for (i, &n) in chunk.iter().enumerate() {
                        let (row, col) = ((i / 2) as f32, (i % 2) as f32);
                        let min = body.min + Vec2::new(col * (cell.x + GAP) + (cell.x - w) / 2.0, row * (cell.y + GAP));
                        let rect = Rect::from_min_size(min, Vec2::new(w, cell.y));
                        self.draw_chart(ui, rect, tab, source, &self.print_options(n, ChartStyle::Compact, source));
                    }
                };
                PageSpec { title: title.to_string(), draw: Box::new(draw) as DrawPage }
            })
            .collect()
    }

    /// A dasa's mahadasas, each a box of its antardasas, twelve to a page
    /// (four across, three down).
    fn dasa_pages<'a>(&'a self, tab: &'a Tab, source: Source, choice: DasaChoice, title: &str) -> Vec<PageSpec<'a>> {
        let annual = annual_for(tab, source, choice);
        let natal = &tab.doc.chart;
        let sys: Rc<dyn jyotish::dasa::DasaSystem> = Rc::from(choice.build_for(natal, annual));
        let until = crate::dasa_view::copy_until(natal, annual, None);
        let mds: Vec<Period> = sys.mahadasas().into_iter().filter(|p| p.start < until).collect();
        let now = jyotish::time::now_jd_ut();
        let off = natal.birth.utc_offset();
        let zone = jyotish::time::fmt_offset(off);
        let caption = trf!(
            "{dasa} · mahadasas and antardasas from their start, local time of birth (UTC {zone})",
            dasa = choice.title(),
            zone = format!("{}{zone}", if off > 0.0 { "+" } else { "" })
        );
        let boxes: Vec<(String, Vec<BoxRow>)> =
            mds.iter().map(|md| (md_title(md, natal, annual), sub_rows(&*sys, md, natal, now))).collect();
        let boxes = Rc::new(boxes);
        let count = boxes.len();
        (0..count.div_ceil(12))
            .map(|page| {
                let boxes = boxes.clone();
                let caption = caption.clone();
                let draw = move |ui: &mut egui::Ui, body: Rect| {
                    let p = ui.painter();
                    let r = p.text(body.left_top(), Align2::LEFT_TOP, &caption, theme::serif(NOTE), theme::pal().text);
                    let area = Rect::from_min_max(Pos2::new(body.left(), r.bottom() + 10.0), body.max);
                    let bw = (area.width() - 3.0 * GAP) / 4.0;
                    let rows: Vec<Vec<BoxRow>> = boxes.iter().map(|b| b.1.clone()).collect();
                    let size = box_text_size(ui, &rows, bw);
                    // As tall as the longest list needs, up to a third of the page.
                    let most = rows.iter().map(Vec::len).max().unwrap_or(1) as f32;
                    let bh = ((area.height() - 2.0 * GAP) / 3.0).min(size * (2.6 + 1.6 * most));
                    for (i, (title, rows)) in boxes.iter().skip(page * 12).take(12).enumerate() {
                        let (row, col) = ((i / 4) as f32, (i % 4) as f32);
                        let rect = Rect::from_min_size(
                            area.min + Vec2::new(col * (bw + GAP), row * (bh + GAP)),
                            Vec2::new(bw, bh),
                        );
                        dasa_box(ui, rect, title, rows, size);
                    }
                };
                PageSpec { title: title.to_string(), draw: Box::new(draw) as DrawPage }
            })
            .collect()
    }

    /// The Western wheel as the Western page shows it (with the bi-wheel's
    /// outer chart), its aspect table, and the points' positions.
    fn western_pages<'a>(&'a self, ui: &egui::Ui, body: Rect) -> Vec<PageSpec<'a>> {
        let Some((inner, outer)) = self.western_skies() else { return Vec::new() };
        let houses = jw::houses(inner.chart, self.prefs.house_system);
        let (aspects, rows, cols) = self.western_aspects();
        let mut wheel_title = trf!("Western · {system}", system = tr(houses.system.name()));
        if outer.is_some() {
            wheel_title = trf!("{wheel_title} · bi-wheel", wheel_title = wheel_title);
        }
        let blocks = self.western_birth_blocks();
        let mut info = vec![(
            format!("{} · {}", self.header_name(), self.western_inner_kind()),
            western::info_rows(&inner, &houses),
        )];
        if let Some(o) = &outer {
            info.push((tr("Outer wheel (in the inner wheel's houses)").to_string(), western::info_rows(o, &houses)));
        }
        let aspects = Rc::new(aspects);
        let (inner, outer, houses) = (Rc::new(inner), Rc::new(outer), Rc::new(houses));
        let mut pages = Vec::new();
        {
            let (aspects, inner, outer, houses) = (aspects.clone(), inner.clone(), outer.clone(), houses.clone());
            let title = wheel_title.clone();
            pages.push(PageSpec {
                title: tr("Western chart").into(),
                draw: Box::new(move |ui: &mut egui::Ui, body: Rect| {
                    let side = body.width().min(body.height() * 0.75 - widgets::HEADER_H);
                    let wheel = Rect::from_min_size(
                        Pos2::new(body.center().x - side / 2.0, body.top()),
                        Vec2::new(side, side + widgets::HEADER_H + 6.0),
                    );
                    let resp = widgets::panel(ui, wheel, "print_wheel", &title, &[]);
                    western_view::draw_wheel(ui, resp.body, &inner, &houses, outer.as_ref().as_ref(), &aspects, None);
                    let data = Rect::from_min_max(Pos2::new(body.left(), wheel.bottom() + GAP), body.max);
                    let resp = widgets::panel(ui, data, "print_birth", tr("Birth data"), &[]);
                    western_view::draw_birth_blocks(ui, resp.body, &blocks);
                }),
            });
        }
        {
            let aspects = aspects.clone();
            pages.push(PageSpec {
                title: tr("Western aspects").into(),
                draw: Box::new(move |ui: &mut egui::Ui, body: Rect| {
                    let side = body.width().min(body.height() - widgets::HEADER_H - 6.0);
                    let rect = Rect::from_min_size(body.min, Vec2::new(side, side + widgets::HEADER_H + 6.0));
                    let title = if cols.is_some() {
                        tr("Aspects (inner × outer), with orbs")
                    } else {
                        tr("Aspects, with orbs")
                    };
                    let resp = widgets::panel(ui, rect, "print_aspects", title, &[]);
                    western_view::draw_aspect_grid(ui, resp.body, &aspects, &rows, cols.as_deref(), None, true);
                }),
            });
        }
        let mut blocks = Vec::new();
        for (title, rows) in info {
            blocks.push(heading(title));
            blocks.push(Block::Table(Table {
                cols: vec![
                    Col::new(tr("Point")),
                    Col::new(tr("Position")),
                    Col::new(tr("Sign")),
                    Col::new(tr("House")),
                ],
                rows: rows
                    .iter()
                    .map(|r| {
                        Row::plain(vec![
                            Cell::colored(
                                format!("{} {}", western_view::point_glyph(r.point), tr(r.point.name())),
                                western_view::point_color(r.point),
                            ),
                            Cell::new(&r.degree),
                            Cell::new(format!("{} {}", r.sign.glyph(), tr(r.sign.name()))),
                            Cell::new(r.house.to_string()),
                        ])
                    })
                    .collect(),
                min_share: 0.6,
                size: BODY,
            }));
        }
        pages.extend(flow_pages(ui, body, tr("Western positions"), blocks));
        pages
    }

    /// The readings of the Western chart's aspects, tightest orb first; with
    /// a bi-wheel the transits, then the transiting planets' houses.
    fn western_reading_blocks(&self) -> Vec<Block> {
        let Some(view) = self.readings_view_of(western::Readings::Transits) else { return Vec::new() };
        let mut blocks = vec![Block::Note(
            if view.bi {
                tr("The outer chart's planets in aspect to the inner chart, tightest orb first, then the transiting \
                 planets in the natal houses.")
            } else {
                tr("The chart's aspects, tightest orb first.")
            }
            .into(),
        )];
        let add = |rows: &[western::ReadingRow], blocks: &mut Vec<Block>| {
            let mut missing = Vec::new();
            for r in rows {
                match r.reading {
                    Some(reading) => {
                        blocks.push(Block::Heading(r.label.clone(), theme::pal().header_border));
                        blocks.extend(reading.text.split("\n\n").map(|p| Block::Text(p.to_string())));
                        if let Some(k) = &reading.keywords {
                            blocks.push(Block::Note(trf!("Keywords: {k}", k = k)));
                        }
                    }
                    None => missing.push(r.label.clone()),
                }
            }
            if !missing.is_empty() {
                blocks.push(heading(tr("Without a reading")));
                blocks.push(Block::Note(missing.join("\n")));
            }
        };
        add(&view.rows, &mut blocks);
        if !view.houses.is_empty() {
            blocks.push(heading(tr("Transiting planets in the natal houses")));
            add(&view.houses, &mut blocks);
        }
        blocks
    }

    /// The Chart Deities tool's varga (D-9 if it has none).
    fn deity_varga(&self) -> u32 {
        if jyotish::deities::VARGAS.contains(&self.deities.varga) {
            self.deities.varga
        } else {
            9
        }
    }

    fn header_name(&self) -> String {
        self.tabs.get(self.current).map(|t| t.doc.display_name()).unwrap_or_default()
    }

    /// Birth data and the birth panchanga.
    fn birth_blocks(&self, tab: &Tab, source: Source) -> Vec<Block> {
        let doc = tab.doc.of(source);
        let chart = &doc.chart;
        let b = &chart.birth;
        let off = b.utc_offset();
        let mut rows = vec![
            (tr("Name"), doc.display_name()),
            (tr("Date"), b.datetime.fmt_dmy_weekday()),
            (tr("Time"), b.datetime.fmt_hms()),
            (tr("Time zone"), trf!("{zone} (DST {dst})", zone = fmt_offset(b.tz_hours), dst = fmt_offset(b.dst_hours))),
            (tr("Place"), b.place()),
            (tr("Latitude"), b.fmt_latitude()),
            (tr("Longitude"), b.fmt_longitude()),
            ("Ayanamsa", format!("{} ({})", jyotish::fmt_dms(chart.ayanamsa), chart.settings.ayanamsa.label())),
        ];
        if source != Source::Natal {
            let d = DateTime::from_jd_ut(chart.jd_ut, off);
            rows.insert(
                0,
                (tr("Chart"), format!("{} · {} {}", tab.doc.source_note(source), d.fmt_dmy_weekday(), d.fmt_hms())),
            );
        }
        let table = |rows: Vec<(String, String)>| {
            Block::Table(Table {
                cols: vec![Col::new(""), Col::wrapped("")],
                rows: rows
                    .into_iter()
                    .map(|(l, v)| match (l.is_empty(), v.is_empty()) {
                        // A blank line between groups.
                        (true, true) => Row { cells: Vec::new(), strong: true },
                        _ => Row::plain(vec![Cell::new(l), Cell::new(v)]),
                    })
                    .collect(),
                min_share: 0.6,
                size: BODY,
            })
        };
        let mut blocks = vec![
            heading(tr("Birth data")),
            table(rows.into_iter().map(|(l, v)| (l.to_string(), v)).collect()),
            heading(tr("Birth panchanga")),
        ];
        match jyotish::panchanga::panchanga(chart) {
            Ok(p) => {
                let lines = crate::tools::panchanga_lines(chart, &p);
                blocks.push(table(lines.into_iter().map(|(l, v)| (l.trim_start().to_string(), v)).collect()));
            }
            Err(e) => blocks.push(Block::Note(e)),
        }
        blocks
    }
}

/// The chart a dasa runs on, as a dasa panel would take it.
fn annual_for(tab: &Tab, source: Source, choice: DasaChoice) -> Annual<'_> {
    match source {
        Source::Tp => Annual::Tp(&tab.doc.of(Source::Tp).chart),
        Source::Varsha => Annual::Varsha { chart: &tab.doc.of(Source::Varsha).chart, year: tab.doc.varsha_year },
        Source::Natal => match tab.doc.compress_years {
            Some(years) if choice != DasaChoice::Patyayini => Annual::Compressed { years },
            _ => Annual::Natal,
        },
    }
}

/// "06/05/1953 06:10", to the nearest minute.
fn dasa_date(jd: f64, off: f64) -> String {
    let jd = (jd * 1440.0).round() / 1440.0 + 0.1 / 86400.0;
    let d = DateTime::from_jd_ut(jd, off);
    format!("{:02}/{:02}/{:04} {:02}:{:02}", d.day, d.month, d.year, d.hour, d.minute)
}

/// A row of a dasa box: the period's lords, its start, its lord's color
/// and whether it is running now.
#[derive(Clone)]
struct BoxRow {
    label: String,
    date: String,
    color: Color32,
    now: bool,
}

fn lord_color(l: DasaLord) -> Color32 {
    match l {
        DasaLord::Planet(p) => theme::planet_color(p),
        DasaLord::Rasi(_) => theme::pal().text,
        DasaLord::Lagna => theme::pal().lagna,
    }
}

/// The antardasas of `md`.
fn sub_rows(sys: &dyn jyotish::dasa::DasaSystem, md: &Period, natal: &Chart, now: f64) -> Vec<BoxRow> {
    let off = natal.birth.utc_offset();
    sys.subdivide(md)
        .iter()
        .map(|p| BoxRow {
            label: p.path.iter().map(|l| l.label()).collect::<Vec<_>>().join("/"),
            date: dasa_date(p.start, off),
            color: lord_color(p.lord()),
            now: p.contains(now),
        })
        .collect()
}

/// "Mercury Mahadasa (35y 2m)": the age only for the natal dasas.
fn md_title(md: &Period, natal: &Chart, annual: Annual) -> String {
    let name = crate::dasa_view::lord_name(md.lord());
    match annual {
        Annual::Natal => match crate::dasa_view::age_text(natal.jd_ut, md.start) {
            Some(age) => trf!("{name} Mahadasa ({age})", name = name, age = age),
            None => trf!("{name} Mahadasa", name = name),
        },
        _ => trf!("{name} Mahadasa", name = name),
    }
}

/// A text size at which every box's widest row fits `width`.
fn box_text_size(ui: &egui::Ui, boxes: &[Vec<BoxRow>], width: f32) -> f32 {
    let p = ui.painter();
    let w = |t: &str| p.layout_no_wrap(t.to_string(), theme::serif(BODY), Color32::BLACK).size().x;
    let widest = boxes.iter().flatten().map(|r| w(&r.label) + w(&r.date)).fold(0.0, f32::max);
    let room = width - 28.0 - BODY;
    if widest > room {
        (BODY * room / widest).max(8.0)
    } else {
        BODY
    }
}

/// A mahadasa's box: its title, then a row per antardasa (the running one
/// highlighted).
fn dasa_box(ui: &egui::Ui, rect: Rect, title: &str, rows: &[BoxRow], size: f32) {
    let pal = theme::pal();
    let p = ui.painter_at(rect.expand(3.0));
    let radius = CornerRadius::same(12);
    p.rect_filled(rect, radius, pal.header_fill);
    p.rect_stroke(rect, radius, Stroke::new(2.0, pal.header_border), StrokeKind::Inside);
    let mut ts = size * 1.05;
    let tw = p.layout_no_wrap(title.to_string(), theme::serif(ts), pal.text).size().x;
    if tw > rect.width() - 16.0 {
        ts *= (rect.width() - 16.0) / tw;
    }
    let r = p.text(
        Pos2::new(rect.center().x, rect.top() + size * 0.4),
        Align2::CENTER_TOP,
        title,
        theme::serif(ts),
        pal.text,
    );
    let underline = r.bottom() - theme::descent_slack(ts);
    p.line_segment([Pos2::new(r.left(), underline), Pos2::new(r.right(), underline)], Stroke::new(1.0, pal.text));
    let top = r.bottom() + size * 0.2;
    let row_h = ((rect.bottom() - size * 0.4 - top) / rows.len().max(1) as f32).min(size * 1.6);
    let font = theme::serif(size);
    for (i, row) in rows.iter().enumerate() {
        let y = top + i as f32 * row_h;
        let band = Rect::from_min_size(Pos2::new(rect.left() + 6.0, y), Vec2::new(rect.width() - 12.0, row_h));
        if row.now {
            p.rect_filled(band, CornerRadius::same(4), pal.highlight);
        }
        p.text(
            Pos2::new(rect.left() + 14.0, band.center().y),
            Align2::LEFT_CENTER,
            &row.label,
            font.clone(),
            row.color,
        );
        p.text(
            Pos2::new(rect.right() - 14.0, band.center().y),
            Align2::RIGHT_CENTER,
            &row.date,
            font.clone(),
            pal.text,
        );
    }
}

/// The Ashtakavarga grids (as in the tool) and every bindu in a table.
fn ashtakavarga_page<'a>(chart: &'a Chart, title: String, layout: chart_view::Layout) -> PageSpec<'a> {
    let draw = move |ui: &mut egui::Ui, body: Rect| {
        use jyotish::ashtakavarga::Ashtakavarga;
        let lagna = chart.varga_rasi(Body::Lagna, 1);
        let av = Ashtakavarga::compute(|p| chart.rasi(p), lagna);
        let pal = theme::pal();
        let p = ui.painter();
        let caption = match layout {
            chart_view::Layout::South => trf!(
                "Bhinna ashtakavarga (BAV) with reference to {sign}; positions highlighted, totals in the centre.",
                sign = tr(lagna.name())
            ),
            chart_view::Layout::North => crate::tools::north_bindus_note(lagna, 1),
        };
        let r = p.text(body.left_top(), Align2::LEFT_TOP, caption, theme::serif(NOTE), pal.text);
        let grids = crate::tools::bindu_charts(&av, |b| chart.varga_rasi(b, 1));
        let top = r.bottom() + 12.0;
        let size = ((body.width() - 2.0 * GAP) / 3.0).min((body.height() * 0.68 - (top - body.top())) / 3.0);
        let left = body.center().x - (3.0 * size + 2.0 * GAP) / 2.0;
        for (i, bindus) in grids.iter().enumerate() {
            let (row, col) = ((i / 3) as f32, (i % 3) as f32);
            let rect =
                Rect::from_min_size(Pos2::new(left + col * (size + GAP), top + row * (size + GAP)), Vec2::splat(size));
            crate::tools::draw_bindus(ui, rect, bindus, layout, lagna);
        }
        // Bindus per sign.
        let mut cols = vec![Col::new("")];
        cols.extend(jyotish::Rasi::ALL.iter().map(|r| Col::new(r.abbr())));
        cols.push(Col::new(tr("Total")));
        let line = |label: &str, color: Color32, v: &[u8; 12], strong: bool| {
            let mut cells = vec![Cell::colored(label, color)];
            cells.extend(v.iter().map(|b| Cell::new(b.to_string())));
            cells.push(Cell::new(v.iter().map(|&b| b as u32).sum::<u32>().to_string()));
            Row { cells, strong }
        };
        let mut rows: Vec<Row> = Planet::SEVEN
            .iter()
            .map(|&pl| line(pl.abbr(), theme::planet_color(pl), &av.bav[pl.idx()], false))
            .collect();
        rows.push(line("As", pal.lagna, &av.lagna_bav, false));
        rows.push(line("SAV", pal.text, &av.sav, true));
        let table = Table { cols, rows, min_share: 0.0, size: BODY };
        let y = top + 3.0 * size + 2.0 * GAP + GAP;
        let l = layout_table(ui, &table, body.width());
        draw_table(ui, Pos2::new(body.left(), y), &table, &l, 0..table.rows.len());
    };
    PageSpec { title, draw: Box::new(draw) }
}

fn shadbala_blocks(doc: &Doc) -> Vec<Block> {
    let mut cols = vec![Col::new("")];
    cols.extend(Planet::SEVEN.iter().map(|p| Col { color: Some(theme::planet_color(*p)), ..Col::new(p.abbr()) }));
    let rows = crate::tools::shadbala_rows(&doc.shadbala)
        .into_iter()
        .map(|(name, strong, values)| {
            let mut cells = vec![Cell::new(name)];
            cells.extend(values.into_iter().map(Cell::new));
            Row { cells, strong }
        })
        .collect();
    vec![
        Block::Note(crate::tools::shadbala_note(&doc.shadbala).into()),
        Block::Table(Table { cols, rows, min_share: 0.0, size: BODY }),
    ]
}

fn bhavabala_blocks(doc: &Doc) -> Vec<Block> {
    let mut cols = vec![Col::new("")];
    cols.extend((1..=12).map(|h| Col::new(crate::chart_view::house_ordinal(h))));
    let rows = crate::tools::bhavabala_rows(&doc.chart, &doc.shadbala)
        .into_iter()
        .map(|(name, strong, values)| {
            let mut cells = vec![Cell::new(name)];
            cells.extend(values.into_iter().map(Cell::new));
            Row { cells, strong }
        })
        .collect();
    vec![
        Block::Note(crate::tools::bhavabala_note(&doc.shadbala).into()),
        Block::Table(Table { cols, rows, min_share: 0.0, size: BODY }),
    ]
}

fn vimsopaka_blocks(chart: &Chart) -> Vec<Block> {
    use jyotish::vimsopaka::{vimsopaka, VargaGroup};
    const GROUPS: [(VargaGroup, &str); 4] = [
        (VargaGroup::Dasavarga, "Dasa Varga (10)"),
        (VargaGroup::Shodasavarga, "Shodasa Varga (16)"),
        (VargaGroup::Saptavarga, "Sapta Varga (7)"),
        (VargaGroup::Shadvarga, "Shad Varga (6)"),
    ];
    let mut cols = vec![Col::new(tr("Planet"))];
    cols.extend(GROUPS.iter().map(|(_, n)| Col::new(*n)));
    let rows = Planet::GRAHAS
        .iter()
        .map(|&p| {
            let mut cells = vec![Cell::colored(tr(p.name()), theme::planet_color(p))];
            cells.extend(GROUPS.iter().map(|(g, _)| {
                let v = vimsopaka(chart, p, *g);
                let r = crate::tools::round_half_up;
                Cell::new(format!("{}  ({}%)", r(v, 2), r(v * 5.0, 2)))
            }));
            Row::plain(cells)
        })
        .collect();
    vec![
        Block::Note(tr("Strength out of 20 from the planet's dignity in each group of divisional charts.").into()),
        Block::Table(Table { cols, rows, min_share: 0.0, size: BODY }),
        Block::Note(
            tr("Own sign 20; otherwise by compound relationship with the sign lord within each varga (18/15/10/7/5).")
                .into(),
        ),
    ]
}

fn yoga_blocks(chart: &Chart) -> Vec<Block> {
    let yogas = jyotish::yogas::yogas(chart, 1);
    if yogas.is_empty() {
        return vec![Block::Note(tr("No yogas in this chart.").into())];
    }
    let rows = yogas
        .iter()
        .map(|y| {
            Row::plain(vec![
                Cell::new(tr(y.name)),
                Cell::new(&y.givers),
                Cell::new(crate::tools::yoga_results(y)),
                Cell::colored(tr(y.definition), theme::pal().arudha),
            ])
        })
        .collect();
    vec![
        Block::Note(trf!("{count} yogas in the rasi chart (D-1).", count = yogas.len())),
        Block::Table(Table {
            cols: vec![
                Col::wrapped("Yoga"),
                Col::wrapped(tr("Givers")),
                Col::wrapped(tr("Results ascribed to yoga")),
                Col::wrapped(tr("Brief definition")),
            ],
            rows,
            min_share: 0.0,
            size: BODY,
        }),
    ]
}

fn avastha_blocks(chart: &Chart) -> Vec<Block> {
    use jyotish::avastha::{avasthas, ACTIVITIES};
    let rows = avasthas(chart);
    let planet = |p: Planet| Cell::colored(tr(p.name()), theme::planet_color(p));
    let states = rows
        .iter()
        .map(|a| {
            let moods: Vec<&str> = a.moods.iter().map(|m| tr(m.name())).collect();
            Row::plain(vec![
                planet(a.planet),
                Cell::new(tr(a.age.name())),
                Cell::new(tr(a.alertness.name())),
                Cell::new(moods.join(", ")),
            ])
        })
        .collect();
    let mut cols = vec![Col::new(tr("Planet")), Col::new(tr("Activity"))];
    cols.extend((1..=5).map(|i| Col::new(trf!("Intensity {i}", i = i))));
    let activity = rows
        .iter()
        .map(|a| {
            let mut cells = vec![planet(a.planet), Cell::new(tr(ACTIVITIES[a.activity - 1]))];
            cells.extend(a.intensity.iter().map(|i| Cell::new(tr(i.name()))));
            Row::plain(cells)
        })
        .collect();
    vec![
        Block::Note(tr("Planetary states in the rasi chart (D-1).").into()),
        Block::Table(Table {
            cols: vec![
                Col::new(tr("Planet")),
                Col::new(tr("Age")),
                Col::new(tr("Alertness")),
                Col::wrapped(tr("Mood")),
            ],
            rows: states,
            min_share: 0.0,
            size: BODY,
        }),
        heading(tr("Activity (Sayanaadi)")),
        Block::Table(Table { cols, rows: activity, min_share: 0.0, size: BODY }),
        Block::Note(trf!(
            "Intensity 1-5: for a name whose first sound is in group {groups}.",
            groups = jyotish::avastha::SOUND_GROUPS
                .iter()
                .enumerate()
                .map(|(i, s)| format!("{} ({s})", i + 1))
                .collect::<Vec<_>>()
                .join(", ")
        )),
    ]
}

fn upagraha_blocks(chart: &Chart) -> Vec<Block> {
    use jyotish::special::SpecialPoint;
    let rows = SpecialPoint::UPAGRAHAS
        .iter()
        .map(|&sp| Row::plain(crate::tools::upagraha_row(chart, sp, 1).into_iter().map(Cell::new).collect()))
        .collect();
    vec![
        Block::Note(tr("Positions in the rasi chart (D-1); houses from its lagna.").into()),
        Block::Table(Table {
            cols: vec![
                Col::new("Upagraha"),
                Col::new(tr("Position")),
                Col::new("Nakshatra (pada)"),
                Col::new(tr("House")),
            ],
            rows,
            min_share: 0.0,
            size: BODY,
        }),
    ]
}

/// What the Nakshatra Table can be counted from, in the tool's order.
fn nak_choices() -> Vec<Body> {
    [Body::Planet(Planet::Moon), Body::Lagna]
        .into_iter()
        .chain(Planet::GRAHAS.into_iter().filter(|&p| p != Planet::Moon).map(Body::Planet))
        .collect()
}

/// Chart Deities in every divisional chart: the points down the side and
/// the deities across, five vargas to a table.
fn all_deity_blocks(chart: &Chart) -> Vec<Block> {
    use jyotish::deities::{deity, VARGAS};
    let points = crate::tools::deity_points(chart);
    let mut blocks = vec![Block::Note(
        tr("The deity ruling each point's part of its sign in every divisional chart \
         (D-30: the degree in the sign); D-5, D-6, D-8 and D-11 have none.")
        .into(),
    )];
    for chunk in VARGAS.chunks(5) {
        let mut cols = vec![Col::new(tr("Point"))];
        cols.extend(chunk.iter().map(|&n| Col::wrapped(varga::short_name(n).replacen('D', "D-", 1))));
        let mut rows = Vec::new();
        let mut group = "";
        for (g, name, lon) in &points {
            if *g != group {
                group = g;
                if *g != tr("Planets") {
                    rows.push(Row { cells: vec![Cell::new(*g)], strong: true });
                }
            }
            let mut cells = vec![point_cell(name)];
            cells.extend(chunk.iter().map(|&n| match lon.and_then(|l| deity(l, n)) {
                Some(d) => Cell::new(tr(d.name)),
                None => Cell::new("—"),
            }));
            rows.push(Row::plain(cells));
        }
        let first = varga::short_name(chunk[0]).replacen('D', "D-", 1);
        let last = varga::short_name(chunk[chunk.len() - 1]).replacen('D', "D-", 1);
        blocks.push(heading(trf!("{first} to {last}", first = first, last = last)));
        blocks.push(Block::Table(Table { cols, rows, min_share: 1.0, size: BODY }));
    }
    blocks
}

/// A point's name in its color (planets and the lagna).
fn point_cell(name: &'static str) -> Cell {
    let color = Planet::ALL
        .into_iter()
        .find(|p| p.name() == name)
        .map(theme::planet_color)
        .or_else(|| (name == "Lagna").then_some(theme::pal().lagna));
    Cell { text: tr(name).to_string(), color }
}

fn deity_blocks(chart: &Chart, n: u32) -> Vec<Block> {
    use jyotish::deities::deity;
    let dn = varga::short_name(n).replacen('D', "D-", 1);
    let mut rows = Vec::new();
    let mut group = "";
    for (g, name, lon) in crate::tools::deity_points(chart) {
        if g != group {
            group = g;
            if g != tr("Planets") {
                rows.push(Row { cells: vec![Cell::new(g)], strong: true });
            }
        }
        let label = point_cell(name);
        rows.push(Row::plain(match lon.and_then(|l| deity(l, n).map(|d| (l, d))) {
            Some((lon, d)) => {
                let r = varga::varga_rasi(lon, n);
                vec![
                    label,
                    Cell::new(format!("{} {}", r.abbr(), jyotish::fmt_dms(varga::varga_degree(lon, n)))),
                    Cell::new(d.part.to_string()),
                    Cell::new(tr(d.name)),
                ]
            }
            None => vec![label, Cell::new("—"), Cell::new(""), Cell::new("")],
        }));
    }

    vec![
        Block::Note(if n == 30 {
            trf!("The deity ruling each point's part (the degree in the sign) in {dn}.", dn = dn)
        } else {
            trf!("The deity ruling each point's part of the sign in {dn}.", dn = dn)
        }),
        Block::Table(Table {
            cols: vec![Col::new(tr("Point")), Col::new(tr("Position")), Col::new(tr("Part")), Col::new(tr("Deity"))],
            rows,
            min_share: 0.0,
            size: BODY,
        }),
    ]
}

/// Navatara and nadi nakshatras counted from `from` (as the tool shows them).
fn nakshatra_blocks(chart: &Chart, from: Body) -> Vec<Block> {
    use jyotish::navatara::{Table as Navatara, TARAS};
    let table = Navatara::new(chart, from);
    let cell = |c: &jyotish::navatara::Cell| {
        // The nadi role beside the name, the occupants below: two lines at most.
        let mut text = format!("{} {}", c.count, jyotish::nakshatra::NAMES[c.nakshatra]);
        if let Some(n) = c.nadi {
            text = format!("{text} · {n}");
        }
        if !c.bodies.is_empty() {
            let names: Vec<&str> = c.bodies.iter().map(|b| tr(crate::tools::body_name(*b))).collect();
            text = format!("{text}\n{}", names.join(", "));
        }
        match c.nadi {
            // Nadi nakshatras in the accent color, as in the tool.
            Some(_) => Cell::colored(text, theme::pal().special),
            None => Cell::new(text),
        }
    };
    let rows = table
        .rows
        .iter()
        .enumerate()
        .map(|(t, row)| {
            let (name, meaning) = TARAS[t];
            let lord = table.lord(t);
            let mut cells = vec![
                Cell::new(format!("{name} – {}", tr(meaning))),
                Cell::colored(lord.abbr(), theme::planet_color(lord)),
            ];
            cells.extend(row.iter().map(cell));
            Row::plain(cells)
        })
        .collect();
    vec![
        heading(trf!("From {body}", body = tr(crate::tools::body_name(from)))),
        Block::Note(tr("Navatara and nadi nakshatras; nadi nakshatras in green.").into()),
        Block::Table(Table {
            cols: vec![
                Col::wrapped(tr("Nakshatra type")),
                Col::new("Pl"),
                Col::wrapped(tr("1st Paryay")),
                Col::wrapped(tr("2nd Paryay")),
                Col::wrapped(tr("3rd Paryay")),
            ],
            rows,
            min_share: 1.0,
            size: NOTE,
        }),
    ]
}

/// The Descriptions of the ascendant and each of `planets` (those with
/// notes) in varga `n`: in its house, then in its sign.
fn planet_description_blocks(chart: &Chart, n: u32, planets: &[Planet]) -> Vec<Block> {
    use crate::descriptions::{content, has_planet, DescriptionTool, Subject};
    let name = if n == 1 { tr("D-1 (rasi chart)").to_string() } else { varga::varga_title(n) };
    let subjects =
        std::iter::once(Subject::Lagna).chain(planets.iter().copied().filter(|&p| has_planet(p)).map(Subject::Planet));
    let mut blocks = Vec::new();
    let mut note = String::new();
    for subject in subjects {
        let tool = DescriptionTool { open: false, subject, varga: n, source: Source::Natal, rotate_to: None, page: 0 };
        let (heading, _, sections, footer) = content(&tool, chart, Default::default());
        if !footer.is_empty() {
            note = footer;
        }
        let color = subject.color();
        blocks.push(Block::Heading(heading, color));
        for s in sections {
            // The ascendant has one section, its heading the window's.
            if s.heading != heading_of(&blocks) {
                blocks.push(Block::Sub(s.heading.clone()));
            }
            for (label, text) in crate::descriptions::LABELS.map(tr).into_iter().zip([&s.positive, &s.negative]) {
                if !text.is_empty() {
                    blocks.push(Block::Text(format!("{label}: {text}")));
                }
            }
        }
    }
    let mut intro =
        trf!("The ascendant and each planet in its house and sign, in {name}; houses from its lagna.", name = name);
    if !note.is_empty() {
        intro = trf!("{intro} How to read it: {note}", intro = intro, note = note);
    }
    blocks.insert(0, Block::Note(intro));
    blocks
}

/// The text of the last heading in `blocks`.
fn heading_of(blocks: &[Block]) -> String {
    blocks
        .iter()
        .rev()
        .find_map(|b| match b {
            Block::Heading(t, _) => Some(t.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

/// A dropdown of every divisional chart, ticked for those in `vargas` (at
/// least one stays chosen), and a button back to the rasi chart alone.
fn varga_picker(ui: &mut egui::Ui, label: &str, id: &str, vargas: &mut Vec<u32>) {
    widgets::wrapped_row(ui, |ui| {
        ui.label(label);
        let short = |n: u32| varga::short_name(n).replacen('D', "D-", 1);
        let text = vargas.iter().map(|&n| short(n)).collect::<Vec<_>>().join(", ");
        egui::ComboBox::from_id_salt(id)
            .selected_text(text)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show_ui(ui, |ui| {
                for n in varga::VARGAS {
                    let mut on = vargas.contains(&n);
                    let name = if n == 1 { tr("D1 (rasi chart)").to_string() } else { varga::varga_title(n) };
                    let last = on && vargas.len() == 1;
                    if ui.add_enabled(!last, egui::Checkbox::new(&mut on, name)).changed() {
                        if on {
                            vargas.push(n);
                            vargas.sort_by_key(|m| varga::VARGAS.iter().position(|v| v == m));
                        } else {
                            vargas.retain(|&m| m != n);
                        }
                    }
                }
            });
        if *vargas != [1] && ui.button(tr("Rasi only")).clicked() {
            *vargas = vec![1];
        }
    });
}

/// The Lordship texts of the twelve house lords (and co-lords) in varga `n`,
/// houses counted from its lagna.
fn house_lord_blocks(chart: &Chart, n: u32) -> Vec<Block> {
    use crate::descriptions::{content, DescriptionTool, Subject};
    let first = chart.varga_rasi(Body::Lagna, n);
    let name = if n == 1 { tr("D-1 (rasi chart)").to_string() } else { varga::varga_title(n) };
    let mut blocks = Vec::new();
    let mut note = String::new();
    for h in 1..=12 {
        let tool = DescriptionTool {
            open: false,
            subject: Subject::Lordship(first.nth(h)),
            varga: n,
            source: Source::Natal,
            rotate_to: None,
            page: 0,
        };
        let (_, _, sections, footer) = content(&tool, chart, Default::default());
        note = footer;
        for s in sections {
            let color = s.color.unwrap_or(theme::pal().header_border);
            blocks.push(Block::Heading(s.heading, color));
            for (label, text) in crate::descriptions::LABELS.map(tr).into_iter().zip([&s.positive, &s.negative]) {
                if !text.is_empty() {
                    blocks.push(Block::Text(format!("{label}: {text}")));
                }
            }
        }
    }
    let mut intro =
        trf!("The lord of each house in the house it occupies, in {name}; houses from its lagna.", name = name);
    if !note.is_empty() {
        intro = trf!("{intro} How to read it: {note}", intro = intro, note = note);
    }
    blocks.insert(0, Block::Note(intro));
    blocks
}

/// Lagna Info, then Planet Info for each of `planets` (rasi chart).
fn planet_info_blocks(info: &crate::planet_info::InfoChart, planets: &[Planet], source: Source) -> Vec<Block> {
    use crate::planet_info::{lagna_rows, rows, LagnaInfoTool, PlanetInfoTool};
    let mut blocks = Vec::new();
    let mut section = |heading: String, color: Color32, sub: String, list: Vec<(String, String)>| {
        blocks.push(Block::Heading(heading, color));
        blocks.push(Block::Note(sub));
        let rows = list
            .into_iter()
            .map(|(l, v)| match (l.is_empty(), v.is_empty()) {
                (true, true) => Row { cells: Vec::new(), strong: true },
                // A label without a value heads the rows under it ("Karakas").
                (false, true) => Row { cells: vec![Cell::new(l)], strong: true },
                _ => Row::plain(vec![Cell::new(l.trim_start()), Cell::new(v)]),
            })
            .collect();
        blocks.push(Block::Table(Table {
            cols: vec![Col::new(""), Col::wrapped("")],
            rows,
            min_share: 0.75,
            size: NOTE,
        }));
    };
    let (h, sub, list) = lagna_rows(&LagnaInfoTool { open: false, varga: 1, source }, info);
    section(h, theme::pal().lagna, sub, list);
    for &p in planets {
        let (h, sub, list) = rows(&PlanetInfoTool { open: false, planet: p, varga: 1, source }, info);
        section(h, theme::planet_color(p), sub, list);
    }
    blocks
}

fn saham_blocks(chart: &Chart) -> Vec<Block> {
    let sahams = jyotish::tajaka::sahams(chart);
    let pos = |lon: f64| format!("{} {}", jyotish::Rasi::of(lon).abbr(), jyotish::fmt_dms(lon.rem_euclid(30.0)));
    let rows = sahams
        .iter()
        .map(|s| {
            Row::plain(vec![
                Cell::new(s.name),
                Cell::new(pos(s.longitude)),
                Cell::new(jyotish::tajaka::nakshatra_name(chart.nak_point(s.longitude, 1))),
                Cell::colored(tr(s.meaning), theme::pal().arudha),
            ])
        })
        .collect();
    let day = chart.is_day_birth();
    vec![
        Block::Note((if day { tr("A day chart.") } else { tr("A night chart (most formulas reversed).") }).to_string()),
        Block::Table(Table {
            cols: vec![Col::new("Saham"), Col::new(tr("Position")), Col::new("Nakshatra"), Col::wrapped(tr("Meaning"))],
            rows,
            min_share: 0.0,
            size: BODY,
        }),
    ]
}

// ---- Page frame -----------------------------------------------------------

/// Where a page's header, body and footer go.
struct Frame {
    header: Rect,
    body: Rect,
    footer: Rect,
}

fn page_frame(screen: Rect) -> Frame {
    let content = screen.shrink(28.0 * SCALE);
    let header = Rect::from_min_size(content.min, Vec2::new(content.width(), 30.0));
    let footer = Rect::from_min_max(Pos2::new(content.left(), content.bottom() - 18.0), content.max);
    let body = Rect::from_min_max(
        Pos2::new(content.left(), header.bottom() + 16.0),
        Pos2::new(content.right(), footer.top() - 14.0),
    );
    Frame { header, body, footer }
}

/// The header (the birth data, as under the tab bar, and the page's name)
/// and the footer (program, page number, date printed).
fn draw_frame(ui: &egui::Ui, f: &Frame, header: &str, title: &str, page: usize, total: usize, printed: &str) {
    let pal = theme::pal();
    let p = ui.painter();
    p.rect_filled(f.header, 0.0, pal.title_bar);
    let title_pos = f.header.right_center() - Vec2::new(10.0, 0.0);
    // No drop shadows: on paper (and in black and white) they only blur.
    let font = theme::italic(18.0);
    let title_rect = p.text(title_pos, Align2::RIGHT_CENTER, title, font, pal.title_text);
    let clip = Rect::from_min_max(f.header.min, Pos2::new(title_rect.left() - 12.0, f.header.bottom()));
    let p = p.with_clip_rect(clip);
    let font = theme::serif(20.0);
    p.text(f.header.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER, header, font, pal.title_text);
    let p = ui.painter();
    let y = f.footer.top();
    p.line_segment([Pos2::new(f.footer.left(), y), Pos2::new(f.footer.right(), y)], Stroke::new(1.0, pal.grid));
    let font = theme::serif(NOTE);
    let mid = f.footer.bottom();
    p.text(
        Pos2::new(f.footer.left(), mid),
        Align2::LEFT_BOTTOM,
        format!("NewAstro {}", env!("CARGO_PKG_VERSION")),
        font.clone(),
        pal.text,
    );
    p.text(
        Pos2::new(f.footer.center().x, mid),
        Align2::CENTER_BOTTOM,
        trf!("Page {page} of {total}", page = page, total = total),
        font.clone(),
        pal.text,
    );
    p.text(Pos2::new(f.footer.right(), mid), Align2::RIGHT_BOTTOM, printed, font, pal.text);
}

/// Today's date on this computer: "3 December 2026".
fn printed_date() -> String {
    use chrono::Datelike;
    let d = chrono::Local::now().date_naive();
    DateTime { year: d.year(), month: d.month(), day: d.day(), hour: 0, minute: 0, second: 0.0 }.fmt_date_long()
}

/// Open a saved file with the system's viewer.
#[cfg(not(target_os = "android"))]
fn open_file(path: &std::path::Path) {
    #[cfg(target_os = "macos")]
    let cmd = std::process::Command::new("open").arg(path).spawn();
    #[cfg(target_os = "windows")]
    let cmd = std::process::Command::new("cmd").args(["/C", "start", ""]).arg(path).spawn();
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let cmd = std::process::Command::new("xdg-open").arg(path).spawn();
    // Reap it when it ends (no zombie process on Linux).
    if let Ok(mut child) = cmd {
        std::thread::spawn(move || child.wait());
    }
}

#[cfg(target_os = "android")]
fn open_file(_: &std::path::Path) {}

// ---- Flowing pages: headings, notes and tables ----------------------------

#[derive(Clone)]
enum Block {
    /// A heading in its color.
    Heading(String, Color32),
    /// A small paragraph.
    Note(String),
    /// A paragraph of body text.
    Text(String),
    /// A small italic heading inside a section.
    Sub(String),
    Table(Table),
}

/// A heading in the panels' title color.
fn heading(t: impl Into<String>) -> Block {
    Block::Heading(t.into(), theme::pal().header_border)
}

#[derive(Clone)]
struct Table {
    cols: Vec<Col>,
    rows: Vec<Row>,
    /// At least this share of the page's width (label/value tables line up).
    min_share: f32,
    /// Text size, at most (smaller when the table is too wide).
    size: f32,
}

#[derive(Clone)]
struct Col {
    title: String,
    color: Option<Color32>,
    /// Long text: wraps when the table would be wider than the page.
    wrap: bool,
}

impl Col {
    fn new(title: impl Into<String>) -> Col {
        Col { title: title.into(), color: None, wrap: false }
    }

    fn wrapped(title: impl Into<String>) -> Col {
        Col { wrap: true, ..Col::new(title) }
    }
}

#[derive(Clone)]
struct Row {
    cells: Vec<Cell>,
    /// A total or group heading: shaded.
    strong: bool,
}

impl Row {
    fn plain(cells: Vec<Cell>) -> Row {
        Row { cells, strong: false }
    }
}

#[derive(Clone)]
struct Cell {
    text: String,
    color: Option<Color32>,
}

impl Cell {
    fn new(text: impl Into<String>) -> Cell {
        Cell { text: text.into(), color: None }
    }

    fn colored(text: impl Into<String>, color: Color32) -> Cell {
        Cell { text: text.into(), color: Some(color) }
    }
}

/// A table's column widths, text size, left offset (centred) and the
/// height of its header and of each row.
struct TableLayout {
    widths: Vec<f32>,
    font: f32,
    x0: f32,
    header_h: f32,
    row_h: Vec<f32>,
}

impl Table {
    fn has_header(&self) -> bool {
        self.cols.iter().any(|c| !c.title.is_empty())
    }
}

fn layout_table(ui: &egui::Ui, t: &Table, width: f32) -> TableLayout {
    let p = ui.painter();
    let n = t.cols.len().max(1);
    let mut font = t.size;
    loop {
        let pad = font * 0.55;
        let measure = |s: &str| p.layout_no_wrap(s.to_string(), theme::serif(font), Color32::BLACK).size().x;
        let natural: Vec<f32> = (0..n)
            .map(|i| {
                t.rows
                    .iter()
                    .filter(|r| r.cells.len() > 1)
                    .filter_map(|r| r.cells.get(i))
                    .map(|c| measure(&c.text))
                    .chain(t.cols.get(i).map(|c| measure(&c.title)))
                    .fold(0.0, f32::max)
                    + 2.0 * pad
            })
            .collect();
        let total: f32 = natural.iter().sum();
        let wraps = |i: usize| t.cols.get(i).is_some_and(|c| c.wrap);
        let widths: Vec<f32> = if total <= width {
            let extra = ((width - total) / n as f32).min(font * 3.0);
            let mut widths: Vec<f32> = natural.iter().map(|w| w + extra).collect();
            // Widen the last column to the table's least width.
            let short = width * t.min_share - widths.iter().sum::<f32>();
            if short > 0.0 {
                *widths.last_mut().expect("a column") += short;
            }
            widths
        } else {
            let fixed: f32 = (0..n).filter(|&i| !wraps(i)).map(|i| natural[i]).sum();
            let wrap_total: f32 = (0..n).filter(|&i| wraps(i)).map(|i| natural[i]).sum();
            let wrap_count = (0..n).filter(|&i| wraps(i)).count() as f32;
            let room = width - fixed;
            if wrap_total > 0.0 && room >= wrap_count * font * 6.0 {
                // Wrapping columns share what is left, by how long their text is
                // (square roots, so a long column does not starve the others).
                let weight: Vec<f32> = (0..n).map(|i| if wraps(i) { natural[i].sqrt() } else { 0.0 }).collect();
                let sum: f32 = weight.iter().sum();
                (0..n).map(|i| if wraps(i) { room * weight[i] / sum } else { natural[i] }).collect()
            } else if font > 10.0 {
                font *= 0.92;
                continue;
            } else {
                natural.iter().map(|w| w * width / total).collect()
            }
        };
        let pad_y = font * 0.25;
        let height = |s: &str, w: f32| {
            p.layout(s.to_string(), theme::serif(font), Color32::BLACK, (w - 2.0 * pad).max(4.0)).size().y
        };
        let header_h = if t.has_header() {
            t.cols.iter().zip(&widths).map(|(c, w)| height(&c.title, *w)).fold(0.0, f32::max) + 2.0 * pad_y
        } else {
            0.0
        };
        let row_h = t
            .rows
            .iter()
            .map(|r| match r.cells.len() {
                // A blank line, a little lower than a row of text.
                0 => font * 0.6,
                1 => height(&r.cells[0].text, widths.iter().sum()) + 2.0 * pad_y,
                _ => r.cells.iter().zip(&widths).map(|(c, w)| height(&c.text, *w)).fold(0.0, f32::max) + 2.0 * pad_y,
            })
            .collect();
        let x0 = ((width - widths.iter().sum::<f32>()) / 2.0).max(0.0);
        return TableLayout { widths, font, x0, header_h, row_h };
    }
}

/// Draw rows `rows` of `t` (with its header) at `origin`; returns the height.
fn draw_table(ui: &egui::Ui, origin: Pos2, t: &Table, l: &TableLayout, rows: Range<usize>) -> f32 {
    let pal = theme::pal();
    let p = ui.painter();
    let font = theme::serif(l.font);
    let pad = l.font * 0.55;
    let pad_y = l.font * 0.25;
    let total_w: f32 = l.widths.iter().sum();
    let left = origin.x + l.x0;
    let line = Stroke::new(0.8, Color32::from_rgb(0xC9, 0xC0, 0xB0));
    let mut y = origin.y;
    let cells = |y: f32, h: f32, texts: Vec<(&str, Option<Color32>)>| {
        let mut x = left;
        for ((text, color), w) in texts.into_iter().zip(&l.widths) {
            let color = color.unwrap_or(pal.text);
            let g = p.layout(text.to_string(), font.clone(), color, (w - 2.0 * pad).max(4.0));
            p.galley(Pos2::new(x + pad, y + pad_y), g, color);
            x += w;
        }
        let _ = h;
    };
    if t.has_header() {
        p.rect_filled(Rect::from_min_size(Pos2::new(left, y), Vec2::new(total_w, l.header_h)), 0.0, pal.title_bar);
        cells(y, l.header_h, t.cols.iter().map(|c| (c.title.as_str(), c.color)).collect());
        y += l.header_h;
    }
    let separators = |y0: f32, y1: f32| {
        let mut x = left;
        for w in &l.widths[..l.widths.len().saturating_sub(1)] {
            x += w;
            p.line_segment([Pos2::new(x, y0), Pos2::new(x, y1)], line);
        }
    };
    if t.has_header() {
        separators(origin.y, y);
    }
    for (k, ri) in rows.clone().enumerate() {
        let row = &t.rows[ri];
        let h = l.row_h[ri];
        let band = Rect::from_min_size(Pos2::new(left, y), Vec2::new(total_w, h));
        if row.strong {
            p.rect_filled(band, 0.0, pal.panel_bg);
        } else if k % 2 == 1 {
            p.rect_filled(band, 0.0, pal.window_bg);
        }
        if row.cells.len() > 1 {
            cells(y, h, row.cells.iter().map(|c| (c.text.as_str(), c.color)).collect());
            separators(y, y + h);
        } else if let Some(c) = row.cells.first() {
            // A group heading across the table.
            let color = c.color.unwrap_or(pal.text);
            let g = p.layout(c.text.clone(), theme::italic(l.font), color, total_w - 2.0 * pad);
            p.galley(Pos2::new(left + pad, y + pad_y), g, color);
        }
        y += h;
        if ri + 1 < rows.end {
            p.line_segment([Pos2::new(left, y), Pos2::new(left + total_w, y)], line);
        }
    }
    let outline = Rect::from_min_max(Pos2::new(left, origin.y), Pos2::new(left + total_w, y));
    p.rect_stroke(outline, 0.0, Stroke::new(1.2, pal.grid), StrokeKind::Middle);
    y - origin.y
}

/// What a flowing page holds, at heights from the body's top.
enum Placed {
    Heading(String, Color32, f32),
    Note(String, f32),
    Text(String, f32),
    Sub(String, f32),
    Table { table: Rc<Table>, layout: Rc<TableLayout>, rows: Range<usize>, y: f32 },
}

/// Blocks laid out down as many pages as they need; a table split across
/// pages repeats its header.
fn flow_pages<'a>(ui: &egui::Ui, body: Rect, title: &str, blocks: Vec<Block>) -> Vec<PageSpec<'a>> {
    let p = ui.painter();
    let height = body.height();
    let mut pages: Vec<Vec<Placed>> = vec![Vec::new()];
    let mut y = 0.0f32;
    let note_h =
        |t: &str| p.layout(t.to_string(), theme::serif(NOTE), Color32::BLACK, body.width()).size().y + NOTE * 0.6;
    let text_h =
        |t: &str| p.layout(t.to_string(), theme::serif(BODY), Color32::BLACK, body.width()).size().y + BODY * 0.6;
    // Tables laid out up front, so a heading can tell how tall its section is.
    let layouts: Vec<Option<Rc<TableLayout>>> = blocks
        .iter()
        .map(|b| match b {
            Block::Table(t) => Some(Rc::new(layout_table(ui, t, body.width()))),
            _ => None,
        })
        .collect();
    // A heading's section: it and the notes and table after it, up to the next heading.
    let section_h = |k: usize| {
        let mut h = HEADING * 2.0;
        for (b, l) in blocks.iter().zip(&layouts).skip(k + 1) {
            match (b, l) {
                (Block::Heading(..), _) => break,
                (Block::Note(t), _) => h += note_h(t),
                (Block::Text(t), _) => h += text_h(t),
                (Block::Sub(_), _) => h += BODY * 2.0,
                (Block::Table(_), Some(l)) => h += l.header_h + l.row_h.iter().sum::<f32>() + BODY * 0.8,
                _ => {}
            }
        }
        h
    };
    let sections: Vec<f32> = (0..blocks.len()).map(section_h).collect();
    for ((block, layout), section) in blocks.into_iter().zip(layouts).zip(sections) {
        match block {
            Block::Heading(t, color) => {
                let h = HEADING * 1.6;
                // Kept with what follows it: the whole section when it fits on a page.
                let need = if section <= height { section } else { h + BODY * 5.0 };
                if y > 0.0 && y + need > height {
                    pages.push(Vec::new());
                    y = 0.0;
                }
                let at = if y > 0.0 { y + HEADING * 0.4 } else { y };
                pages.last_mut().expect("a page").push(Placed::Heading(t, color, at));
                y = at + h;
            }
            Block::Sub(t) => {
                let h = BODY * 2.0;
                // Kept with a few lines of what follows it.
                if y > 0.0 && y + h + BODY * 3.0 > height {
                    pages.push(Vec::new());
                    y = 0.0;
                }
                pages.last_mut().expect("a page").push(Placed::Sub(t, y + BODY * 0.3));
                y += h;
            }
            Block::Text(t) => {
                let h = text_h(&t);
                if y > 0.0 && y + h > height {
                    pages.push(Vec::new());
                    y = 0.0;
                }
                pages.last_mut().expect("a page").push(Placed::Text(t, y));
                y += h;
            }
            Block::Note(t) => {
                let h = note_h(&t);
                if y > 0.0 && y + h > height {
                    pages.push(Vec::new());
                    y = 0.0;
                }
                pages.last_mut().expect("a page").push(Placed::Note(t, y));
                y += h;
            }
            Block::Table(t) => {
                let layout = layout.expect("laid out above");
                let table = Rc::new(t);
                let mut i = 0;
                while i < table.rows.len() {
                    let room = height - y - layout.header_h;
                    let mut j = i;
                    let mut used = 0.0;
                    while j < table.rows.len() && used + layout.row_h[j] <= room {
                        used += layout.row_h[j];
                        j += 1;
                    }
                    if j == i {
                        if y > 0.0 {
                            pages.push(Vec::new());
                            y = 0.0;
                            continue;
                        }
                        // A row taller than a page: alone, cut off.
                        j = i + 1;
                        used = layout.row_h[i];
                    }
                    pages.last_mut().expect("a page").push(Placed::Table {
                        table: table.clone(),
                        layout: layout.clone(),
                        rows: i..j,
                        y,
                    });
                    y += layout.header_h + used;
                    i = j;
                    if i < table.rows.len() {
                        pages.push(Vec::new());
                        y = 0.0;
                    }
                }
                y += BODY * 0.8;
            }
        }
    }
    pages
        .into_iter()
        .filter(|p| !p.is_empty())
        .map(|placed| {
            let draw = move |ui: &mut egui::Ui, body: Rect| {
                let pal = theme::pal();
                for item in &placed {
                    match item {
                        Placed::Heading(t, color, y) => {
                            ui.painter().text(
                                Pos2::new(body.left(), body.top() + y),
                                Align2::LEFT_TOP,
                                t,
                                theme::serif(HEADING),
                                *color,
                            );
                        }
                        Placed::Sub(t, y) => {
                            ui.painter().text(
                                Pos2::new(body.left(), body.top() + y),
                                Align2::LEFT_TOP,
                                t,
                                theme::italic(BODY * 1.1),
                                pal.header_border,
                            );
                        }
                        Placed::Text(t, y) => {
                            let g = ui.painter().layout(t.clone(), theme::serif(BODY), pal.text, body.width());
                            ui.painter().galley(Pos2::new(body.left(), body.top() + y), g, pal.text);
                        }
                        Placed::Note(t, y) => {
                            let g = ui.painter().layout(t.clone(), theme::serif(NOTE), pal.text, body.width());
                            ui.painter().galley(Pos2::new(body.left(), body.top() + y), g, pal.text);
                        }
                        Placed::Table { table, layout, rows, y } => {
                            draw_table(ui, Pos2::new(body.left(), body.top() + y), table, layout, rows.clone());
                        }
                    }
                }
            };
            PageSpec { title: title.to_string(), draw: Box::new(draw) as DrawPage }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_path_numbers_taken_names() {
        let dir = std::env::temp_dir().join(format!("newastro-free-path-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(free_path(&dir, "A"), dir.join("A.pdf"));
        std::fs::write(dir.join("A.pdf"), b"").unwrap();
        assert_eq!(free_path(&dir, "A"), dir.join("A (2).pdf"));
        std::fs::write(dir.join("A (2).pdf"), b"").unwrap();
        assert_eq!(free_path(&dir, "A"), dir.join("A (3).pdf"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn new_pages_join_after_their_neighbour() {
        // A list saved before Western readings existed.
        let items = items_from_pref("yogas,western,main");
        let at = |key: &str| items.iter().position(|(i, _)| i.key() == key).unwrap();
        assert_eq!(at("western_readings"), at("western") + 1);
        assert!(!items[at("western_readings")].1);
        assert!(items[at("western")].1);
    }

    #[test]
    fn items_round_trip() {
        let mut items = default_items();
        items.push((Item::Dasa(DasaChoice::Narayana(9)), false));
        items.swap(0, 3);
        assert_eq!(items_from_pref(&items_to_pref(&items)), items);
    }

    /// Development aid: `NEWASTRO_PDF=out.pdf cargo test -p newastro --lib
    /// sample_report -- --ignored` prints every page for the sample chart
    /// (`NEWASTRO_LANG=pt-BR` in a language, `NEWASTRO_PDF_SOURCE=tp|varsha`, `NEWASTRO_PDF_MONO=1` for the others,
    /// `NEWASTRO_LAYOUT=north` for North Indian charts,
    /// `NEWASTRO_PDF_DEITIES_ALL=1` for the deities of every varga,
    /// `NEWASTRO_PDF_LORDS=1,9` and `NEWASTRO_PDF_PLANETS=1,9` for the House
    /// Lords and Planet Descriptions charts).
    #[test]
    #[ignore]
    fn sample_report() {
        if let Ok(code) = std::env::var("NEWASTRO_LANG") {
            crate::i18n::select(&code);
        }
        let mut app = NewAstroApp::new(Vec::new(), None);
        app.print.items.iter_mut().for_each(|(_, on)| *on = true);
        app.print.items.push((Item::Dasa(DasaChoice::Jaimini(jyotish::dasa::jaimini::Kind::Chatushtaya)), true));
        app.print.items.push((Item::Dasa(DasaChoice::Narayana(1)), true));
        app.print.source = match std::env::var("NEWASTRO_PDF_SOURCE").as_deref() {
            Ok("tp") => Source::Tp,
            Ok("varsha") => Source::Varsha,
            _ => Source::Natal,
        };
        app.print.mono = std::env::var("NEWASTRO_PDF_MONO").is_ok();
        if std::env::var("NEWASTRO_LAYOUT").as_deref() == Ok("north") {
            app.prefs.chart_layout = chart_view::Layout::North;
        }
        app.print.deities_all = std::env::var("NEWASTRO_PDF_DEITIES_ALL").is_ok();
        if let Ok(v) = std::env::var("NEWASTRO_PDF_LORDS") {
            app.print.lord_vargas = v.split(',').filter_map(|n| n.parse().ok()).collect();
        }
        if let Ok(v) = std::env::var("NEWASTRO_PDF_PLANETS") {
            app.print.planet_vargas = v.split(',').filter_map(|n| n.parse().ok()).collect();
        }
        let source = app.print.source;
        assert_eq!(app.tabs[0].doc.refresh(source), source);
        app.refresh_outer();
        let bytes = app.render_pdf("Sample");
        assert!(bytes.starts_with(b"%PDF"));
        if let Ok(path) = std::env::var("NEWASTRO_PDF") {
            std::fs::write(path, bytes).unwrap();
        }
    }

    #[test]
    fn every_dasa_has_its_own_key() {
        let dasas = DasaChoice::all();
        for c in &dasas {
            assert_eq!(Item::from_key(&Item::Dasa(*c).key()), Some(Item::Dasa(*c)), "{}", c.title());
        }
    }
}
