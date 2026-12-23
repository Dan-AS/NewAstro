//! The Western page: a Western wheel (or bi-wheel), its birth data and the
//! aspect grid; on phones a screen of its own.

use super::*;
use crate::i18n::tr;
use crate::western_view;
use jyotish::western::{self, HouseSystem};

/// What the outer wheel of a bi-wheel shows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum OuterKind {
    /// The sky now at the birth place.
    Transits,
    /// A chart from a file, another tab or the form.
    Chart,
    /// The solar return of the tab's Varshaphala year (followed as it changes).
    SolarReturn,
    /// The secondary progressions for the tab's progression date (its
    /// `birth` holds that date, so time steps move it).
    Progressed,
}

/// The outer wheel of a bi-wheel.
pub(super) struct Outer {
    pub birth: BirthData,
    pub kind: OuterKind,
    /// Computed with the app's settings (recomputed when they change).
    chart: Chart,
}

/// What the Readings window shows.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Readings {
    /// A point's aspects (of the inner chart when `true`; in a bi-wheel the
    /// transit aspects).
    Point(western::Point, bool),
    /// Every transit aspect of a bi-wheel, then the transiting planets'
    /// houses; on a single wheel, every natal aspect ("Chart readings").
    Transits,
    /// One aspect (from the aspect table): its two points, inner and outer
    /// in a bi-wheel.
    Aspect(western::Point, western::Point),
}

// i18n: translated where shown.
const TRANSITS_TIP: &str = "Every transit aspect, tightest first, and the transiting planets' houses, with readings";
// i18n: translated where shown.
const CHART_READINGS_TIP: &str = "Every aspect of the chart, tightest first, with their readings";

/// A line of the Readings window: its label and reading, if there is one.
pub(super) struct ReadingRow {
    pub(super) label: String,
    pub(super) reading: Option<&'static crate::readings::Reading>,
}

/// "1°23′ applying".
fn orb_text(f: &western::Found) -> String {
    let (d, m) = (f.orb.floor() as u32, ((f.orb - f.orb.floor()) * 60.0).floor() as u32);
    format!("{d}°{m:02}′ {}", if f.applying { tr("applying") } else { tr("separating") })
}

/// A bi-wheel choice from a menu, carried out after the menu closes.
pub(super) enum BiWheelAction {
    Off,
    Transits,
    Tab(usize),
    File,
    New,
    /// The solar return around the natal chart.
    SolarReturn,
    /// The solar return alone (toggles).
    SolarReturnAlone,
    /// The secondary progressions around the natal chart (toggles).
    Progressed,
    /// The secondary progressed chart alone (toggles).
    ProgressedAlone,
}

/// "5 Dec 2026", in the birth's zone.
fn progressed_date(target: f64, birth: &BirthData) -> String {
    jyotish::time::DateTime::from_jd_ut(target, birth.utc_offset()).fmt_date_long()
}

/// "Progressed 5 Dec 2026": the date `target` (UT Julian day) in the birth's zone.
fn progressed_name(target: f64, birth: &BirthData) -> String {
    trf!("Progressed {date}", date = progressed_date(target, birth))
}

/// The outer wheel of the secondary progressions of `natal` for `target`.
fn progressed_outer(natal: &Chart, target: f64) -> Result<Outer, String> {
    let chart = jyotish::progression::secondary(natal, target)?;
    let mut birth = natal.birth.clone();
    birth.datetime = jyotish::time::DateTime::from_jd_ut(target, birth.utc_offset());
    birth.name = progressed_name(target, &natal.birth);
    Ok(Outer { birth, kind: OuterKind::Progressed, chart })
}

/// Whether `chart` is the progression of `natal` for `target` with `settings`.
fn progressed_current(chart: &Chart, natal: &Chart, target: f64, settings: jyotish::Settings) -> bool {
    let jd = jyotish::progression::progressed_jd(natal.jd_ut, target);
    (chart.jd_ut - jd).abs() < 1e-7
        && chart.settings == settings
        && chart.birth.latitude == natal.birth.latitude
        && chart.birth.longitude == natal.birth.longitude
}

/// Birth data for now at `birth`'s place, with the place's current time
/// zone (from the place list when the place is known, else the birth zone).
pub(super) fn transits_now(birth: &BirthData) -> BirthData {
    let jd = jyotish::time::now_jd_ut();
    let unix = ((jd - 2440587.5) * 86400.0).round() as i64;
    let zone = places::nearest(birth.latitude, birth.longitude, 150.0)
        .and_then(|p| places::offset_at_instant(&p.timezone, unix))
        .unwrap_or(birth.tz_hours + birth.dst_hours);
    // Keep the birth's standard zone when the difference is a usual DST.
    let dst = zone - birth.tz_hours;
    let (tz_hours, dst_hours) = if [0.0, 0.5, 1.0, 2.0].contains(&dst) { (birth.tz_hours, dst) } else { (zone, 0.0) };
    BirthData {
        name: tr("Transits").into(),
        datetime: jyotish::time::DateTime::from_jd_ut(jd, zone),
        tz_hours,
        dst_hours,
        rodden: 0,
        gender: None,
        ..birth.clone()
    }
}

impl NewAstroApp {
    pub(super) fn set_bi_wheel(&mut self, birth: BirthData, kind: OuterKind) {
        match Chart::compute(&birth, self.settings) {
            Ok(chart) => {
                if let Some(tab) = self.tabs.get_mut(self.current) {
                    tab.western = Some(Outer { birth, kind, chart });
                }
            }
            Err(e) => self.error = Some(e),
        }
    }

    pub(super) fn bi_wheel_from_file(&mut self, path: &std::path::Path) {
        match fileio::load(path) {
            Ok(mut b) => {
                if b.name.is_empty() {
                    b.name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                }
                self.set_bi_wheel(b, OuterKind::Chart);
            }
            Err(e) => self.error = Some(e),
        }
    }

    pub(super) fn bi_wheel_action(&mut self, action: BiWheelAction) {
        let Some(tab) = self.tabs.get(self.current) else { return };
        match action {
            BiWheelAction::Off => {
                let tab = &mut self.tabs[self.current];
                if tab.western.as_ref().is_some_and(|o| o.kind == OuterKind::SolarReturn) {
                    tab.western_sr = false;
                }
                tab.western = None;
                // An outer point's highlight goes with the outer wheel.
                if tab.western_focus.is_some_and(|f| !f.1) {
                    tab.western_focus = None;
                }
            }
            BiWheelAction::Transits => {
                let birth = transits_now(&tab.doc.chart.birth);
                self.set_bi_wheel(birth, OuterKind::Transits);
            }
            BiWheelAction::Tab(i) => {
                if let Some(other) = self.tabs.get(i) {
                    let mut birth = other.doc.chart.birth.clone();
                    birth.name = other.doc.display_name();
                    self.set_bi_wheel(birth, OuterKind::Chart);
                }
            }
            BiWheelAction::File => {
                #[cfg(target_os = "android")]
                {
                    self.library_bi_wheel = true;
                    self.library_open = true;
                }
                #[cfg(not(target_os = "android"))]
                if let Some(path) = rfd::FileDialog::new().add_filter(tr("Birth data"), &["jhd", "xml"]).pick_file() {
                    self.bi_wheel_from_file(&path);
                }
            }
            BiWheelAction::SolarReturn => {
                let tab = &mut self.tabs[self.current];
                let on = tab.western.as_ref().is_some_and(|o| o.kind == OuterKind::SolarReturn);
                tab.western_sr = false;
                tab.western_prog = None;
                if on {
                    tab.western = None;
                } else if tab.doc.refresh(Source::Varsha) == Source::Varsha {
                    let chart = tab.doc.of(Source::Varsha).chart.clone();
                    let mut birth = chart.birth.clone();
                    birth.name = trf!("Solar Return {year}", year = tab.doc.varsha_year);
                    tab.western = Some(Outer { birth, kind: OuterKind::SolarReturn, chart });
                } else {
                    self.error = Some(self.solar_return_error());
                }
                self.drop_outer_focus();
            }
            BiWheelAction::SolarReturnAlone => {
                let tab = &mut self.tabs[self.current];
                if tab.western_sr {
                    tab.western_sr = false;
                } else if tab.doc.refresh(Source::Varsha) == Source::Varsha {
                    tab.western_sr = true;
                    tab.western_prog = None;
                    if tab.western.as_ref().is_some_and(|o| o.kind == OuterKind::SolarReturn) {
                        tab.western = None;
                    }
                } else {
                    self.error = Some(self.solar_return_error());
                }
                // The highlight was of the other chart's points.
                self.tabs[self.current].western_focus = None;
            }
            BiWheelAction::Progressed => {
                let tab = &mut self.tabs[self.current];
                let on = tab.western.as_ref().is_some_and(|o| o.kind == OuterKind::Progressed);
                if on {
                    tab.western = None;
                } else {
                    let target = *tab.prog_target.get_or_insert_with(jyotish::time::now_jd_ut);
                    match progressed_outer(&tab.doc.chart, target) {
                        Ok(o) => {
                            // The natal chart inside.
                            tab.western = Some(o);
                            tab.western_sr = false;
                            tab.western_prog = None;
                        }
                        Err(e) => self.error = Some(e),
                    }
                }
                self.drop_outer_focus();
            }
            BiWheelAction::ProgressedAlone => {
                let tab = &mut self.tabs[self.current];
                if tab.western_prog.is_some() {
                    tab.western_prog = None;
                } else {
                    let target = *tab.prog_target.get_or_insert_with(jyotish::time::now_jd_ut);
                    match jyotish::progression::secondary(&tab.doc.chart, target) {
                        Ok(c) => {
                            tab.western_prog = Some(c);
                            tab.western_sr = false;
                            if tab.western.as_ref().is_some_and(|o| o.kind == OuterKind::Progressed) {
                                tab.western = None;
                            }
                        }
                        Err(e) => self.error = Some(e),
                    }
                }
                // The highlight was of the other chart's points.
                self.tabs[self.current].western_focus = None;
            }
            BiWheelAction::New => {
                // The form starts at now, at the birth place.
                let mut form = dialogs::BirthForm::from_birth(&transits_now(&tab.doc.chart.birth));
                form.name = String::new();
                form.bi_wheel = true;
                self.form = Some(form);
            }
        }
    }

    fn solar_return_error(&self) -> String {
        let tab = self.tabs.get(self.current);
        let year = tab.map_or(0, |t| t.doc.varsha_year);
        match tab.and_then(|t| t.doc.varsha.as_ref()) {
            Some((_, Err(e))) => trf!("Solar Return {year}: {e}", year = year, e = e),
            _ => trf!("Solar Return {year} not available", year = year),
        }
    }

    /// An outer point's highlight goes with the outer wheel.
    fn drop_outer_focus(&mut self) {
        if let Some(tab) = self.tabs.get_mut(self.current) {
            if tab.western_focus.is_some_and(|f| !f.1) {
                tab.western_focus = None;
            }
        }
    }

    /// Whether time changes move the outer chart: asked for, in a bi-wheel
    /// whose outer chart has a time of its own, with the wheel on screen.
    pub(super) fn time_moves_outer(&self) -> bool {
        self.western_shown
            && self.tabs.get(self.current).is_some_and(|t| {
                t.western_time_outer && t.western.as_ref().is_some_and(|o| o.kind != OuterKind::SolarReturn)
            })
    }

    /// For the Time Change window's toggle: (outer chosen, inner name, outer
    /// name), when there is a choice.
    pub(super) fn western_time_choice(&self) -> Option<(bool, String, String)> {
        if !self.western_shown {
            return None;
        }
        let tab = self.tabs.get(self.current)?;
        let o = tab.western.as_ref().filter(|o| o.kind != OuterKind::SolarReturn)?;
        let inner = if tab.western_sr || tab.western_prog.is_some() {
            self.western_inner_kind()
        } else {
            tab.doc.display_name()
        };
        Some((tab.western_time_outer, inner, o.birth.name.clone()))
    }

    /// Step the outer chart's time (the progressions' date).
    pub(super) fn shift_outer_time(&mut self, unit: jyotish::time::TimeUnit, amount: i64) {
        let settings = self.settings;
        let Some(tab) = self.tabs.get_mut(self.current) else { return };
        let Some(o) = tab.western.as_mut() else { return };
        let mut birth = o.birth.clone();
        birth.datetime = birth.datetime.shifted(unit, amount);
        if o.kind == OuterKind::Progressed {
            let target = birth.jd_ut();
            match progressed_outer(&tab.doc.chart, target) {
                Ok(p) => {
                    *o = p;
                    tab.prog_target = Some(target);
                }
                Err(e) => self.error = Some(e),
            }
            return;
        }
        match Chart::compute(&birth, settings) {
            Ok(c) => {
                o.birth = birth;
                o.chart = c;
            }
            Err(e) => self.error = Some(e),
        }
    }

    /// Whether the wheel shows the solar return alone.
    fn solar_return_alone(&self) -> bool {
        self.tabs.get(self.current).is_some_and(|t| t.western_sr)
    }

    /// Keep the outer chart computed with the current settings, the solar
    /// return with the natal chart, the settings and the year, and the
    /// progressions with the natal chart, the settings and their date.
    pub(super) fn refresh_outer(&mut self) {
        let settings = self.settings;
        let Some(tab) = self.tabs.get_mut(self.current) else { return };
        // The names made here follow the language (the solar return's below).
        match (&mut tab.western, tab.prog_target) {
            (Some(o), _) if o.kind == OuterKind::Transits => o.birth.name = tr("Transits").into(),
            (Some(o), Some(target)) if o.kind == OuterKind::Progressed => {
                o.birth.name = progressed_name(target, &tab.doc.chart.birth);
            }
            _ => {}
        }
        if let Some(target) = tab.prog_target {
            let natal = &tab.doc.chart;
            let mut error = None;
            if tab.western_prog.as_ref().is_some_and(|c| !progressed_current(c, natal, target, settings)) {
                match jyotish::progression::secondary(natal, target) {
                    Ok(c) => tab.western_prog = Some(c),
                    Err(e) => {
                        tab.western_prog = None;
                        error = Some(e);
                    }
                }
            }
            if let Some(o) = tab.western.as_mut().filter(|o| o.kind == OuterKind::Progressed) {
                if !progressed_current(&o.chart, natal, target, settings) {
                    match progressed_outer(natal, target) {
                        Ok(p) => *o = p,
                        Err(e) => {
                            tab.western = None;
                            error = Some(e);
                        }
                    }
                }
            }
            if error.is_some() {
                self.error = error;
                return;
            }
        }
        let sr_outer = tab.western.as_ref().is_some_and(|o| o.kind == OuterKind::SolarReturn);
        if tab.western_sr || sr_outer {
            if tab.doc.refresh(Source::Varsha) != Source::Varsha {
                tab.western_sr = false;
                if sr_outer {
                    tab.western = None;
                }
                self.error = Some(self.solar_return_error());
                return;
            }
            if sr_outer {
                let year = tab.doc.varsha_year;
                let sr = &tab.doc.of(Source::Varsha).chart;
                let outer = tab.western.as_mut().expect("checked");
                if outer.chart.jd_ut != sr.jd_ut || outer.chart.settings != sr.settings {
                    outer.chart = sr.clone();
                    outer.birth = sr.birth.clone();
                }
                outer.birth.name = trf!("Solar Return {year}", year = year);
                return;
            }
        }
        if let Some(outer) = tab.western.as_mut().filter(|o| o.kind != OuterKind::Progressed) {
            if outer.chart.settings != settings {
                match Chart::compute(&outer.birth, settings) {
                    Ok(c) => outer.chart = c,
                    Err(e) => {
                        tab.western = None;
                        self.error = Some(e);
                    }
                }
            }
        }
    }

    /// Menu of the wheel (its title, a right-click or long press on it):
    /// the house system and the bi-wheel.
    fn western_menu(&mut self, ui: &mut egui::Ui) -> Option<BiWheelAction> {
        let mut action = None;
        let houses = &mut self.prefs.house_system;
        ui.menu_button(trf!("Houses: {system}", system = tr(houses.name())), |ui| {
            crate::theme::menu(ui, |ui| {
                for h in HouseSystem::ALL {
                    if ui.selectable_label(*houses == h, tr(h.name())).clicked() {
                        *houses = h;
                        ui.close();
                    }
                }
            })
        });
        let extras = &mut self.prefs.western_extras;
        ui.menu_button(tr("Asteroids"), |ui| {
            crate::theme::menu(ui, |ui| {
                for a in western::Asteroid::ALL {
                    let glyph = western_view::asteroid_glyph(a);
                    ui.checkbox(extras.set(a), format!("{} {glyph}", tr(a.name())));
                }
                if jyotish::ephemeris::has_data_file(western::ASTEROID_FILE) {
                    ui.weak(tr("Available for 1800–2400 only"));
                } else {
                    ui.weak(trf!("Unavailable: {file} not found", file = western::ASTEROID_FILE));
                }
            })
        });
        ui.menu_button(tr("Points"), |ui| {
            crate::theme::menu(ui, |ui| {
                ui.checkbox(&mut extras.dsc, tr("Descendant (Ds)"));
                ui.checkbox(&mut extras.ic, tr("Imum Coeli (Ic)"));
                ui.checkbox(&mut extras.fortune, tr("Part of Fortune (⊗)"))
                    .on_hover_text(tr("Pars Fortunae: Ascendant + Moon − Sun by day, Ascendant + Sun − Moon by night"));
            })
        });
        let other = crate::chart_view::node_lower(self.settings.node.other());
        ui.checkbox(&mut extras.other_node, trf!("North node ({other}) (NN)", other = other))
            .on_hover_text(tr("The other node method's north node, on the wheel only (no aspects)"));
        ui.separator();
        let outer =
            self.tabs.get(self.current).and_then(|t| t.western.as_ref()).map(|o| (o.kind, o.birth.name.clone()));
        let label = match &outer {
            Some((OuterKind::Transits, _)) => tr("Bi-wheel: transits").to_string(),
            Some((OuterKind::Chart | OuterKind::SolarReturn | OuterKind::Progressed, name)) => {
                trf!("Bi-wheel: {name}", name = name)
            }
            None => tr("Bi-wheel").to_string(),
        };
        let others: Vec<(usize, String)> = self
            .tabs
            .iter()
            .enumerate()
            .filter(|&(i, _)| i != self.current)
            .map(|(i, t)| (i, t.doc.display_name()))
            .collect();
        ui.menu_button(label, |ui| {
            crate::theme::menu(ui, |ui| {
                ui.set_min_width(220.0);
                let now = if matches!(outer, Some((OuterKind::Transits, _))) {
                    tr("Transits now (update)")
                } else {
                    tr("Transits now")
                };
                if ui.button(now).on_hover_text(tr("The sky now, at the birth place")).clicked() {
                    action = Some(BiWheelAction::Transits);
                    ui.close();
                }
                if !others.is_empty() {
                    ui.menu_button(tr("Open chart"), |ui| {
                        crate::theme::menu(ui, |ui| {
                            for (i, name) in &others {
                                if ui.button(name).clicked() {
                                    action = Some(BiWheelAction::Tab(*i));
                                    ui.close();
                                }
                            }
                        })
                    });
                }
                if ui.button(tr("From file…")).clicked() {
                    action = Some(BiWheelAction::File);
                    ui.close();
                }
                if ui.button(tr("New chart…")).on_hover_text(tr("Enter the outer chart's data (starts at now)")).clicked() {
                    action = Some(BiWheelAction::New);
                    ui.close();
                }
                if let Some((kind, _)) = &outer {
                    ui.separator();
                    if *kind != OuterKind::SolarReturn {
                        if let Some(tab) = self.tabs.get_mut(self.current) {
                            let tip = tr("Time steps (◀ ▶, Shift+←/→, Time Change) move the outer chart instead of the inner one");
                            ui.checkbox(&mut tab.western_time_outer, tr("Time change moves outer chart")).on_hover_text(tip);
                        }
                    }
                    if ui.button(tr("Single wheel")).clicked() {
                        action = Some(BiWheelAction::Off);
                        ui.close();
                    }
                }
            })
        });
        let year = self.tabs.get(self.current).map_or(0, |t| t.doc.varsha_year);
        let alone = self.solar_return_alone();
        let around = matches!(outer, Some((OuterKind::SolarReturn, _)));
        let mut pick_year = false;
        let mut pick_prog_date = false;
        let prog_alone = self.tabs.get(self.current).is_some_and(|t| t.western_prog.is_some());
        let prog_around = matches!(outer, Some((OuterKind::Progressed, _)));
        let prog_date = self
            .tabs
            .get(self.current)
            .and_then(|t| t.prog_target.map(|jd| progressed_date(jd, &t.doc.chart.birth)))
            .unwrap_or_else(|| tr("today").to_string());
        ui.menu_button(tr("Special"), |ui| {
            crate::theme::menu(ui, |ui| {
                let label = if alone || around { trf!("Solar Return {year} ✔", year = year) } else { tr("Solar Return").into() };
                ui.menu_button(label, |ui| {
                    crate::theme::menu(ui, |ui| {
                        ui.set_min_width(240.0);
                        let tip = tr("The chart of the Sun's return to its natal longitude (the Varshaphala chart), at the birthplace");
                        if ui.add(egui::Button::selectable(alone, trf!("Solar Return {year}", year = year))).on_hover_text(tip).clicked() {
                            action = Some(BiWheelAction::SolarReturnAlone);
                            ui.close();
                        }
                        let tip = tr("Natal chart inside, the solar return outside");
                        let item = egui::Button::selectable(around, trf!("Solar Return {year} around natal", year = year));
                        if ui.add(item).on_hover_text(tip).clicked() {
                            action = Some(BiWheelAction::SolarReturn);
                            ui.close();
                        }
                        ui.separator();
                        if ui.button(tr("Year…")).on_hover_text(tr("The Varshaphala year (Shift+V)")).clicked() {
                            pick_year = true;
                            ui.close();
                        }
                        if (alone || around)
                            && ui.button(tr("Natal chart")).on_hover_text(tr("Back to the natal wheel")).clicked()
                        {
                                action = Some(if alone { BiWheelAction::SolarReturnAlone } else { BiWheelAction::Off });
                                ui.close();
                        }
                    })
                });
                let on = prog_alone || prog_around;
                let label = if on { tr("Secondary Progressions ✔") } else { tr("Secondary Progressions") };
                ui.menu_button(label, |ui| {
                    crate::theme::menu(ui, |ui| {
                        ui.set_min_width(260.0);
                        let tip = tr("A day after birth for each year of life: the planets of that day, the angles \
                                   and houses by solar arc");
                        let item = egui::Button::selectable(prog_alone, trf!("Progressed chart ({prog_date})", prog_date = prog_date));
                        if ui.add(item).on_hover_text(tip).clicked() {
                            action = Some(BiWheelAction::ProgressedAlone);
                            ui.close();
                        }
                        let tip = tr("Natal chart inside with its houses, the progressions outside, and their \
                                   aspects to the natal points within 1°");
                        let item = egui::Button::selectable(prog_around, tr("Progressed around natal"));
                        if ui.add(item).on_hover_text(tip).clicked() {
                            action = Some(BiWheelAction::Progressed);
                            ui.close();
                        }
                        ui.separator();
                        if ui.button(tr("Date…")).on_hover_text(tr("The date the progressions are for")).clicked() {
                            pick_prog_date = true;
                            ui.close();
                        }
                        if on && ui.button(tr("Natal chart")).on_hover_text(tr("Back to the natal wheel")).clicked() {
                            action =
                                Some(if prog_alone { BiWheelAction::ProgressedAlone } else { BiWheelAction::Progressed });
                            ui.close();
                        }
                    })
                });
            })
        });
        if pick_year {
            self.varsha_year_tool.open = true;
        }
        if pick_prog_date {
            self.prog_date_open = true;
        }
        action
    }

    /// The chart in the inner wheel: the natal chart, its solar return or
    /// its progressions.
    fn western_inner(&self) -> Option<&Chart> {
        let tab = self.tabs.get(self.current)?;
        if let Some(c) = &tab.western_prog {
            return Some(c);
        }
        Some(&tab.doc.of(if tab.western_sr { Source::Varsha } else { Source::Natal }).chart)
    }

    /// "Natal", "Solar Return 2026" or "Progressed 5 Dec 2026".
    pub(super) fn western_inner_kind(&self) -> String {
        match self.tabs.get(self.current) {
            Some(t) if t.western_sr => trf!("Solar Return {year}", year = t.doc.varsha_year),
            Some(t) if t.western_prog.is_some() => {
                progressed_name(t.prog_target.unwrap_or(t.doc.chart.jd_ut), &t.doc.chart.birth)
            }
            _ => tr("Natal").into(),
        }
    }

    /// Aspects between the wheels: the progressions' to the natal points
    /// within 1°, other charts' with the bi-wheel orbs.
    pub(super) fn bi_aspects(&self, inner: &western::Sky, outer: &western::Sky) -> Vec<western::Found> {
        let tab = self.tabs.get(self.current);
        if tab.and_then(|t| t.western.as_ref()).is_some_and(|o| o.kind == OuterKind::Progressed) {
            western::progressed_aspects(inner, outer)
        } else {
            western::cross_aspects(inner, outer)
        }
    }

    /// The Secondary Progressions ▸ Date… window: the date the
    /// progressions are for, in the birth's time zone.
    pub(super) fn prog_date_window(&mut self, ctx: &egui::Context) {
        use crate::widgets::{step_button, HeaderButton};
        use jyotish::time::{DateTime, TimeUnit};
        let Some(tab) = self.tabs.get_mut(self.current) else {
            self.prog_date_open = false;
            return;
        };
        let natal = &tab.doc.chart;
        let off = natal.birth.utc_offset();
        let target = *tab.prog_target.get_or_insert_with(jyotish::time::now_jd_ut);
        let mut dt = DateTime::from_jd_ut(target, off);
        let before = dt;
        let mut open = self.prog_date_open;
        widgets::window(ctx, "Progression Date").open(&mut open).resizable(false).show(ctx, |ui| {
            ui.label(tr("Date of the secondary progressions for this tab:"));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let days = jyotish::time::days_in_month(dt.year, dt.month);
                ui.add(egui::DragValue::new(&mut dt.day).range(1..=days).speed(0.2)).on_hover_text(tr("Day"));
                ui.add(egui::DragValue::new(&mut dt.month).range(1..=12).speed(0.1)).on_hover_text(tr("Month"));
                ui.add(egui::DragValue::new(&mut dt.year).range(-3000..=3000).speed(0.2)).on_hover_text(tr("Year"));
                if ui.button(tr("Today")).clicked() {
                    dt = DateTime::from_jd_ut(jyotish::time::now_jd_ut(), off);
                }
            });
            ui.horizontal(|ui| {
                for (unit, name) in [(TimeUnit::Month, tr("Month")), (TimeUnit::Year, tr("Year"))] {
                    ui.label(name);
                    let month = unit == TimeUnit::Month;
                    let previous = if month { tr("Previous month") } else { tr("Previous year") };
                    let next = if month { tr("Next month") } else { tr("Next year") };
                    if step_button(ui, HeaderButton::Minus).on_hover_text(previous).clicked() {
                        dt = dt.shifted(unit, -1);
                    }
                    if step_button(ui, HeaderButton::Plus).on_hover_text(next).clicked() {
                        dt = dt.shifted(unit, 1);
                    }
                    ui.add_space(8.0);
                }
            });
            dt.day = dt.day.min(jyotish::time::days_in_month(dt.year, dt.month));
            ui.add_space(4.0);
            let jd = dt.to_jd_ut(off);
            let moment = DateTime::from_jd_ut(jyotish::progression::progressed_jd(natal.jd_ut, jd), off);
            let age = (jd - natal.jd_ut) / jyotish::progression::YEAR_DAYS;
            ui.label(trf!(
                "Age {age} years · the sky of {date} {time}",
                age = format_args!("{:.2}", age),
                date = moment.fmt_dmy_weekday(),
                time = moment.fmt_hms()
            ));
            ui.weak(tr("Time steps move this date when the progressions are the outer wheel."));
        });
        if dt != before {
            tab.prog_target = Some(dt.to_jd_ut(off));
        }
        self.prog_date_open = open;
    }

    /// The current chart (and the bi-wheel's outer one) with the asteroids shown.
    pub(super) fn western_skies(&self) -> Option<(western::Sky<'_>, Option<western::Sky<'_>>)> {
        let tab = self.tabs.get(self.current)?;
        let extras = self.prefs.western_extras;
        let inner = western::Sky::new(self.western_inner()?, extras);
        let outer = tab.western.as_ref().map(|o| western::Sky::new(&o.chart, extras));
        Some((inner, outer))
    }

    /// Western page: the wheel on the left (where Home has its two charts
    /// and the table), birth data and aspects on the right; on a portrait
    /// screen the wheel on top, aspects and birth data side by side below.
    pub(super) fn western_layout(&mut self, ui: &mut egui::Ui, full: Rect) {
        let gap = 12.0;
        if full.height() > full.width() {
            let wheel_h = (full.width() + widgets::HEADER_H).min((full.height() - gap) * 0.7);
            self.western_wheel_panel(ui, Rect::from_min_size(full.min, Vec2::new(full.width(), wheel_h)));
            let y = full.top() + wheel_h + gap;
            let aspects_w = (full.width() - gap) * 0.6;
            let aspects =
                Rect::from_min_max(Pos2::new(full.left(), y), Pos2::new(full.left() + aspects_w, full.bottom()));
            let data = Rect::from_min_max(Pos2::new(aspects.right() + gap, y), full.max);
            self.western_side(ui, data, aspects);
        } else {
            let col_w = (full.width() - 2.0 * gap) / 3.0;
            let wheel = Rect::from_min_size(full.min, Vec2::new(2.0 * col_w + gap, full.height()));
            self.western_wheel_panel(ui, wheel);
            let x = wheel.right() + gap;
            let aspects_h = (col_w + widgets::HEADER_H).min(full.height() * 0.68);
            let data =
                Rect::from_min_max(Pos2::new(x, full.top()), Pos2::new(full.right(), full.bottom() - aspects_h - gap));
            let aspects = Rect::from_min_max(Pos2::new(x, full.bottom() - aspects_h), full.max);
            self.western_side(ui, data, aspects);
        }
    }

    fn western_wheel_panel(&mut self, ui: &mut egui::Ui, rect: Rect) {
        self.refresh_outer();
        let Some(tab) = self.tabs.get(self.current) else { return };
        let Some((inner, outer)) = self.western_skies() else { return };
        let houses = western::houses(inner.chart, self.prefs.house_system);
        let mut title = trf!("Western · {system}", system = tr(houses.system.name()));
        if tab.western_sr || tab.western_prog.is_some() {
            title = format!("{title} · {}", self.western_inner_kind());
        }
        if houses.system != self.prefs.house_system {
            title = trf!(
                "{title} ({system} not possible here)",
                title = title,
                system = tr(self.prefs.house_system.name())
            );
        }
        if let Some(o) = &tab.western {
            let with = match o.kind {
                OuterKind::Transits => tr("Bi-wheel with transits").to_string(),
                OuterKind::SolarReturn | OuterKind::Progressed => trf!("Natal with {name}", name = o.birth.name),
                OuterKind::Chart => trf!("Bi-wheel with {name}", name = o.birth.name),
            };
            title = format!("{title} · {with}");
        }
        let extras = self.prefs.western_extras;
        if !inner.missing(extras).is_empty() || outer.as_ref().is_some_and(|o| !o.missing(extras).is_empty()) {
            title = if jyotish::ephemeris::has_data_file(western::ASTEROID_FILE) {
                trf!("{title} · no asteroids outside 1800–2400", title = title)
            } else {
                trf!("{title} · no asteroids: {file} not found", title = title, file = western::ASTEROID_FILE)
            };
        }
        let resp = widgets::panel(ui, rect, "western_wheel", &title, &[]);
        let aspects = match &outer {
            None => western::natal_aspects(&inner),
            Some(o) => self.bi_aspects(&inner, o),
        };
        let focus = tab.western_focus;
        let hits = western_view::draw_wheel(ui, resp.body, &inner, &houses, outer.as_ref(), &aspects, focus);
        let body = ui.interact(resp.body, ui.id().with("western_body"), egui::Sense::click());
        if body.double_clicked() {
            // On a point (with a mouse): its aspects, again to clear; away
            // from the points (and on touch screens): clear.
            #[cfg(not(target_os = "android"))]
            let target = body
                .interact_pointer_pos()
                .and_then(|pos| hits.iter().find(|h| h.rect.expand(4.0).contains(pos)))
                .and_then(|h| h.point())
                .filter(|(p, _)| !matches!(p, western::Point::OtherNode | western::Point::Planet(Planet::Ketu)));
            #[cfg(target_os = "android")]
            let target = None;
            if let Some(tab) = self.tabs.get_mut(self.current) {
                tab.western_focus = match target {
                    Some(t) if tab.western_focus != Some(t) => Some(t),
                    _ => None,
                };
            }
        }
        let mut action = None;
        let mut copy = false;
        // The header: house system, bi-wheel and copying the wheel.
        egui::Popup::menu(&resp.title).show(|ui| {
            crate::theme::menu(ui, |ui| {
                action = self.western_menu(ui);
                #[cfg(not(target_os = "android"))]
                {
                    ui.separator();
                    if ui
                        .button(tr("Copy chart as image"))
                        .on_hover_text(tr("Copy the wheel to the clipboard"))
                        .clicked()
                    {
                        copy = true;
                        ui.close();
                    }
                }
            })
        });
        self.western_point_menu(ui, &body, &hits);
        if let Some(pos) = body.hover_pos() {
            if let Some(hit) = hits.iter().find(|h| h.rect.contains(pos)) {
                body.on_hover_text(&hit.tip);
            } else {
                body.on_hover_text(tr("Click the title for the house system, the bi-wheel and copying"));
            }
        }
        if copy {
            self.copy_chart = Some((rect, 2));
        }
        if let Some(a) = action {
            self.bi_wheel_action(a);
        }
    }

    /// Right-click (long press) on a point: highlighting its aspects and,
    /// for the inner chart's planets and ascendant, their tools.
    fn western_point_menu(&mut self, ui: &egui::Ui, body: &egui::Response, hits: &[western_view::WheelHit]) {
        use western::Point;
        let id = body.id.with("point");
        if body.secondary_clicked() || body.long_touched() {
            let pos = body.interact_pointer_pos();
            let hit = pos.and_then(|pos| hits.iter().find(|h| h.rect.expand(4.0).contains(pos)));
            let target = hit.and_then(|h| h.point()).filter(|(p, _)| *p != Point::OtherNode);
            let house = hit.and_then(|h| match h.target {
                western_view::WheelTarget::House(n) => Some(n),
                _ => None,
            });
            ui.ctx().data_mut(|d| {
                d.insert_temp(id, target);
                d.insert_temp(id.with("house"), house);
            });
        }
        let target = ui.ctx().data(|d| d.get_temp::<Option<(Point, bool)>>(id)).flatten();
        let house = ui.ctx().data(|d| d.get_temp::<Option<usize>>(id.with("house"))).flatten();
        if let Some(h) = house {
            self.western_house_menu(body, h);
            return;
        }
        let bi_wheel = self.tabs.get(self.current).is_some_and(|t| t.western.is_some());
        let mut readings = None;
        // Away from the points, the menu opens the chart's readings (the
        // transit readings in a bi-wheel) and clears a highlight.
        let (all_label, all_tip) = if bi_wheel {
            (tr("Transit readings"), tr(TRANSITS_TIP))
        } else {
            (tr("Chart readings"), tr(CHART_READINGS_TIP))
        };
        if target.is_none() {
            let Some(tab) = self.tabs.get_mut(self.current) else { return };
            egui::Popup::context_menu(body).show(|ui| {
                crate::theme::menu(ui, |ui| {
                    if ui.button(all_label).on_hover_text(all_tip).clicked() {
                        readings = Some(Readings::Transits);
                        ui.close();
                    }
                    if tab.western_focus.is_some()
                        && ui.button(tr("Clear highlight")).on_hover_text(tr("Or double-click the wheel")).clicked()
                    {
                        tab.western_focus = None;
                        ui.close();
                    }
                })
            });
            if readings.is_some() {
                self.readings = readings;
            }
            return;
        }
        let Some((point, inner)) = target else { return };
        let Some(lon) =
            self.western_skies().and_then(|(i, o)| if inner { Some(i.lon(point)) } else { o.map(|o| o.lon(point)) })
        else {
            return;
        };
        let Some(tab) = self.tabs.get_mut(self.current) else { return };
        let sr = tab.western_sr;
        // The tools are the natal chart's (or the solar return's).
        let prog = tab.western_prog.is_some();
        let source = if sr { crate::planet_info::Source::Varsha } else { crate::planet_info::Source::Natal };
        let focus = &mut tab.western_focus;
        let planet_info = &mut self.planet_info;
        let lagna_info = &mut self.lagna_info;
        let sign_change = &mut self.sign_change;
        let planet_return = &mut self.planet_return;
        let descriptions = &mut self.descriptions;
        // Descriptions on the wheel's signs and Western houses.
        let mut describe = |ui: &mut egui::Ui, subject: crate::descriptions::Subject, name: &str| {
            let tip = trf!("{name} in its Western house and sign: strengths and challenges", name = name);
            if ui.button(tr("Descriptions")).on_hover_text(tip).clicked() {
                descriptions.show(subject, crate::descriptions::WESTERN, source, None);
                ui.close();
            }
        };
        egui::Popup::context_menu(body).show(|ui| {
            crate::theme::menu(ui, |ui| {
                ui.set_min_width(200.0);
                let sign = jyotish::Rasi::of(lon);
                let what = trf!("{planet} in {sign}", planet = tr(point.name()), sign = tr(sign.name()));
                let what = if inner { what } else { trf!("Outer {what}", what = what) };
                let header = egui::RichText::new(what).strong();
                ui.label(header.color(western_view::point_color(point)));
                ui.separator();
                // The south node takes no aspects of its own.
                if point != Point::Planet(Planet::Ketu) {
                    let on = *focus == Some((point, inner));
                    let item = egui::Button::selectable(on, trf!("{point} aspects", point = tr(point.name())));
                    let tip = if cfg!(target_os = "android") {
                        tr("Highlight its aspect lines and the points it aspects (double-tap the wheel to clear)")
                    } else {
                        tr("Highlight its aspect lines and the points it aspects (or double-click it; double-click the wheel to clear)")
                    };
                    if ui.add(item).on_hover_text(tip).clicked() {
                        *focus = if on { None } else { Some((point, inner)) };
                        ui.close();
                    }
                }
                if focus.is_some() && ui.button(tr("Clear highlight")).on_hover_text(tr("Or double-click the wheel")).clicked()
                {
                    *focus = None;
                    ui.close();
                }
                // Its aspects' readings (transit readings in a bi-wheel).
                if point != Point::Planet(Planet::Ketu) {
                    ui.separator();
                    let tip = if bi_wheel {
                        tr("Its transit aspects, tightest first, with their readings")
                    } else {
                        tr("Its aspects, tightest first, with their readings")
                    };
                    if ui.button(trf!("{point} readings", point = tr(point.name()))).on_hover_text(tip).clicked() {
                        readings = Some(Readings::Point(point, inner));
                        ui.close();
                    }
                    if ui.button(all_label).on_hover_text(all_tip).clicked() {
                        readings = Some(Readings::Transits);
                        ui.close();
                    }
                }
                if !inner || prog {
                    return;
                }
                match point {
                    Point::Planet(p) => {
                        ui.separator();
                        if ui.button(tr("Planet Info")).on_hover_text(tr("Sign, nakshatra, dignity, strengths")).clicked() {
                            planet_info.show(p, 1, source);
                            ui.close();
                        }
                        if crate::descriptions::has_planet(p) {
                            describe(ui, crate::descriptions::Subject::Planet(p), tr(point.name()));
                        }
                        // Sign changes and returns are the natal chart's.
                        if sr {
                            return;
                        }
                        let tip = trf!("When {planet} entered {sign} and when it leaves", planet = tr(p.name()), sign = tr(sign.name()));
                        if ui.button(tr("Sign Change")).on_hover_text(tip).clicked() {
                            sign_change.show(Subject::Planet(p), 1);
                            ui.close();
                        }
                        if ui.button(tr("Planet Return")).on_hover_text(trf!("{planet} returns", planet = tr(p.name()))).clicked() {
                            planet_return.show(Subject::Planet(p));
                            ui.close();
                        }
                    }
                    Point::Asc => {
                        ui.separator();
                        if ui.button(tr("Lagna Info")).on_hover_text(tr("Sign, nakshatra and the special lagnas")).clicked() {
                            lagna_info.show(1, source);
                            ui.close();
                        }
                        describe(ui, crate::descriptions::Subject::Lagna, tr(point.name()));
                    }
                    Point::Asteroid(western::Asteroid::Chiron) => {
                        ui.separator();
                        describe(ui, crate::descriptions::Subject::Chiron, tr(point.name()));
                    }
                    _ => {}
                }
            })
        });
        if readings.is_some() {
            self.readings = readings;
        }
    }

    /// Right-click (long press) on a house number: its Lordship on the
    /// Western houses (the natal chart's or the solar return's).
    fn western_house_menu(&mut self, body: &egui::Response, h: usize) {
        let Some(tab) = self.tabs.get(self.current) else { return };
        let prog = tab.western_prog.is_some();
        let source = if tab.western_sr { Source::Varsha } else { Source::Natal };
        let Some(inner) = self.western_inner() else { return };
        let cusp = western::houses(inner, self.prefs.house_system).cusps[h - 1];
        let sign = jyotish::Rasi::of(cusp);
        let descriptions = &mut self.descriptions;
        egui::Popup::context_menu(body).show(|ui| {
            crate::theme::menu(ui, |ui| {
                ui.set_min_width(200.0);
                let header = trf!(
                    "{house} house · {sign}",
                    house = crate::chart_view::house_ordinal(h as i32),
                    sign = tr(sign.name())
                );
                ui.label(egui::RichText::new(header).strong());
                ui.separator();
                let (tip, enabled) = if prog {
                    (tr("Not for the progressed chart"), false)
                } else {
                    (tr("The lord of its cusp's sign, in its Western house: strengths and challenges"), true)
                };
                if ui.add_enabled(enabled, egui::Button::new(tr("Lordship"))).on_hover_text(tip).clicked() {
                    let subject = crate::descriptions::Subject::HouseLord(h as i32);
                    descriptions.show(subject, crate::descriptions::WESTERN, source, None);
                    ui.close();
                }
            })
        });
    }

    /// Birth data blocks for the current chart (and the outer one).
    pub(super) fn western_birth_blocks(&self) -> Vec<Vec<String>> {
        let (Some(tab), Some(chart)) = (self.tabs.get(self.current), self.western_inner()) else { return Vec::new() };
        let houses = tr(western::houses(chart, self.prefs.house_system).system.name());
        let name = tab.doc.display_name();
        let inner_kind = self.western_inner_kind();
        let lines = |c: &Chart, name: &str, kind: &str, houses: Option<&str>| {
            if c.armc.is_some() {
                western_view::progressed_lines(c, name, kind, houses)
            } else {
                western_view::birth_lines(c, name, kind, houses)
            }
        };
        match &tab.western {
            None => vec![lines(chart, &name, &inner_kind, Some(houses))],
            Some(o) => {
                let (outer_name, kind) = match o.kind {
                    OuterKind::Transits => (o.birth.name.clone(), tr("Transits · outer wheel").to_string()),
                    // The same person: the name, with the year as the kind.
                    OuterKind::SolarReturn | OuterKind::Progressed => {
                        (name.clone(), trf!("{name} · outer wheel", name = o.birth.name))
                    }
                    OuterKind::Chart if o.birth.name.is_empty() => (tr("Chart").into(), tr("Outer wheel").into()),
                    OuterKind::Chart => (o.birth.name.clone(), tr("Outer wheel").into()),
                };
                vec![
                    lines(chart, &name, &trf!("{inner_kind} · inner wheel", inner_kind = inner_kind), Some(houses)),
                    lines(&o.chart, &outer_name, &kind, None),
                ]
            }
        }
    }

    /// The aspects, the grid's rows and, in a bi-wheel, its columns.
    pub(super) fn western_aspects(&self) -> (Vec<western::Found>, Vec<western::Point>, Option<Vec<western::Point>>) {
        let Some((inner, outer)) = self.western_skies() else { return (Vec::new(), Vec::new(), None) };
        match outer {
            None => (western::natal_aspects(&inner), inner.points.clone(), None),
            Some(o) => (self.bi_aspects(&inner, &o), inner.points.clone(), Some(o.points.clone())),
        }
    }

    fn western_side(&mut self, ui: &mut egui::Ui, data: Rect, aspects_rect: Rect) {
        let title =
            if self.tabs.get(self.current).is_some_and(|t| t.western.is_some()) { tr("Charts") } else { tr("Chart") };
        let resp = widgets::panel(ui, data, "western_data", title, &[]);
        egui::Popup::menu(&resp.title).show(|ui| {
            crate::theme::menu(ui, |ui| {
                let tip = tr("Each point's degree, sign and house, with a copy as text");
                if ui.button(tr("Info table")).on_hover_text(tip).clicked() {
                    self.info_open = true;
                    ui.close();
                }
            })
        });
        western_view::draw_birth_blocks(ui, resp.body, &self.western_birth_blocks());
        let (aspects, rows, cols) = self.western_aspects();
        let title = if cols.is_some() { tr("Aspects (inner × outer)") } else { tr("Aspects") };
        let resp = widgets::panel(ui, aspects_rect, "western_aspects", title, &[]);
        let mut copy = false;
        let mut expand = false;
        egui::Popup::menu(&resp.title).show(|ui| {
            crate::theme::menu(ui, |ui| {
                if ui.button(tr("Expand")).on_hover_text(tr("A bigger table in a window, with the orbs")).clicked() {
                    expand = true;
                    ui.close();
                }
                #[cfg(not(target_os = "android"))]
                if ui
                    .button(tr("Copy aspect table as image"))
                    .on_hover_text(tr("Copy the grid to the clipboard"))
                    .clicked()
                {
                    copy = true;
                    ui.close();
                }
            })
        });
        if copy {
            self.copy_chart = Some((aspects_rect, 2));
        }
        if expand {
            self.aspects_open = true;
        }
        let focus = self.tabs.get(self.current).and_then(|t| t.western_focus);
        let hits = western_view::draw_aspect_grid(ui, resp.body, &aspects, &rows, cols.as_deref(), focus, false);
        let body = ui.interact(resp.body, ui.id().with("western_aspects_body"), egui::Sense::click());
        self.grid_interact(body, &hits);
    }

    /// An aspect grid's pointer: a cell's aspect on hover (or tap), and a
    /// click on a point's label toggles the highlight of its aspects.
    fn grid_interact(&mut self, resp: egui::Response, hits: &western_view::GridHits) {
        let Some(pos) = resp.hover_pos().or(resp.interact_pointer_pos()) else { return };
        let (tip, label) = hits.at(pos);
        // Double-click (long press) on an aspect: its reading.
        if resp.double_clicked() || resp.long_touched() {
            if let Some((a, b)) = hits.cell_at(pos) {
                self.readings = Some(Readings::Aspect(a, b));
                return;
            }
        }
        if resp.clicked() {
            if let (Some(l), Some(tab)) = (label, self.tabs.get_mut(self.current)) {
                tab.western_focus = if tab.western_focus == Some(l) { None } else { Some(l) };
                return;
            }
        }
        if let Some(t) = tip {
            let more = if hits.cell_at(pos).is_some() { tr("\nDouble-click for its reading") } else { "" };
            resp.on_hover_text(format!("{t}{more}"));
        } else if let Some((p, _)) = label {
            resp.on_hover_text(trf!("Click to highlight the {planet} aspects (again to clear)", planet = tr(p.name())));
        }
    }

    /// The pinch on the phone's aspect table so far (1 = none): accumulated
    /// over the gesture, since egui reports it frame by frame.
    fn pinch(ui: &egui::Ui, area: Rect) -> f32 {
        let id = egui::Id::new("western_pinch");
        match ui.input(|i| i.multi_touch()).filter(|m| area.contains(m.start_pos)) {
            Some(m) => {
                let total = ui.ctx().data(|d| d.get_temp::<f32>(id)).unwrap_or(1.0) * m.zoom_delta;
                ui.ctx().data_mut(|d| d.insert_temp(id, total));
                total
            }
            None => {
                ui.ctx().data_mut(|d| d.remove::<f32>(id));
                1.0
            }
        }
    }

    /// Phones: the aspect table full screen with the orbs (pinch out on the
    /// table to open it, pinch in or Back to return).
    fn western_phone_grid(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.add(egui::Button::new(tr("◀ Wheel")).min_size(Vec2::new(0.0, 32.0))).clicked() {
                self.phone.western_grid = false;
            }
            ui.add_space(8.0);
            ui.label(egui::RichText::new(tr("Aspects")).size(20.0).strong());
        });
        ui.weak(tr("Orbs: a = applying, s = separating. Tap a planet's symbol to highlight its aspects."));
        ui.separator();
        let area = ui.available_rect_before_wrap();
        if Self::pinch(ui, area) < 0.87 {
            self.phone.western_grid = false;
        }
        let (aspects, rows, cols) = self.western_aspects();
        let focus = self.tabs.get(self.current).and_then(|t| t.western_focus);
        let n = rows.len().max(cols.as_ref().map_or(0, Vec::len)) as f32 + 1.0;
        let side = 60.0 * n + 8.0;
        let mut out = None;
        egui::ScrollArea::both().auto_shrink([false, false]).id_salt("western_phone_grid_full").show(ui, |ui| {
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(side), egui::Sense::click());
            let hits = western_view::draw_aspect_grid(ui, rect, &aspects, &rows, cols.as_deref(), focus, true);
            out = Some((resp, hits));
        });
        if let Some((resp, hits)) = out {
            self.grid_interact(resp, &hits);
        }
    }

    /// Phones: the wheel across the screen, then the birth data and the
    /// aspect grid, with the house system and the bi-wheel as buttons.
    pub(super) fn western_phone(&mut self, ui: &mut egui::Ui) {
        self.refresh_outer();
        let mut action = None;
        ui.horizontal(|ui| {
            if ui.add(egui::Button::new(tr("◀ Back")).min_size(Vec2::new(0.0, 32.0))).clicked() {
                self.phone.western = false;
            }
            ui.add_space(8.0);
            ui.label(egui::RichText::new(tr("Western")).size(20.0).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let b = egui::Button::new(tr("Options ▾")).min_size(Vec2::new(0.0, 32.0));
                let resp = ui.add(b);
                egui::Popup::menu(&resp).show(|ui| {
                    crate::theme::menu(ui, |ui| {
                        action = self.western_menu(ui);
                        ui.separator();
                        if ui.button(tr("Info table")).clicked() {
                            self.info_open = true;
                            ui.close();
                        }
                    })
                });
            });
        });
        ui.separator();
        if self.readings.is_some() {
            self.readings_phone(ui);
            return;
        }
        if self.phone.western_grid {
            self.western_phone_grid(ui);
            return;
        }
        let mut hits = Vec::new();
        let mut wheel_body = None;
        let mut table = None;
        let mut pinched = false;
        let mut new_view = (self.phone.wheel_zoom, self.phone.wheel_pan);
        // Two fingers zoom the wheel (or open the table), not scroll the page.
        let pinching = ui.input(|i| i.multi_touch().is_some());
        let source = if pinching { egui::scroll_area::ScrollSource::NONE } else { Default::default() };
        egui::ScrollArea::vertical().id_salt("western_phone").scroll_source(source).show(ui, |ui| {
            let w = ui.available_width();
            let Some((inner, outer)) = self.western_skies() else { return };
            let houses = western::houses(inner.chart, self.prefs.house_system);
            let (area, wheel_resp) = ui.allocate_exact_size(Vec2::splat(w), egui::Sense::click_and_drag());
            // Zoom: pinch on the wheel (about the fingers), drag to pan while
            // zoomed, double-tap to reset.
            let (mut zoom, mut pan) = (self.phone.wheel_zoom, self.phone.wheel_pan);
            if let Some(m) = ui.input(|i| i.multi_touch()).filter(|m| area.contains(m.start_pos)) {
                let new_zoom = (zoom * m.zoom_delta).clamp(1.0, 4.0);
                let k = new_zoom / zoom;
                let centre = area.center() + pan;
                pan = (m.center_pos + (centre - m.center_pos) * k) - area.center() + m.translation_delta;
                zoom = new_zoom;
            } else if zoom > 1.0 && wheel_resp.dragged() {
                pan += wheel_resp.drag_delta();
            }
            if wheel_resp.double_clicked() {
                (zoom, pan) = (1.0, Vec2::ZERO);
            }
            // Keep the wheel covering its area.
            let slack = (zoom - 1.0) * w / 2.0;
            pan = Vec2::new(pan.x.clamp(-slack, slack), pan.y.clamp(-slack, slack));
            new_view = (zoom, pan);
            let wheel = Rect::from_center_size(area.center() + pan, area.size() * zoom);
            let aspects = match &outer {
                None => western::natal_aspects(&inner),
                Some(o) => self.bi_aspects(&inner, o),
            };
            let focus = self.tabs.get(self.current).and_then(|t| t.western_focus);
            let mut clipped = ui.new_child(egui::UiBuilder::new().max_rect(area));
            clipped.set_clip_rect(area.intersect(ui.clip_rect()));
            hits = western_view::draw_wheel(&clipped, wheel, &inner, &houses, outer.as_ref(), &aspects, focus);
            hits.retain(|h| area.intersects(h.rect));
            wheel_body = Some(wheel_resp);
            let hint = if zoom > 1.0 {
                tr("Drag to move around; double-tap to zoom out.")
            } else {
                tr("Pinch the wheel to zoom in.")
            };
            ui.weak(hint);
            ui.add_space(6.0);
            let blocks = self.western_birth_blocks();
            let lines: usize = blocks.iter().map(Vec::len).sum();
            let (data, _) = ui.allocate_exact_size(Vec2::new(w, lines as f32 * 22.0 + 30.0), egui::Sense::hover());
            ui.painter().rect_filled(data, 8.0, theme::pal().panel_bg);
            western_view::draw_birth_blocks(ui, data, &blocks);
            ui.add_space(6.0);
            let (aspects, rows, cols) = self.western_aspects();
            let (grid, _) = ui.allocate_exact_size(Vec2::splat(w), egui::Sense::hover());
            ui.painter().rect_filled(grid, 8.0, theme::pal().panel_bg);
            let grid_hits =
                western_view::draw_aspect_grid(ui, grid.shrink(4.0), &aspects, &rows, cols.as_deref(), focus, false);
            ui.weak(tr("Pinch out on the table for a bigger one with the orbs."));
            let resp = ui.interact(grid, ui.id().with("western_phone_grid"), egui::Sense::click());
            if Self::pinch(ui, grid) > 1.15 {
                pinched = true;
            }
            table = Some((resp, grid_hits));
        });
        (self.phone.wheel_zoom, self.phone.wheel_pan) = new_view;
        if pinched {
            self.phone.western_grid = true;
        }
        // A tap on a cell names the aspect; on a symbol, highlights its aspects.
        if let Some((resp, grid_hits)) = table {
            self.grid_interact(resp, &grid_hits);
        }
        // A long press on a planet opens its tools.
        if let Some(body) = wheel_body {
            self.western_point_menu(ui, &body, &hits);
        }
        if let Some(a) = action {
            self.bi_wheel_action(a);
        }
    }

    /// The Readings window: a point's aspects (natal, or its transits in a
    /// bi-wheel), every transit of a bi-wheel, or one aspect, tightest orb
    /// first; those with a reading open to show it.
    /// What the Readings view shows: its title, whether it is a bi-wheel's,
    /// the aspect rows (tightest orb first) and, for transits, the
    /// transiting planets' houses.
    fn readings_view(&self) -> Option<ReadingsView> {
        self.readings_view_of(self.readings?)
    }

    /// The Readings view of `what` (on a single wheel `Transits` is every
    /// natal aspect).
    pub(super) fn readings_view_of(&self, what: Readings) -> Option<ReadingsView> {
        let (inner, outer) = self.western_skies()?;
        let bi = outer.is_some();
        let mut aspects = match &outer {
            None => western::natal_aspects(&inner),
            Some(o) => self.bi_aspects(&inner, o),
        };
        aspects.sort_by(|x, y| x.orb.total_cmp(&y.orb));
        let point_name = |p: western::Point| tr(p.name()).to_string();
        // A row for an aspect: natal (the chosen point first), or transit.
        let row = |f: &western::Found, first: Option<western::Point>| {
            let asp = tr(f.aspect.name()).to_lowercase();
            if bi {
                ReadingRow {
                    label: trf!(
                        "Transiting {transiting} {asp} natal {natal} · {orb}",
                        transiting = point_name(f.b),
                        asp = asp,
                        natal = point_name(f.a),
                        orb = orb_text(f)
                    ),
                    reading: crate::readings::transit(f.b, f.aspect, f.a),
                }
            } else {
                let (a, b) = if first == Some(f.b) { (f.b, f.a) } else { (f.a, f.b) };
                ReadingRow {
                    label: format!("{} {asp} {} · {}", point_name(a), point_name(b), orb_text(f)),
                    reading: crate::readings::natal(f.a, f.aspect, f.b),
                }
            }
        };
        let (title, rows, houses): (String, Vec<ReadingRow>, Vec<ReadingRow>) = match what {
            Readings::Point(p, is_inner) => {
                let mine = |f: &&western::Found| {
                    if !bi {
                        f.a == p || f.b == p
                    } else if is_inner {
                        f.a == p
                    } else {
                        f.b == p
                    }
                };
                let title = match (bi, is_inner) {
                    (false, _) => trf!("{point} readings", point = tr(p.name())),
                    (true, true) => trf!("Transits to natal {planet}", planet = tr(p.name())),
                    (true, false) => trf!("Transiting {planet} readings", planet = tr(p.name())),
                };
                (title, aspects.iter().filter(mine).map(|f| row(f, Some(p))).collect(), Vec::new())
            }
            Readings::Transits => {
                let natal_houses = western::houses(inner.chart, self.prefs.house_system);
                let houses = outer
                    .as_ref()
                    .map(|o| {
                        o.points
                            .iter()
                            .filter(|p| {
                                matches!(
                                    p,
                                    western::Point::Planet(_) | western::Point::Asteroid(western::Asteroid::Chiron)
                                )
                            })
                            .map(|&p| {
                                let h = natal_houses.house_of(o.lon(p));
                                ReadingRow {
                                    label: trf!(
                                        "Transiting {planet} in the natal {house}",
                                        planet = tr(p.name()),
                                        house = crate::chart_view::house_ordinal(h as i32)
                                    ),
                                    reading: crate::readings::house(p, h),
                                }
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let title = if bi { tr("Transit readings") } else { tr("Chart readings") };
                (title.to_string(), aspects.iter().map(|f| row(f, None)).collect(), houses)
            }
            Readings::Aspect(a, b) => {
                let found: Vec<ReadingRow> = aspects
                    .iter()
                    .filter(|f| (f.a, f.b) == (a, b) || (!bi && (f.a, f.b) == (b, a)))
                    .map(|f| row(f, Some(a)))
                    .collect();
                let title = found.first().map_or_else(|| tr("Aspect reading").to_string(), |r| r.label.clone());
                (title, found, Vec::new())
            }
        };
        Some(ReadingsView { title, bi, single: matches!(what, Readings::Aspect(..)), rows, houses })
    }

    /// The Readings window (desktops and tablets; phones show it full screen).
    pub(super) fn readings_window(&mut self, ctx: &egui::Context) {
        if self.is_phone(ctx) {
            return;
        }
        let Some(view) = self.readings_view() else {
            self.readings = None;
            return;
        };
        let mut open = true;
        let screen = ctx.content_rect();
        let width = 560.0f32.min(screen.width() - 32.0);
        widgets::window(ctx, "Readings")
            .open(&mut open)
            .resizable(true)
            .vscroll(true)
            .default_width(width)
            .default_height(screen.height() * 0.7)
            .show(ctx, |ui| {
                ui.set_max_width(width - 16.0);
                ui.add(egui::Label::new(egui::RichText::new(&view.title).heading().strong()).wrap());
                readings_ui(ui, &view);
            });
        if !open {
            self.readings = None;
        }
    }

    /// Phones: the Readings full screen in the Western view, with Back.
    fn readings_phone(&mut self, ui: &mut egui::Ui) {
        let Some(view) = self.readings_view() else {
            self.readings = None;
            return;
        };
        ui.horizontal(|ui| {
            if ui.add(egui::Button::new(tr("◀ Wheel")).min_size(Vec2::new(0.0, 32.0))).clicked() {
                self.readings = None;
            }
            ui.add_space(8.0);
            ui.add(egui::Label::new(egui::RichText::new(&view.title).size(20.0).strong()).wrap());
        });
        ui.separator();
        egui::ScrollArea::vertical().id_salt("readings_phone").auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(ui.available_width());
            readings_ui(ui, &view);
        });
    }

    /// The aspect table's "Expand": the grid with bigger cells and each
    /// aspect's orb, scrolling when it does not fit.
    pub(super) fn aspects_window(&mut self, ctx: &egui::Context) {
        let (aspects, rows, cols) = self.western_aspects();
        let focus = self.tabs.get(self.current).and_then(|t| t.western_focus);
        // i18n: translated where shown.
        let title = if cols.is_some() { "Aspects (inner × outer)" } else { "Aspects" };
        let n = rows.len().max(cols.as_ref().map_or(0, Vec::len)) as f32 + 1.0;
        let side = 64.0 * n + 16.0;
        let screen = ctx.content_rect();
        let size = Vec2::new(side.min(screen.width() * 0.9), side.min(screen.height() * 0.7));
        let mut open = self.aspects_open;
        let mut clicked = None;
        widgets::window(ctx, title).open(&mut open).resizable(true).default_size(size).show(ctx, |ui| {
            ui.weak(tr(
                "Orbs in degrees and minutes; a = applying, s = separating. Click a symbol to highlight its aspects.",
            ));
            egui::ScrollArea::both()
                .auto_shrink([false, false])
                .min_scrolled_width(size.x - 24.0)
                .min_scrolled_height(size.y - 80.0)
                .show(ui, |ui| {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(side), egui::Sense::click());
                    let hits = western_view::draw_aspect_grid(ui, rect, &aspects, &rows, cols.as_deref(), focus, true);
                    clicked = Some((resp, hits));
                });
        });
        if let Some((resp, hits)) = clicked {
            self.grid_interact(resp, &hits);
        }
        self.aspects_open = open && !self.tabs.is_empty();
    }

    /// The Chart header's "Info table": each point's degree (R retrograde,
    /// S stationary), sign and house; two tables in a bi-wheel, the outer
    /// chart's points in the inner wheel's houses.
    pub(super) fn info_window(&mut self, ctx: &egui::Context) {
        let Some(tab) = self.tabs.get(self.current) else {
            self.info_open = false;
            return;
        };
        let Some((inner, outer)) = self.western_skies() else { return };
        let houses = western::houses(inner.chart, self.prefs.house_system);
        let mut tables =
            vec![(format!("{} · {}", tab.doc.display_name(), self.western_inner_kind()), info_rows(&inner, &houses))];
        if let (Some(o), Some(w)) = (&outer, &tab.western) {
            let name = if w.kind == OuterKind::Transits { tr("Transits").to_string() } else { w.birth.name.clone() };
            tables.push((trf!("{name} · Outer wheel (inner wheel houses)", name = name), info_rows(o, &houses)));
        }
        let side_by_side = tables.len() > 1 && !widgets::narrow(ctx);
        let mut open = self.info_open;
        widgets::window(ctx, "Info table").open(&mut open).resizable(false).show(ctx, |ui| {
            let show = |ui: &mut egui::Ui, k: usize, (title, rows): &(String, Vec<InfoRow>)| {
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(title).strong());
                    egui::Grid::new(("western_info", k)).striped(true).spacing([18.0, 4.0]).show(ui, |ui| {
                        for h in [tr("Point"), tr("Degree"), tr("Sign"), tr("House")] {
                            ui.label(egui::RichText::new(h).weak());
                        }
                        ui.end_row();
                        for r in rows {
                            let glyph = western_view::point_glyph(r.point);
                            ui.label(
                                egui::RichText::new(format!("{glyph}  {}", tr(r.point.name())))
                                    .color(western_view::point_color(r.point)),
                            );
                            ui.label(&r.degree);
                            ui.label(
                                egui::RichText::new(format!("{} {}", r.sign.glyph(), tr(r.sign.name())))
                                    .color(western_view::sign_color(r.sign)),
                            );
                            ui.label(r.house.to_string());
                            ui.end_row();
                        }
                    });
                });
            };
            if side_by_side {
                ui.horizontal_top(|ui| {
                    for (k, t) in tables.iter().enumerate() {
                        show(ui, k, t);
                        ui.add_space(16.0);
                    }
                });
            } else {
                for (k, t) in tables.iter().enumerate() {
                    show(ui, k, t);
                    ui.add_space(8.0);
                }
            }
            ui.weak(tr("R retrograde, S stationary."));
            ui.separator();
            if ui.button(tr("Copy")).on_hover_text(tr("Copy the table as text")).clicked() {
                let text: Vec<String> = tables.iter().map(|(t, rows)| info_text(t, rows)).collect();
                ctx.copy_text(text.join("\n"));
            }
        });
        self.info_open = open;
    }
}

/// A row of the Info table.
pub(super) struct InfoRow {
    pub(super) point: western::Point,
    /// "22°09′41″", with " R" or " S".
    pub(super) degree: String,
    pub(super) sign: jyotish::Rasi,
    pub(super) house: usize,
}

/// Every point on the wheel (with the south node and the other node when
/// shown), in the aspect grid's order.
pub(super) fn info_rows(sky: &western::Sky, houses: &western::Houses) -> Vec<InfoRow> {
    use western::Point;
    let mut points = sky.points.clone();
    if let Some(k) = points.iter().position(|&p| p == Point::Planet(Planet::Rahu)) {
        points.insert(k + 1, Point::Planet(Planet::Ketu));
        if sky.has_other_node() {
            points.insert(k + 2, Point::OtherNode);
        }
    }
    points
        .into_iter()
        .map(|point| {
            let lon = sky.lon(point);
            // Truncated to the second, like the minutes on the wheel.
            let secs = (lon.rem_euclid(30.0) * 3600.0 + 1e-6).floor() as u32;
            let (d, m, sec) = (secs / 3600, secs / 60 % 60, secs % 60);
            let mark = sky.motion(point).mark();
            let degree =
                format!("{d}°{m:02}′{sec:02}″{}", if mark.is_empty() { String::new() } else { format!(" {mark}") });
            InfoRow { point, degree, sign: jyotish::Rasi::of(lon), house: houses.house_of(lon) }
        })
        .collect()
}

/// The table as text, in aligned columns under `title`.
fn info_text(title: &str, rows: &[InfoRow]) -> String {
    let mut out = format!("{title}\n{:<20}{:<14}{:<14}{}\n", tr("Point"), tr("Degree"), tr("Sign"), tr("House"));
    for r in rows {
        out.push_str(&format!("{:<20}{:<14}{:<14}{}\n", tr(r.point.name()), r.degree, tr(r.sign.name()), r.house));
    }
    out
}

/// The contents of the Readings view.
pub(super) struct ReadingsView {
    title: String,
    pub(super) bi: bool,
    /// One aspect (from the aspect table): its reading shown open.
    single: bool,
    pub(super) rows: Vec<ReadingRow>,
    pub(super) houses: Vec<ReadingRow>,
}

/// The rows of a Readings view: aspects with a reading open to show it.
fn readings_ui(ui: &mut egui::Ui, view: &ReadingsView) {
    let (bi, single, rows, houses) = (view.bi, view.single, &view.rows, &view.houses);
    ui.weak(if bi {
        tr("Transit readings: the outer chart's planets to the inner chart. Tightest orb first.")
    } else {
        tr("Tightest orb first. Aspects with a reading open to show it.")
    });
    ui.separator();
    if rows.is_empty() && houses.is_empty() {
        ui.label(tr("No aspects."));
    }
    let show = |ui: &mut egui::Ui, k: usize, r: &ReadingRow| match r.reading {
        Some(text) if single => {
            reading_body(ui, text);
        }
        Some(text) => {
            // A tappable, wrapping line (egui's collapsing header does not
            // wrap, so long titles ran off a phone's screen).
            let id = ui.id().with(("reading", k));
            let open = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
            #[cfg(feature = "screenshot")]
            let open = open || (k == 0 && std::env::var("NEWASTRO_READINGS_OPEN").is_ok());
            let arrow = if open { "▾" } else { "▸" };
            let line = ui
                .add(egui::Label::new(format!("{arrow} {}", r.label)).wrap().sense(egui::Sense::click()))
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(&text.title);
            if line.clicked() {
                ui.ctx().data_mut(|d| d.insert_temp(id, !open));
            }
            if open {
                ui.indent(id, |ui| reading_body(ui, text));
                ui.add_space(4.0);
            }
        }
        None => {
            // Listed, but nothing to open (lined up with the others' text).
            ui.add(egui::Label::new(egui::RichText::new(format!("   {}", r.label)).weak()).wrap());
        }
    };
    for (k, r) in rows.iter().enumerate() {
        if single && r.reading.is_none() {
            ui.weak(tr("No reading for this aspect."));
        }
        show(ui, k, r);
    }
    if !houses.is_empty() {
        ui.add_space(8.0);
        ui.label(egui::RichText::new(tr("Transiting planets in the natal houses")).strong());
        for (k, r) in houses.iter().enumerate() {
            show(ui, 1000 + k, r);
        }
    }
}

/// A reading's text and keywords (a paragraph's `**Label:**` in bold).
fn reading_body(ui: &mut egui::Ui, r: &crate::readings::Reading) {
    for para in r.text.split("\n\n") {
        let labelled = para.strip_prefix("**").and_then(|p| p.split_once(":**"));
        match labelled {
            Some((label, rest)) => {
                let mut job = egui::text::LayoutJob::default();
                let font = egui::TextStyle::Body.resolve(ui.style());
                let color = ui.visuals().text_color();
                let strong = ui.visuals().strong_text_color();
                job.append(&format!("{label}:"), 0.0, egui::TextFormat::simple(font.clone(), strong));
                if !rest.trim().is_empty() {
                    job.append(&format!(" {}", rest.trim()), 0.0, egui::TextFormat::simple(font, color));
                }
                ui.add(egui::Label::new(job).wrap());
            }
            None => {
                ui.add(egui::Label::new(para).wrap());
            }
        }
    }
    if let Some(k) = &r.keywords {
        ui.add_space(4.0);
        ui.add(egui::Label::new(egui::RichText::new(trf!("Keywords: {k}", k = k)).weak()).wrap());
    }
}
