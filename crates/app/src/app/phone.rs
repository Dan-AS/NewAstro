//! Phone layout (portrait): a header with the
//! menu, chart name and time step; three swipeable screens; a hamburger menu;
//! and Tithi Pravesha and Varshaphala modes for the whole layout.

use super::*;
use crate::i18n::tr;
use crate::table::TableOptions;

/// Which chart the phone's screens show.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum PhoneMode {
    Natal,
    /// The Tithi Pravesha chart of the tab's TP year.
    Tp,
    /// The Varshaphala chart of the tab's Varshaphala year.
    Varsha,
}

impl PhoneMode {
    fn name(self) -> &'static str {
        match self {
            PhoneMode::Natal => tr("Birth"),
            PhoneMode::Tp => "TP",
            PhoneMode::Varsha => "Varshaphala",
        }
    }
}

pub(super) struct PhoneState {
    /// 0 = left (vargas), 1 = centre (birth chart), 2 = right (dasas).
    pub screen: usize,
    pub menu_open: bool,
    /// The menu's list of recently opened charts, shown (Recents).
    pub recents_open: bool,
    /// The TP or Varshaphala mode's year prompt, while open.
    pub prompt: Option<(PhoneMode, i32)>,
    /// Showing the natal, Tithi Pravesha or Varshaphala chart everywhere.
    pub mode: PhoneMode,
    /// Where the current touch began, and where it must not start a swipe.
    swipe_from: Option<Pos2>,
    no_swipe: Vec<Rect>,
    pub table_opts: TableOptions,
    av: crate::tools::AshtakavargaTool,
    /// The Western wheel fills the screen (like the Transit List).
    pub western: bool,
    /// The Western screen's aspect table full screen (pinch out on it).
    pub western_grid: bool,
    /// The phone's Western wheel zoomed (1 = fits the screen) and moved.
    pub wheel_zoom: f32,
    pub wheel_pan: Vec2,
}

impl Default for PhoneState {
    fn default() -> Self {
        PhoneState {
            screen: 1,
            menu_open: false,
            recents_open: false,
            prompt: None,
            mode: PhoneMode::Natal,
            swipe_from: None,
            no_swipe: Vec::new(),
            table_opts: TableOptions::compact(),
            av: Default::default(),
            western: false,
            western_grid: false,
            wheel_zoom: 1.0,
            wheel_pan: Vec2::ZERO,
        }
    }
}

// i18n: translated where shown.
const SCREENS: [&str; 3] = ["Vargas", "Birth", "Dasas"];

impl NewAstroApp {
    /// The phone layout is used on Android phones (and when forced with
    /// `NEWASTRO_PHONE` for testing). Tablets keep the desktop layout,
    /// arranged for portrait when turned.
    pub(super) fn is_phone(&self, ctx: &egui::Context) -> bool {
        if std::env::var_os("NEWASTRO_PHONE").is_some() {
            return true;
        }
        let r = ctx.content_rect();
        cfg!(target_os = "android")
            && r.height() > r.width()
            && !crate::platform::TABLET.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub(super) fn phone_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        egui::Panel::top("phone_header").show(ui, |ui| {
            crate::theme::normal_text(ui);
            self.phone_header(ui);
        });
        // The Transit List takes the whole screen below the header.
        if self.transit_tool.open && !self.tabs.is_empty() {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::pal().window_bg).inner_margin(6)).show(
                ui,
                |ui| {
                    crate::theme::normal_text(ui);
                    let chart = &self.tabs[self.current].doc.chart;
                    crate::transit_tool::transit_phone(ui, &mut self.transit_tool, chart);
                },
            );
            self.phone_menu(&ctx);
            self.phone_tp_prompt(&ctx);
            return;
        }
        // So does the Western wheel.
        if self.phone.western && !self.tabs.is_empty() {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::pal().window_bg).inner_margin(6)).show(
                ui,
                |ui| {
                    crate::theme::normal_text(ui);
                    self.western_phone(ui);
                },
            );
            self.phone_menu(&ctx);
            self.phone_tp_prompt(&ctx);
            return;
        }
        let dots = egui::Panel::bottom("phone_screens").show(ui, |ui| {
            crate::theme::normal_text(ui);
            ui.horizontal(|ui| {
                let w = ui.available_width() / 3.0;
                for (i, name) in SCREENS.iter().enumerate() {
                    let text = if i == self.phone.screen {
                        egui::RichText::new(format!("● {}", tr(name))).strong()
                    } else {
                        egui::RichText::new(format!("○ {}", tr(name))).weak()
                    };
                    let b = egui::Button::new(text).frame(false).min_size(Vec2::new(w - 8.0, 26.0));
                    if ui.add(b).clicked() {
                        self.phone.screen = i;
                    }
                }
            });
        });
        let _ = dots;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::pal().window_bg).inner_margin(6)).show(
            ui,
            |ui| {
                crate::theme::normal_text(ui);
                if self.tabs.is_empty() {
                    ui.label(tr("No chart open — use ☰ ▸ New chart."));
                    return;
                }
                self.phone.no_swipe.clear();
                let screen = self.phone.screen;
                #[allow(unused_mut)]
                let mut area = egui::ScrollArea::vertical().id_salt(("phone_screen", screen));
                // Screenshot tool: `NEWASTRO_PHONE_SCROLL=600` scrolls down.
                #[cfg(feature = "screenshot")]
                if let Some(y) = std::env::var("NEWASTRO_PHONE_SCROLL").ok().and_then(|v| v.parse::<f32>().ok()) {
                    if ui.ctx().cumulative_pass_nr() < 5 {
                        area = area.vertical_scroll_offset(y);
                    }
                }
                area.show(ui, |ui| match screen {
                    0 => self.phone_left(ui),
                    2 => self.phone_right(ui),
                    _ => self.phone_centre(ui),
                });
            },
        );
        self.phone_swipe(&ctx);
        self.phone_menu(&ctx);
        self.phone_tp_prompt(&ctx);
    }

    fn phone_header(&mut self, ui: &mut egui::Ui) {
        let name = self.tabs.get(self.current).map(|t| t.doc.tab_name()).unwrap_or_else(|| "NewAstro".into());
        ui.horizontal(|ui| {
            let big = |t: &str| egui::RichText::new(t).size(24.0);
            if ui.add(egui::Button::new(big("☰")).min_size(Vec2::splat(40.0))).clicked() {
                self.phone.menu_open = true;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let has_tab = !self.tabs.is_empty();
                let unit = self.time_tool.shortcut;
                let n = self.time_tool.amount(unit);
                if ui.add_enabled(has_tab, egui::Button::new(big("▶")).min_size(Vec2::splat(40.0))).clicked() {
                    self.shift_time(unit, n);
                }
                if ui.add_enabled(has_tab, egui::Button::new(big("◀")).min_size(Vec2::splat(40.0))).clicked() {
                    self.shift_time(unit, -n);
                }
                let clock = ui
                    .add_enabled(has_tab, egui::Button::new("").min_size(Vec2::splat(36.0)))
                    .on_hover_text(self.time_tool.shortcut_text());
                // A clock face (drawn: the fonts have no clock glyph).
                let color = ui.style().interact(&clock).fg_stroke.color;
                let c = clock.rect.center();
                let r = 9.5;
                let p = ui.painter();
                p.circle_stroke(c, r, egui::Stroke::new(1.8, color));
                let hand = egui::Stroke::new(1.8, color);
                p.line_segment([c, c + Vec2::new(0.0, -r * 0.65)], hand);
                p.line_segment([c, c + Vec2::new(r * 0.5, r * 0.2)], hand);
                if clock.clicked() {
                    self.time_tool.open = true;
                }
                // The chart name (and mode) takes the rest, shrunk to fit; never
                // past the buttons, so they always get their taps.
                let title = match (self.phone.mode, self.tabs.get(self.current)) {
                    (PhoneMode::Tp, Some(t)) => format!("{name} · TP {}", t.doc.tp_year),
                    (PhoneMode::Varsha, Some(t)) => format!("{name} · Varsha {}", t.doc.varsha_year),
                    _ => name.clone(),
                };
                // Time steps moving a bi-wheel's outer chart.
                let title = match self.western_time_choice() {
                    Some((true, _, outer)) => trf!("Outer · {outer}", outer = outer),
                    _ => title,
                };
                let w = (ui.available_width() - 8.0).max(0.0);
                let mut size = 24.0;
                let measure =
                    |s: f32| ui.painter().layout_no_wrap(title.clone(), theme::serif(s), theme::pal().text).size().x;
                while size > 12.0 && measure(size) > w {
                    size -= 1.0;
                }
                // Long-press the name to edit the birth data.
                let layout = egui::Layout::left_to_right(egui::Align::Center);
                let label = ui
                    .allocate_ui_with_layout(Vec2::new(w, 40.0), layout, |ui| {
                        ui.set_max_width(w);
                        ui.add(
                            // Not selectable text, which a long press would start.
                            egui::Label::new(egui::RichText::new(title).font(theme::serif(size)))
                                .truncate()
                                .selectable(false)
                                .sense(egui::Sense::click()),
                        )
                    })
                    .inner;
                if label.long_touched() && !self.tabs.is_empty() {
                    self.new_chart_form(true);
                }
            });
        });
    }

    /// A chart panel as a square the width of the screen (plus its title).
    fn phone_chart(&mut self, ui: &mut egui::Ui, slot: usize) {
        let w = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, w * 0.92 + widgets::HEADER_H + 6.0), egui::Sense::hover());
        self.chart_panel(ui, rect, slot);
        ui.add_space(8.0);
    }

    /// The tab's chart to show: the TP or Varshaphala chart in those modes.
    fn phone_chart_data(&mut self) -> Option<Chart> {
        let mode = self.phone.mode;
        let tab = self.tabs.get_mut(self.current)?;
        match mode {
            PhoneMode::Tp if tab.doc.refresh_tp() => tab.doc.tp_doc().map(|d| d.chart.clone()),
            PhoneMode::Varsha if tab.doc.refresh_varsha() => tab.doc.varsha_doc().map(|d| d.chart.clone()),
            _ => Some(tab.doc.chart.clone()),
        }
    }

    fn phone_centre(&mut self, ui: &mut egui::Ui) {
        self.phone_chart(ui, PHONE_D1_SLOT);
        let w = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 14.0 * 25.0), egui::Sense::hover());
        self.table_panel(ui, rect, PHONE_TABLE);
        ui.add_space(8.0);
        if let Some(chart) = self.phone_chart_data() {
            let title = trf!("{chart} Panchanga", chart = self.phone.mode.name());
            egui::CollapsingHeader::new(egui::RichText::new(title).strong().size(18.0))
                .id_salt("phone_panchanga")
                .show(ui, |ui| {
                    let r = ui.max_rect();
                    egui::ScrollArea::horizontal()
                        .id_salt("phone_panchanga_h")
                        .show(ui, |ui| crate::tools::panchanga_contents(ui, &mut self.panchanga, &chart));
                    self.phone.no_swipe.push(r);
                });
        }
    }

    fn phone_left(&mut self, ui: &mut egui::Ui) {
        for slot in PHONE_LEFT_SLOTS {
            self.phone_chart(ui, slot);
        }
        let Some(chart) = self.phone_chart_data() else { return };
        egui::CollapsingHeader::new(egui::RichText::new("Ashtakavarga").strong().size(18.0))
            .id_salt("phone_av")
            .show(ui, |ui| {
                crate::tools::ashtakavarga_contents(ui, &mut self.phone.av, &chart, self.prefs.chart_layout)
            });
        egui::CollapsingHeader::new(egui::RichText::new("Vimsopaka Bala").strong().size(18.0))
            .id_salt("phone_vb")
            .show(ui, |ui| {
                let r = ui.max_rect();
                egui::ScrollArea::horizontal()
                    .id_salt("phone_vb_h")
                    .show(ui, |ui| crate::tools::vimsopaka_contents(ui, &chart));
                self.phone.no_swipe.push(r);
            });
    }

    fn phone_right(&mut self, ui: &mut egui::Ui) {
        let mode = self.phone.mode;
        let Some(tab) = self.tabs.get_mut(self.current) else { return };
        let (tp_year, varsha_year) = (tab.doc.tp_year, tab.doc.varsha_year);
        // The annual chart of the mode, with its shadbala.
        let annual = match mode {
            PhoneMode::Tp if tab.doc.refresh_tp() => tab.doc.tp_doc().map(|d| (d.chart.clone(), d.shadbala)),
            PhoneMode::Varsha if tab.doc.refresh_varsha() => {
                tab.doc.varsha_doc().map(|d| (d.chart.clone(), d.shadbala))
            }
            _ => None,
        };
        let sb = annual.as_ref().map_or(tab.doc.shadbala, |a| a.1);
        let natal = tab.doc.chart.clone();
        let name = tab.doc.display_name();
        let compress = tab.doc.compress_years;
        let state = &mut tab.dasa[PHONE_DASA];
        state.tp = annual.is_some() && mode == PhoneMode::Tp;
        state.varsha = annual.is_some() && mode == PhoneMode::Varsha;
        let which = match (&annual, mode) {
            (Some((c, _)), PhoneMode::Tp) => dasa_view::Annual::Tp(c),
            (Some((c, _)), PhoneMode::Varsha) => dasa_view::Annual::Varsha { chart: c, year: varsha_year },
            _ => match compress {
                Some(years) if state.choice != DasaChoice::Patyayini => dasa_view::Annual::Compressed { years },
                _ => dasa_view::Annual::Natal,
            },
        };
        // Header: tap to change the dasa (as on the charts).
        let title = if state.tp {
            format!("{} (TP {tp_year})", state.title())
        } else if state.varsha {
            format!("{} (Varsha {varsha_year})", state.title())
        } else if let (Some(y), dasa_view::Annual::Compressed { .. }) = (compress, which) {
            trf!("{dasa} (in {years} y)", dasa = state.title(), years = dasa_view::fmt_years(y))
        } else {
            state.title()
        };
        let w = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, widgets::HEADER_H + 4.0), egui::Sense::hover());
        let resp = widgets::panel(ui, rect, "phone_dasa", &title, &[]);
        let chart_for_menu = annual.as_ref().map_or_else(|| natal.clone(), |a| a.0.clone());
        let varga_defaults = &mut self.prefs.varga_defaults;
        let mut open_options = false;
        egui::Popup::menu(&resp.title).show(|ui| {
            crate::theme::menu(ui, |ui| {
                dasa_choice_menu(ui, state, &chart_for_menu, varga_defaults);
                ui.separator();
                ui.checkbox(&mut state.age, tr("Age"))
                    .on_hover_text(tr("The native's age at the start of each period"));
                if super::panels::option_button(ui, state) {
                    open_options = true;
                }
                // Text only (no image copy on Android), down to the deepest
                // level opened in the tree.
                if let Some(Some(kind)) = dasa_view::copy_menu(ui, false) {
                    let shown = 1 + state.expanded.iter().map(|p| p.len()).max().unwrap_or(0);
                    let level = std::mem::replace(&mut state.level, shown);
                    let offset = natal.birth.utc_offset();
                    let now = jyotish::time::now_jd_ut();
                    let text = dasa_view::copy_text(kind, state, &natal, which, offset, now, &name, &title);
                    state.level = level;
                    ui.ctx().copy_text(text);
                }
            })
        });
        if open_options {
            self.dasa_options.show(PHONE_DASA);
        }
        ui.weak(tr("Tap the title to change the dasa or copy it; tap a period for its sub-periods."));
        ui.add_space(4.0);
        let offset = natal.birth.utc_offset();
        let entry = dasa_view::draw_tree(ui, state, &natal, which, offset, jyotish::time::now_jd_ut());
        ui.add_space(8.0);
        let mut yuddha_changed = false;
        egui::CollapsingHeader::new(egui::RichText::new("Shadbala").strong().size(18.0)).id_salt("phone_sb").show(
            ui,
            |ui| {
                let r = ui.max_rect();
                yuddha_changed = egui::ScrollArea::horizontal()
                    .id_salt("phone_sb_h")
                    .show(ui, |ui| crate::tools::shadbala_contents(ui, &sb, &mut self.settings.shadbala2_yuddha))
                    .inner;
                self.phone.no_swipe.push(r);
            },
        );
        let chart = annual.as_ref().map_or(&natal, |a| &a.0);
        egui::CollapsingHeader::new(egui::RichText::new("Bhava Bala").strong().size(18.0)).id_salt("phone_bb").show(
            ui,
            |ui| {
                let r = ui.max_rect();
                egui::ScrollArea::horizontal()
                    .id_salt("phone_bb_h")
                    .show(ui, |ui| crate::tools::bhavabala_contents(ui, chart, &sb));
                self.phone.no_swipe.push(r);
            },
        );
        if yuddha_changed {
            self.recompute_all();
        }
        if let Some(p) = entry {
            self.add_event_charts(vec![dasa_view::entry_chart(&p, &natal.birth)]);
        }
    }

    /// A quick horizontal drag switches screens (not over sideways-scrolling
    /// tables, nor with a menu or window in the way).
    fn phone_swipe(&mut self, ctx: &egui::Context) {
        let (pressed, released, pos) =
            ctx.input(|i| (i.pointer.any_pressed(), i.pointer.any_released(), i.pointer.latest_pos()));
        if pressed {
            let blocked = |p: Pos2| self.phone.no_swipe.iter().any(|r| r.contains(p));
            // Not from a window or popup (they are above the background layer).
            let over_window = |p: Pos2| ctx.layer_id_at(p).is_some_and(|l| l.order != egui::Order::Background);
            self.phone.swipe_from = pos.filter(|p| !blocked(*p) && !over_window(*p));
        }
        if released {
            if let (Some(from), Some(to)) = (self.phone.swipe_from.take(), pos) {
                let d = to - from;
                let min = (ctx.content_rect().width() * 0.18).max(60.0);
                if d.x.abs() > min && d.x.abs() > 2.0 * d.y.abs() && !ctx.any_popup_open() {
                    if d.x < 0.0 && self.phone.screen < 2 {
                        self.phone.screen += 1;
                    } else if d.x > 0.0 && self.phone.screen > 0 {
                        self.phone.screen -= 1;
                    }
                }
            }
        }
    }

    fn phone_menu(&mut self, ctx: &egui::Context) {
        if !self.phone.menu_open {
            return;
        }
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::new("phone_menu")).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() * 0.85).min(460.0));
            egui::ScrollArea::vertical().max_height(ctx.content_rect().height() * 0.8).show(ui, |ui| {
                // Birth data.
                if let Some(tab) = self.tabs.get(self.current) {
                    let b = &tab.doc.chart.birth;
                    ui.label(egui::RichText::new(tab.doc.display_name()).strong().size(20.0));
                    ui.label(format!("{} {}", b.datetime.fmt_dmy_weekday(), b.datetime.fmt_hms()));
                    ui.label(b.place());
                    ui.label(trf!(
                        "Zone {zone} DST {dst} · {latitude} {longitude}",
                        zone = fmt_offset(b.tz_hours),
                        dst = fmt_offset(b.dst_hours),
                        latitude = b.fmt_latitude(),
                        longitude = b.fmt_longitude()
                    ));
                }
                ui.add_space(6.0);
                let has_tab = !self.tabs.is_empty();
                let wide =
                    |t: &str| egui::Button::new(egui::RichText::new(t).size(18.0)).min_size(Vec2::new(0.0, 36.0));
                crate::widgets::wrapped_row(ui, |ui| {
                    if ui.add_enabled(has_tab, wide(tr("Edit"))).clicked() {
                        self.new_chart_form(true);
                        close = true;
                    }
                    if ui.add(wide(tr("New chart"))).clicked() {
                        self.new_chart_form(false);
                        close = true;
                    }
                    if ui.add(wide(tr("New (clipboard)"))).clicked() {
                        self.new_chart_from_clipboard();
                        close = true;
                    }
                    if ui.add_enabled(has_tab, wide(tr("Save"))).clicked() {
                        self.save_tab(self.current, None);
                        close = true;
                    }
                    if ui.add_enabled(self.notes_available(), wide(tr("Notes"))).clicked() {
                        self.open_notes();
                        close = true;
                    }
                    if ui.add(wide(tr("Open"))).clicked() {
                        self.open_dialog();
                        close = true;
                    }
                    if ui.add(wide(tr("Chart Browser"))).clicked() {
                        self.open_chart_browser();
                        close = true;
                    }
                    if ui.add_enabled(has_tab, wide(tr("Set default place"))).clicked() {
                        self.set_default_place();
                        close = true;
                    }
                    let recents =
                        ui.add_enabled(!self.recent.is_empty(), wide(tr("Recents")).selected(self.phone.recents_open));
                    if recents.clicked() {
                        self.phone.recents_open = !self.phone.recents_open;
                    }
                });
                // The charts opened or saved last, newest first: tap one to
                // open it (or go to its tab, when it is open).
                if self.phone.recents_open && !self.recent.is_empty() {
                    ui.separator();
                    ui.label(egui::RichText::new(tr("Recent charts")).strong());
                    let mut chosen = None;
                    for path in &self.recent {
                        let name = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        let item = egui::Button::new(egui::RichText::new(name).size(18.0))
                            .frame(false)
                            .min_size(Vec2::new(ui.available_width(), 32.0));
                        if ui.add(item).clicked() {
                            chosen = Some(path.clone());
                        }
                    }
                    if let Some(path) = chosen {
                        let open = self
                            .tabs
                            .iter()
                            .position(|t| t.doc.path.as_deref().map(canonical) == Some(canonical(&path)));
                        match open {
                            Some(i) => self.current = i,
                            None => self.open_recent(path),
                        }
                        self.phone.recents_open = false;
                        close = true;
                    }
                }
                // Open charts (tabs).
                if self.tabs.len() > 1 {
                    ui.separator();
                    ui.label(egui::RichText::new(tr("Open charts")).strong());
                    let mut select = None;
                    let mut close_tab = None;
                    for (i, t) in self.tabs.iter().enumerate() {
                        ui.horizontal(|ui| {
                            if ui
                                .selectable_label(i == self.current, egui::RichText::new(t.doc.tab_name()).size(18.0))
                                .clicked()
                            {
                                select = Some(i);
                            }
                            if ui.small_button("×").clicked() {
                                close_tab = Some(i);
                            }
                        });
                    }
                    if let Some(i) = select {
                        self.current = i;
                    }
                    if let Some(i) = close_tab {
                        self.request_close_tab(i);
                    }
                }
                ui.separator();
                // Display toggles.
                let mut dark = theme::is_dark();
                if ui.checkbox(&mut dark, egui::RichText::new(tr("Dark mode")).size(18.0)).changed() {
                    self.prefs.theme = if dark { ThemeChoice::Dark } else { ThemeChoice::Light };
                }
                let mut north = self.prefs.chart_layout == chart_view::Layout::North;
                if ui.checkbox(&mut north, egui::RichText::new(tr("North Indian charts")).size(18.0)).changed() {
                    self.prefs.chart_layout = if north { chart_view::Layout::North } else { chart_view::Layout::South };
                }
                let (mut arudhas, mut outer) = self.tabs.get(self.current).map_or((false, true), |t| {
                    (t.slots[PHONE_D1_SLOT].show_arudhas, t.slots[PHONE_D1_SLOT].show_outer)
                });
                if ui.checkbox(&mut arudhas, egui::RichText::new(tr("Arudha padas (all charts)")).size(18.0)).changed()
                {
                    self.set_on_all_charts(|o| &mut o.show_arudhas, arudhas);
                    self.prefs.show_arudhas = arudhas;
                }
                if ui.checkbox(&mut outer, egui::RichText::new(tr("Uranus, Neptune, Pluto")).size(18.0)).changed() {
                    self.set_on_all_charts(|o| &mut o.show_outer, outer);
                    self.prefs.show_outer = outer;
                }
                ui.separator();
                crate::widgets::wrapped_row(ui, |ui| {
                    if ui.add_enabled(has_tab, wide(tr("Transit List"))).clicked() {
                        self.transit_tool.open = true;
                        self.phone.western = false;
                        close = true;
                    }
                    if ui.add_enabled(has_tab, wide(tr("Western"))).clicked() {
                        self.phone.western = true;
                        self.transit_tool.open = false;
                        close = true;
                    }
                    for mode in [PhoneMode::Tp, PhoneMode::Varsha] {
                        let label = if self.phone.mode == mode {
                            trf!("{chart} (on)", chart = mode.name())
                        } else {
                            mode.name().into()
                        };
                        if ui.add_enabled(has_tab, wide(&label)).clicked() {
                            let tab = &self.tabs[self.current];
                            let year = if mode == PhoneMode::Tp { tab.doc.tp_year } else { tab.doc.varsha_year };
                            self.phone.prompt = Some((mode, year));
                            close = true;
                        }
                    }
                    if ui.add_enabled(has_tab, wide("Sahams")).clicked() {
                        self.sahams.open = true;
                        close = true;
                    }
                    if ui.add_enabled(has_tab, wide(tr("Dasha Compression"))).clicked() {
                        let current = self.tabs.get(self.current).and_then(|t| t.doc.compress_years);
                        self.compression.show(current);
                        close = true;
                    }
                    if ui.add_enabled(has_tab, wide("Upagrahas")).clicked() {
                        self.upagrahas.open = true;
                        close = true;
                    }
                    if ui.add_enabled(has_tab, wide(tr("Chart Deities"))).clicked() {
                        self.deities.open = true;
                        close = true;
                    }
                    if ui.add_enabled(has_tab, wide("Avasthas")).clicked() {
                        self.avasthas.open = true;
                        close = true;
                    }
                    if ui.add_enabled(has_tab, wide("Yogas")).clicked() {
                        self.yogas.open_natal();
                        close = true;
                    }
                    if ui.add_enabled(has_tab, wide(tr("Nakshatra Table"))).clicked() {
                        self.nakshatra_table.open = true;
                        close = true;
                    }
                    // Undo time changes (Ctrl+Z / Ctrl+Shift+Z on desktop).
                    let tab = self.tabs.get(self.current);
                    let can_undo = tab.is_some_and(|t| !t.time_undo.is_empty());
                    let changed = tab.is_some_and(|t| t.doc.chart.birth.datetime != t.saved_birth.datetime);
                    if ui.add_enabled(can_undo, wide(tr("Undo Time Change"))).clicked() {
                        self.undo_time();
                        close = true;
                    }
                    if ui.add_enabled(changed, wide(tr("Revert to Saved Time"))).clicked() {
                        self.revert_time();
                        close = true;
                    }
                    if ui.add(wide(tr("Settings"))).clicked() {
                        self.settings_open = true;
                        close = true;
                    }
                    // To and from Documents/NewAstro/NewAstro settings.txt.
                    if ui.add(wide(tr("Export settings"))).clicked() {
                        self.export_settings();
                        close = true;
                    }
                    if ui.add(wide(tr("Import settings"))).clicked() {
                        self.import_settings();
                        close = true;
                    }
                    // File ▸ Print on desktop: a PDF report in Documents/NewAstro/Reports.
                    if ui.add_enabled(has_tab, wide(tr("Print"))).clicked() {
                        self.print.open = true;
                        close = true;
                    }
                });
                ui.add_space(6.0);
                if ui.add(wide(tr("Close"))).clicked() {
                    close = true;
                }
            });
        });
        if close || modal.should_close() {
            self.phone.menu_open = false;
        }
    }

    /// Set a chart option to `on` on every chart of every tab.
    fn set_on_all_charts(&mut self, field: impl Fn(&mut ChartOptions) -> &mut bool, on: bool) {
        for tab in &mut self.tabs {
            for o in &mut tab.slots {
                *field(o) = on;
            }
        }
    }

    /// The TP or Varshaphala mode's year prompt: OK shows the year's annual
    /// chart on all three screens; Cancel returns to the natal chart.
    fn phone_tp_prompt(&mut self, ctx: &egui::Context) {
        let Some((mode, mut year)) = self.phone.prompt else { return };
        let mut done: Option<bool> = None;
        egui::Modal::new(egui::Id::new("phone_tp")).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() * 0.85).min(420.0));
            let heading = if mode == PhoneMode::Tp { "Tithi Pravesha" } else { "Varshaphala" };
            ui.label(egui::RichText::new(heading).strong().size(20.0));
            ui.label(tr("Show the annual chart (and compressed dasas) of the year:"));
            ui.horizontal(|ui| {
                let big = |t: &str| egui::Button::new(egui::RichText::new(t).size(20.0)).min_size(Vec2::splat(40.0));
                if ui.add(big("−")).clicked() {
                    year -= 1;
                }
                ui.add(egui::DragValue::new(&mut year).range(1801..=2398).speed(0.2));
                if ui.add(big("+")).clicked() {
                    year += 1;
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let wide =
                    |t: &str| egui::Button::new(egui::RichText::new(t).size(18.0)).min_size(Vec2::new(90.0, 38.0));
                if ui.add(wide(tr("OK"))).clicked() {
                    done = Some(true);
                }
                if ui.add(wide(tr("Cancel"))).clicked() {
                    done = Some(false);
                }
            });
        });
        self.phone.prompt = Some((mode, year));
        if let Some(ok) = done {
            self.phone.prompt = None;
            self.phone.mode = if ok { mode } else { PhoneMode::Natal };
            let (tp, varsha) = (ok && mode == PhoneMode::Tp, ok && mode == PhoneMode::Varsha);
            if let Some(tab) = self.tabs.get_mut(self.current) {
                match mode {
                    PhoneMode::Tp if ok => tab.doc.tp_year = year,
                    PhoneMode::Varsha if ok => tab.doc.varsha_year = year,
                    _ => {}
                }
                for slot in std::iter::once(PHONE_D1_SLOT).chain(PHONE_LEFT_SLOTS) {
                    tab.slots[slot].tp = tp;
                    tab.slots[slot].varsha = varsha;
                }
                tab.table_tp[PHONE_TABLE] = tp;
                tab.table_varsha[PHONE_TABLE] = varsha;
                tab.dasa[PHONE_DASA].tp = tp;
                tab.dasa[PHONE_DASA].varsha = varsha;
                tab.dasa[PHONE_DASA].expanded.clear();
            }
        }
    }
}
