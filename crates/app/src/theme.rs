//! Colours, fonts and visuals.

use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId};
use jyotish::Planet;

/// Colours used by the custom-drawn panels, charts and tables.
pub struct Palette {
    pub window_bg: Color32,
    pub panel_bg: Color32,
    pub panel_border: Color32,
    pub grid: Color32,
    pub header_border: Color32,
    pub header_fill: Color32,
    pub title_bar: Color32,
    pub title_text: Color32,
    pub title_shadow: Color32,
    pub text: Color32,
    pub highlight: Color32,
    pub button_top: Color32,
    pub button_bottom: Color32,
    /// Outline of the round −/+/↑/↓ buttons.
    pub button_border: Color32,
    pub lagna: Color32,
    pub special: Color32,
    pub arudha: Color32,
    pub varnada: Color32,
    pub upagraha: Color32,
    pub tab_active: Color32,
    /// Highlight for sign (rasi drishti) aspects.
    pub sign_aspect: Color32,
    /// Argala highlight: signs with argala (blue) and virodhaargala (red).
    pub argala: Color32,
    pub virodha: Color32,
    /// Sun … Pluto, in `Planet` order.
    planets: [Color32; 12],
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub const LIGHT: Palette = Palette {
    window_bg: rgb(0xFA, 0xF4, 0xE8),
    panel_bg: rgb(0xFC, 0xE6, 0xC4),
    panel_border: rgb(0x55, 0x55, 0x55),
    grid: rgb(0x6A, 0x6A, 0x6A),
    header_border: rgb(0x9B, 0x6B, 0x29),
    header_fill: rgb(0xFF, 0xFF, 0xFF),
    title_bar: rgb(0xE6, 0xE6, 0xE6),
    title_text: rgb(0x10, 0x10, 0x10),
    title_shadow: rgb(0x96, 0x96, 0x96),
    text: rgb(0x10, 0x10, 0x10),
    highlight: rgb(0xF2, 0xD3, 0xA6),
    button_top: rgb(0xEA, 0xD6, 0x1E),
    button_bottom: rgb(0xEA, 0xD6, 0x1E),
    button_border: rgb(0xB8, 0xA2, 0x10),
    lagna: rgb(0xA8, 0x4B, 0x2E),
    special: rgb(0x5E, 0x6B, 0x3A),
    arudha: rgb(0x5A, 0x5A, 0x5A),
    varnada: rgb(0x00, 0x80, 0x40),
    upagraha: rgb(0x8A, 0x56, 0x10),
    tab_active: rgb(0xFC, 0xE6, 0xC4),
    sign_aspect: rgb(0x1E, 0x84, 0x84),
    argala: rgb(0x25, 0x63, 0xEB),
    virodha: rgb(0xDC, 0x26, 0x26),
    planets: [
        rgb(0xE6, 0x1E, 0x14),
        rgb(0x10, 0x10, 0x10),
        rgb(0xCC, 0x1A, 0x1A),
        rgb(0x12, 0x9A, 0x2E),
        rgb(0xF0, 0x8A, 0x00),
        rgb(0xF0, 0x12, 0xE0),
        rgb(0x1C, 0x36, 0xE6),
        rgb(0x4E, 0x5A, 0x78),
        rgb(0x8C, 0x34, 0x22),
        rgb(0x74, 0x48, 0xC8),
        rgb(0x10, 0xA4, 0xEC),
        rgb(0x8A, 0x16, 0x16),
    ],
};

pub const DARK: Palette = Palette {
    window_bg: rgb(0x1B, 0x1B, 0x1F),
    panel_bg: rgb(0x2A, 0x25, 0x1F),
    panel_border: rgb(0x80, 0x76, 0x68),
    grid: rgb(0x6E, 0x66, 0x5A),
    header_border: rgb(0xA8, 0x84, 0x48),
    header_fill: rgb(0x30, 0x2D, 0x29),
    title_bar: rgb(0x2E, 0x2E, 0x33),
    title_text: rgb(0xE6, 0xE6, 0xE6),
    title_shadow: rgb(0x10, 0x10, 0x10),
    text: rgb(0xE8, 0xE2, 0xD6),
    highlight: rgb(0x4E, 0x40, 0x2C),
    button_top: rgb(0x91, 0x84, 0x0E),
    button_bottom: rgb(0x91, 0x84, 0x0E),
    button_border: rgb(0xD4, 0xC0, 0x28),
    lagna: rgb(0xE8, 0x92, 0x70),
    special: rgb(0xB8, 0xC4, 0x7A),
    arudha: rgb(0xA4, 0xA4, 0xA4),
    varnada: rgb(0x4C, 0xD0, 0x8A),
    upagraha: rgb(0xC8, 0x98, 0x58),
    tab_active: rgb(0x2A, 0x25, 0x1F),
    sign_aspect: rgb(0x4F, 0xC8, 0xC0),
    argala: rgb(0x60, 0xA5, 0xFA),
    virodha: rgb(0xF8, 0x71, 0x71),
    planets: [
        rgb(0xFF, 0x5E, 0x52),
        rgb(0xEC, 0xEC, 0xEC),
        rgb(0xFF, 0x48, 0x48),
        rgb(0x52, 0xD8, 0x6A),
        rgb(0xFF, 0xAA, 0x2E),
        rgb(0xFF, 0x66, 0xF0),
        rgb(0x7A, 0x94, 0xFF),
        rgb(0xA0, 0xAE, 0xCC),
        rgb(0xD8, 0x8A, 0x68),
        rgb(0xB8, 0x96, 0xFF),
        rgb(0x52, 0xC8, 0xF8),
        rgb(0xE6, 0x6A, 0x6A),
    ],
};

static DARK_MODE: AtomicBool = AtomicBool::new(false);

/// The palette for the current light/dark mode.
pub fn pal() -> &'static Palette {
    if DARK_MODE.load(Ordering::Relaxed) {
        &DARK
    } else {
        &LIGHT
    }
}

pub fn is_dark() -> bool {
    DARK_MODE.load(Ordering::Relaxed)
}

pub fn planet_color(p: Planet) -> Color32 {
    pal().planets[p.idx()]
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeChoice {
    Light,
    Dark,
    System,
}

impl ThemeChoice {
    pub const ALL: [ThemeChoice; 3] = [ThemeChoice::Light, ThemeChoice::Dark, ThemeChoice::System];

    // i18n: translated where shown.
    pub fn label(self) -> &'static str {
        match self {
            ThemeChoice::Light => "Light",
            ThemeChoice::Dark => "Dark",
            ThemeChoice::System => "Follow system",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            ThemeChoice::Light => "light",
            ThemeChoice::Dark => "dark",
            ThemeChoice::System => "system",
        }
    }

    pub fn from_key(s: &str) -> Option<ThemeChoice> {
        ThemeChoice::ALL.into_iter().find(|t| t.key() == s)
    }
}

/// Switch light/dark if the effective mode changed. Call once per frame.
pub fn apply(ctx: &egui::Context, choice: ThemeChoice) {
    let dark = match choice {
        ThemeChoice::Light => false,
        ThemeChoice::Dark => true,
        ThemeChoice::System => ctx.system_theme() == Some(egui::Theme::Dark),
    };
    let first = !INSTALLED_VISUALS.swap(true, Ordering::Relaxed);
    if !first && dark == is_dark() {
        return;
    }
    DARK_MODE.store(dark, Ordering::Relaxed);
    crate::platform::set_light_system_bars(!dark);
    ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
    let p = pal();
    ctx.all_styles_mut(|style| {
        style.visuals.panel_fill = p.window_bg;
        style.visuals.window_fill = if dark { rgb(0x26, 0x24, 0x22) } else { rgb(0xFF, 0xFB, 0xF2) };
        style.visuals.extreme_bg_color = if dark { rgb(0x14, 0x14, 0x16) } else { Color32::WHITE };
    });
}

static INSTALLED_VISUALS: AtomicBool = AtomicBool::new(false);

pub fn serif(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// How far below the bottom of its line box text can be anchored: Titillium
/// Web keeps 0.39 em under the baseline, while the labels' Latin letters
/// need about 0.22 em. Bottom-aligned labels move down by this much.
pub fn descent_slack(size: f32) -> f32 {
    size * 0.17
}

/// The same at the top: Titillium Web's line box starts 1.13 em above the
/// baseline, about 0.18 em more than the sign glyphs (DejaVu) need. Top-
/// aligned glyphs move up by this much to sit as close to a border as the
/// labels.
pub fn ascent_slack(size: f32) -> f32 {
    size * 0.18
}

pub fn italic(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("italic".into()))
}

/// Run `f` with the light palette (printing), whatever the screen shows.
pub fn with_light<R>(f: impl FnOnce() -> R) -> R {
    let dark = DARK_MODE.swap(false, Ordering::Relaxed);
    let r = f();
    DARK_MODE.store(dark, Ordering::Relaxed);
    r
}

pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(font_definitions());
    ctx.all_styles_mut(|style| {
        style.text_styles = base_text_styles(1.0);
        style.spacing.item_spacing = egui::vec2(8.0, 5.0);
    });
}

/// The app's fonts and font families (also what a PDF embeds).
pub fn font_definitions() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "serif".into(),
        FontData::from_static(include_bytes!("../../../assets/fonts/TitilliumWeb-Regular.ttf")).into(),
    );
    fonts.font_data.insert(
        "serif-italic".into(),
        FontData::from_static(include_bytes!("../../../assets/fonts/TitilliumWeb-Italic.ttf")).into(),
    );
    fonts
        .font_data
        .insert("symbols".into(), FontData::from_static(include_bytes!("../../../assets/fonts/DejaVuSans.ttf")).into());
    let prop = fonts.families.entry(FontFamily::Proportional).or_default();
    prop.insert(0, "serif".into());
    prop.insert(1, "symbols".into());
    fonts.families.entry(FontFamily::Monospace).or_default().push("symbols".into());
    let mut italic = vec!["serif-italic".to_string(), "symbols".to_string()];
    italic.extend(fonts.families[&FontFamily::Proportional].iter().skip(2).cloned());
    fonts.families.insert(FontFamily::Name("italic".into()), italic);
    fonts
}

/// egui's text sizes as used by the main window, times `scale`.
fn base_text_styles(scale: f32) -> std::collections::BTreeMap<egui::TextStyle, FontId> {
    let mut styles = egui::Style::default().text_styles;
    for f in styles.values_mut() {
        f.size = (f.size * 1.15).round() * scale;
    }
    styles
}

/// Menus, popups, tooltips and windows take the global style, so the menu/window
/// text scale goes there; the main window's panels pin the normal sizes back
/// with [`normal_text`]. Call once per frame (cheap when unchanged).
pub fn apply_popup_scale(ctx: &egui::Context, scale: f32) {
    if POPUP_SCALE.swap(scale.to_bits(), Ordering::Relaxed) == scale.to_bits() {
        return;
    }
    let styles = base_text_styles(scale);
    ctx.all_styles_mut(|style| style.text_styles = styles.clone());
}

static POPUP_SCALE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Normal text sizes for a main-window panel, whatever the menu/window scale.
pub fn normal_text(ui: &mut egui::Ui) {
    ui.style_mut().text_styles = base_text_styles(1.0);
}

/// Wraps a menu's or submenu's contents: it scrolls a menu that would be
/// taller than the window, and on Android gives the items bigger touch
/// targets (egui sizes them for a mouse pointer). Every submenu starts from
/// the base menu style again, so each closure needs its own call.
pub fn menu<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let android = cfg!(target_os = "android");
    if android {
        // Phones get slightly tighter rows so more of a long menu fits at once.
        let phone = !crate::platform::TABLET.load(Ordering::Relaxed);
        let s = ui.spacing_mut();
        s.button_padding = if phone { egui::vec2(10.0, 5.0) } else { egui::vec2(10.0, 8.0) };
        s.interact_size.y = s.interact_size.y.max(if phone { 30.0 } else { 36.0 });
        s.item_spacing.y = s.item_spacing.y.max(if phone { 2.0 } else { 4.0 });
        s.icon_width = s.icon_width.max(20.0);
        s.icon_width_inner = s.icon_width_inner.max(12.0);
    }
    // A menu taller than the window scrolls (the table's, with the font's tall
    // rows, outgrew a desktop window). On Android, room is also left for the
    // status and navigation bars; elsewhere for the menu's frame.
    let margin = if android { 96.0 } else { 32.0 };
    let max_h = (ui.ctx().content_rect().height() - margin).max(120.0);
    // Labels keep their natural width on desktop, as before menus scrolled:
    // inside the scroll area a long one wrapped, its letters spread across
    // the menu's row ("PgUp/PgDown or Home/End").
    if !android {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
    }
    // min_scrolled_height: a menu that needs to scroll takes the full
    // height; otherwise egui keeps a popup's scroll area at its first,
    // much smaller, size.
    egui::ScrollArea::vertical().max_height(max_h).min_scrolled_height(max_h).show(ui, add).inner
}
