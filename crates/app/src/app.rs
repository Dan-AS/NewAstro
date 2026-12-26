//! Main window: menu, title strip and the chart/dasa/table layout.

use std::path::PathBuf;

use crate::i18n::tr;
use eframe::egui::{self, Align2, Pos2, Rect, Vec2};
use jyotish::ashtakavarga::Ashtakavarga;
use jyotish::chart::{Body, Settings};
use jyotish::karaka::{chara_karakas, Karaka};
use jyotish::shadbala::{self, Shadbala};
use jyotish::time::{fmt_offset, DateTime, TimeUnit};
use jyotish::{fileio, varga, BirthData, Chart, Planet};

use crate::chart_view::{self, ChartOptions, ChartStyle, Highlight, Target};
use crate::dasa_view::{self, DasaChoice, DasaPanel};
use crate::dialogs::{self, BirthForm, FormAction, Prefs};
use crate::planet_info::Source;
use crate::table::{TableData, TableOptions};
use crate::theme::{self, ThemeChoice};
use crate::tools::{AshtakavargaTool, Subject, TimeTool};
use crate::widgets::{self, HeaderButton};
use jyotish::dasa::conditional::Conditional;

#[cfg(feature = "screenshot")]
mod dev;
mod layout;
mod panels;
mod phone;
mod print;
mod western;
mod windows;

use panels::dasa_choice_menu;
use windows::chart_library_window;
use windows::shortcuts_window;
#[cfg(target_os = "android")]
use windows::storage_prompt;

/// Birth data file formats the app writes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum FileFormat {
    Jhd,
    Xml,
}

impl FileFormat {
    fn of(path: &std::path::Path) -> Option<FileFormat> {
        let ext = path.extension()?.to_str()?;
        if ext.eq_ignore_ascii_case("jhd") {
            Some(FileFormat::Jhd)
        } else if ext.eq_ignore_ascii_case("xml") {
            Some(FileFormat::Xml)
        } else {
            None
        }
    }

    fn extension(self) -> &'static str {
        match self {
            FileFormat::Jhd => "jhd",
            FileFormat::Xml => "xml",
        }
    }

    #[cfg_attr(target_os = "android", allow(dead_code))]
    fn label(self) -> &'static str {
        match self {
            FileFormat::Jhd => "Jagannatha Hora",
            FileFormat::Xml => "Jagannatha Hora XML",
        }
    }
}

/// Natal moment, settings and year a TP chart was computed for.
type TpKey = (u64, Settings, i32);

/// A loaded chart plus values derived from it.
pub struct Doc {
    pub chart: Chart,
    pub path: Option<PathBuf>,
    pub karakas8: Vec<(Planet, Karaka)>,
    pub karakas7: Vec<(Planet, Karaka)>,
    pub av: Ashtakavarga,
    pub shadbala: [Shadbala; 7],
    /// Changed since it was opened or last saved (time steps, edits, new chart).
    pub dirty: bool,
    /// Lagna windows per varga, computed on demand.
    windows: std::collections::HashMap<u32, (f64, f64)>,
    /// Year of the Tithi Pravesha (annual) chart shown by TP panels.
    pub tp_year: i32,
    /// The TP chart's own Doc, for the natal moment, settings and year it was
    /// computed for.
    tp: Option<(TpKey, Result<Box<Doc>, String>)>,
    /// Year of the Varshaphala (Tajaka annual) chart shown by Varshaphala panels.
    pub varsha_year: i32,
    /// The Varshaphala chart's own Doc, as for `tp`.
    varsha: Option<(TpKey, Result<Box<Doc>, String>)>,
    /// Natal dasas compressed into this many years (Time ▸ Dasha Compression).
    pub compress_years: Option<f64>,
}

impl Doc {
    /// A newly opened or created chart, showing the annual charts running now.
    pub fn new(birth: &BirthData, settings: Settings, path: Option<PathBuf>) -> Result<Doc, String> {
        let chart = Chart::compute(birth, settings)?;
        let now = jyotish::time::now_jd_ut();
        let this_year = jyotish::time::revjul(now).0;
        let tp_year = jyotish::tp::tp_year_at(&chart, now).unwrap_or(this_year);
        let varsha_year = jyotish::tajaka::year_at(&chart, now).unwrap_or(this_year);
        Ok(Doc::from_chart(chart, path, tp_year, varsha_year))
    }

    /// This chart recomputed for other birth data or settings: the file, the
    /// annual years and the dasa compression stay as they are.
    fn recomputed(&self, birth: &BirthData, settings: Settings, dirty: bool) -> Result<Doc, String> {
        let chart = Chart::compute(birth, settings)?;
        Ok(Doc {
            dirty,
            compress_years: self.compress_years,
            ..Doc::from_chart(chart, self.path.clone(), self.tp_year, self.varsha_year)
        })
    }

    fn from_chart(chart: Chart, path: Option<PathBuf>, tp_year: i32, varsha_year: i32) -> Doc {
        let karakas8 = chara_karakas(&chart, true);
        let karakas7 = chara_karakas(&chart, false);
        let av = Ashtakavarga::compute(|p| chart.rasi(p), chart.lagna_rasi());
        let shadbala = shadbala::shadbala(&chart);
        Doc {
            chart,
            path,
            karakas8,
            karakas7,
            av,
            shadbala,
            dirty: false,
            windows: Default::default(),
            tp_year,
            tp: None,
            varsha_year,
            varsha: None,
            compress_years: None,
        }
    }

    /// Bring the TP chart up to date; true when it is available.
    fn refresh_tp(&mut self) -> bool {
        let key = (self.chart.jd_ut.to_bits(), self.chart.settings, self.tp_year);
        if self.tp.as_ref().map(|(k, _)| *k) != Some(key) {
            let r = jyotish::tp::tp_chart(&self.chart, self.tp_year).map(|(c, _)| self.annual_doc(c));
            self.tp = Some((key, r));
        }
        matches!(&self.tp, Some((_, Ok(_))))
    }

    /// Bring the Varshaphala chart up to date; true when it is available.
    fn refresh_varsha(&mut self) -> bool {
        let key = (self.chart.jd_ut.to_bits(), self.chart.settings, self.varsha_year);
        if self.varsha.as_ref().map(|(k, _)| *k) != Some(key) {
            let r = jyotish::tajaka::annual_chart(&self.chart, self.varsha_year).map(|(c, _)| self.annual_doc(c));
            self.varsha = Some((key, r));
        }
        matches!(&self.varsha, Some((_, Ok(_))))
    }

    /// The Doc of an annual chart of this one (its own annual years are not used).
    fn annual_doc(&self, chart: Chart) -> Box<Doc> {
        Box::new(Doc::from_chart(chart, None, self.tp_year, self.varsha_year))
    }

    /// Bring the annual chart `source` asks for up to date. Returns the chart
    /// to show: `source`, or the natal chart when the annual one cannot be found.
    fn refresh(&mut self, source: Source) -> Source {
        match source {
            Source::Tp if self.refresh_tp() => Source::Tp,
            Source::Varsha if self.refresh_varsha() => Source::Varsha,
            _ => Source::Natal,
        }
    }

    /// The Doc of `source` as `refresh` returned it.
    fn of(&self, source: Source) -> &Doc {
        match (source, &self.tp, &self.varsha) {
            (Source::Tp, Some((_, Ok(d))), _) | (Source::Varsha, _, Some((_, Ok(d)))) => d,
            _ => self,
        }
    }

    /// As `of`, to change it.
    fn of_mut(&mut self, source: Source) -> &mut Doc {
        match source {
            Source::Tp if matches!(self.tp, Some((_, Ok(_)))) => self.tp_doc().expect("checked"),
            Source::Varsha if matches!(self.varsha, Some((_, Ok(_)))) => self.varsha_doc().expect("checked"),
            _ => self,
        }
    }

    /// What a window showing `source` adds to its title: "TP 2026",
    /// "Varshaphala 2026", or nothing for the natal chart.
    fn source_note(&self, source: Source) -> String {
        match source {
            Source::Natal => String::new(),
            Source::Tp => format!("TP {}", self.tp_year),
            Source::Varsha => format!("Varshaphala {}", self.varsha_year),
        }
    }

    /// The Varshaphala chart's Doc (call `refresh_varsha` first).
    fn varsha_doc(&mut self) -> Option<&mut Doc> {
        match &mut self.varsha {
            Some((_, Ok(d))) => Some(&mut **d),
            _ => None,
        }
    }

    /// Muntha of the Varshaphala year (natal lagna moved a sign a year).
    fn muntha(&self) -> f64 {
        jyotish::tajaka::muntha(&self.chart, self.varsha_year)
    }

    /// The TP chart's Doc (call `refresh_tp` first).
    fn tp_doc(&mut self) -> Option<&mut Doc> {
        match &mut self.tp {
            Some((_, Ok(d))) => Some(&mut **d),
            _ => None,
        }
    }

    fn window(&mut self, n: u32) -> (f64, f64) {
        let chart = &self.chart;
        *self.windows.entry(n).or_insert_with(|| chart.varga_lagna_window(n))
    }

    /// Name shown in the tab and title, with `*` when there are unsaved changes.
    fn tab_name(&self) -> String {
        if self.dirty {
            format!("*{}", self.display_name())
        } else {
            self.display_name()
        }
    }

    fn display_name(&self) -> String {
        if self.chart.birth.name.is_empty() {
            tr("Untitled").into()
        } else {
            self.chart.birth.name.clone()
        }
    }
}

/// Jagannatha Hora's spelling of divisional chart names.
fn varga_label(n: u32) -> String {
    let name = match n {
        1 => return tr("Birth Chart").into(),
        2 => "Hora",
        3 => "Dreshkana",
        4 => "Chaturthamsha",
        5 => "Panchamsha",
        6 => "Shashthamsha",
        7 => "Saptamsha",
        8 => "Ashtamsha",
        9 => "Navamsha",
        10 => "Dasamsha",
        11 => "Rudramsha",
        12 => "Dwadasamsha",
        16 => "Shodasamsha",
        20 => "Vimsamsha",
        24 => "Chaturvimsamsha",
        27 => "Nakshatramsha",
        30 => "Trimsamsha",
        40 => "Khavedamsha",
        45 => "Akshavedamsha",
        60 => "Shashtyamsha",
        varga::D3_SOMANATHA => "Somanatha Drekkana",
        varga::D3_JAGANNATHA => "Jagannatha Drekkana",
        // The Iyer variants spell their varga as the standard one does.
        n if varga::IYER.contains(&n) => {
            let base = varga_label(varga::base_of(n));
            return format!("{} {}", varga::short_name(n), base.split_once(' ').map_or("", |s| s.1));
        }
        n if varga::VARIANTS.contains(&n) => return varga::varga_title(n),
        _ => "Varga",
    };
    format!("{} {name}", varga::short_name(n))
}

/// The Tools menu, in order: Alt+1 … Alt+0, then Alt+, and Alt+. open them.
// i18n: translated where shown.
const TOOLS: [&str; 12] = [
    "Shadbala",
    "Yogas",
    "Ashtakavarga",
    "Vimsopaka Bala",
    "Sahams",
    "Chart Deities",
    "Avasthas",
    "Upagrahas",
    "Nakshatra Table",
    "Birth Panchanga",
    "Bhava Bala",
    "Western Aspects",
];

/// Where the top bar's submenus are noted each frame (for ←/→).
const SUBMENUS: &str = "top_menu_submenus";

/// A submenu of a top-bar menu: its button and, while open, its layer.
#[derive(Clone)]
struct SubmenuEntry {
    button: egui::Id,
    layer: Option<egui::LayerId>,
}

/// The items that can be clicked in `layer` (a menu or submenu) this frame,
/// top to bottom.
fn menu_items(ctx: &egui::Context, layer: egui::LayerId) -> Vec<egui::Id> {
    let mut items: Vec<(f32, egui::Id)> = ctx.viewport(|vp| {
        vp.this_pass
            .widgets
            .get_layer(layer)
            // Not the menu window's own handle ("move").
            // (Labels sense clicks for text selection but are not focusable.)
            .filter(|w| w.enabled && w.sense.is_focusable() && w.id != layer.id.with("move"))
            .map(|w| (w.rect.top(), w.id))
            .collect()
    });
    items.sort_by(|a, b| a.0.total_cmp(&b.0));
    items.into_iter().map(|x| x.1).collect()
}

/// The topmost item of `layer` (a submenu).
fn first_item(ctx: &egui::Context, layer: egui::LayerId) -> Option<egui::Id> {
    menu_items(ctx, layer).first().copied()
}

/// A submenu in a top-bar menu, which → opens and ← closes from the keyboard.
fn top_submenu<R>(
    ui: &mut egui::Ui,
    text: impl Into<egui::WidgetText>,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<Option<R>> {
    let r = ui.menu_button(text.into(), |ui| (ui.layer_id(), add(ui)));
    let entry = SubmenuEntry { button: r.response.id, layer: r.inner.as_ref().map(|x| x.0) };
    ui.ctx().data_mut(|d| d.get_temp_mut_or_default::<Vec<SubmenuEntry>>(egui::Id::new(SUBMENUS)).push(entry));
    egui::InnerResponse::new(r.inner.map(|x| x.1), r.response)
}

/// The top bar's menus, in order. Settings opens its window.
// i18n: translated where shown.
pub(crate) const MENUS: [&str; 7] = ["File", "View", "Time", "Tools", "Settings", "Pages", "Help"];
const SETTINGS_MENU: usize = 4;

/// The letter that opens each of the [`MENUS`] with Alt, in the language in
/// use.
pub(crate) fn menu_letters() -> [char; 7] {
    letters_of(MENUS.map(tr))
}

/// Each title's first letter that no earlier title has (File F, Time T,
/// Tools O). A title without a free Latin letter takes that of the English one.
fn letters_of(titles: [&str; 7]) -> [char; 7] {
    let mut letters = ['\0'; 7];
    for i in 0..7 {
        let free = titles[i]
            .chars()
            .chain(MENUS[i].chars())
            .map(|c| c.to_ascii_uppercase())
            .find(|c| c.is_ascii_uppercase() && !letters.contains(c));
        letters[i] = free.unwrap_or('\0');
    }
    letters
}

/// A top-bar menu title with the first `letter` in it underlined while Alt
/// is held (Alt+that letter opens it).
fn mnemonic(font: &egui::FontId, text: &str, letter: char, alt: bool) -> egui::WidgetText {
    let mut job = egui::text::LayoutJob::default();
    let at = text.find(|c: char| c.eq_ignore_ascii_case(&letter)).filter(|_| alt);
    for (i, ch) in text.char_indices() {
        let mut format = egui::TextFormat::simple(font.clone(), egui::Color32::PLACEHOLDER);
        if Some(i) == at {
            format.underline = egui::Stroke::new(1.0, egui::Color32::PLACEHOLDER);
        }
        job.append(ch.encode_utf8(&mut [0; 4]), 0.0, format);
    }
    job.into()
}

/// A page of panels; every tab shows the same page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    /// Two charts, dasas, the table and a small chart.
    Home,
    /// 3×3 grids of small charts.
    Vargas,
    Vargas2,
    /// Home's layout for the Varshaphala (Tajaka annual) chart.
    Varshaphala,
    /// Home's layout for the Tithi Pravesha (annual) chart.
    TithiPravesha,
    /// A Western wheel, its birth data and aspect grid (bi-wheel too).
    Western,
}

impl Page {
    pub const ALL: [Page; 6] =
        [Page::Home, Page::Vargas, Page::Vargas2, Page::Varshaphala, Page::Western, Page::TithiPravesha];

    /// Name in the saved page list.
    fn key(self) -> &'static str {
        match self {
            Page::Home => "home",
            Page::Vargas => "vargas",
            Page::Vargas2 => "vargas2",
            Page::Varshaphala => "varshaphala",
            Page::TithiPravesha => "tp",
            Page::Western => "western",
        }
    }

    fn from_key(key: &str) -> Option<Page> {
        Page::ALL.into_iter().find(|p| p.key() == key)
    }

    // i18n: translated where shown.
    pub fn name(self) -> &'static str {
        match self {
            Page::Home => "Home",
            Page::Vargas => "Vargas",
            Page::Vargas2 => "Vargas 2",
            Page::Varshaphala => "Varshaphala",
            Page::TithiPravesha => "Tithi Pravesha",
            Page::Western => "Western",
        }
    }

    /// Chart slots (big, big, small), dasa panels and table of a Home-like page.
    fn home_like(self) -> Option<([usize; 3], [usize; 2], usize)> {
        match self {
            Page::Home => Some(([0, 1, 2], [0, 1], 0)),
            Page::TithiPravesha => Some(([TP_SLOTS, TP_D9_SLOT, TP_BIRTH_SLOT], [2, 3], 1)),
            Page::Varshaphala => Some(([VARSHA_SLOT, VARSHA_D9_SLOT, VARSHA_BIRTH_SLOT], [5, 6], 3)),
            _ => None,
        }
    }

    /// First chart slot of a grid page.
    fn grid_slot(self) -> Option<usize> {
        match self {
            Page::Home | Page::TithiPravesha | Page::Varshaphala | Page::Western => None,
            Page::Vargas => Some(3),
            Page::Vargas2 => Some(12),
        }
    }
}

/// Chart slots: 0..3 on the Home page, 9 for each grid page, 3 on the
/// Tithi Pravesha page, 3 for the phone and 3 on the Varshaphala page.
const SLOTS: usize = 30;
const TP_SLOTS: usize = 21;
const TP_D9_SLOT: usize = TP_SLOTS + 1;
/// The Tithi Pravesha page's small chart: always the natal chart.
const TP_BIRTH_SLOT: usize = 23;
/// Phone layout: the centre screen's chart and the left screen's two.
const PHONE_D1_SLOT: usize = 24;
const PHONE_LEFT_SLOTS: [usize; 2] = [25, 26];
/// The Varshaphala page's charts: annual D1 and D9, and the natal chart.
const VARSHA_SLOT: usize = 27;
const VARSHA_D9_SLOT: usize = 28;
const VARSHA_BIRTH_SLOT: usize = 29;
/// Phone layout's dasa panel and table.
const PHONE_DASA: usize = 4;
const PHONE_TABLE: usize = 2;
const HOME_SLOTS: usize = 3;
/// Default charts of the grid pages, row by row.
const GRID_PAGES: [u32; 18] = [
    1, 3, 9, 4, 12, 10, 27, 30, 60, // Vargas
    24, 20, 7, 16, 40, 45, 4, 2, 1, // Vargas 2
];

/// Default options of chart slot `i` (a new chart, or a page's Reset).
fn default_slot(i: usize) -> ChartOptions {
    match i {
        0 => ChartOptions::new(1, ChartStyle::Detailed),
        1 => ChartOptions::new(9, ChartStyle::Detailed),
        2 => ChartOptions::new(3, ChartStyle::Compact),
        // Tithi Pravesha page: the TP chart's D1 and D9, and the birth chart.
        TP_SLOTS => ChartOptions { tp: true, ..ChartOptions::new(1, ChartStyle::Detailed) },
        TP_D9_SLOT => ChartOptions { tp: true, ..ChartOptions::new(9, ChartStyle::Detailed) },
        TP_BIRTH_SLOT => ChartOptions::new(1, ChartStyle::Compact),
        PHONE_D1_SLOT => ChartOptions::new(1, ChartStyle::Detailed),
        25 => ChartOptions::new(9, ChartStyle::Detailed),
        26 => ChartOptions::new(3, ChartStyle::Detailed),
        VARSHA_SLOT => ChartOptions { varsha: true, ..ChartOptions::new(1, ChartStyle::Detailed) },
        VARSHA_D9_SLOT => ChartOptions { varsha: true, ..ChartOptions::new(9, ChartStyle::Detailed) },
        VARSHA_BIRTH_SLOT => ChartOptions::new(1, ChartStyle::Compact),
        i => ChartOptions::new(GRID_PAGES[i - HOME_SLOTS], ChartStyle::Compact),
    }
}

/// Default dasa panel `i`.
fn default_dasa(i: usize) -> DasaPanel {
    let panels = [
        DasaPanel::new(DasaChoice::Vimshottari),
        DasaPanel::new(DasaChoice::Narayana(1)),
        DasaPanel { tp: true, ..DasaPanel::new(DasaChoice::TithiAshtottari) },
        DasaPanel { tp: true, ..DasaPanel::new(DasaChoice::Narayana(1)) },
        // Phone: mahadasas only, opened by tapping.
        DasaPanel::new(DasaChoice::Vimshottari),
        // Varshaphala page.
        DasaPanel { varsha: true, ..DasaPanel::new(DasaChoice::Patyayini) },
        DasaPanel { varsha: true, ..DasaPanel::new(DasaChoice::Narayana(1)) },
    ];
    panels.into_iter().nth(i).unwrap_or_else(|| DasaPanel::new(DasaChoice::Vimshottari))
}

/// Default tables showing the TP or Varshaphala chart (Home, Tithi Pravesha
/// page, phone, Varshaphala page).
const DEFAULT_TABLE_TP: [bool; 4] = [false, true, false, false];
const DEFAULT_TABLE_VARSHA: [bool; 4] = [false, false, false, true];

/// The preferences kept between sessions (all but the recent files), as
/// read from storage or a settings file.
struct StoredPrefs {
    prefs: Prefs,
    transit_default: Option<crate::transit_tool::Selection>,
    table_opts: TableOptions,
    phone_table: TableOptions,
    pages: Vec<Page>,
    settings: Settings,
    print: print::PrintTool,
    /// None before the panels' choices were first saved.
    panel_layout: Option<layout::PanelLayout>,
}

impl StoredPrefs {
    /// From storage; anything missing keeps its default.
    fn load(storage: Option<&dyn eframe::Storage>) -> StoredPrefs {
        let mut prefs = Prefs::default();
        let mut transit_default: Option<crate::transit_tool::Selection> = None;
        if let Some(st) = storage {
            if let Some(code) = st.get_string(PREF_LANGUAGE).filter(|c| crate::i18n::valid_code(c)) {
                prefs.language = code;
            }
            if let Some(t) = st.get_string(PREF_THEME).and_then(|s| ThemeChoice::from_key(&s)) {
                prefs.theme = t;
            }
            // 8 karakas unless 7 was chosen and saved.
            prefs.karakas8 = st.get_string(PREF_KARAKAS).as_deref() != Some("7");
            if let Some(t) = st.get_string(PREF_TRANSITS).and_then(|s| crate::transit_tool::Selection::from_pref(&s)) {
                transit_default = Some(t);
            }
            if let Some(l) = st.get_string(PREF_LAYOUT).and_then(|s| chart_view::Layout::from_key(&s)) {
                prefs.chart_layout = l;
            }
            prefs.show_outer = st.get_string(PREF_OUTER).as_deref() != Some("0");
            prefs.show_arudhas = st.get_string(PREF_ARUDHAS).as_deref() == Some("1");
            prefs.hints = st.get_string(PREF_HINTS).as_deref() != Some("0");
            prefs.save_xml = st.get_string(PREF_FORMAT).as_deref() == Some("xml");
            if let Some(h) = st.get_string(PREF_HOUSES).and_then(|s| jyotish::western::HouseSystem::from_key(&s)) {
                prefs.house_system = h;
            }
            if let Some(v) = st.get_string(PREF_ASTEROIDS) {
                let mut flags = v.split(',').map(|f| f == "1");
                for shown in prefs.western_extras.shown.iter_mut() {
                    *shown = flags.next().unwrap_or(*shown);
                }
                prefs.western_extras.other_node = flags.next().unwrap_or(false);
                prefs.western_extras.dsc = flags.next().unwrap_or(false);
                prefs.western_extras.ic = flags.next().unwrap_or(false);
                prefs.western_extras.fortune = flags.next().unwrap_or(false);
            }
            // "2:110,3:103": a varga and the variant it opens.
            if let Some(v) = st.get_string(PREF_VARGA_DEFAULTS) {
                for (base, n) in v.split(',').filter_map(|p| {
                    let (a, b) = p.split_once(':')?;
                    Some((a.parse::<u32>().ok()?, b.parse::<u32>().ok()?))
                }) {
                    let k = jyotish::varga::VARIANT_BASES.iter().position(|&b| b == base);
                    if let Some(k) = k.filter(|_| jyotish::varga::variants_of(base).contains(&n)) {
                        prefs.varga_defaults[k] = n;
                    }
                }
            }
            if let Some(v) = st.get_string(PREF_POPUP_SCALE).and_then(|s| s.parse::<f32>().ok()) {
                let (lo, hi) = dialogs::POPUP_SCALE_RANGE;
                prefs.popup_text_scale = v.clamp(lo, hi);
            }
            if let Some(v) = st.get_string(PREF_ZOOM).and_then(|s| s.parse::<f32>().ok()) {
                let (lo, hi) = dialogs::ZOOM_RANGE;
                prefs.zoom = v.clamp(lo, hi);
            }
        }
        let table_opts =
            storage.and_then(|st| st.get_string(PREF_TABLE)).map(|s| TableOptions::from_pref(&s)).unwrap_or_default();
        let phone_table = storage
            .and_then(|st| st.get_string(PREF_PHONE_TABLE))
            .map(|s| TableOptions::from_pref(&s))
            .unwrap_or_else(|| phone::PhoneState::default().table_opts);
        let pages = storage
            .and_then(|st| st.get_string(PREF_PAGES))
            .map(|v| pages_from_pref(&v))
            .filter(|p| !p.is_empty())
            .unwrap_or_else(|| Page::ALL.to_vec());
        let settings = storage
            .and_then(|st| st.get_string(PREF_SETTINGS))
            .map(|s| dialogs::settings_from_pref(&s))
            .unwrap_or_default();
        let print = print::PrintTool::load(storage);
        let panel_layout = storage.and_then(layout::PanelLayout::load);
        StoredPrefs { prefs, transit_default, table_opts, phone_table, pages, settings, print, panel_layout }
    }
}

/// Settings in memory, as `key=value` lines in a settings file.
#[derive(Default)]
struct PrefMap(std::collections::BTreeMap<String, String>);

impl eframe::Storage for PrefMap {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }

    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.to_string(), value);
    }

    fn remove_string(&mut self, key: &str) {
        self.0.remove(key);
    }

    fn flush(&mut self) {}
}

/// First line of a settings file.
const SETTINGS_HEADER: &str = "# NewAstro settings";

impl PrefMap {
    fn to_text(&self) -> String {
        let mut out = format!("{SETTINGS_HEADER}\n");
        for (k, v) in &self.0 {
            out.push_str(&format!("{k}={}\n", v.replace('\n', " ")));
        }
        out
    }

    /// A settings file's `key=value` lines (comments and blank lines skipped).
    fn from_text(text: &str) -> Result<PrefMap, String> {
        if !text.trim_start().starts_with(SETTINGS_HEADER) {
            return Err(tr("This is not a NewAstro settings file.").into());
        }
        let mut map = PrefMap::default();
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            if let Some((k, v)) = line.split_once('=') {
                map.0.insert(k.trim().to_string(), v.to_string());
            }
        }
        Ok(map)
    }
}

/// One open chart with its own panel layout.
pub struct Tab {
    pub doc: Doc,
    slots: [ChartOptions; SLOTS],
    /// Dasa panels: two on Home, two on the Tithi Pravesha page, the phone's,
    /// two on the Varshaphala page.
    dasa: [DasaPanel; 7],
    /// Tables (Home, Tithi Pravesha page, phone, Varshaphala page) showing
    /// the TP or the Varshaphala chart.
    table_tp: [bool; 4],
    table_varsha: [bool; 4],
    /// Planet or sign under the pointer when a chart's context menu was opened.
    menu_target: [Option<Target>; SLOTS],
    /// Birth data as in the file (or as created), for Ctrl+Shift+Z.
    saved_birth: BirthData,
    /// Times before each time change, for Ctrl+Z (latest last).
    time_undo: Vec<jyotish::time::DateTime>,
    /// Free-text notes of an `.xml` chart (File ▸ Notes); None for `.jhd`
    /// files and charts not saved yet, which have no place for them.
    notes: Option<String>,
    /// The Western page's outer wheel, when it shows a bi-wheel.
    western: Option<western::Outer>,
    /// The Western point whose aspects are highlighted.
    western_focus: crate::western_view::Focus,
    /// The Western wheel shows the solar return (of the Varshaphala year)
    /// instead of the natal chart.
    western_sr: bool,
    /// The Western wheel shows the secondary progressed chart instead of the
    /// natal chart.
    western_prog: Option<Chart>,
    /// The date (UT Julian day) the secondary progressions are for: set to
    /// now when they are first shown.
    prog_target: Option<f64>,
    /// Time changes move the bi-wheel's outer chart (on the Western page).
    western_time_outer: bool,
}

impl Tab {
    /// A tab with the panel choices of `like` (the current tab's, or the
    /// remembered ones).
    fn new(doc: Doc, like: &layout::PanelLayout) -> Tab {
        let (saved_birth, time_undo) = (doc.chart.birth.clone(), Vec::new());
        let (table_tp, table_varsha) = like.tables();
        Tab {
            doc,
            slots: like.slots(),
            dasa: like.dasa(),
            table_tp,
            table_varsha,
            menu_target: [None; SLOTS],
            saved_birth,
            time_undo,
            notes: None,
            western: None,
            western_focus: None,
            western_sr: false,
            western_prog: None,
            prog_target: None,
            western_time_outer: false,
        }
    }
}

pub struct NewAstroApp {
    tabs: Vec<Tab>,
    current: usize,
    page: Page,
    /// The pages in the user's order (Pages ▸ Edit pages: reordered, some
    /// deleted); PgUp/PgDown and the page menus follow it.
    pages: Vec<Page>,
    /// The Edit pages window, and the page selected in it.
    pages_edit_open: bool,
    pages_selected: usize,
    /// The Western wheel is on screen (this frame's page or phone screen).
    western_shown: bool,
    settings: Settings,
    prefs: Prefs,
    /// The panels' choices (charts, dasas, annual tables) for a tab opened
    /// with no other open: the last ones used, kept between sessions.
    panel_layout: layout::PanelLayout,
    /// File ▸ Open Recent: the last files opened or saved, newest first.
    recent: Vec<PathBuf>,
    table_opts: TableOptions,
    av_tool: AshtakavargaTool,
    shadbala_tool: crate::tools::ShadbalaTool,
    vimsopaka_tool: crate::tools::VimsopakaTool,
    bhavabala_tool: crate::tools::ShadbalaTool,
    time_tool: TimeTool,
    sign_change: crate::tools::SignChangeTool,
    planet_return: crate::tools::PlanetReturnTool,
    panchanga: crate::tools::PanchangaTool,
    tp_year_tool: crate::tools::TpYearTool,
    varsha_year_tool: crate::tools::TpYearTool,
    /// The Western page's Secondary Progressions ▸ Date… window.
    prog_date_open: bool,
    sahams: crate::tools::SahamsTool,
    upagrahas: crate::tools::UpagrahasTool,
    varnadas: crate::tools::VarnadasTool,
    compression: crate::tools::CompressionTool,
    go_to_date: crate::dasa_view::GoToDateTool,
    dasa_options: crate::dasa_view::DasaOptionsTool,
    deities: crate::tools::DeitiesTool,
    avasthas: crate::tools::AvasthasTool,
    planet_info: crate::planet_info::PlanetInfoTool,
    lagna_info: crate::planet_info::LagnaInfoTool,
    descriptions: crate::descriptions::Descriptions,
    nakshatra_desc: crate::descriptions::NakshatraTool,
    yogas: crate::tools::YogasTool,
    nakshatra_table: crate::tools::NakshatraTableTool,
    /// File ▸ Print: the PDF report's pages and options.
    print: print::PrintTool,
    /// The logo for the About window, loaded when first shown.
    logo: Option<egui::TextureHandle>,
    /// Charts for 3+ Transit List events from the clipboard, awaiting a yes.
    pending_events: Option<Vec<BirthData>>,
    transit_tool: crate::transit_tool::TransitTool,
    /// A chart panel (screen rect) to copy to the clipboard, and frames left
    /// before capturing it (so the context menu has closed).
    copy_chart: Option<(Rect, u8)>,
    /// The zoom last given to egui, to tell a Settings change from Ctrl +/−.
    applied_zoom: Option<f32>,
    /// The tab being dragged in the tab bar, if any.
    tab_drag: Option<usize>,
    /// Which tabs the bar shows when they do not all fit.
    tab_scroll: TabScroll,
    /// A copy is being captured: keep tooltips off the charts.
    capturing: bool,
    /// A close waiting for the user to decide about unsaved changes.
    pending_close: Option<CloseRequest>,
    /// After a batch save on quitting: the charts with a file of their own,
    /// still to be asked about one by one.
    overwrite_queue: Vec<usize>,
    /// Set once the user has confirmed quitting.
    allow_exit: bool,
    form: Option<BirthForm>,
    settings_open: bool,
    /// The one of [`MENUS`] asked for with Alt+its letter, opened as the bar is drawn.
    menu_key: Option<usize>,
    /// A message to show (as the Error window, but not an error).
    message: Option<String>,
    /// Import settings on Android: the `.txt` files to pick from.
    settings_files: Option<Vec<PathBuf>>,
    /// Keyboard in the top bar's menus: a menu is open (←/→ and Enter are
    /// then taken from egui's input), ←/→ pressed, Enter or Space pressed.
    top_menu_open: bool,
    menu_step: Option<i32>,
    menu_enter: bool,
    /// → opened a submenu: the focus moves into it once its items are
    /// drawn (frames left to wait for them).
    menu_into_sub: u8,
    /// ↓ (1) or ↑ (-1) in an open menu: the next or previous item.
    menu_vertical: Option<i32>,
    /// File ▸ Notes: the current chart's notes.
    notes_open: bool,
    /// The Western page's aspect table, expanded in a window.
    aspects_open: bool,
    /// The Western readings window: what it shows.
    readings: Option<western::Readings>,
    /// The Western page's Info table.
    info_open: bool,
    about_open: bool,
    /// The keyboard shortcuts window (F1).
    shortcuts_open: bool,
    /// The phone (portrait) layout's state.
    phone: phone::PhoneState,
    /// The in-app chart library: Android's File ▸ Open, and File ▸ Chart Browser.
    library_open: bool,
    /// Desktop: the folder File ▸ Chart Browser shows.
    #[cfg_attr(target_os = "android", allow(dead_code))]
    browser_dir: Option<PathBuf>,
    /// Where the "Transit" chart the app opens with is cast (File ▸ Set
    /// default place).
    default_place: crate::default_place::DefaultPlace,
    /// The library picks the Western page's outer wheel, not a chart to open.
    #[cfg(target_os = "android")]
    library_bi_wheel: bool,
    /// The Saved charts window's search, opened folders, file list and filter.
    library: windows::Library,
    /// Android: offer to keep charts in Documents/NewAstro (once).
    #[cfg(target_os = "android")]
    storage_prompt: bool,
    error: Option<String>,
}

/// Marks the screenshot taken for "Copy chart as image".
struct CopyChartTag;

#[derive(Clone, Copy, Debug, PartialEq)]
enum CloseRequest {
    Tab(usize),
    App,
}

const PREF_LANGUAGE: &str = "language";
const PREF_THEME: &str = "theme";
const PREF_KARAKAS: &str = "karakas";
const PREF_TABLE: &str = "table";
/// The phone layout's table columns (compact by default).
const PREF_PHONE_TABLE: &str = "phone_table";
const PREF_POPUP_SCALE: &str = "popup_text_scale";
const PREF_ZOOM: &str = "zoom";
const PREF_HINTS: &str = "hints";
/// File ▸ Open Recent, one path per line.
const PREF_RECENT: &str = "recent_files";
/// The folder File ▸ Chart Browser shows (desktop).
const PREF_BROWSER_DIR: &str = "chart_browser_dir";
/// File ▸ Set default place ([`crate::default_place::DefaultPlace::to_pref`]).
const PREF_DEFAULT_PLACE: &str = "default_place";
/// How many files File ▸ Open Recent lists.
const RECENT_MAX: usize = 10;
/// Format of new charts' files: "jhd" or "xml" (Settings).
const PREF_FORMAT: &str = "file_format";
const PREF_HOUSES: &str = "western_houses";
/// 0/1 flags: Chiron, Ceres, Pallas, Juno, Vesta, then the other node.
const PREF_ASTEROIDS: &str = "western_asteroids";
const PREF_VARGA_DEFAULTS: &str = "varga_defaults";
const PREF_LAYOUT: &str = "chart_layout";
const PREF_PAGES: &str = "pages";
/// The kind of device a settings file was written on ("desktop", "phone",
/// "tablet"): its interface sizes are only taken on the same kind.
const PREF_DEVICE: &str = "device";

/// Where Import settings looks for `.txt` files on Android (Documents/NewAstro);
/// in screenshot mode, `NEWASTRO_SETTINGS_DIR`.
fn settings_dir() -> Option<PathBuf> {
    #[cfg(target_os = "android")]
    return crate::platform::charts_dir();
    #[cfg(not(target_os = "android"))]
    return std::env::var("NEWASTRO_SETTINGS_DIR").ok().map(PathBuf::from);
}

fn device_kind() -> &'static str {
    if !cfg!(target_os = "android") {
        "desktop"
    } else if crate::platform::TABLET.load(std::sync::atomic::Ordering::Relaxed) {
        "tablet"
    } else {
        "phone"
    }
}

/// "home,vargas,western": the pages in order (unknown names left out).
fn pages_from_pref(v: &str) -> Vec<Page> {
    let mut pages: Vec<Page> = Vec::new();
    for p in v.split(',').filter_map(Page::from_key) {
        if !pages.contains(&p) {
            pages.push(p);
        }
    }
    pages
}
const PREF_TRANSITS: &str = "transit_list";
/// Calculation settings (Settings window).
const PREF_SETTINGS: &str = "calc_settings";
/// The "on all charts" toggles (Ctrl+Shift+H / Ctrl+Shift+A).
const PREF_OUTER: &str = "show_outer";
const PREF_ARUDHAS: &str = "show_arudhas";

impl NewAstroApp {
    pub fn new(initial: Vec<PathBuf>, storage: Option<&dyn eframe::Storage>) -> Self {
        let StoredPrefs { prefs, transit_default, table_opts, phone_table, pages, settings, print, panel_layout } =
            StoredPrefs::load(storage);
        // Before the panels were saved: the "on all charts" toggles on the defaults.
        let panel_layout = panel_layout.unwrap_or_else(|| {
            let mut l = layout::PanelLayout::default();
            l.set_on_all(|o| {
                o.show_outer = prefs.show_outer;
                o.show_arudhas = prefs.show_arudhas;
            });
            l
        });
        let mut phone = phone::PhoneState::default();
        phone.table_opts = phone_table;
        let mut app = NewAstroApp {
            tabs: Vec::new(),
            current: 0,
            page: Page::Home,
            pages,
            pages_edit_open: false,
            pages_selected: 0,
            western_shown: false,
            settings,
            prefs,
            panel_layout,
            recent: storage.and_then(|st| st.get_string(PREF_RECENT)).map(|s| recent_from_pref(&s)).unwrap_or_default(),
            table_opts,
            av_tool: Default::default(),
            shadbala_tool: Default::default(),
            vimsopaka_tool: Default::default(),
            bhavabala_tool: Default::default(),
            time_tool: TimeTool::default(),
            sign_change: Default::default(),
            planet_return: Default::default(),
            panchanga: Default::default(),
            tp_year_tool: Default::default(),
            varsha_year_tool: crate::tools::TpYearTool::varsha(),
            prog_date_open: false,
            sahams: Default::default(),
            upagrahas: Default::default(),
            varnadas: Default::default(),
            compression: Default::default(),
            go_to_date: Default::default(),
            dasa_options: Default::default(),
            deities: Default::default(),
            avasthas: Default::default(),
            planet_info: Default::default(),
            lagna_info: Default::default(),
            descriptions: Default::default(),
            nakshatra_desc: Default::default(),
            yogas: Default::default(),
            nakshatra_table: Default::default(),
            print,
            logo: None,
            pending_events: None,
            transit_tool: Default::default(),
            copy_chart: None,
            applied_zoom: None,
            tab_drag: None,
            tab_scroll: Default::default(),
            capturing: false,
            pending_close: None,
            overwrite_queue: Vec::new(),
            allow_exit: false,
            form: None,
            settings_open: false,
            menu_key: None,
            message: None,
            settings_files: None,
            top_menu_open: false,
            menu_step: None,
            menu_enter: false,
            menu_into_sub: 0,
            menu_vertical: None,
            notes_open: false,
            aspects_open: false,
            readings: None,
            info_open: false,
            about_open: false,
            shortcuts_open: false,
            phone,
            library_open: false,
            browser_dir: storage
                .and_then(|st| st.get_string(PREF_BROWSER_DIR))
                .filter(|s| !s.is_empty())
                .map(PathBuf::from),
            default_place: storage
                .and_then(|st| st.get_string(PREF_DEFAULT_PLACE))
                .and_then(|s| crate::default_place::DefaultPlace::from_pref(&s))
                .unwrap_or_default(),
            #[cfg(target_os = "android")]
            library_bi_wheel: false,
            library: Default::default(),
            #[cfg(target_os = "android")]
            storage_prompt: crate::platform::storage_prompt_due(),
            error: None,
        };
        #[cfg(feature = "screenshot")]
        dev::before_charts(&mut app);
        // Without files to open: a "Transit" chart for now at the default place.
        if initial.is_empty() {
            let b = app.default_place.chart_at(jyotish::time::now_jd_ut());
            app.add_tab(&b, None);
        }
        for path in initial {
            app.open_path(path);
        }
        if let Some(t) = transit_default {
            app.transit_tool.sel = t.clone();
            app.transit_tool.default = t;
        }
        #[cfg(feature = "screenshot")]
        dev::after_charts(&mut app);
        app
    }

    fn add_tab(&mut self, birth: &BirthData, path: Option<PathBuf>) {
        match Doc::new(birth, self.settings, path) {
            Ok(doc) => {
                // The current tab's panel choices, or the remembered ones.
                let like = self.tabs.get(self.current).map(layout::PanelLayout::of);
                let tab = Tab::new(doc, like.as_ref().unwrap_or(&self.panel_layout));
                self.tabs.push(tab);
                self.current = self.tabs.len() - 1;
            }
            Err(e) => self.error = Some(e),
        }
    }

    fn close_tab(&mut self, i: usize) {
        // The last tab's choices for the next one opened.
        if self.tabs.len() == 1 {
            self.panel_layout = layout::PanelLayout::of(&self.tabs[0]);
        }
        if i < self.tabs.len() {
            self.tabs.remove(i);
            if self.current > i || self.current >= self.tabs.len() {
                self.current = self.current.saturating_sub(1);
            }
        }
    }

    fn open_path(&mut self, path: PathBuf) {
        match fileio::load(&path) {
            Ok(mut b) => {
                if b.name.is_empty() {
                    b.name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                }
                let notes = fileio::load_notes(&path);
                remember_recent(&mut self.recent, &path);
                self.add_tab(&b, Some(path));
                if let Some(tab) = self.tabs.last_mut() {
                    tab.notes = notes;
                }
            }
            Err(e) => self.error = Some(e),
        }
    }

    fn recompute_all(&mut self) {
        let settings = self.settings;
        let mut errors = Vec::new();
        for tab in &mut self.tabs {
            match tab.doc.recomputed(&tab.doc.chart.birth, settings, tab.doc.dirty) {
                Ok(d) => tab.doc = d,
                Err(e) => errors.push(e),
            }
        }
        if let Some(e) = errors.pop() {
            self.error = Some(e);
        }
    }

    /// Android: the in-app chart library.
    #[cfg(target_os = "android")]
    fn open_dialog(&mut self) {
        self.library_open = true;
    }

    #[cfg(not(target_os = "android"))]
    fn open_dialog(&mut self) {
        if let Some(paths) = rfd::FileDialog::new().add_filter(tr("Birth data"), &["jhd", "xml"]).pick_files() {
            for path in paths {
                self.open_path(path);
            }
        }
    }

    /// File ▸ Chart Browser: the library window, its filter open on Android
    /// (where File ▸ Open shows the same charts).
    fn open_chart_browser(&mut self) {
        self.library_open = true;
        #[cfg(target_os = "android")]
        {
            self.library_bi_wheel = false;
            self.library.filter_open = true;
            self.library.arrange = true;
        }
    }

    /// A chart picked in the library: opened (on Android, the library
    /// closes; on the desktop it stays, to open more), or on Android put
    /// around the Western page's chart.
    fn library_pick(&mut self, path: PathBuf) {
        #[cfg(target_os = "android")]
        {
            if std::mem::take(&mut self.library_bi_wheel) {
                self.bi_wheel_from_file(&path);
            } else {
                self.open_path(path);
            }
            self.library_open = false;
        }
        #[cfg(not(target_os = "android"))]
        self.open_path(path);
    }

    /// Ctrl+L: the newest recent file that is not open in a tab.
    #[cfg_attr(target_os = "android", allow(dead_code))]
    fn reopen_candidate(&self) -> Option<PathBuf> {
        let open: Vec<PathBuf> = self.tabs.iter().filter_map(|t| t.doc.path.as_deref()).map(canonical).collect();
        self.recent.iter().find(|p| !open.contains(&canonical(p))).cloned()
    }

    /// Open a file from File ▸ Open Recent, dropping it from the list when it is gone.
    fn open_recent(&mut self, path: PathBuf) {
        if path.exists() {
            self.open_path(path);
        } else {
            self.recent.retain(|p| *p != path);
            self.error = Some(trf!("{path} no longer exists.", path = path.display()));
        }
    }

    /// Whether the current chart can keep notes: an `.xml` chart, or one not
    /// saved yet when new charts are saved as `.xml` (Settings).
    fn notes_available(&self) -> bool {
        self.tabs.get(self.current).is_some_and(|t| t.notes.is_some() || (t.doc.path.is_none() && self.prefs.save_xml))
    }

    /// Open File ▸ Notes when the current chart can keep notes.
    fn open_notes(&mut self) {
        if !self.notes_available() {
            return;
        }
        if let Some(tab) = self.tabs.get_mut(self.current) {
            tab.notes.get_or_insert_with(String::new);
            self.notes_open = true;
        }
    }

    /// File ▸ Notes: the current `.xml` chart's notes, edited in place (an
    /// edit marks the chart unsaved).
    fn notes_window(&mut self, ctx: &egui::Context) {
        let mut open = self.notes_open;
        // (Switching to a chart not saved yet, with .xml as the format for new charts.)
        let fresh_xml = self.prefs.save_xml;
        let Some(tab) = self.tabs.get_mut(self.current) else {
            self.notes_open = false;
            return;
        };
        if tab.doc.path.is_none() && fresh_xml {
            tab.notes.get_or_insert_with(String::new);
        }
        let name = tab.doc.display_name();
        let screen = ctx.content_rect();
        let narrow = crate::widgets::narrow(ctx);
        crate::widgets::window(ctx, "Notes").open(&mut open).resizable(!narrow).vscroll(false).show(ctx, |ui| {
            let width = if narrow { screen.width() - 48.0 } else { (screen.width() * 0.5).clamp(360.0, 640.0) };
            ui.set_width(width);
            ui.label(egui::RichText::new(&name).strong());
            let Some(notes) = tab.notes.as_mut() else {
                ui.weak(tr("Only .xml charts keep notes."));
                return;
            };
            egui::ScrollArea::vertical().max_height(screen.height() * if narrow { 0.5 } else { 0.6 }).show(ui, |ui| {
                let edit = egui::TextEdit::multiline(notes).desired_width(f32::INFINITY).desired_rows(12);
                if ui.add(edit).changed() {
                    tab.doc.dirty = true;
                }
            });
            ui.weak(trf!("Saved with the chart ({keys}).", keys = keys("Ctrl+S")));
        });
        self.notes_open = open;
    }

    /// Save tab `i` to its own file, in its format (`.jhd` or Jagannatha
    /// Hora's `.xml`), or ask for a file name in format `save_as` (also when
    /// the tab has no file yet: `.jhd`). Returns false if nothing was saved.
    fn save_tab(&mut self, i: usize, save_as: Option<FileFormat>) -> bool {
        let Some(tab) = self.tabs.get(i) else { return false };
        let own = tab.doc.path.as_ref().and_then(|p| FileFormat::of(p).map(|f| (p.clone(), f)));
        let (path, format) = match (own, save_as) {
            (Some((p, f)), None) => (Some(p), f),
            (_, format) => {
                let format = format.unwrap_or(self.default_format(tab));
                let ext = format.extension();
                let default = format!("{}.{ext}", tab.doc.display_name().replace(' ', ""));
                #[cfg(not(target_os = "android"))]
                let picked =
                    rfd::FileDialog::new().add_filter(format.label(), &[ext]).set_file_name(default).save_file();
                // Android: into the in-app chart library, by name.
                #[cfg(target_os = "android")]
                let picked: Option<PathBuf> = crate::platform::charts_dir().map(|d| d.join(&default));
                (picked, format)
            }
        };
        let Some(path) = path else { return false };
        self.write_tab(i, path, format, true)
    }

    /// The format a chart is first saved in: the one in Settings, but .xml
    /// when it has notes, so they are not lost.
    fn default_format(&self, tab: &Tab) -> FileFormat {
        let has_notes = tab.notes.as_deref().is_some_and(|n| !n.is_empty());
        if self.prefs.save_xml || has_notes {
            FileFormat::Xml
        } else {
            FileFormat::Jhd
        }
    }

    /// Write tab `i` to `path` and mark it saved; `recent` adds the file to
    /// the recent charts.
    fn write_tab(&mut self, i: usize, path: PathBuf, format: FileFormat, recent: bool) -> bool {
        let Some(tab) = self.tabs.get(i) else { return false };
        let birth = &tab.doc.chart.birth;
        let result = match format {
            FileFormat::Jhd => fileio::save_jhd(&path, birth),
            // An .xml keeps the events and notes of the file the chart came from.
            FileFormat::Xml => {
                let from = tab.doc.path.as_deref().filter(|p| FileFormat::of(p) == Some(FileFormat::Xml));
                fileio::save_xml(&path, birth, tab.notes.as_deref(), from)
            }
        };
        match result {
            Ok(()) => {
                let tab = &mut self.tabs[i];
                // A .jhd keeps no notes; an .xml always can.
                tab.notes = match format {
                    FileFormat::Jhd => None,
                    FileFormat::Xml => Some(tab.notes.take().unwrap_or_default()),
                };
                tab.saved_birth = tab.doc.chart.birth.clone();
                if recent {
                    remember_recent(&mut self.recent, &path);
                }
                tab.doc.path = Some(path);
                tab.doc.dirty = false;
                true
            }
            Err(e) => {
                self.error = Some(e);
                false
            }
        }
    }

    /// Close a tab, asking first if it has unsaved changes.
    fn request_close_tab(&mut self, i: usize) {
        match self.tabs.get(i) {
            Some(t) if t.doc.dirty => self.pending_close = Some(CloseRequest::Tab(i)),
            Some(_) => self.close_tab(i),
            None => {}
        }
    }

    /// Move the current chart's birth time; marks it as changed.
    /// Move the current chart to the first second of the next (or previous)
    /// sign of its D-`n` lagna; on a TP or Varshaphala chart (`annual`), move
    /// the birth time so that chart's lagna changes sign.
    fn step_lagna(&mut self, n: u32, forward: bool, annual: Option<Source>) {
        let Some(tab) = self.tabs.get(self.current) else { return };
        let chart = &tab.doc.chart;
        let (tp_year, varsha_year) = (tab.doc.tp_year, tab.doc.varsha_year);
        let tp = |c: &Chart| jyotish::tp::tp_chart(c, tp_year).map(|r| r.0);
        let varsha = |c: &Chart| jyotish::tajaka::annual_chart(c, varsha_year).map(|r| r.0);
        let jd = match annual {
            Some(Source::Tp) => jyotish::tp::annual_lagna_step(chart, n, forward, &tp),
            Some(Source::Varsha) => jyotish::tp::annual_lagna_step(chart, n, forward, &varsha),
            _ => chart.varga_lagna_step(n, forward),
        };
        match jd {
            Ok(jd) => {
                let dt = jyotish::time::DateTime::from_jd_ut(jd, chart.birth.utc_offset());
                self.set_time(dt, true);
            }
            Err(e) => self.error = Some(e),
        }
    }

    fn shift_time(&mut self, unit: TimeUnit, amount: i64) {
        if self.time_moves_outer() {
            self.shift_outer_time(unit, amount);
            return;
        }
        let Some(tab) = self.tabs.get(self.current) else { return };
        let dt = tab.doc.chart.birth.datetime.shifted(unit, amount);
        self.set_time(dt, true);
    }

    /// Set the current chart's time (not saved to its file). `undoable` keeps
    /// the old time for Ctrl+Z. The chart counts as changed unless it is back
    /// to what is in its file.
    fn set_time(&mut self, dt: jyotish::time::DateTime, undoable: bool) {
        let Some(tab) = self.tabs.get_mut(self.current) else { return };
        let mut birth = tab.doc.chart.birth.clone();
        let old = birth.datetime;
        birth.datetime = dt;
        match tab.doc.recomputed(&birth, self.settings, birth != tab.saved_birth) {
            Ok(d) => {
                if undoable {
                    tab.time_undo.push(old);
                    // Plenty, and bounded.
                    if tab.time_undo.len() > 500 {
                        tab.time_undo.remove(0);
                    }
                }
                tab.doc = d;
            }
            Err(e) => self.error = Some(e),
        }
    }

    /// Ctrl+Z: back to the time before the last time change.
    fn undo_time(&mut self) {
        let Some(dt) = self.tabs.get_mut(self.current).and_then(|t| t.time_undo.pop()) else { return };
        self.set_time(dt, false);
    }

    /// Ctrl+Shift+Z: back to the time in the chart's file (itself undoable).
    fn revert_time(&mut self) {
        let Some(tab) = self.tabs.get(self.current) else { return };
        let saved = tab.saved_birth.datetime;
        if tab.doc.chart.birth.datetime != saved {
            self.set_time(saved, true);
        }
    }

    /// File ▸ New (clipboard): a New chart form filled from birth data on the
    /// clipboard (Astro-Databank format), for the user to check and create.
    fn new_chart_from_clipboard(&mut self) {
        let text = crate::platform::read_clipboard_text();
        let text = match text {
            Ok(t) => t,
            Err(e) => {
                self.error = Some(trf!("Could not read the clipboard: {e}", e = e));
                return;
            }
        };
        self.new_chart_from_text(&text);
    }

    /// New chart(s) from pasted text: Transit List lines, or birth data.
    fn new_chart_from_text(&mut self, text: &str) {
        // Lines copied from the Transit List: charts at the current chart's
        // place, cast straight away (asking first for three or more).
        if let Some(tab) = self.tabs.get(self.current) {
            let events = crate::transit_tool::event_charts(text, &tab.doc.chart);
            if events.len() >= 3 {
                self.pending_events = Some(events);
                return;
            }
            if !events.is_empty() {
                self.add_event_charts(events);
                return;
            }
        }
        let parsed = crate::import::parse(text);
        if !parsed.is_useful() {
            self.error =
                Some(tr("The clipboard has no birth data. Copy an Astro-Databank entry and try again.").into());
            return;
        }
        self.new_chart_form(false);
        let Some(form) = &mut self.form else { return };
        form.fill_from(&parsed);
        // Astro-Databank's own Sun, Moon and ascendant: when the chart agrees
        // with all three, cast it straight away; otherwise say which differ.
        let has_all = parsed.checks.len() == 3 && parsed.time.is_some();
        if !has_all {
            return;
        }
        let template = self.tabs.get(self.current).map(|t| t.doc.chart.birth.clone()).unwrap_or_default();
        let birth = form.to_birth(&template);
        let tropical = jyotish::Settings { tropical: true, ..self.settings };
        let Ok(chart) = Chart::compute(&birth, tropical) else { return };
        let differ = crate::import::check_positions(&parsed.checks, |b| chart.lon(b));
        if differ.is_empty() {
            self.form = None;
            self.add_tab(&birth, None);
            if let Some(t) = self.tabs.last_mut() {
                t.doc.dirty = true;
            }
        } else {
            form.import_note.push(trf!(
                "Astro-Databank's tropical positions differ: {positions}. Check the time and time zone.",
                positions = differ.join("; ")
            ));
        }
    }

    fn add_event_charts(&mut self, events: Vec<BirthData>) {
        for b in events {
            self.add_tab(&b, None);
            if let Some(t) = self.tabs.last_mut() {
                t.doc.dirty = true;
            }
        }
    }

    /// Confirm casting the charts of many Transit List events.
    fn events_prompt(&mut self, ctx: &egui::Context) {
        let Some(events) = &self.pending_events else { return };
        let n = events.len();
        let place = events.first().map(|b| b.place()).unwrap_or_default();
        let mut choice = None;
        egui::Modal::new(egui::Id::new("transit_events")).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 48.0).min(420.0));
            ui.heading(tr("Charts from the clipboard"));
            ui.add_space(4.0);
            ui.label(trf!(
                "The clipboard has {n} Transit List events. Cast a chart for each, at {place}?",
                n = n,
                place = place
            ));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(trf!("Cast {n} charts", n = n)).clicked() {
                    choice = Some(true);
                }
                if ui.button(tr("Cancel")).clicked() {
                    choice = Some(false);
                }
            });
        });
        match choice {
            Some(true) => {
                if let Some(events) = self.pending_events.take() {
                    self.add_event_charts(events);
                }
            }
            Some(false) => self.pending_events = None,
            None => {}
        }
    }

    /// File ▸ Set default place: the current chart's place.
    fn set_default_place(&mut self) {
        let Some(tab) = self.tabs.get(self.current) else { return };
        self.default_place = crate::default_place::DefaultPlace::of(&tab.doc.chart.birth);
    }

    fn new_chart_form(&mut self, edit: bool) {
        let template = self.tabs.get(self.current).map(|t| t.doc.chart.birth.clone()).unwrap_or_default();
        let mut form = BirthForm::from_birth(&template);
        let xml_chart = edit
            && self.tabs.get(self.current).and_then(|t| t.doc.path.as_deref()).and_then(FileFormat::of)
                == Some(FileFormat::Xml);
        form.show_rodden = self.prefs.save_xml || xml_chart;
        if edit {
            form.editing = Some(self.current);
        } else {
            form.name = String::new();
            form.city = String::new();
            form.country = String::new();
            form.rodden = 0;
            form.gender = None;
            form.set_now();
        }
        self.form = Some(form);
    }

    fn menu(&mut self, ui: &mut egui::Ui) {
        let has_tab = !self.tabs.is_empty();
        let ctx = ui.ctx().clone();
        // Alt+letter opens a menu (the letter underlined while Alt is held).
        let key = self.menu_key.take();
        ctx.data_mut(|d| d.remove::<Vec<SubmenuEntry>>(egui::Id::new(SUBMENUS)));
        let alt = ctx.input(|i| i.modifiers.alt);
        let font = egui::TextStyle::Button.resolve(ui.style());
        let letters = menu_letters();
        let title = |menu: usize| mnemonic(&font, tr(MENUS[menu]), letters[menu], alt);
        let open = |resp: &egui::Response, menu: usize| {
            if key == Some(menu) {
                egui::Popup::toggle_id(&ctx, egui::Popup::default_response_id(resp));
                // Focused, so ↓ goes into the menu.
                resp.request_focus();
            }
        };
        let menus = egui::MenuBar::new().ui(ui, |ui| {
            let file = ui.menu_button(title(0), |ui| {
                crate::theme::menu(ui, |ui| {
                    if ui.add(egui::Button::new(tr("New chart…")).shortcut_text(keys("Ctrl+N"))).clicked() {
                        self.new_chart_form(false);
                    }
                    let item = ui
                        .add(egui::Button::new(tr("New (clipboard)…")).shortcut_text(keys("Ctrl+Shift+N")))
                        .on_hover_text(tr("Autofill a chart with clipboard data"));
                    if item.clicked() {
                        self.new_chart_from_clipboard();
                    }
                    if ui.button(tr("Open…")).clicked() {
                        self.open_dialog();
                    }
                    // The last files opened or saved (desktop and tablets).
                    ui.add_enabled_ui(!self.recent.is_empty(), |ui| {
                        top_submenu(ui, tr("Open Recent"), |ui| {
                            crate::theme::menu(ui, |ui| {
                                let mut chosen = None;
                                let reopen = self.reopen_candidate();
                                for path in &self.recent {
                                    let name =
                                        path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                                    let mut item = egui::Button::new(name);
                                    if reopen.as_ref() == Some(path) && !cfg!(target_os = "android") {
                                        item = item.shortcut_text(keys("Ctrl+L"));
                                    }
                                    if ui.add(item).on_hover_text(path.display().to_string()).clicked() {
                                        chosen = Some(path.clone());
                                    }
                                }
                                ui.separator();
                                if ui.button(tr("Clear list")).clicked() {
                                    self.recent.clear();
                                }
                                if let Some(path) = chosen {
                                    ui.close();
                                    self.open_recent(path);
                                }
                            })
                        });
                    });
                    let item =
                        ui.add(egui::Button::new(tr("Chart Browser…")).shortcut_text(keys("Ctrl+M"))).on_hover_text(
                            tr("Browse a folder of charts and find those with a planet in a house, sign or nakshatra"),
                        );
                    if item.clicked() {
                        self.open_chart_browser();
                    }
                    if ui.add_enabled(has_tab, egui::Button::new(tr("Save")).shortcut_text(keys("Ctrl+S"))).clicked() {
                        self.save_tab(self.current, None);
                    }
                    if ui.add_enabled(has_tab, egui::Button::new(tr("Save as .jhd…"))).clicked() {
                        self.save_tab(self.current, Some(FileFormat::Jhd));
                    }
                    let item = ui
                        .add_enabled(has_tab, egui::Button::new(tr("Save as .xml…")))
                        .on_hover_text(tr("XML birth data; saved from an .xml, its events and notes are kept"));
                    if item.clicked() {
                        self.save_tab(self.current, Some(FileFormat::Xml));
                    }
                    let has_notes = self.notes_available();
                    let item = ui.add_enabled(has_notes, egui::Button::new(tr("Notes…")).shortcut_text(keys("Ctrl+B")));
                    let item = if has_notes {
                        item.on_hover_text(tr("Read and edit the chart's notes"))
                    } else {
                        item.on_disabled_hover_text(tr(
                            "Only .xml charts keep notes (Save as .xml…, or Settings ▸ Save new charts as .xml)",
                        ))
                    };
                    if item.clicked() {
                        self.open_notes();
                    }
                    let item = ui
                        .add_enabled(has_tab, egui::Button::new(tr("Print…")).shortcut_text(keys("Ctrl+Shift+P")))
                        .on_hover_text(tr("A PDF report: charts, strengths, dashas and more"));
                    if item.clicked() {
                        self.print.open = true;
                    }
                    ui.separator();
                    if ui
                        .add_enabled(has_tab, egui::Button::new(tr("Edit birth data…")).shortcut_text(keys("Ctrl+D")))
                        .clicked()
                    {
                        self.new_chart_form(true);
                    }
                    let tip = trf!(
                        "Use this chart's place for the Transit chart NewAstro opens with (now: {place})",
                        place = self.default_place.label()
                    );
                    if ui.add_enabled(has_tab, egui::Button::new(tr("Set default place"))).on_hover_text(tip).clicked()
                    {
                        self.set_default_place();
                    }
                    if ui
                        .add_enabled(has_tab, egui::Button::new(tr("Close tab")).shortcut_text(keys("Ctrl+W")))
                        .clicked()
                    {
                        self.request_close_tab(self.current);
                    }
                    // Another copy of the program, as a window of its own (desktop).
                    #[cfg(not(target_os = "android"))]
                    if ui.button(tr("New window")).on_hover_text(tr("Open another NewAstro window")).clicked() {
                        match std::env::current_exe().and_then(|exe| std::process::Command::new(exe).spawn()) {
                            // Reap it when it closes (no zombie process on Linux).
                            Ok(mut child) => drop(std::thread::spawn(move || child.wait())),
                            Err(e) => self.error = Some(trf!("Could not open a new window: {error}", error = e)),
                        }
                    }
                    ui.separator();
                    let tip = tr("Save every setting and preference to a file (to keep, or for another computer)");
                    if ui.button(tr("Export settings…")).on_hover_text(tip).clicked() {
                        self.export_settings();
                    }
                    let tip = tr("Load settings and preferences from a file saved by Export settings");
                    if ui.button(tr("Import settings…")).on_hover_text(tip).clicked() {
                        self.import_settings();
                    }
                    ui.separator();
                    if ui.button(tr("Quit")).clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                })
            });
            open(&file.response, 0);
            let view = ui.menu_button(title(1), |ui| {
                crate::theme::menu(ui, |ui| {
                    ui.label(tr("Appearance"));
                    for t in ThemeChoice::ALL {
                        ui.radio_value(&mut self.prefs.theme, t, tr(t.label()));
                    }
                    ui.weak(keys("Ctrl+Shift+U"));
                    ui.separator();
                    ui.label(tr("Chart style"));
                    ui.radio_value(&mut self.prefs.chart_layout, chart_view::Layout::South, tr("South Indian"));
                    ui.radio_value(&mut self.prefs.chart_layout, chart_view::Layout::North, tr("North Indian"));
                    ui.weak(keys("Ctrl+Shift+Y"));
                    ui.separator();
                    // The same toggles as Ctrl+Shift+H / Ctrl+Shift+A: on every
                    // chart; ticked when every chart on this page shows them.
                    let slots = self.tabs.get(self.current).map_or(&[][..], |t| &t.slots[..]);
                    let outer_on = !slots.is_empty() && slots.iter().all(|o| o.show_outer);
                    let arudhas_on = !slots.is_empty() && slots.iter().all(|o| o.show_arudhas);
                    if view_toggle(ui, has_tab, outer_on, tr("Outer Planets"), "Ctrl+Shift+H") {
                        self.prefs.show_outer = self.toggle_on_all_charts(|o| &mut o.show_outer);
                    }
                    if view_toggle(ui, has_tab, arudhas_on, tr("Arudhas"), "Ctrl+Shift+A") {
                        self.prefs.show_arudhas = self.toggle_on_all_charts(|o| &mut o.show_arudhas);
                    }
                    // Desktop only: Android apps already fill the screen.
                    if !cfg!(target_os = "android") {
                        let full = ui.ctx().input(|i| i.viewport().fullscreen.unwrap_or(false));
                        if view_toggle(ui, true, full, tr("Full screen"), FULL_SCREEN_KEYS) {
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Fullscreen(!full));
                        }
                    }
                    ui.separator();
                    ui.checkbox(&mut self.prefs.hints, tr("Hints"))
                        .on_hover_text(tr("Show a hint when the cursor rests on a chart, a button or a menu item"));
                })
            });
            open(&view.response, 1);
            let time = ui.menu_button(title(2), |ui| {
                crate::theme::menu(ui, |ui| {
                    if ui
                        .add_enabled(has_tab, egui::Button::new(tr("Time Change")).shortcut_text(keys("Shift+T")))
                        .clicked()
                    {
                        self.time_tool.open = true;
                    }
                    ui.weak(self.time_tool.shortcut_text());
                    let tab = self.tabs.get(self.current);
                    let can_undo = tab.is_some_and(|t| !t.time_undo.is_empty());
                    let changed = tab.is_some_and(|t| t.doc.chart.birth.datetime != t.saved_birth.datetime);
                    if ui
                        .add_enabled(can_undo, egui::Button::new(tr("Undo Time Change")).shortcut_text(keys("Ctrl+Z")))
                        .clicked()
                    {
                        self.undo_time();
                    }
                    if ui
                        .add_enabled(
                            changed,
                            egui::Button::new(tr("Revert to Saved Time")).shortcut_text(keys("Ctrl+Shift+Z")),
                        )
                        .clicked()
                    {
                        self.revert_time();
                    }
                    if ui
                        .add_enabled(has_tab, egui::Button::new(tr("TP Year…")).shortcut_text(keys("Shift+Y")))
                        .clicked()
                    {
                        self.tp_year_tool.open = true;
                    }
                    if ui
                        .add_enabled(has_tab, egui::Button::new(tr("Varshaphala Year…")).shortcut_text(keys("Shift+V")))
                        .clicked()
                    {
                        self.varsha_year_tool.open = true;
                    }
                    ui.separator();
                    if ui.add_enabled(has_tab, egui::Button::new(tr("Dasha Compression…"))).clicked() {
                        let current = self.tabs.get(self.current).and_then(|t| t.doc.compress_years);
                        self.compression.show(current);
                    }
                    if ui
                        .add_enabled(has_tab, egui::Button::new(tr("Transit List…")).shortcut_text(keys("F9")))
                        .clicked()
                    {
                        self.transit_tool.open = true;
                    }
                    ui.separator();
                    let item = ui
                        .add_enabled(has_tab, egui::Button::new(tr("Sign Change")))
                        .on_hover_text(tr("Planet entering or leaving sign"));
                    if item.clicked() {
                        self.sign_change.open = true;
                    }
                    let item = ui
                        .add_enabled(has_tab, egui::Button::new(tr("Planet Return")))
                        .on_hover_text(tr("Last and next planetary returns"));
                    if item.clicked() {
                        self.planet_return.open = true;
                    }
                })
            });
            open(&time.response, 2);
            let tools = ui.menu_button(title(3), |ui| {
                crate::theme::menu(ui, |ui| {
                    let item = |ui: &mut egui::Ui, name: &str, k: usize| {
                        let alt = match k {
                            0..10 => format!("Alt+{}", (k + 1) % 10),
                            10 => "Alt+,".into(),
                            _ => "Alt+.".into(),
                        };
                        ui.add_enabled(has_tab, egui::Button::new(name).shortcut_text(keys(&alt))).clicked()
                    };
                    for (k, name) in TOOLS.iter().enumerate() {
                        if item(ui, tr(name), k) {
                            self.open_tool(k);
                        }
                    }
                })
            });
            open(&tools.response, 3);
            if ui.button(title(SETTINGS_MENU)).on_hover_text(keys("Ctrl+, or Ctrl+.")).clicked() {
                self.settings_open = true;
            }
            let pages = ui.menu_button(title(5), |ui| {
                crate::theme::menu(ui, |ui| {
                    for &page in &self.pages {
                        if ui.selectable_label(self.page == page, tr(page.name())).clicked() {
                            self.page = page;
                        }
                    }
                    ui.separator();
                    if ui
                        .button(tr("Edit pages…"))
                        .on_hover_text(tr("Reorder, delete, add back or reset pages"))
                        .clicked()
                    {
                        self.pages_selected = self.pages.iter().position(|p| *p == self.page).unwrap_or(0);
                        self.pages_edit_open = true;
                    }
                    ui.weak(tr("PgUp/PgDown or Home/End"));
                })
            });
            open(&pages.response, 5);
            let help = ui.menu_button(title(6), |ui| {
                crate::theme::menu(ui, |ui| {
                    if ui.add(egui::Button::new(tr("Keyboard shortcuts")).shortcut_text(keys("F1"))).clicked() {
                        self.shortcuts_open = true;
                    }
                    if ui.button(tr("About NewAstro")).clicked() {
                        self.about_open = true;
                    }
                })
            });
            open(&help.response, 6);
            [file.response, view.response, time.response, tools.response, pages.response, help.response]
        });
        self.menu_keyboard(&ctx, &menus.inner);
    }

    /// Keyboard in the top bar's open menu: its title gets the focus (so ↑/↓
    /// move through the items), ←/→ open the next or previous menu, and Enter
    /// or Space (picking the focused item) closes it.
    fn menu_keyboard(&mut self, ctx: &egui::Context, menus: &[egui::Response]) {
        let popup = |r: &egui::Response| egui::Popup::default_response_id(r);
        let open = menus.iter().position(|r| egui::Popup::is_id_open(ctx, popup(r)));
        let (step, enter) = (self.menu_step.take(), std::mem::take(&mut self.menu_enter));
        self.top_menu_open = open.is_some();
        let Some(i) = open else { return };
        if self.menu_into_sub > 0 {
            // Once the submenu is drawn (to the right of its button), its
            // first item.
            let subs = ctx.data(|d| d.get_temp::<Vec<SubmenuEntry>>(egui::Id::new(SUBMENUS))).unwrap_or_default();
            let focused = ctx.memory(|m| m.focused());
            match subs.iter().find(|s| Some(s.button) == focused) {
                Some(SubmenuEntry { layer: Some(layer), .. }) if first_item(ctx, *layer).is_some() => {
                    let first = first_item(ctx, *layer).expect("checked");
                    ctx.memory_mut(|m| m.request_focus(first));
                    self.menu_into_sub = 0;
                }
                Some(_) => {
                    self.menu_into_sub -= 1;
                    ctx.request_repaint();
                }
                None => self.menu_into_sub = 0,
            }
        } else if let Some(dir) = self.menu_vertical.take() {
            // The menu (or submenu) holding the focus, else the open menu.
            let focused = ctx.memory(|m| m.focused());
            let menu_layer = egui::LayerId::new(egui::Order::Foreground, popup(&menus[i]));
            let subs = ctx.data(|d| d.get_temp::<Vec<SubmenuEntry>>(egui::Id::new(SUBMENUS))).unwrap_or_default();
            let layer = focused
                .and_then(|f| ctx.read_response(f))
                .map(|r| r.layer_id)
                .filter(|l| *l == menu_layer || subs.iter().any(|s| s.layer == Some(*l)))
                .unwrap_or(menu_layer);
            let items = menu_items(ctx, layer);
            if !items.is_empty() {
                let at = focused.and_then(|f| items.iter().position(|&id| id == f));
                let next = match at {
                    Some(k) => (k as i32 + dir).rem_euclid(items.len() as i32) as usize,
                    None if dir > 0 => 0,
                    None => items.len() - 1,
                };
                ctx.memory_mut(|m| m.request_focus(items[next]));
            }
        } else if let Some(step) = step {
            let j = (i as i32 + step).rem_euclid(menus.len() as i32) as usize;
            egui::Popup::open_id(ctx, popup(&menus[j]));
            menus[j].request_focus();
        } else if enter && ctx.memory(|m| m.focused()) != Some(menus[i].id) {
            egui::Popup::close_id(ctx, popup(&menus[i]));
        } else if ctx.memory(|m| m.focused()).is_none() {
            menus[i].request_focus();
        }
    }

    /// Pages ▸ Edit pages: the pages in order, with ▲/▼ to move the selected
    /// one, Add (a deleted page back, at the end), Delete, Reset (the page's
    /// charts, dasas and table, or the Western wheel's options, back to their
    /// defaults in every open chart) and Default order (all pages, in order).
    fn pages_window(&mut self, ctx: &egui::Context) {
        let mut open = self.pages_edit_open;
        let mut reset = None;
        widgets::window(ctx, "Edit Pages").open(&mut open).resizable(false).show(ctx, |ui| {
            ui.weak(tr("The order of the Pages menu and of PgUp/PgDown."));
            ui.add_space(4.0);
            let sel = self.pages_selected.min(self.pages.len() - 1);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_min_width(180.0);
                    for (k, page) in self.pages.iter().enumerate() {
                        let text = format!("{}. {}", k + 1, tr(page.name()));
                        if ui.selectable_label(k == sel, text).clicked() {
                            self.pages_selected = k;
                        }
                    }
                });
                ui.vertical(|ui| {
                    let n = self.pages.len();
                    if ui.add_enabled(sel > 0, egui::Button::new(tr("▲ Up"))).clicked() {
                        self.pages.swap(sel, sel - 1);
                        self.pages_selected = sel - 1;
                    }
                    if ui.add_enabled(sel + 1 < n, egui::Button::new(tr("▼ Down"))).clicked() {
                        self.pages.swap(sel, sel + 1);
                        self.pages_selected = sel + 1;
                    }
                    ui.separator();
                    let deleted: Vec<Page> = Page::ALL.into_iter().filter(|p| !self.pages.contains(p)).collect();
                    ui.add_enabled_ui(!deleted.is_empty(), |ui| {
                        ui.menu_button(tr("Add ▾"), |ui| {
                            crate::theme::menu(ui, |ui| {
                                for p in &deleted {
                                    if ui.button(tr(p.name())).clicked() {
                                        self.pages.push(*p);
                                        self.pages_selected = self.pages.len() - 1;
                                        ui.close();
                                    }
                                }
                            })
                        })
                        .response
                        .on_hover_text(tr("Add a deleted page back (at the end)"))
                        .on_disabled_hover_text(tr("No page has been deleted"));
                    });
                    let delete = ui
                        .add_enabled(n > 1, egui::Button::new(tr("Delete")))
                        .on_hover_text(tr("Remove the selected page (Add brings it back)"))
                        .on_disabled_hover_text(tr("The last page cannot be deleted"));
                    if delete.clicked() {
                        let gone = self.pages.remove(sel);
                        self.pages_selected = sel.min(self.pages.len() - 1);
                        if self.page == gone {
                            self.page = self.pages[self.pages_selected];
                        }
                    }
                    let tip = tr("The selected page's settings back to their defaults (in every open chart)");
                    if ui.button(tr("Reset")).on_hover_text(tip).clicked() {
                        reset = Some(self.pages[sel]);
                    }
                    ui.separator();
                    let default = self.pages == Page::ALL;
                    let tip = tr("All the pages back, in the default order (their settings are kept)");
                    if ui.add_enabled(!default, egui::Button::new(tr("Default order"))).on_hover_text(tip).clicked() {
                        let selected = self.pages[sel];
                        self.pages = Page::ALL.to_vec();
                        self.pages_selected = self.pages.iter().position(|p| *p == selected).unwrap_or(0);
                    }
                });
            });
        });
        if let Some(page) = reset {
            self.reset_page(page);
        }
        self.pages_edit_open = open;
    }

    /// A page's settings back to their defaults: its chart slots, dasa
    /// panels and table in every tab; for the Western page, the wheel's
    /// options (house system, points) and bi-wheel.
    fn reset_page(&mut self, page: Page) {
        for tab in &mut self.tabs {
            if let Some((charts, dasas, table)) = page.home_like() {
                for s in charts {
                    tab.slots[s] = default_slot(s);
                }
                for d in dasas {
                    tab.dasa[d] = default_dasa(d);
                }
                tab.table_tp[table] = DEFAULT_TABLE_TP[table];
                tab.table_varsha[table] = DEFAULT_TABLE_VARSHA[table];
            }
            if let Some(first) = page.grid_slot() {
                for s in first..first + 9 {
                    tab.slots[s] = default_slot(s);
                }
            }
            if page == Page::Western {
                tab.western = None;
                tab.western_focus = None;
                tab.western_sr = false;
                tab.western_prog = None;
                tab.western_time_outer = false;
            }
        }
        if page == Page::Western {
            let defaults = dialogs::Prefs::default();
            self.prefs.house_system = defaults.house_system;
            self.prefs.western_extras = defaults.western_extras;
        }
    }

    /// Open tool `k` of [`TOOLS`].
    fn open_tool(&mut self, k: usize) {
        match k {
            0 => self.shadbala_tool.open = true,
            1 => self.yogas.open_natal(),
            2 => self.av_tool.open = true,
            3 => self.vimsopaka_tool.open = true,
            4 => self.sahams.open = true,
            5 => self.deities.open = true,
            6 => self.avasthas.open = true,
            7 => self.upagrahas.open = true,
            8 => self.nakshatra_table.open = true,
            9 => self.panchanga.open = true,
            10 => self.bhavabala_tool.open = true,
            // The Western page's aspect table, expanded (its "Expand").
            _ => self.aspects_open = true,
        }
    }

    fn tab_bar(&mut self, ui: &mut egui::Ui) {
        let mut select = None;
        let mut close = None;
        // Each shown tab's index and rectangle, for dropping a dragged tab.
        let mut rects: Vec<(usize, Rect)> = Vec::with_capacity(self.tabs.len());
        let mut drag_started = None;
        const GAP: f32 = 4.0;
        // One row. When the tabs do not all fit, a run of them is shown (the
        // wheel over the bar moves along it) and a menu lists every tab.
        let text_width = |ui: &egui::Ui, text: String| {
            let font = egui::TextStyle::Body.resolve(ui.style());
            ui.painter().layout_no_wrap(text, font, egui::Color32::WHITE).size().x
        };
        let names: Vec<String> = self.tabs.iter().map(|t| t.doc.tab_name()).collect();
        let pad = ui.spacing().button_padding.x * 2.0;
        // A tab's frame, margins and close button around its name: measured
        // on the last frame drawn, guessed before that.
        let chrome = self.tab_scroll.chrome.unwrap_or_else(|| 16.0 + 2.0 + GAP + text_width(ui, "×".into()) + pad);
        let widths: Vec<f32> = names.iter().map(|n| text_width(ui, n.clone()) + chrome + GAP).collect();
        let plus_w = text_width(ui, " + ".into()) + pad + GAP;
        let total: f32 = widths.iter().sum();
        let avail = ui.available_width() - plus_w;
        let shown = if total <= avail || self.tabs.is_empty() {
            0..self.tabs.len()
        } else {
            let more_w = text_width(ui, trf!("{count} more ▾", count = self.tabs.len())) + pad + GAP;
            let avail = avail - more_w;
            let bar = ui.max_rect();
            let wheel = ui.input(|i| {
                let over = i.pointer.hover_pos().is_some_and(|p| bar.contains(p));
                if over {
                    i.smooth_scroll_delta.x + i.smooth_scroll_delta.y
                } else {
                    0.0
                }
            });
            let ts = &mut self.tab_scroll;
            if ts.seen_current != Some(self.current) {
                ts.first = first_showing(&widths, avail, ts.first, self.current);
                ts.seen_current = Some(self.current);
            }
            // One tab per notch of the wheel (a touchpad's small steps add up).
            ts.wheel += wheel;
            const NOTCH: f32 = 40.0;
            while ts.wheel.abs() >= NOTCH {
                let w = tab_window(&widths, avail, ts.first);
                if ts.wheel > 0.0 {
                    ts.first = ts.first.saturating_sub(1);
                    ts.wheel -= NOTCH;
                } else {
                    if w.end < widths.len() {
                        ts.first = w.start + 1;
                    }
                    ts.wheel += NOTCH;
                }
            }
            tab_window(&widths, avail, ts.first)
        };
        let hidden = self.tabs.len() - shown.len();
        // Top-aligned: in egui's centred rows each tab, taller than the row
        // with the font's tall line box, landed a little lower than the one before.
        let row = egui::Layout::left_to_right(egui::Align::Min);
        ui.with_layout(row, |ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for (i, tab) in self.tabs.iter().enumerate().filter(|(i, _)| shown.contains(i)) {
                let active = i == self.current;
                let fill = if active { theme::pal().tab_active } else { egui::Color32::TRANSPARENT };
                let stroke = egui::Stroke::new(1.0, if active { theme::pal().panel_border } else { theme::pal().grid });
                let frame = egui::Frame::new()
                    .fill(fill)
                    .stroke(stroke)
                    .corner_radius(egui::CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 })
                    .inner_margin(egui::Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let name = egui::RichText::new(&names[i]).color(theme::pal().text);
                            // Drag the name to move the tab.
                            // Not selectable text, so a press-and-move always drags.
                            let label =
                                ui.add(egui::Label::new(name).selectable(false).sense(egui::Sense::click_and_drag()));
                            let label = if self.tab_drag.is_none() {
                                label.on_hover_cursor(egui::CursorIcon::Grab)
                            } else {
                                label
                            };
                            if label.drag_started() {
                                drag_started = Some(i);
                            }
                            let label = match &tab.doc.path {
                                Some(p) => label.on_hover_text(p.display().to_string()),
                                None => label,
                            };
                            if label.clicked() {
                                select = Some(i);
                            }
                            if label.middle_clicked() {
                                close = Some(i);
                            }
                            if ui
                                .small_button("×")
                                .on_hover_text(trf!("Close tab ({keys})", keys = keys("Ctrl+W")))
                                .clicked()
                            {
                                close = Some(i);
                            }
                        });
                    });
                if self.tab_scroll.chrome.is_none() {
                    self.tab_scroll.chrome = Some(frame.response.rect.width() - text_width(ui, names[i].clone()));
                }
                rects.push((i, frame.response.rect));
            }
            if hidden > 0 {
                let more = ui
                    .button(trf!("{hidden} more ▾", hidden = hidden))
                    .on_hover_text(tr("Every open chart (or turn the wheel over the tabs to move along them)"));
                egui::Popup::menu(&more).show(|ui| {
                    theme::menu(ui, |ui| {
                        let max_height = ui.ctx().content_rect().height() * 0.7;
                        egui::ScrollArea::vertical().max_height(max_height).show(ui, |ui| {
                            for (i, name) in names.iter().enumerate() {
                                ui.horizontal(|ui| {
                                    if ui.selectable_label(i == self.current, name).clicked() {
                                        select = Some(i);
                                    }
                                    if ui.small_button("×").on_hover_text(tr("Close tab")).clicked() {
                                        close = Some(i);
                                    }
                                });
                            }
                        });
                    });
                });
            }
            if ui.button(" + ").on_hover_text(trf!("New chart ({keys})", keys = keys("Ctrl+N"))).clicked() {
                self.new_chart_form(false);
            }
        });
        if drag_started.is_some() {
            self.tab_drag = drag_started;
        }
        if let Some(from) = self.tab_drag.filter(|&f| f < self.tabs.len()) {
            let (pos, down) = ui.input(|i| (i.pointer.interact_pos(), i.pointer.primary_down()));
            // The tab under the pointer (or the nearest one on its row).
            let target = pos.and_then(|p| {
                rects
                    .iter()
                    .find(|(_, r)| r.contains(p))
                    .or_else(|| {
                        let row = rects.iter().filter(|(_, r)| r.y_range().contains(p.y));
                        row.min_by(|a, b| {
                            let d = |r: &Rect| (r.center().x - p.x).abs();
                            d(&a.1).total_cmp(&d(&b.1))
                        })
                    })
                    .map(|&(i, _)| i)
            });
            if down {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                // A faint copy of the tab follows the pointer.
                if let Some(p) = pos {
                    let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("tab_drag_ghost"));
                    let painter = ui.ctx().layer_painter(layer);
                    let size = rects.iter().find(|(i, _)| *i == from).map_or(Vec2::new(80.0, 24.0), |(_, r)| r.size());
                    let ghost = Rect::from_center_size(p, size);
                    let pal = theme::pal();
                    let radius = egui::CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 };
                    painter.rect_filled(ghost, radius, pal.tab_active.gamma_multiply(0.85));
                    painter.rect_stroke(
                        ghost,
                        radius,
                        egui::Stroke::new(1.0, pal.panel_border),
                        egui::StrokeKind::Inside,
                    );
                    let name = self.tabs[from].doc.tab_name();
                    let font = egui::TextStyle::Body.resolve(ui.style());
                    painter.text(ghost.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER, name, font, pal.text);
                }
                // A bar on the side the tab will land.
                if let Some(to) = target.filter(|&t| t != from) {
                    let r = rects.iter().find(|(i, _)| *i == to).map_or(Rect::NOTHING, |(_, r)| *r);
                    let x = if to > from { r.right() + 2.0 } else { r.left() - 2.0 };
                    let stroke = egui::Stroke::new(3.0, theme::pal().panel_border);
                    ui.painter().vline(x, r.y_range(), stroke);
                }
            } else {
                if let Some(to) = target.filter(|&t| t != from) {
                    self.move_tab(from, to);
                }
                self.tab_drag = None;
            }
        } else {
            self.tab_drag = None;
        }
        if let Some(i) = select {
            self.current = i;
        }
        if let Some(i) = close {
            self.request_close_tab(i);
        }
    }

    /// Keep the saved zoom and egui's in step: a change in Settings is applied,
    /// and one made with Ctrl + / Ctrl − is remembered.
    #[cfg(not(target_os = "android"))]
    fn sync_zoom(&mut self, ctx: &egui::Context) {
        #[cfg(feature = "screenshot")]
        if std::env::var("NEWASTRO_ZOOM").is_ok() {
            return;
        }
        let (lo, hi) = dialogs::ZOOM_RANGE;
        let wanted = self.prefs.zoom.clamp(lo, hi);
        if self.applied_zoom != Some(wanted) {
            ctx.set_zoom_factor(wanted);
            self.applied_zoom = Some(wanted);
        } else if (ctx.zoom_factor() - wanted).abs() > 1e-4 {
            let z = ctx.zoom_factor().clamp(lo, hi);
            self.prefs.zoom = z;
            self.applied_zoom = Some(z);
        }
    }

    /// Hover hints on or off (View ▸ Hints). egui has no switch for them, so
    /// "off" is a delay no cursor will ever wait out.
    fn sync_hints(&self, ctx: &egui::Context) {
        const DEFAULT_DELAY: f32 = 0.5;
        let delay = if self.prefs.hints { DEFAULT_DELAY } else { 1e9 };
        if ctx.global_style().interaction.tooltip_delay != delay {
            ctx.global_style_mut(|s| s.interaction.tooltip_delay = delay);
        }
    }

    /// Move tab `from` to position `to`, keeping the same tab selected.
    fn move_tab(&mut self, from: usize, to: usize) {
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        self.current = index_after_move(self.current, from, to);
    }

    fn title_strip(&mut self, ui: &mut egui::Ui) {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), egui::Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, 0.0, theme::pal().title_bar);
        // Current page on the right: "Home (1/4)".
        let at = self.pages.iter().position(|q| *q == self.page).unwrap_or(0);
        let page = format!("{} ({}/{})", tr(self.page.name()), at + 1, self.pages.len());
        let page_font = theme::italic(20.0);
        let page_pos = rect.right_center() - Vec2::new(10.0, 0.0);
        p.text(
            page_pos + Vec2::new(1.0, 1.0),
            Align2::RIGHT_CENTER,
            &page,
            page_font.clone(),
            theme::pal().title_shadow,
        );
        let page_rect = p.text(page_pos, Align2::RIGHT_CENTER, &page, page_font, theme::pal().title_text);
        // Click the page name for the list of pages.
        let resp = ui
            .interact(page_rect.expand(4.0), ui.id().with("page_subtitle"), egui::Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(tr("Pages (PgUp/PgDown or Home/End)"));
        egui::Popup::menu(&resp).show(|ui| {
            crate::theme::menu(ui, |ui| {
                theme::normal_text(ui);
                for &page in &self.pages {
                    if ui.selectable_label(self.page == page, tr(page.name())).clicked() {
                        self.page = page;
                        ui.close();
                    }
                }
            })
        });
        let p = ui.painter();
        let Some(tab) = self.tabs.get(self.current) else { return };
        let doc = &tab.doc;
        let b = &doc.chart.birth;
        let mut text = format!("{} {} {}", doc.tab_name(), b.datetime.fmt_date_title(), b.datetime.fmt_hms());
        // On Android the place is left out (Edit Chart shows it): long names
        // would run into the page name on a tablet.
        if !cfg!(target_os = "android") {
            text = format!("{text}  {}", b.place());
        }
        let font = theme::serif(24.0);
        // Never under the page name.
        let p = p.with_clip_rect(Rect::from_min_max(rect.min, Pos2::new(page_rect.left() - 12.0, rect.bottom())));
        p.text(
            rect.left_center() + Vec2::new(9.0, 1.0),
            Align2::LEFT_CENTER,
            &text,
            font.clone(),
            theme::pal().title_shadow,
        );
        let text_rect =
            p.text(rect.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER, &text, font, theme::pal().title_text);
        // On Android (tablets), a long press on the birth data edits the chart.
        if cfg!(target_os = "android") {
            let resp = ui.interact(text_rect.intersect(rect), ui.id().with("title_birth"), egui::Sense::click());
            if resp.long_touched() {
                self.new_chart_form(true);
            }
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        let phone = self.is_phone(ctx);
        let mut apply = None;
        if let Some(form) = &mut self.form {
            if let FormAction::Apply = dialogs::birth_form(ctx, form) {
                let template = self.tabs.get(self.current).map(|t| t.doc.chart.birth.clone()).unwrap_or_default();
                apply = Some((form.to_birth(&template), form.editing, form.bi_wheel));
            }
            if !form.open {
                self.form = None;
            }
        }
        if let Some((birth, editing, bi_wheel)) = apply {
            match editing {
                _ if bi_wheel => self.set_bi_wheel(birth, western::OuterKind::Chart),
                Some(i) if i < self.tabs.len() => match self.tabs[i].doc.recomputed(&birth, self.settings, true) {
                    Ok(d) => self.tabs[i].doc = d,
                    Err(e) => self.error = Some(e),
                },
                _ => {
                    self.add_tab(&birth, None);
                    if let Some(t) = self.tabs.last_mut() {
                        t.doc.dirty = true;
                    }
                }
            }
        }
        if self.settings_open
            && dialogs::settings_window(ctx, &mut self.settings_open, &mut self.settings, &mut self.prefs)
        {
            self.recompute_all();
        }
        if self.time_tool.open {
            let outer = self.time_moves_outer();
            let birth = self.tabs.get(self.current).map(|t| match (&t.western, outer) {
                (Some(o), true) => o.birth.clone(),
                _ => t.doc.chart.birth.clone(),
            });
            // In a bi-wheel on the Western page: which chart the steps move.
            let mut choice = self.western_time_choice();
            let toggle = choice.as_mut().map(|(on, inner, outer)| (on, inner.as_str(), outer.as_str()));
            let (step, changed) = crate::tools::time_window(ctx, &mut self.time_tool, birth.as_ref(), toggle);
            if let (true, Some((on, ..)), Some(tab)) = (changed, choice, self.tabs.get_mut(self.current)) {
                tab.western_time_outer = on;
            }
            if let Some((unit, n)) = step {
                self.shift_time(unit, n);
            }
        }
        self.close_prompt(ctx);
        self.events_prompt(ctx);
        #[cfg(target_os = "android")]
        if self.storage_prompt {
            storage_prompt(ctx, &mut self.storage_prompt);
        }
        let mut yuddha_changed = false;
        if let Some(tab) = self.tabs.get(self.current) {
            let (tp_year, varsha_year) = (tab.doc.tp_year, tab.doc.varsha_year);
            if self.av_tool.open {
                crate::tools::ashtakavarga_window(
                    ctx,
                    &mut self.av_tool,
                    &tab.doc.chart,
                    tp_year,
                    varsha_year,
                    self.prefs.chart_layout,
                );
            }
            if self.shadbala_tool.open {
                yuddha_changed = crate::tools::shadbala_window(
                    ctx,
                    &mut self.shadbala_tool,
                    &tab.doc.chart,
                    tp_year,
                    varsha_year,
                    &mut self.settings.shadbala2_yuddha,
                );
            }
            if self.bhavabala_tool.open {
                crate::tools::bhavabala_window(ctx, &mut self.bhavabala_tool, &tab.doc.chart, tp_year, varsha_year);
            }
            if self.vimsopaka_tool.open {
                crate::tools::vimsopaka_window(ctx, &mut self.vimsopaka_tool, &tab.doc.chart, tp_year, varsha_year);
            }
            if self.sign_change.open {
                crate::tools::sign_change_window(ctx, &mut self.sign_change, &tab.doc.chart);
            }
            if self.planet_return.open {
                crate::tools::planet_return_window(ctx, &mut self.planet_return, &tab.doc.chart);
            }
            if self.panchanga.open {
                crate::tools::panchanga_window(ctx, &mut self.panchanga, &tab.doc.chart);
            }
            // On a phone the Transit List is a screen of its own.
            if self.transit_tool.open && !phone {
                crate::transit_tool::transit_window(ctx, &mut self.transit_tool, &tab.doc.chart);
            }
        }
        if yuddha_changed {
            self.recompute_all();
        }
        if self.tp_year_tool.open {
            if let Some(tab) = self.tabs.get_mut(self.current) {
                crate::tools::tp_year_window(ctx, &mut self.tp_year_tool, &tab.doc.chart, &mut tab.doc.tp_year);
            }
        }
        if self.prog_date_open {
            self.prog_date_window(ctx);
        }
        if self.varsha_year_tool.open {
            if let Some(tab) = self.tabs.get_mut(self.current) {
                crate::tools::tp_year_window(ctx, &mut self.varsha_year_tool, &tab.doc.chart, &mut tab.doc.varsha_year);
            }
        }
        if self.planet_info.open {
            let karakas8 = self.prefs.karakas8;
            if let Some(tab) = self.tabs.get_mut(self.current) {
                let source = tab.doc.refresh(self.planet_info.source);
                let doc = tab.doc.of(source);
                let info = crate::planet_info::InfoChart {
                    chart: &doc.chart,
                    shadbala: &doc.shadbala,
                    karakas: if karakas8 { &doc.karakas8 } else { &doc.karakas7 },
                    note: tab.doc.source_note(source),
                };
                crate::planet_info::planet_info_window(ctx, &mut self.planet_info, &info);
            }
        }
        if self.lagna_info.open {
            let karakas8 = self.prefs.karakas8;
            if let Some(tab) = self.tabs.get_mut(self.current) {
                let source = tab.doc.refresh(self.lagna_info.source);
                let doc = tab.doc.of(source);
                let info = crate::planet_info::InfoChart {
                    chart: &doc.chart,
                    shadbala: &doc.shadbala,
                    karakas: if karakas8 { &doc.karakas8 } else { &doc.karakas7 },
                    note: tab.doc.source_note(source),
                };
                crate::planet_info::lagna_info_window(ctx, &mut self.lagna_info, &info);
            }
        }
        let house_system = self.prefs.house_system;
        for tool in self.descriptions.tools() {
            if !tool.open {
                continue;
            }
            let Some(tab) = self.tabs.get_mut(self.current) else { break };
            let source = tab.doc.refresh(tool.source);
            let note = tab.doc.source_note(source);
            crate::descriptions::description_window(ctx, tool, &tab.doc.of(source).chart, &note, house_system);
        }
        if self.nakshatra_desc.open {
            if let Some(tab) = self.tabs.get_mut(self.current) {
                let source = tab.doc.refresh(self.nakshatra_desc.source);
                let note = tab.doc.source_note(source);
                let tool = &mut self.nakshatra_desc;
                crate::descriptions::nakshatra_window(ctx, tool, &tab.doc.of(source).chart, &note);
            }
        }
        if self.yogas.open {
            if let Some(tab) = self.tabs.get(self.current) {
                let (tp_year, varsha_year) = (tab.doc.tp_year, tab.doc.varsha_year);
                crate::tools::yogas_window(ctx, &mut self.yogas, &tab.doc.chart, tp_year, varsha_year);
            }
        }
        if self.nakshatra_table.open {
            if let Some(tab) = self.tabs.get(self.current) {
                crate::tools::nakshatra_table_window(ctx, &mut self.nakshatra_table, &tab.doc.chart);
            }
        }
        if self.go_to_date.open {
            if let Some((y, m, d)) = crate::dasa_view::go_to_date_window(ctx, &mut self.go_to_date) {
                if let Some(tab) = self.tabs.get_mut(self.current) {
                    // Midnight at the birthplace (its zone), as the dates are shown.
                    let jd = jyotish::time::julday(y, m, d, 0.0) - tab.doc.chart.birth.utc_offset() / 24.0;
                    if let Some(state) = tab.dasa.get_mut(self.go_to_date.panel) {
                        state.go_to(jd);
                    }
                }
            }
        }
        if self.dasa_options.open {
            if let Some(state) = self.tabs.get_mut(self.current).and_then(|t| t.dasa.get_mut(self.dasa_options.panel)) {
                crate::dasa_view::options_window(ctx, &mut self.dasa_options, state);
            }
        }
        if self.compression.open {
            if let Some(tab) = self.tabs.get_mut(self.current) {
                crate::tools::compression_window(ctx, &mut self.compression, &mut tab.doc.compress_years);
            }
        }
        if self.deities.open {
            if let Some(tab) = self.tabs.get(self.current) {
                let (tp_year, varsha_year) = (tab.doc.tp_year, tab.doc.varsha_year);
                crate::tools::deities_window(ctx, &mut self.deities, &tab.doc.chart, tp_year, varsha_year);
            }
        }
        if self.notes_open {
            self.notes_window(ctx);
        }
        if self.print.open {
            self.print_window(ctx);
        }
        if self.pages_edit_open {
            self.pages_window(ctx);
        }
        if self.readings.is_some() {
            self.readings_window(ctx);
        }
        if self.aspects_open {
            self.aspects_window(ctx);
        }
        if self.info_open {
            self.info_window(ctx);
        }
        if self.avasthas.open {
            if let Some(tab) = self.tabs.get(self.current) {
                let (tp_year, varsha_year) = (tab.doc.tp_year, tab.doc.varsha_year);
                crate::tools::avasthas_window(ctx, &mut self.avasthas, &tab.doc.chart, tp_year, varsha_year);
            }
        }
        if self.upagrahas.open {
            if let Some(tab) = self.tabs.get(self.current) {
                let (tp_year, varsha_year) = (tab.doc.tp_year, tab.doc.varsha_year);
                crate::tools::upagrahas_window(ctx, &mut self.upagrahas, &tab.doc.chart, tp_year, varsha_year);
            }
        }
        if self.varnadas.open {
            if let Some(tab) = self.tabs.get(self.current) {
                let (tp_year, varsha_year) = (tab.doc.tp_year, tab.doc.varsha_year);
                crate::tools::varnadas_window(ctx, &mut self.varnadas, &tab.doc.chart, tp_year, varsha_year);
            }
        }
        if self.sahams.open {
            if let Some(tab) = self.tabs.get(self.current) {
                crate::tools::sahams_window(ctx, &mut self.sahams, &tab.doc.chart, tab.doc.varsha_year);
            }
        }
        if self.shortcuts_open {
            shortcuts_window(ctx, &mut self.shortcuts_open);
        }
        if self.library_open {
            #[cfg(target_os = "android")]
            let dir = crate::platform::charts_dir();
            #[cfg(not(target_os = "android"))]
            let dir = self.browser_dir.clone();
            self.library.filter.eight_karakas = self.prefs.karakas8;
            let basis = crate::chart_index::Basis { settings: self.settings, houses: self.prefs.house_system };
            let action = chart_library_window(ctx, &mut self.library_open, &mut self.library, dir.as_deref(), &basis);
            match action {
                Some(windows::LibraryAction::Open(path)) => self.library_pick(path),
                #[cfg(not(target_os = "android"))]
                Some(windows::LibraryAction::ChooseFolder) => {
                    let mut dialog = rfd::FileDialog::new().set_title(tr("Folder of charts to browse"));
                    if let Some(d) = &self.browser_dir {
                        dialog = dialog.set_directory(d);
                    }
                    if let Some(d) = dialog.pick_folder() {
                        self.browser_dir = Some(d);
                    }
                }
                _ => {}
            }
        }
        if self.about_open {
            let logo = self
                .logo
                .get_or_insert_with(|| {
                    let icon = eframe::icon_data::from_png_bytes(crate::LOGO_PNG).unwrap_or_default();
                    let size = [icon.width as usize, icon.height as usize];
                    let image = egui::ColorImage::from_rgba_unmultiplied(size, &icon.rgba);
                    ctx.load_texture("logo", image, egui::TextureOptions::LINEAR)
                })
                .clone();
            crate::widgets::window(ctx, "About NewAstro").open(&mut self.about_open).collapsible(false).show(
                ctx,
                |ui| {
                    ui.horizontal(|ui| {
                        ui.add(egui::Image::new(&logo).fit_to_exact_size(Vec2::splat(72.0)));
                        ui.vertical(|ui| {
                            ui.add_space(14.0);
                            ui.heading("NewAstro");
                            ui.label(trf!("Version {version}", version = env!("CARGO_PKG_VERSION")));
                        });
                    });
                    ui.add_space(6.0);
                    ui.label(tr("Astrology for the new age."));
                    ui.label(tr("Fast, Simple, Modern."));
                    ui.label(trf!("\nEphemeris: Swiss Ephemeris {version}", version = jyotish::ephemeris::version()));
                    ui.label(tr("City data: GeoNames (geonames.org), CC BY 4.0."));
                    ui.label(tr("Time zones: IANA time zone database (chrono-tz)."));
                },
            );
        }
        if let Some(files) = &self.settings_files {
            let dir = settings_dir();
            let mut open = true;
            let picked = windows::settings_files_window(ctx, &mut open, files, dir.as_deref());
            if !open {
                self.settings_files = None;
            }
            if let Some(path) = picked {
                self.settings_files = None;
                self.import_settings_from(&path);
            }
        }
        if let Some(msg) = self.message.clone() {
            let mut open = true;
            crate::widgets::window(ctx, "Settings File").open(&mut open).collapsible(false).show(ctx, |ui| {
                ui.label(msg);
            });
            if !open {
                self.message = None;
            }
        }
        if let Some(err) = self.error.clone() {
            let mut open = true;
            crate::widgets::window(ctx, "Error").open(&mut open).collapsible(false).show(ctx, |ui| {
                ui.label(err);
            });
            if !open {
                self.error = None;
            }
        }
    }

    /// Switch a chart option on every chart of every tab: on everywhere if
    /// any chart of the current tab has it off, otherwise off everywhere.
    /// Returns the new state.
    fn toggle_on_all_charts(&mut self, field: impl Fn(&mut ChartOptions) -> &mut bool) -> bool {
        let Some(tab) = self.tabs.get_mut(self.current) else { return false };
        let on = tab.slots.iter_mut().any(|o| !*field(o));
        for tab in &mut self.tabs {
            for o in &mut tab.slots {
                *field(o) = on;
            }
        }
        on
    }

    /// Drive a "Copy chart as image": wait for the menu to close, take a
    /// screenshot, then crop it to the chart panel and put it on the clipboard.
    fn copy_chart_frame(&mut self, ctx: &egui::Context) {
        let image = ctx.input(|i| {
            i.raw.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, user_data, .. }
                    if user_data.data.as_ref().is_some_and(|d| d.downcast_ref::<CopyChartTag>().is_some()) =>
                {
                    Some(image.clone())
                }
                _ => None,
            })
        });
        if let Some(image) = image {
            if let Some((rect, _)) = self.copy_chart.take() {
                let ppp = ctx.pixels_per_point();
                let [w, h] = image.size;
                let bounds = Rect::from_min_size(Pos2::ZERO, Vec2::new(w as f32, h as f32) / ppp);
                let crop = rect.expand(1.0).intersect(bounds);
                if crop.width() >= 1.0 && crop.height() >= 1.0 {
                    let cropped = image.region(&crop, Some(ppp));
                    #[cfg(feature = "screenshot")]
                    if let Ok(path) = std::env::var("NEWASTRO_COPY_OUT") {
                        let [w, h] = cropped.size;
                        let bytes: Vec<u8> = cropped.pixels.iter().flat_map(|c| c.to_array()).collect();
                        if let Some(buf) = image::RgbaImage::from_raw(w as u32, h as u32, bytes) {
                            let _ = buf.save(path);
                        }
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    ctx.copy_image(cropped);
                }
            }
            self.capturing = false;
            return;
        }
        match &mut self.copy_chart {
            Some((_, 0)) => {}
            Some((_, frames)) => {
                *frames -= 1;
                self.capturing = true;
                ctx.request_repaint();
                if *frames == 0 {
                    let tag = egui::UserData::new(CopyChartTag);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(tag));
                }
            }
            None => self.capturing = false,
        }
    }

    /// Whether saving tab `i` needs a file name: it was never saved, or came
    /// from a file it cannot be saved back to.
    fn never_saved(&self, i: usize) -> bool {
        self.tabs.get(i).is_some_and(|t| t.doc.path.as_deref().and_then(FileFormat::of).is_none())
    }

    /// Save the never-saved charts `dirty` without asking for file names: into
    /// a BatchSave_DD_MM_YY folder of the Chart Browser folder, each named
    /// after its chart. Without a Chart Browser folder, one dialog asks for
    /// the folder to put it in. False when cancelled or when a chart failed.
    fn batch_save(&mut self, dirty: &[usize]) -> bool {
        #[cfg(target_os = "android")]
        let base = crate::platform::charts_dir();
        #[cfg(not(target_os = "android"))]
        let base = self
            .browser_dir
            .clone()
            .filter(|d| d.is_dir())
            .or_else(|| rfd::FileDialog::new().set_title(tr("Folder for the batch save")).pick_folder());
        let Some(base) = base else { return false };
        let dir = base.join(chrono::Local::now().format("BatchSave_%d_%m_%y").to_string());
        if let Err(e) = std::fs::create_dir_all(&dir) {
            self.error = Some(trf!("Could not create {path}: {e}", path = dir.display(), e = e));
            return false;
        }
        for &i in dirty {
            let Some(tab) = self.tabs.get(i) else { continue };
            let format = self.default_format(tab);
            let path = unique_path(&dir, &file_stem(&tab.doc.display_name()), format.extension());
            if !self.write_tab(i, path, format, false) {
                return false;
            }
        }
        self.message = Some(trf!("{count} charts saved to {path}.", count = dirty.len(), path = dir.display()));
        true
    }

    /// Ask about unsaved changes before closing a tab or quitting.
    fn close_prompt(&mut self, ctx: &egui::Context) {
        let Some(req) = self.pending_close else { return };
        if !self.overwrite_queue.is_empty() {
            self.overwrite_prompt(ctx);
            return;
        }
        let dirty: Vec<usize> = match req {
            CloseRequest::Tab(i) => vec![i],
            CloseRequest::App => (0..self.tabs.len()).filter(|&i| self.tabs[i].doc.dirty).collect(),
        };
        let (new, with_file): (Vec<usize>, Vec<usize>) = dirty.iter().partition(|&&i| self.never_saved(i));
        let mut choice = None;
        egui::Modal::new(egui::Id::new("unsaved_changes")).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 48.0).min(420.0));
            ui.heading(tr("Unsaved changes"));
            ui.add_space(4.0);
            if dirty.len() == 1 {
                let name = self.tabs.get(dirty[0]).map(|t| t.doc.display_name()).unwrap_or_default();
                ui.label(trf!("Save the changes to \"{name}\" before closing?", name = name));
            } else {
                ui.label(trf!("{count} charts have unsaved changes:", count = dirty.len()));
                // Many charts would push the buttons off screen: scroll the list,
                // leaving room for the heading, the label and the buttons.
                let max_h = (ctx.content_rect().height() - 200.0).max(80.0);
                egui::ScrollArea::vertical().max_height(max_h).show(ui, |ui| {
                    for &i in &dirty {
                        let mark = if new.contains(&i) { tr("  (never saved)") } else { "" };
                        ui.label(format!("  • {}{mark}", self.tabs[i].doc.display_name()));
                    }
                });
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let save = if dirty.len() == 1 { tr("Save") } else { tr("Save all") };
                if ui.button(save).clicked() {
                    choice = Some(0);
                }
                let hover = trf!("Save the {count} never-saved charts, named after each chart, into a BatchSave_DD_MM_YY folder of the Chart Browser folder; then ask about each chart that has a file", count = new.len());
                if dirty.len() > 1 && !new.is_empty() && ui.button(tr("Batch save")).on_hover_text(hover).clicked() {
                    choice = Some(3);
                }
                if ui.button(tr("Don't save")).clicked() {
                    choice = Some(1);
                }
                if ui.button(tr("Cancel")).clicked() {
                    choice = Some(2);
                }
            });
        });
        let Some(choice) = choice else { return };
        self.pending_close = None;
        match choice {
            2 => return,
            3 => {
                if !self.batch_save(&new) {
                    return; // Folder not chosen or a save failed: keep everything open.
                }
                if !with_file.is_empty() {
                    // Keep quitting, asking about each chart with a file.
                    self.overwrite_queue = with_file;
                    self.pending_close = Some(req);
                    return;
                }
            }
            0 => {
                for &i in &dirty {
                    if !self.save_tab(i, None) {
                        return; // Save dialog cancelled or failed: keep everything open.
                    }
                }
            }
            _ => {}
        }
        self.finish_close(ctx, req);
    }

    /// After a batch save: ask whether to save each chart that has a file of
    /// its own over that file, one at a time, then quit.
    fn overwrite_prompt(&mut self, ctx: &egui::Context) {
        let i = self.overwrite_queue[0];
        let left = self.overwrite_queue.len();
        let mut choice = None;
        egui::Modal::new(egui::Id::new("overwrite_changes")).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 48.0).min(420.0));
            ui.heading(tr("Unsaved changes"));
            ui.add_space(4.0);
            if let Some(tab) = self.tabs.get(i) {
                ui.label(trf!("Save the changes to \"{name}\" over its file?", name = tab.doc.display_name()));
                if let Some(path) = &tab.doc.path {
                    ui.weak(path.display().to_string());
                }
            }
            if left > 1 {
                ui.weak(trf!("{count} more after this one.", count = left - 1));
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(tr("Save")).clicked() {
                    choice = Some(0);
                }
                if ui.button(tr("Don't save")).clicked() {
                    choice = Some(1);
                }
                if ui.button(tr("Cancel")).clicked() {
                    choice = Some(2);
                }
            });
        });
        let Some(choice) = choice else { return };
        if choice == 2 || (choice == 0 && !self.save_tab(i, None)) {
            // Cancelled, or the save failed: stay open (the batch is saved).
            self.overwrite_queue.clear();
            self.pending_close = None;
            return;
        }
        self.overwrite_queue.remove(0);
        if self.overwrite_queue.is_empty() {
            if let Some(req) = self.pending_close.take() {
                self.finish_close(ctx, req);
            }
        }
    }

    /// Close the tab or quit, once the unsaved changes are dealt with.
    fn finish_close(&mut self, ctx: &egui::Context, req: CloseRequest) {
        match req {
            CloseRequest::Tab(i) => self.close_tab(i),
            CloseRequest::App => {
                self.allow_exit = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    /// Esc closes the topmost open tool/dialog window (or cancels the unsaved
    /// changes prompt). Text fields and open menus keep Esc for themselves.
    fn escape(&mut self, ctx: &egui::Context) {
        if !ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            return;
        }
        if self.pending_close.is_some() {
            self.pending_close = None;
            self.overwrite_queue.clear();
            return;
        }
        if ctx.egui_wants_keyboard_input() || ctx.any_popup_open() {
            return;
        }
        // The windows by their English titles, which give their egui ids.
        let form_title = self.form.as_ref().map(|f| if f.editing.is_some() { "Edit chart" } else { "New chart" });
        let open: Vec<&str> = [
            (form_title.is_some(), form_title.unwrap_or("")),
            (self.settings_open, "Settings"),
            (self.about_open, "About NewAstro"),
            (self.shortcuts_open, "Keyboard Shortcuts"),
            (self.error.is_some(), "Error"),
            (self.av_tool.open, "Ashtakavarga"),
            (self.shadbala_tool.open, "Shadbala"),
            (self.vimsopaka_tool.open, "Vimsopaka Bala"),
            (self.bhavabala_tool.open, "Bhava Bala"),
            (self.time_tool.open, "Time Change"),
            (self.sign_change.open, "Sign Change"),
            (self.planet_return.open, "Planet Return"),
            (self.panchanga.open, "Birth Panchanga"),
            (self.tp_year_tool.open, "TP Year"),
            (self.varsha_year_tool.open, "Varshaphala Year"),
            (self.sahams.open, "Sahams"),
            (self.upagrahas.open, "Upagrahas"),
            (self.varnadas.open, "Varnadas"),
            (self.deities.open, "Chart Deities"),
            (self.avasthas.open, "Avasthas"),
            (self.notes_open, "Notes"),
            (self.print.open, "Print"),
            (self.compression.open, "Dasha Compression"),
            (self.go_to_date.open, "Go to Date"),
            (self.dasa_options.open, crate::dasa_view::OPTIONS_TITLE),
            (self.planet_info.open, "Planet Info"),
            (self.lagna_info.open, "Lagna Info"),
            (self.descriptions.place.open, "Sign & House Description"),
            (self.descriptions.lordship.open, "Lordship"),
            (self.descriptions.planet.open, "Descriptions"),
            (self.nakshatra_desc.open, crate::descriptions::NAKSHATRA_TITLE),
            (self.yogas.open, "Yogas"),
            (self.nakshatra_table.open, "Nakshatra Table"),
            (self.transit_tool.open, "Transit List"),
            // The Western page's expanded aspect table (titled after the
            // wheel: single or bi-wheel) and its Info table.
            (self.aspects_open, "Aspects"),
            (self.aspects_open, "Aspects (inner × outer)"),
            (self.info_open, "Info table"),
            (self.prog_date_open, "Progression Date"),
            (self.library.filter_open, "Chart Filter"),
            (self.library_open, windows::LIBRARY_TITLE),
            (self.pages_edit_open, "Edit Pages"),
            (self.readings.is_some(), "Readings"),
            (self.message.is_some(), "Settings File"),
            (self.settings_files.is_some(), "Import Settings"),
        ]
        .into_iter()
        .filter(|(is_open, _)| *is_open)
        .map(|(_, title)| title)
        .collect();
        // Topmost of the open windows in egui's back-to-front layer order.
        let top = ctx
            .memory(|m| {
                m.layer_ids().filter_map(|l| open.iter().find(|t| widgets::window_id(t) == l.id).copied()).last()
            })
            .or_else(|| open.last().copied());
        match top {
            Some("Edit chart" | "New chart") => self.form = None,
            Some("Settings") => self.settings_open = false,
            Some("About NewAstro") => self.about_open = false,
            Some("Keyboard Shortcuts") => self.shortcuts_open = false,
            Some("Error") => self.error = None,
            Some("Ashtakavarga") => self.av_tool.open = false,
            Some("Shadbala") => self.shadbala_tool.open = false,
            Some("Vimsopaka Bala") => self.vimsopaka_tool.open = false,
            Some("Bhava Bala") => self.bhavabala_tool.open = false,
            Some("Time Change") => self.time_tool.open = false,
            Some("Sign Change") => self.sign_change.open = false,
            Some("Planet Return") => self.planet_return.open = false,
            Some("Birth Panchanga") => self.panchanga.open = false,
            Some("TP Year") => self.tp_year_tool.open = false,
            Some("Varshaphala Year") => self.varsha_year_tool.open = false,
            Some("Sahams") => self.sahams.open = false,
            Some("Upagrahas") => self.upagrahas.open = false,
            Some("Varnadas") => self.varnadas.open = false,
            Some("Chart Deities") => self.deities.open = false,
            Some("Avasthas") => self.avasthas.open = false,
            Some("Notes") => self.notes_open = false,
            Some("Print") => self.print.open = false,
            Some("Dasha Compression") => self.compression.open = false,
            Some("Go to Date") => self.go_to_date.open = false,
            Some(crate::dasa_view::OPTIONS_TITLE) => self.dasa_options.open = false,
            Some("Planet Info") => self.planet_info.open = false,
            Some("Lagna Info") => self.lagna_info.open = false,
            Some("Sign & House Description") => self.descriptions.place.open = false,
            Some("Lordship") => self.descriptions.lordship.open = false,
            Some("Descriptions") => self.descriptions.planet.open = false,
            Some(crate::descriptions::NAKSHATRA_TITLE) => self.nakshatra_desc.open = false,
            Some("Yogas") => self.yogas.open = false,
            Some("Nakshatra Table") => self.nakshatra_table.open = false,
            Some("Transit List") => self.transit_tool.open = false,
            Some("Aspects" | "Aspects (inner × outer)") => self.aspects_open = false,
            Some("Info table") => self.info_open = false,
            Some("Progression Date") => self.prog_date_open = false,
            Some("Chart Filter") => self.library.filter_open = false,
            Some(t) if t == windows::LIBRARY_TITLE => self.library_open = false,
            Some("Edit Pages") => self.pages_edit_open = false,
            Some("Readings") => self.readings = None,
            Some("Settings File") => self.message = None,
            Some("Import Settings") => self.settings_files = None,
            _ => {}
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        self.escape(ctx);
        // Ctrl+D edits the birth data, Ctrl+, / Ctrl+. open the settings.
        // Before Ctrl+N, which would otherwise also match Ctrl+Shift+N.
        let both = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
        if ctx.input_mut(|i| i.consume_key(both, egui::Key::N)) {
            self.new_chart_from_clipboard();
        }
        let (edit, settings) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::D),
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::Comma)
                    || i.consume_key(egui::Modifiers::COMMAND, egui::Key::Period),
            )
        });
        // Ctrl+Shift+Z back to the saved time, Ctrl+Z undo a time change (not
        // while typing, where they undo text).
        if !self.tabs.is_empty() && !ctx.egui_wants_keyboard_input() {
            let shift_z =
                ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z));
            if shift_z {
                self.revert_time();
            } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z)) {
                self.undo_time();
            }
        }
        if edit && !self.tabs.is_empty() {
            self.new_chart_form(true);
        }
        if settings {
            self.settings_open = true;
        }
        // Alt+1 … Alt+0, Alt+, and Alt+. open the tools in the Tools menu's order, and Alt+its
        // letter opens a menu of the top bar (not while typing, where Alt may
        // enter characters).
        if !ctx.egui_wants_keyboard_input() {
            use egui::Key;
            let alt = egui::Modifiers::ALT;
            const DIGITS: [Key; 10] = [
                Key::Num1,
                Key::Num2,
                Key::Num3,
                Key::Num4,
                Key::Num5,
                Key::Num6,
                Key::Num7,
                Key::Num8,
                Key::Num9,
                Key::Num0,
            ];
            for (k, key) in DIGITS.into_iter().chain([Key::Comma, Key::Period]).enumerate() {
                if ctx.input_mut(|i| i.consume_key(alt, key)) && !self.tabs.is_empty() {
                    self.open_tool(k);
                }
            }
            for (menu, letter) in menu_letters().into_iter().enumerate() {
                let Some(key) = Key::from_name(&letter.to_string()) else { continue };
                if !ctx.input_mut(|i| i.consume_key(alt, key)) {
                } else if menu == SETTINGS_MENU {
                    self.settings_open = true;
                } else {
                    self.menu_key = Some(menu);
                }
            }
        }
        // Ctrl+Shift+Y: South/North Indian charts; Ctrl+Shift+U: light/dark.
        let (layout, dark) = ctx.input_mut(|i| (i.consume_key(both, egui::Key::Y), i.consume_key(both, egui::Key::U)));
        if layout {
            self.prefs.chart_layout = match self.prefs.chart_layout {
                chart_view::Layout::South => chart_view::Layout::North,
                chart_view::Layout::North => chart_view::Layout::South,
            };
        }
        if dark {
            // From whatever is showing now (the System choice included).
            self.prefs.theme = if theme::is_dark() { ThemeChoice::Light } else { ThemeChoice::Dark };
        }
        // Ctrl+Shift+J: tropical / sidereal signs (Settings ▸ Tropical signs).
        if ctx.input_mut(|i| i.consume_key(both, egui::Key::J)) {
            self.settings.tropical = !self.settings.tropical;
            self.recompute_all();
        }
        // F11 (Control+Cmd+F on a Mac, where F11 is the system's): full
        // screen (desktop), even from a text field.
        let full_screen_key = if cfg!(target_os = "macos") {
            (egui::Modifiers::CTRL | egui::Modifiers::MAC_CMD, egui::Key::F)
        } else {
            (egui::Modifiers::NONE, egui::Key::F11)
        };
        if !cfg!(target_os = "android") && ctx.input_mut(|i| i.consume_key(full_screen_key.0, full_screen_key.1)) {
            let full = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!full));
        }
        // Ctrl+Shift+H: outer planets, Ctrl+Shift+A: arudha padas, on every
        // chart; F1: the list of shortcuts.
        if !ctx.egui_wants_keyboard_input() {
            let (outer, arudhas, help) = ctx.input_mut(|i| {
                (
                    i.consume_key(both, egui::Key::H),
                    i.consume_key(both, egui::Key::A),
                    i.consume_key(egui::Modifiers::NONE, egui::Key::F1),
                )
            });
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F9)) && !self.tabs.is_empty() {
                self.transit_tool.open = true;
            }
            if outer && !self.tabs.is_empty() {
                self.prefs.show_outer = self.toggle_on_all_charts(|o| &mut o.show_outer);
            }
            if arudhas && !self.tabs.is_empty() {
                self.prefs.show_arudhas = self.toggle_on_all_charts(|o| &mut o.show_arudhas);
            }
            if help {
                self.shortcuts_open = !self.shortcuts_open;
            }
        }
        // Shift+T and Shift+←/→ only when no text field has the keyboard (so
        // they don't swallow a capital T or text selection).
        if !ctx.egui_wants_keyboard_input() {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, egui::Key::Y)) && !self.tabs.is_empty() {
                self.tp_year_tool.open = true;
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, egui::Key::V)) && !self.tabs.is_empty() {
                self.varsha_year_tool.open = true;
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, egui::Key::T)) && !self.tabs.is_empty() {
                self.time_tool.open = true;
            }
            let (back, fwd) = ctx.input_mut(|i| {
                (
                    i.consume_key(egui::Modifiers::SHIFT, egui::Key::ArrowLeft),
                    i.consume_key(egui::Modifiers::SHIFT, egui::Key::ArrowRight),
                )
            });
            let unit = self.time_tool.shortcut;
            let n = self.time_tool.amount(unit);
            if back {
                self.shift_time(unit, -n);
            }
            if fwd {
                self.shift_time(unit, n);
            }
        }
        // Ctrl+L: reopen the newest recent file not already open (desktop).
        #[cfg(not(target_os = "android"))]
        if !ctx.egui_wants_keyboard_input() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::L))
        {
            if let Some(path) = self.reopen_candidate() {
                self.open_recent(path);
            }
        }
        // Ctrl+M: File ▸ Chart Browser (also closes it).
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::M)) {
            if self.library_open {
                self.library_open = false;
            } else {
                self.open_chart_browser();
            }
        }
        // Ctrl+B: File ▸ Notes (also closes it, even while typing in it).
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::B)) {
            if self.notes_open {
                self.notes_open = false;
            } else {
                self.open_notes();
            }
        }
        // Ctrl+Shift+P: File ▸ Print (not Ctrl+P, a slip away from Ctrl+O).
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::P))
            && !self.tabs.is_empty()
        {
            self.print.open = !self.print.open;
        }
        let (open, new, close, next, prev, save) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::O),
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::N),
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::W),
                i.consume_key(egui::Modifiers::CTRL, egui::Key::Tab)
                    || i.consume_key(egui::Modifiers::CTRL, egui::Key::PageDown),
                i.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::Tab)
                    || i.consume_key(egui::Modifiers::CTRL, egui::Key::PageUp),
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::S),
            )
        });
        if save && !self.tabs.is_empty() {
            self.save_tab(self.current, None);
        }
        if open {
            self.open_dialog();
        }
        if new {
            self.new_chart_form(false);
        }
        if close {
            self.request_close_tab(self.current);
        }
        let n = self.tabs.len();
        if n > 0 && next {
            self.current = (self.current + 1) % n;
        }
        if n > 0 && prev {
            self.current = (self.current + n - 1) % n;
        }
        // Page Up / Page Down (without Ctrl) step through the pages.
        if !ctx.egui_wants_keyboard_input() {
            let (down, up) = ctx.input_mut(|i| {
                (
                    i.consume_key(egui::Modifiers::NONE, egui::Key::PageDown),
                    i.consume_key(egui::Modifiers::NONE, egui::Key::PageUp),
                )
            });
            let at = self.pages.iter().position(|p| *p == self.page).unwrap_or(0);
            if down {
                self.page = self.pages[(at + 1).min(self.pages.len() - 1)];
            }
            if up {
                self.page = self.pages[at.saturating_sub(1)];
            }
            // Home / End: first / last page.
            let (first, last) = ctx.input_mut(|i| {
                (
                    i.consume_key(egui::Modifiers::NONE, egui::Key::Home),
                    i.consume_key(egui::Modifiers::NONE, egui::Key::End),
                )
            });
            if first {
                self.page = self.pages[0];
            }
            if last {
                self.page = self.pages[self.pages.len() - 1];
            }
        }
        let mut dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect()
        });
        dropped.append(&mut DROPPED_FILES.lock().unwrap());
        for p in dropped {
            self.open_path(p);
        }
    }
}

/// Files dropped on the window that egui does not report (Wayland, see `lib.rs`).
pub(crate) static DROPPED_FILES: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

/// Which tabs the bar shows when they do not all fit.
#[derive(Default)]
struct TabScroll {
    /// The first tab shown.
    first: usize,
    /// The selected tab when `first` was last checked: a newly selected tab
    /// is brought into view, but the wheel may then move away from it.
    seen_current: Option<usize>,
    /// Wheel movement not yet a whole step.
    wheel: f32,
    /// A tab's width beyond its name, measured.
    chrome: Option<f32>,
}

/// The tabs shown from `first` in `avail` (widths include their gaps): as
/// many as fit, at least one, and earlier ones when the end leaves room.
fn tab_window(widths: &[f32], avail: f32, first: usize) -> std::ops::Range<usize> {
    let n = widths.len();
    let mut start = first.min(n.saturating_sub(1));
    let mut end = start;
    let mut used = 0.0;
    while end < n && (end == start || used + widths[end] <= avail) {
        used += widths[end];
        end += 1;
    }
    while start > 0 && used + widths[start - 1] <= avail {
        start -= 1;
        used += widths[start];
    }
    start..end
}

/// The first tab to show so that `current` is among the shown, moving the
/// run from `first` as little as possible.
fn first_showing(widths: &[f32], avail: f32, first: usize, current: usize) -> usize {
    let w = tab_window(widths, avail, first);
    if w.contains(&current) || current >= widths.len() {
        return w.start;
    }
    if current < w.start {
        return current;
    }
    // The run that ends with `current`.
    let mut start = current;
    let mut used = widths[current];
    while start > 0 && used + widths[start - 1] <= avail {
        start -= 1;
        used += widths[start];
    }
    start
}

/// Where the tab at `i` ends up when the tab at `from` moves to `to`.
fn index_after_move(i: usize, from: usize, to: usize) -> usize {
    if i == from {
        to
    } else if from < i && i <= to {
        i - 1
    } else if to <= i && i < from {
        i + 1
    } else {
        i
    }
}

impl NewAstroApp {
    /// The preferences kept between sessions, but the recent files (also
    /// what a settings file holds).
    fn write_prefs(&self, storage: &mut dyn eframe::Storage) {
        storage.set_string(PREF_LANGUAGE, self.prefs.language.clone());
        storage.set_string(PREF_THEME, self.prefs.theme.key().into());
        storage.set_string(PREF_KARAKAS, if self.prefs.karakas8 { "8" } else { "7" }.into());
        storage.set_string(PREF_TABLE, self.table_opts.to_pref());
        storage.set_string(PREF_SETTINGS, dialogs::settings_to_pref(&self.settings));
        storage.set_string(PREF_OUTER, if self.prefs.show_outer { "1" } else { "0" }.into());
        storage.set_string(PREF_ARUDHAS, if self.prefs.show_arudhas { "1" } else { "0" }.into());
        storage.set_string(PREF_PHONE_TABLE, self.phone.table_opts.to_pref());
        storage.set_string(PREF_POPUP_SCALE, self.prefs.popup_text_scale.to_string());
        storage.set_string(PREF_ZOOM, self.prefs.zoom.to_string());
        storage.set_string(PREF_HINTS, if self.prefs.hints { "1" } else { "0" }.into());
        storage.set_string(PREF_FORMAT, if self.prefs.save_xml { "xml" } else { "jhd" }.into());
        storage.set_string(PREF_HOUSES, self.prefs.house_system.key().into());
        let defaults: Vec<String> = jyotish::varga::VARIANT_BASES
            .iter()
            .zip(self.prefs.varga_defaults)
            .map(|(base, n)| format!("{base}:{n}"))
            .collect();
        storage.set_string(PREF_VARGA_DEFAULTS, defaults.join(","));
        let x = self.prefs.western_extras;
        let flags: Vec<&str> = x
            .shown
            .iter()
            .chain([&x.other_node, &x.dsc, &x.ic, &x.fortune])
            .map(|&s| if s { "1" } else { "0" })
            .collect();
        storage.set_string(PREF_ASTEROIDS, flags.join(","));
        storage.set_string(PREF_LAYOUT, self.prefs.chart_layout.key().into());
        let pages: Vec<&str> = self.pages.iter().map(|p| p.key()).collect();
        storage.set_string(PREF_PAGES, pages.join(","));
        storage.set_string(PREF_TRANSITS, self.transit_tool.default.to_pref());
        self.print.save(storage);
        // The current tab's panels, as a new tab will open.
        match self.tabs.get(self.current) {
            Some(tab) => layout::PanelLayout::of(tab).save(storage),
            None => self.panel_layout.save(storage),
        }
    }

    /// File ▸ Export settings: every preference but the recent files, and
    /// the kind of device they come from.
    fn settings_text(&self) -> String {
        let mut map = PrefMap::default();
        self.write_prefs(&mut map);
        eframe::Storage::set_string(&mut map, PREF_DEVICE, device_kind().into());
        map.to_text()
    }

    /// File ▸ Import settings: a settings file's preferences in place of
    /// ours (anything it lacks back to its default), charts recomputed.
    fn apply_settings_text(&mut self, text: &str) -> Result<(), String> {
        let map = PrefMap::from_text(text)?;
        let s = StoredPrefs::load(Some(&map));
        // The interface and popup text sizes suit the device they were set
        // on: kept as they are when the file is from another kind of device.
        let same_device = map.0.get(PREF_DEVICE).is_none_or(|d| d == device_kind());
        let (zoom, popup) = (self.prefs.zoom, self.prefs.popup_text_scale);
        self.prefs = s.prefs;
        if !same_device {
            (self.prefs.zoom, self.prefs.popup_text_scale) = (zoom, popup);
        }
        self.table_opts = s.table_opts;
        self.phone.table_opts = s.phone_table;
        self.pages = s.pages;
        let print_open = self.print.open;
        self.print = s.print;
        self.print.open = print_open;
        if let Some(t) = s.transit_default {
            self.transit_tool.default = t;
        }
        // The file's panel choices on every open tab (a file without them
        // leaves the panels as they are).
        if let Some(l) = s.panel_layout {
            for tab in &mut self.tabs {
                l.apply(tab);
            }
            self.panel_layout = l;
        }
        if self.settings != s.settings {
            self.settings = s.settings;
            self.recompute_all();
        }
        Ok(())
    }

    /// Export the settings: a file chosen on the desktop, Documents/NewAstro
    /// on Android (named after today, so exports add up).
    fn export_settings(&mut self) {
        let text = self.settings_text();
        let today = jyotish::time::DateTime::from_jd_ut(jyotish::time::now_jd_ut(), 0.0);
        let name = format!("NewAstro settings {:04}-{:02}-{:02}.txt", today.year, today.month, today.day);
        #[cfg(not(target_os = "android"))]
        let path = rfd::FileDialog::new().add_filter("NewAstro settings", &["txt"]).set_file_name(&name).save_file();
        #[cfg(target_os = "android")]
        let path = crate::platform::charts_dir().map(|d| d.join(&name));
        let Some(path) = path else { return };
        match std::fs::write(&path, text) {
            Ok(()) => self.message = Some(trf!("Settings saved to {path}.", path = path.display())),
            Err(e) => self.error = Some(trf!("Could not save {path}: {e}", path = path.display(), e = e)),
        }
    }

    /// Import the settings from a file: chosen in a dialog on the desktop,
    /// from the `.txt` files in Documents/NewAstro on Android.
    fn import_settings(&mut self) {
        #[cfg(not(target_os = "android"))]
        if let Some(path) = rfd::FileDialog::new().add_filter("NewAstro settings", &["txt"]).pick_file() {
            self.import_settings_from(&path);
        }
        #[cfg(target_os = "android")]
        {
            self.settings_files = settings_dir().map(|d| windows::settings_files(&d));
        }
    }

    fn import_settings_from(&mut self, path: &std::path::Path) {
        let result =
            std::fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|t| self.apply_settings_text(&t));
        match result {
            Ok(()) => self.message = Some(trf!("Settings loaded from {path}.", path = path.display())),
            Err(e) => self.error = Some(trf!("Could not load {path}: {e}", path = path.display(), e = e)),
        }
    }
}

impl eframe::App for NewAstroApp {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        #[cfg(feature = "screenshot")]
        if std::env::var("NEWASTRO_SCREENSHOT").is_ok() {
            return;
        }
        self.write_prefs(storage);
        storage.set_string(PREF_RECENT, recent_to_pref(&self.recent));
        let browser_dir = self.browser_dir.as_ref().map(|d| d.to_string_lossy().into_owned());
        storage.set_string(PREF_BROWSER_DIR, browser_dir.unwrap_or_default());
        storage.set_string(PREF_DEFAULT_PLACE, self.default_place.to_pref());
    }

    /// Only our own preferences are stored, not egui's window/popup state.
    fn persist_egui_memory(&self) -> bool {
        false
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        // Simulated input first, so it goes through the same handling.
        #[cfg(feature = "screenshot")]
        dev::input(raw);
        // Android's back button (winit reports it as BrowserBack) acts as Esc:
        // it closes the open menu, leaves a text field, or closes the topmost
        // window. With nothing open it does nothing, as before.
        for e in &mut raw.events {
            if let egui::Event::Key { key: k @ egui::Key::BrowserBack, .. } = e {
                *k = egui::Key::Escape;
            }
        }
        // In an open top-bar menu, ←/→ switch menus (taken here, before egui
        // moves the focus with them), or open a submenu from its button (→)
        // and close it from inside (←); Enter or Space closes the menu.
        if self.top_menu_open {
            let focused = ctx.memory(|m| m.focused());
            let subs = ctx.data(|d| d.get_temp::<Vec<SubmenuEntry>>(egui::Id::new(SUBMENUS))).unwrap_or_default();
            let on_button = focused.filter(|f| subs.iter().any(|s| s.button == *f));
            // That submenu is open already (→ then only moves into it).
            let sub_open = subs.iter().any(|s| Some(s.button) == focused && s.layer.is_some());
            let layer = focused.and_then(|f| ctx.read_response(f)).map(|r| r.layer_id);
            let inside = subs.iter().find(|s| s.layer.is_some() && s.layer == layer).map(|s| s.button);
            let mut step = None;
            let mut enter = false;
            let mut into_sub = false;
            let mut vertical = None;
            let mut events = Vec::with_capacity(raw.events.len());
            for e in std::mem::take(&mut raw.events) {
                match &e {
                    egui::Event::Key {
                        key: k @ (egui::Key::ArrowLeft | egui::Key::ArrowRight),
                        pressed,
                        modifiers,
                        ..
                    } if !modifiers.any() => {
                        let right = *k == egui::Key::ArrowRight;
                        match (right, on_button, inside) {
                            // A keyboard click on the submenu's button
                            // opens it (← from inside: closes it).
                            (true, Some(_), _) | (false, _, Some(_)) => {
                                if let (false, Some(button)) = (right, inside) {
                                    ctx.memory_mut(|m| m.request_focus(button));
                                }
                                into_sub |= right && *pressed;
                                if !(right && sub_open) {
                                    events.push(egui::Event::Key {
                                        key: egui::Key::Enter,
                                        physical_key: None,
                                        pressed: *pressed,
                                        repeat: false,
                                        modifiers: egui::Modifiers::NONE,
                                    });
                                }
                            }
                            _ => {
                                if *pressed {
                                    step = Some(if right { 1 } else { -1 });
                                }
                            }
                        }
                    }
                    egui::Event::Key {
                        key: k @ (egui::Key::ArrowUp | egui::Key::ArrowDown),
                        pressed,
                        modifiers,
                        ..
                    } if !modifiers.any() => {
                        if *pressed {
                            vertical = Some(if *k == egui::Key::ArrowDown { 1 } else { -1 });
                        }
                    }
                    // Enter or Space picks an item and closes the menu (on a
                    // submenu's button it opens the submenu instead).
                    egui::Event::Key { key: egui::Key::Enter | egui::Key::Space, pressed: true, .. } => {
                        enter |= on_button.is_none();
                        events.push(e);
                    }
                    _ => events.push(e),
                }
            }
            raw.events = events;
            self.menu_step = step.or(self.menu_step);
            if into_sub {
                self.menu_into_sub = 5;
            }
            self.menu_vertical = vertical.or(self.menu_vertical);
            self.menu_enter |= enter;
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        #[cfg(feature = "screenshot")]
        {
            dev::switch_language(self, &ctx);
            dev::screenshot(&ctx);
        }
        crate::i18n::select(&self.prefs.language);
        theme::apply(&ctx, self.prefs.theme);
        theme::apply_popup_scale(&ctx, self.prefs.popup_text_scale);
        #[cfg(not(target_os = "android"))]
        self.sync_zoom(&ctx);
        self.sync_hints(&ctx);
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_exit && self.tabs.iter().any(|t| t.doc.dirty) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.pending_close = Some(CloseRequest::App);
        }
        // Development aid: `NEWASTRO_KEYS=Y,U` presses Ctrl+Shift+<key> on frame 3
        // (`alt+A` presses Alt+A, `plain+F9` F9 alone).
        #[cfg(feature = "screenshot")]
        if ctx.cumulative_pass_nr() == 3 {
            if let Ok(keys) = std::env::var("NEWASTRO_KEYS") {
                for (k, modifiers) in keys.split(',').filter_map(|k| {
                    let (k, m) = if let Some(k) = k.strip_prefix("alt+") {
                        (k, egui::Modifiers::ALT)
                    } else if let Some(k) = k.strip_prefix("plain+") {
                        (k, egui::Modifiers::NONE)
                    } else {
                        (k, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT)
                    };
                    egui::Key::from_name(k).map(|k| (k, m))
                }) {
                    ctx.input_mut(|i| {
                        i.events.push(egui::Event::Key {
                            key: k,
                            physical_key: None,
                            pressed: true,
                            repeat: false,
                            modifiers,
                        })
                    });
                }
            }
        }
        // A deleted page is not shown (the first one in the list instead).
        if !self.pages.contains(&self.page) {
            self.page = self.pages[0];
        }
        self.western_shown = if self.is_phone(&ctx) {
            self.phone.western && !self.transit_tool.open
        } else {
            self.page == Page::Western
        };
        self.shortcuts(&ctx);
        self.copy_chart_frame(&ctx);
        // On Android, keep clear of the status and navigation bars.
        let (bar_top, bar_bottom) = crate::system_bar_insets(&ctx);
        if bar_top > 0.0 {
            egui::Panel::top("system_bar_top").exact_size(bar_top).resizable(false).show(ui, |_| {});
        }
        if bar_bottom > 0.0 {
            egui::Panel::bottom("system_bar_bottom").exact_size(bar_bottom).resizable(false).show(ui, |_| {});
        }
        if self.is_phone(&ctx) {
            self.phone_ui(ui);
            self.dialogs(&ctx);
            #[cfg(target_os = "android")]
            crate::platform::forward_copies(&ctx);
            return;
        }
        egui::Panel::top("menu").show(ui, |ui| {
            theme::normal_text(ui);
            self.menu(ui)
        });
        egui::Panel::top("tabs").show(ui, |ui| {
            theme::normal_text(ui);
            self.tab_bar(ui)
        });
        egui::Panel::top("title").frame(egui::Frame::new()).show(ui, |ui| {
            theme::normal_text(ui);
            self.title_strip(ui)
        });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::pal().window_bg)).show(ui, |ui| {
            theme::normal_text(ui);
            self.layout(ui)
        });
        self.dialogs(&ctx);
        #[cfg(target_os = "android")]
        crate::platform::forward_copies(&ctx);
    }
}

/// The full screen shortcut's name: F11, which a Mac keeps for itself.
pub(crate) const FULL_SCREEN_KEYS: &str = if cfg!(target_os = "macos") { "Control+Cmd+F" } else { "F11" };

/// A shortcut as the app shows it. On macOS the handlers' Ctrl is Cmd
/// (egui's `COMMAND`) and Alt is Option, written ⌥ to keep it short
/// ("⌥1"); elsewhere the text as it is.
pub(crate) fn keys(text: &str) -> String {
    if cfg!(target_os = "macos") {
        text.replace("Ctrl+", "Cmd+").replace("Alt+", "⌥")
    } else {
        text.to_string()
    }
}

/// A View menu checkbox with its shortcut beside it; true when clicked.
fn view_toggle(ui: &mut egui::Ui, enabled: bool, mut on: bool, label: &str, keys: &str) -> bool {
    ui.horizontal(|ui| {
        let changed = ui.add_enabled(enabled, egui::Checkbox::new(&mut on, label)).changed();
        ui.weak(self::keys(keys));
        changed
    })
    .inner
}

/// `path` made absolute with links resolved, when it exists.
fn canonical(path: &std::path::Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Put `path` first in the recent files (once), keeping [`RECENT_MAX`].
/// A chart name made safe as a file name, without spaces like a first save.
fn file_stem(name: &str) -> String {
    let stem: String = name
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| if c.is_control() || r#"/\:*?"<>|"#.contains(c) { '_' } else { c })
        .collect();
    let stem = stem.trim_matches('.').to_string();
    if stem.is_empty() {
        "Untitled".into()
    } else {
        stem
    }
}

/// `dir/stem.ext`, or `dir/stem_2.ext`, `_3`… when that file is taken.
fn unique_path(dir: &std::path::Path, stem: &str, ext: &str) -> PathBuf {
    let mut path = dir.join(format!("{stem}.{ext}"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{stem}_{n}.{ext}"));
        n += 1;
    }
    path
}

fn remember_recent(recent: &mut Vec<PathBuf>, path: &std::path::Path) {
    let path = canonical(path);
    recent.retain(|p| *p != path);
    recent.insert(0, path);
    recent.truncate(RECENT_MAX);
}

fn recent_to_pref(recent: &[PathBuf]) -> String {
    recent.iter().map(|p| p.to_string_lossy().into_owned()).collect::<Vec<_>>().join("\n")
}

fn recent_from_pref(s: &str) -> Vec<PathBuf> {
    s.lines().filter(|l| !l.trim().is_empty()).map(PathBuf::from).take(RECENT_MAX).collect()
}

#[cfg(test)]
mod recent_tests {
    use super::*;

    #[test]
    fn recent_files_newest_first() {
        let mut r = Vec::new();
        for n in ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "b"] {
            remember_recent(&mut r, std::path::Path::new(&format!("/nonexistent/{n}.jhd")));
        }
        let names: Vec<_> = r.iter().map(|p| p.file_stem().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["b", "l", "k", "j", "i", "h", "g", "f", "e", "d"]);
        assert_eq!(recent_from_pref(&recent_to_pref(&r)), r);
    }
}

#[cfg(test)]
mod menu_letter_tests {
    use super::{letters_of, MENUS};

    #[test]
    fn a_letter_for_every_menu() {
        assert_eq!(letters_of(MENUS), ['F', 'V', 'T', 'O', 'S', 'P', 'H']);
        let pt = ["Arquivo", "Exibir", "Tempo", "Ferramentas", "Configurações", "Páginas", "Ajuda"];
        assert_eq!(letters_of(pt), ['A', 'E', 'T', 'F', 'C', 'P', 'J']);
        let ru = ["Файл", "Вид", "Время", "Инструменты", "Настройки", "Страницы", "Справка"];
        assert_eq!(letters_of(ru), letters_of(MENUS));
    }
}

#[cfg(test)]
mod tab_window_tests {
    use super::{first_showing, tab_window};

    /// The shown run fits (or is one tab), holds the selected tab, and is
    /// not left short when tabs before it would fit.
    #[test]
    fn selected_tab_always_shown() {
        let widths: Vec<f32> = (0..27).map(|i| 60.0 + (i * 37 % 50) as f32).collect();
        for avail in [50.0, 200.0, 500.0, 1000.0] {
            for first in 0..widths.len() {
                for current in 0..widths.len() {
                    let f = first_showing(&widths, avail, first, current);
                    let w = tab_window(&widths, avail, f);
                    assert!(w.contains(&current), "avail {avail} first {first} current {current}: {w:?}");
                    let used: f32 = widths[w.clone()].iter().sum();
                    assert!(used <= avail || w.len() == 1);
                    if w.start > 0 {
                        assert!(used + widths[w.start - 1] > avail || w.end < widths.len());
                    }
                }
            }
        }
    }

    #[test]
    fn stays_put_when_selected_is_shown() {
        let widths = [100.0; 10];
        assert_eq!(first_showing(&widths, 350.0, 4, 5), 4);
        assert_eq!(first_showing(&widths, 350.0, 4, 8), 6);
        assert_eq!(first_showing(&widths, 350.0, 4, 1), 1);
        assert_eq!(tab_window(&widths, 350.0, 9), 7..10);
    }
}

#[cfg(test)]
mod tab_move_tests {
    /// Moving a tab keeps every other tab's identity: compare with Vec moves.
    #[test]
    fn index_after_move() {
        for n in 1..6 {
            for from in 0..n {
                for to in 0..n {
                    let mut v: Vec<usize> = (0..n).collect();
                    let t = v.remove(from);
                    v.insert(to, t);
                    for i in 0..n {
                        assert_eq!(v[super::index_after_move(i, from, to)], i, "n {n} from {from} to {to} i {i}");
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod settings_file_tests {
    use super::*;

    /// Settings changed here, exported, and imported into a fresh app come
    /// back the same; the recent files are not in the file.
    #[test]
    fn export_then_import() {
        let mut a = NewAstroApp::new(Vec::new(), None);
        a.prefs.karakas8 = !a.prefs.karakas8;
        a.prefs.language = "pt-BR".into();
        a.prefs.house_system = jyotish::western::HouseSystem::Koch;
        a.prefs.varga_defaults[0] = jyotish::varga::D2_US;
        a.prefs.western_extras.dsc = true;
        a.prefs.western_extras.fortune = true;
        a.prefs.theme = ThemeChoice::ALL[1];
        a.pages = vec![Page::Western, Page::Home];
        a.settings.ayanamsa = jyotish::ephemeris::Ayanamsa::ALL[3];
        a.settings.tropical = true;
        a.recent = vec![PathBuf::from("/somewhere/private.jhd")];
        let text = a.settings_text();
        assert!(text.starts_with(SETTINGS_HEADER));
        assert!(!text.contains("private.jhd"));
        let mut b = NewAstroApp::new(Vec::new(), None);
        b.apply_settings_text(&text).unwrap();
        assert_eq!(b.prefs, a.prefs);
        assert_eq!(b.settings, a.settings);
        assert_eq!(b.pages, a.pages);
        assert_eq!(b.settings_text(), text);
        // The open chart follows the imported settings.
        assert!(b.tabs.iter().all(|t| t.doc.chart.settings == a.settings));
        assert!(b.apply_settings_text("theme=dark").is_err());
        // Interface sizes only from the same kind of device.
        a.prefs.zoom = 1.6;
        a.prefs.popup_text_scale = 1.4;
        let desktop = a.settings_text();
        assert!(desktop.contains("device=desktop"));
        let mut c = NewAstroApp::new(Vec::new(), None);
        c.apply_settings_text(&desktop).unwrap();
        assert_eq!((c.prefs.zoom, c.prefs.popup_text_scale), (1.6, 1.4));
        let phone = desktop.replace("device=desktop", "device=phone");
        let mut d = NewAstroApp::new(Vec::new(), None);
        let before = (d.prefs.zoom, d.prefs.popup_text_scale);
        d.apply_settings_text(&phone).unwrap();
        assert_eq!((d.prefs.zoom, d.prefs.popup_text_scale), before);
        assert_eq!(d.prefs.house_system, a.prefs.house_system);
    }
}
