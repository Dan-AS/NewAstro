//! Time ▸ Transit List: choose transiting bodies, aspects, targets, ingresses
//! and events, search a period, and get a copyable list.

use crate::i18n::tr;
use std::sync::mpsc;

use eframe::egui;
use jyotish::time::DateTime;
use jyotish::transits::{has_chiron, search, Aspect, Event, Point, Query};
use jyotish::{Chart, Planet};

/// Transiting bodies: the 12 planets, then Chiron.
pub const BODIES: usize = 13;
const CHIRON: usize = 12;
/// "To Natal" targets: the 12 planets, Asc, Mc and (added last, so that saved
/// choices keep their places) Chiron.
pub const NATAL_TARGETS: usize = 15;
const NATAL_CHIRON: usize = 14;
/// Labels of the natal points after the planets, and their names in the list.
// i18n: translated where shown.
const NATAL_POINTS: [(&str, &str); 2] = [("Asc", "Ascendant"), ("Mc", "Midheaven")];

/// Ticked boxes (everything but the dates).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Selection {
    /// The 12 planets, then Chiron.
    pub transiting: [bool; BODIES],
    pub eclipse: bool,
    pub aspects: [bool; 9],
    /// The 12 planets, then the natal ascendant, midheaven and Chiron.
    pub to_natal: [bool; NATAL_TARGETS],
    pub to_transiting: [bool; BODIES],
    pub rasi: bool,
    pub nakshatra: bool,
    pub retro_direct: bool,
    pub stationary: bool,
    pub lunations: bool,
    pub orb: String,
}

impl Selection {
    /// Compact text form for the preferences.
    pub fn to_pref(&self) -> String {
        let bits = |v: &[bool]| v.iter().map(|b| if *b { '1' } else { '0' }).collect::<String>();
        let flags = [self.eclipse, self.rasi, self.nakshatra, self.retro_direct, self.stationary, self.lunations];
        format!(
            "{};{};{};{};{};{}",
            bits(&self.transiting),
            bits(&self.aspects),
            bits(&self.to_natal),
            bits(&self.to_transiting),
            bits(&flags),
            self.orb
        )
    }

    pub fn from_pref(s: &str) -> Option<Selection> {
        let parts: Vec<&str> = s.split(';').collect();
        if parts.len() != 6 {
            return None;
        }
        fn bits<const N: usize>(s: &str) -> Option<[bool; N]> {
            let v: Vec<bool> = s.chars().map(|c| c == '1').collect();
            v.try_into().ok()
        }
        // Saved before Asc and Mc, or Chiron, were added: those stay unticked.
        fn points<const N: usize>(s: &str) -> Option<[bool; N]> {
            let mut v: Vec<bool> = s.chars().map(|c| c == '1').collect();
            if v.len() >= 12 && v.len() < N {
                v.resize(N, false);
            }
            v.try_into().ok()
        }
        let flags: [bool; 6] = bits(parts[4])?;
        Some(Selection {
            transiting: points(parts[0])?,
            aspects: bits(parts[1])?,
            to_natal: points(parts[2])?,
            to_transiting: points(parts[3])?,
            eclipse: flags[0],
            rasi: flags[1],
            nakshatra: flags[2],
            retro_direct: flags[3],
            stationary: flags[4],
            lunations: flags[5],
            orb: parts[5].to_string(),
        })
    }

    /// Whether Chiron is ticked among the transiting bodies.
    fn moving_chiron(&self) -> bool {
        self.transiting[CHIRON] || self.to_transiting[CHIRON]
    }

    #[cfg(feature = "screenshot")]
    pub fn tick_chiron(&mut self) {
        (self.transiting[CHIRON], self.to_natal[NATAL_CHIRON], self.to_transiting[CHIRON]) = (true, true, true);
        self.aspects = [true; 9];
        self.rasi = true;
        self.nakshatra = true;
    }
}

pub struct TransitTool {
    pub open: bool,
    pub sel: Selection,
    /// Saved with "Set As Default".
    pub default: Selection,
    from: String,
    until: String,
    running: Option<mpsc::Receiver<Vec<Event>>>,
    /// The list as text, and a header line (period, zone, count).
    result: String,
    header: String,
    error: Option<String>,
    /// Start a search when the window is next shown (screenshot tool).
    pub autorun: bool,
    /// Phone: the results as selectable text (dragging then selects instead
    /// of scrolling), and the text selected in it.
    select: bool,
    selection: String,
}

impl Default for TransitTool {
    fn default() -> Self {
        let (y, _, _, _) = jyotish::time::revjul(jyotish::time::now_jd_ut());
        TransitTool {
            open: false,
            sel: Selection::default(),
            default: Selection::default(),
            from: format!("01/01/{y}"),
            until: format!("01/01/{}", y + 1),
            running: None,
            result: String::new(),
            header: String::new(),
            error: None,
            autorun: false,
            select: false,
            selection: String::new(),
        }
    }
}

/// Local time zone of a chart's place: the IANA zone of the nearest known
/// place (with its historical daylight saving), else the chart's own offset.
struct Zone {
    tz: Option<String>,
    fixed: f64,
}

impl Zone {
    fn of(chart: &Chart) -> Zone {
        let b = &chart.birth;
        let tz = places::nearest(b.latitude, b.longitude, 300.0).map(|p| p.timezone.clone());
        Zone { tz, fixed: b.utc_offset() }
    }

    fn offset_at(&self, jd_ut: f64) -> f64 {
        let unix = ((jd_ut - 2440587.5) * 86400.0).round() as i64;
        self.tz.as_deref().and_then(|tz| places::offset_at_instant(tz, unix)).unwrap_or(self.fixed)
    }

    fn name(&self) -> String {
        match &self.tz {
            Some(tz) => tz.clone(),
            None => format!("UTC{:+}", self.fixed),
        }
    }

    /// `dd/mm/yyyy` at local midnight, as a UT Julian day.
    fn parse(&self, s: &str) -> Option<f64> {
        let p: Vec<&str> = s.trim().split(['/', '-', '.']).collect();
        let [d, m, y] = p.as_slice() else { return None };
        let (d, m, y): (u32, u32, i32) = (d.parse().ok()?, m.parse().ok()?, y.parse().ok()?);
        if !(1..=12).contains(&m) || d == 0 || d > jyotish::time::days_in_month(y, m) {
            return None;
        }
        let local = jyotish::time::julday(y, m, d, 0.0);
        // Two passes: the offset depends on the instant.
        let mut jd = local - self.offset_at(local) / 24.0;
        jd = local - self.offset_at(jd) / 24.0;
        Some(jd)
    }

    /// `14/01/2026 04:37` (nearest minute).
    fn fmt(&self, jd_ut: f64) -> String {
        let jd = ((jd_ut * 1440.0).round()) / 1440.0;
        let d = DateTime::from_jd_ut(jd, self.offset_at(jd));
        format!("{:02}/{:02}/{} {:02}:{:02}", d.day, d.month, d.year, d.hour, d.minute)
    }
}

fn today() -> String {
    let d = DateTime::from_jd_ut(jyotish::time::now_jd_ut(), 0.0);
    format!("{:02}/{:02}/{}", d.day, d.month, d.year)
}

/// Select All / Clear All under a column; true when Clear All was clicked.
fn all_none(ui: &mut egui::Ui, flags: &mut [&mut bool]) -> bool {
    ui.vertical(|ui| all_none_buttons(ui, flags)).inner
}

fn all_none_buttons(ui: &mut egui::Ui, flags: &mut [&mut bool]) -> bool {
    if ui.button(tr("Select All")).clicked() {
        flags.iter_mut().for_each(|f| **f = true);
    }
    let clear = ui.button(tr("Clear All")).clicked();
    if clear {
        flags.iter_mut().for_each(|f| **f = false);
    }
    clear
}

fn chiron_box(ui: &mut egui::Ui, ticked: &mut bool) {
    let chiron = jyotish::western::Point::Asteroid(jyotish::western::Asteroid::Chiron);
    let color = crate::western_view::point_color(chiron);
    ui.checkbox(ticked, egui::RichText::new(tr(chiron.name())).color(color))
        .on_hover_text(tr("From 1800 to 2400. It casts no graha drishti"));
}

/// The planets, then Chiron (at `chiron` in `ticks`).
fn planet_column(ui: &mut egui::Ui, title: &str, ticks: &mut [bool], chiron: usize) {
    ui.vertical(|ui| {
        ui.label(egui::RichText::new(title).strong());
        for p in Planet::ALL {
            ui.checkbox(&mut ticks[p.idx()], egui::RichText::new(tr(p.name())).color(crate::theme::planet_color(p)));
        }
        chiron_box(ui, &mut ticks[chiron]);
    });
}

/// Start a requested search and collect a finished one.
fn poll(ctx: &egui::Context, tool: &mut TransitTool, chart: &Chart) {
    if std::mem::take(&mut tool.autorun) {
        start(tool, chart);
    }
    // Collect a finished search.
    if let Some(rx) = &tool.running {
        if let Ok(events) = rx.try_recv() {
            let zone = Zone::of(chart);
            tool.result =
                events.iter().map(|e| format!("{} {}", zone.fmt(e.jd_ut), e.text)).collect::<Vec<_>>().join("\n");
            tool.header =
                trf!("{count} events · times in {zone} (chart place)", count = events.len(), zone = zone.name());
            tool.running = None;
            #[cfg(feature = "screenshot")]
            if let Ok(path) = std::env::var("NEWASTRO_TRANSIT_OUT") {
                let _ = std::fs::write(path, format!("{}\n{}\n", tool.header, tool.result));
            }
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}

pub fn transit_window(ctx: &egui::Context, tool: &mut TransitTool, chart: &Chart) {
    poll(ctx, tool, chart);
    let mut open = tool.open;
    let screen = ctx.content_rect();
    crate::widgets::window(ctx, "Transit List").open(&mut open).resizable(true).default_width(980.0).show(ctx, |ui| {
        // At least as tall as the form (measured last frame), so all of it
        // shows when the window opens; only the results need scrolling.
        let form_id = egui::Id::new("transit_form_height");
        let max_h = screen.height() * 0.85;
        let form_h: f32 = ctx.data(|d| d.get_temp(form_id)).unwrap_or(0.0);
        egui::ScrollArea::vertical().max_height(max_h).min_scrolled_height(form_h.min(max_h)).show(ui, |ui| {
            let top = ui.cursor().top();
            form(ui, tool, chart);
            let h = ui.cursor().top() - top;
            ctx.data_mut(|d| d.insert_temp(form_id, h));
            ui.separator();
            results(ui, tool, false);
        });
    });
    tool.open = open;
}

/// Error, progress, or the list with Copy all / Clear search.
fn results(ui: &mut egui::Ui, tool: &mut TransitTool, phone: bool) {
    if let Some(e) = &tool.error {
        ui.colored_label(egui::Color32::RED, e);
    }
    if tool.running.is_some() {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(tr("Searching…"));
        });
    } else if !tool.result.is_empty() || !tool.header.is_empty() {
        crate::widgets::wrapped_row(ui, |ui| {
            ui.label(&tool.header);
            if ui.button(tr("Copy all")).clicked() {
                ui.ctx().copy_text(tool.result.clone());
            }
            if ui.button(tr("Clear search")).clicked() {
                tool.result.clear();
                tool.header.clear();
            }
        });
        if phone {
            // Plain text that scrolls with the screen, or (Select text) a
            // read-only text box where dragging selects; being read-only it
            // does not bring up the keyboard.
            crate::widgets::wrapped_row(ui, |ui| {
                if ui.selectable_label(tool.select, tr("Select text")).clicked() {
                    tool.select = !tool.select;
                    tool.selection.clear();
                }
                if tool.select {
                    let copy = egui::Button::new(tr("Copy selection"));
                    if ui.add_enabled(!tool.selection.is_empty(), copy).clicked() {
                        ui.ctx().copy_text(tool.selection.clone());
                    }
                }
            });
            if tool.select {
                let rows = tool.result.lines().count();
                let mut text = tool.result.as_str();
                let out = egui::TextEdit::multiline(&mut text)
                    .font(egui::TextStyle::Monospace)
                    .desired_width(f32::INFINITY)
                    .desired_rows(rows)
                    .show(ui);
                if let Some(range) = out.cursor_range {
                    tool.selection = range.slice_str(&tool.result).to_string();
                }
            } else {
                ui.add(egui::Label::new(egui::RichText::new(&tool.result).monospace()).wrap());
            }
        } else {
            // Read-only but selectable: drag to select, Ctrl+C to copy.
            let mut text = tool.result.as_str();
            ui.add(
                egui::TextEdit::multiline(&mut text)
                    .font(egui::TextStyle::Monospace)
                    .desired_width(f32::INFINITY)
                    .desired_rows(16),
            );
        }
    }
}

/// The ticked natal targets with their longitudes: planets, Chiron (when its
/// position is known), then the ascendant and midheaven.
fn natal_targets(ticks: &[bool; NATAL_TARGETS], chart: &Chart) -> Vec<(String, f64)> {
    let planets =
        Planet::ALL.into_iter().filter(|p| ticks[p.idx()]).map(|p| (tr(p.name()).to_string(), chart.pos(p).lon));
    let points = [chart.lagna, chart.mc]
        .into_iter()
        .zip(NATAL_POINTS)
        .enumerate()
        .filter(|(i, _)| ticks[12 + i])
        .map(|(_, (lon, (_, name)))| (tr(name).to_string(), lon));
    let chiron = ticks[NATAL_CHIRON].then(|| crate::descriptions::chiron_lon(chart)).flatten();
    let chiron = chiron.map(|lon| (tr(Point::Chiron.name()).to_string(), lon));
    planets.chain(chiron).chain(points).collect()
}

/// Asc and Mc check boxes (after a natal planet list).
fn natal_point_boxes(ui: &mut egui::Ui, ticks: &mut [bool; NATAL_TARGETS]) {
    for (i, (label, name)) in NATAL_POINTS.into_iter().enumerate() {
        ui.checkbox(&mut ticks[12 + i], label)
            .on_hover_text(trf!("The natal {point}", point = tr(name).to_lowercase()));
    }
}

/// Check boxes of the planets and Chiron (at `chiron` in `ticks`) in three columns.
fn planet_grid(ui: &mut egui::Ui, id: &str, ticks: &mut [bool], chiron: usize) {
    egui::Grid::new(id).num_columns(3).spacing([16.0, 6.0]).show(ui, |ui| {
        for (i, p) in Planet::ALL.into_iter().enumerate() {
            ui.checkbox(&mut ticks[p.idx()], egui::RichText::new(tr(p.name())).color(crate::theme::planet_color(p)));
            if i % 3 == 2 {
                ui.end_row();
            }
        }
        chiron_box(ui, &mut ticks[chiron]);
    });
}

/// A collapsible section titled with how many boxes are ticked.
fn section(ui: &mut egui::Ui, title: &str, ticked: usize, close: bool, body: impl FnOnce(&mut egui::Ui)) {
    let text = if ticked > 0 { format!("{title} ({ticked})") } else { title.to_string() };
    egui::CollapsingHeader::new(egui::RichText::new(text).strong())
        .id_salt(("transit_phone", title))
        .open(close.then_some(false))
        .show(ui, body);
}

/// The Transit List as a full screen on a phone: dates and Search on top,
/// the choices in collapsible sections, then the list.
pub fn transit_phone(ui: &mut egui::Ui, tool: &mut TransitTool, chart: &Chart) {
    poll(ui.ctx(), tool, chart);
    ui.horizontal(|ui| {
        if ui.add(egui::Button::new(tr("◀ Back")).min_size(egui::Vec2::new(0.0, 32.0))).clicked() {
            tool.open = false;
        }
        ui.add_space(8.0);
        ui.label(egui::RichText::new(tr("Transit List")).size(20.0).strong());
    });
    ui.separator();
    egui::ScrollArea::vertical().id_salt("transit_phone").show(ui, |ui| {
        // Plain rows with fixed sizes: in a grid the text boxes were squeezed
        // to the column width and showed only the day and month.
        let row_h = ui.spacing().interact_size.y + 8.0;
        for (label, field) in [(tr("From"), &mut tool.from), (tr("Until"), &mut tool.until)] {
            ui.horizontal(|ui| {
                let layout = egui::Layout::left_to_right(egui::Align::Center);
                ui.allocate_ui_with_layout(egui::Vec2::new(56.0, row_h), layout, |ui| {
                    ui.set_min_width(56.0);
                    ui.label(label);
                });
                ui.add_sized([150.0, row_h], egui::TextEdit::singleline(field).hint_text("dd/mm/yyyy"));
                if ui.button(tr("Now")).clicked() {
                    *field = today();
                }
            });
        }
        ui.add_space(4.0);
        let mut searched = false;
        crate::widgets::wrapped_row(ui, |ui| {
            let busy = tool.running.is_some();
            let search =
                egui::Button::new(egui::RichText::new(tr("Search")).strong()).min_size(egui::Vec2::new(90.0, 32.0));
            if ui.add_enabled(!busy, search).clicked() {
                start(tool, chart);
                searched = true;
            }
            if ui.button(tr("Set As Default")).clicked() {
                tool.default = tool.sel.clone();
            }
            if ui.button(tr("Reset")).clicked() {
                tool.sel = tool.default.clone();
            }
        });
        ui.separator();
        let count = |v: &[bool]| v.iter().filter(|b| **b).count();
        let sel = &mut tool.sel;
        section(ui, tr("Transiting"), count(&sel.transiting) + sel.eclipse as usize, searched, |ui| {
            planet_grid(ui, "tp_transiting", &mut sel.transiting, CHIRON);
            ui.checkbox(&mut sel.eclipse, tr("Eclipse"));
            ui.horizontal(|ui| {
                ui.label(tr("Orb (optional):"));
                ui.add(egui::TextEdit::singleline(&mut sel.orb).desired_width(40.0).hint_text("—"));
                ui.label("°");
            });
            let mut f: Vec<&mut bool> = sel.transiting.iter_mut().collect();
            f.push(&mut sel.eclipse);
            // Clear All empties the orb too.
            if ui.horizontal(|ui| all_none_buttons(ui, &mut f)).inner {
                sel.orb.clear();
            }
        });
        section(ui, tr("Aspects"), count(&sel.aspects), searched, |ui| {
            for (i, a) in Aspect::ALL.iter().enumerate() {
                ui.checkbox(&mut sel.aspects[i], tr(a.label()));
            }
            let mut f: Vec<&mut bool> = sel.aspects.iter_mut().collect();
            ui.horizontal(|ui| all_none_buttons(ui, &mut f));
        });
        section(ui, tr("To Natal"), count(&sel.to_natal), searched, |ui| {
            planet_grid(ui, "tp_natal", &mut sel.to_natal, NATAL_CHIRON);
            ui.horizontal(|ui| natal_point_boxes(ui, &mut sel.to_natal));
            let mut f: Vec<&mut bool> = sel.to_natal.iter_mut().collect();
            ui.horizontal(|ui| all_none_buttons(ui, &mut f));
        });
        section(ui, tr("To Transiting"), count(&sel.to_transiting), searched, |ui| {
            planet_grid(ui, "tp_to_transiting", &mut sel.to_transiting, CHIRON);
            let mut f: Vec<&mut bool> = sel.to_transiting.iter_mut().collect();
            ui.horizontal(|ui| all_none_buttons(ui, &mut f));
        });
        let events = [sel.rasi, sel.nakshatra, sel.retro_direct, sel.stationary, sel.lunations];
        section(ui, tr("Ingresses and events"), count(&events), searched, |ui| {
            ui.checkbox(&mut sel.rasi, tr("Rasi ingress"));
            ui.checkbox(&mut sel.nakshatra, tr("Nakshatra ingress"));
            ui.checkbox(&mut sel.retro_direct, tr("Retrograde/Direct"));
            ui.checkbox(&mut sel.stationary, tr("Stationary"));
            ui.checkbox(&mut sel.lunations, tr("Lunations (New and Full Moons)"));
            let mut f =
                vec![&mut sel.rasi, &mut sel.nakshatra, &mut sel.retro_direct, &mut sel.stationary, &mut sel.lunations];
            ui.horizontal(|ui| all_none_buttons(ui, &mut f));
        });
        ui.separator();
        results(ui, tool, true);
    });
}

fn form(ui: &mut egui::Ui, tool: &mut TransitTool, chart: &Chart) {
    // Period and actions on top.
    crate::widgets::wrapped_row(ui, |ui| {
        ui.label(tr("From:"));
        ui.add(egui::TextEdit::singleline(&mut tool.from).desired_width(125.0).hint_text("dd/mm/yyyy"));
        if ui.small_button(tr("Now")).clicked() {
            tool.from = today();
        }
        ui.add_space(12.0);
        ui.label(tr("Until:"));
        ui.add(egui::TextEdit::singleline(&mut tool.until).desired_width(125.0).hint_text("dd/mm/yyyy"));
        if ui.small_button(tr("Now")).clicked() {
            tool.until = today();
        }
        ui.add_space(16.0);
        let busy = tool.running.is_some();
        if ui.add_enabled(!busy, egui::Button::new(egui::RichText::new(tr("Search")).strong())).clicked() {
            start(tool, chart);
        }
        ui.add_space(16.0);
        if ui.button(tr("Set As Default")).on_hover_text(tr("Remember these choices (not the dates)")).clicked() {
            tool.default = tool.sel.clone();
        }
        if ui.button(tr("Reset")).on_hover_text(tr("Back to the default choices")).clicked() {
            tool.sel = tool.default.clone();
        }
        if ui.button(tr("Cancel")).clicked() {
            tool.open = false;
        }
    });
    ui.separator();
    ui.horizontal_top(|ui| {
        let sel = &mut tool.sel;
        // Transiting.
        ui.vertical(|ui| {
            planet_column(ui, tr("Transiting"), &mut sel.transiting, CHIRON);
            ui.checkbox(&mut sel.eclipse, tr("Eclipse"))
                .on_hover_text(tr("Solar and lunar eclipses. With natal targets and aspects ticked, only the eclipses aspecting them within the orb (1° if empty)"));
            ui.horizontal(|ui| {
                ui.label(tr("Orb:"));
                ui.add(egui::TextEdit::singleline(&mut sel.orb).desired_width(36.0).hint_text("—"));
                ui.label("°");
            })
            .response
            .on_hover_text(tr("Optional: also list when aspects come within and leave this orb (degrees)"));
            let mut f: Vec<&mut bool> = sel.transiting.iter_mut().collect();
            f.push(&mut sel.eclipse);
            // Clear All empties the orb too.
            if all_none(ui, &mut f) {
                sel.orb.clear();
            }
        });
        ui.label("→");
        // Aspects.
        ui.vertical(|ui| {
            ui.label(egui::RichText::new(tr("Aspects")).strong());
            for (i, a) in Aspect::ALL.iter().enumerate() {
                let r = ui.checkbox(&mut sel.aspects[i], tr(a.label()));
                if *a == Aspect::FullDrishti {
                    r.on_hover_text(tr("Graha drishti at exact angles, with the special aspects of Mars, Jupiter, Saturn and the nodes"));
                }
            }
            let mut f: Vec<&mut bool> = sel.aspects.iter_mut().collect();
            all_none(ui, &mut f);
        });
        ui.label("→");
        ui.vertical(|ui| {
            planet_column(ui, tr("To Natal"), &mut sel.to_natal, NATAL_CHIRON);
            natal_point_boxes(ui, &mut sel.to_natal);
            let mut f: Vec<&mut bool> = sel.to_natal.iter_mut().collect();
            all_none(ui, &mut f);
        });
        ui.vertical(|ui| {
            planet_column(ui, tr("To Transiting"), &mut sel.to_transiting, CHIRON);
            let mut f: Vec<&mut bool> = sel.to_transiting.iter_mut().collect();
            all_none(ui, &mut f);
        });
        // A line as tall as the columns: a separator would take all the
        // height offered, and the window is sized from this form's height.
        let line_x = ui.cursor().left() + ui.spacing().item_spacing.x / 2.0;
        ui.add_space(ui.spacing().item_spacing.x);
        // Ingresses and events.
        ui.vertical(|ui| {
            ui.label(egui::RichText::new(tr("Ingresses")).strong());
            ui.checkbox(&mut sel.rasi, "Rasi");
            ui.checkbox(&mut sel.nakshatra, "Nakshatra");
            ui.add_space(8.0);
            ui.checkbox(&mut sel.retro_direct, tr("Retrograde/Direct"));
            ui.checkbox(&mut sel.stationary, tr("Stationary")).on_hover_text(
                tr("Speed at or below Astrodienst's limits: Mercury 5′/day, Venus 3′, Mars 90″, Jupiter and Saturn 60″, Uranus 20″, Neptune and Pluto 10″; Chiron, not among them, 20″"),
            );
            ui.checkbox(&mut sel.lunations, tr("Lunations")).on_hover_text(tr("New Moons and Full Moons"));
            let mut f = vec![
                &mut sel.rasi,
                &mut sel.nakshatra,
                &mut sel.retro_direct,
                &mut sel.stationary,
                &mut sel.lunations,
            ];
            all_none(ui, &mut f);
        });
        let rows = ui.min_rect().y_range();
        ui.painter().vline(line_x, rows, ui.visuals().widgets.noninteractive.bg_stroke);
    });
}

fn start(tool: &mut TransitTool, chart: &Chart) {
    tool.error = None;
    let zone = Zone::of(chart);
    let (Some(from), Some(until)) = (zone.parse(&tool.from), zone.parse(&tool.until)) else {
        tool.error = Some(tr("Dates must be dd/mm/yyyy.").into());
        return;
    };
    if until <= from {
        tool.error = Some(tr("\"Until\" must be after \"From\".").into());
        return;
    }
    let orb = match tool.sel.orb.trim() {
        "" => 0.0,
        s => match s.replace(',', ".").parse::<f64>() {
            Ok(v) if (0.0..=30.0).contains(&v) => v,
            _ => {
                tool.error = Some(tr("Orb must be a number of degrees (or empty).").into());
                return;
            }
        },
    };
    let sel = &tool.sel;
    let pick = |t: &[bool; BODIES]| {
        let planets = Planet::ALL.into_iter().filter(|p| t[p.idx()]).map(Point::from);
        planets.chain(t[CHIRON].then_some(Point::Chiron)).collect::<Vec<_>>()
    };
    let no_natal = sel.to_natal[NATAL_CHIRON] && crate::descriptions::chiron_lon(chart).is_none();
    if no_natal || (sel.moving_chiron() && !has_chiron(chart.settings, from, until)) {
        // The rest of the list is still searched.
        tool.error = Some(tr("Chiron is left out where its position is not known (before 1800 or after 2400).").into());
    }
    let q = Query {
        transiting: pick(&sel.transiting),
        eclipses: sel.eclipse,
        aspects: Aspect::ALL.into_iter().enumerate().filter(|(i, _)| sel.aspects[*i]).map(|(_, a)| a).collect(),
        to_natal: natal_targets(&sel.to_natal, chart),
        to_transiting: pick(&sel.to_transiting),
        rasi_ingress: sel.rasi,
        nakshatra_ingress: sel.nakshatra,
        retro_direct: sel.retro_direct,
        stationary: sel.stationary,
        lunations: sel.lunations,
        orb,
        from,
        until,
    };
    let settings = chart.settings;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(search(settings, &q));
    });
    tool.running = Some(rx);
    tool.result.clear();
    tool.header.clear();
}

/// Charts for events copied from the Transit List (one per line such as
/// `17/02/2026 12:12 Solar Eclipse in Dhanishtha 04°42′ Aquarius`): the
/// event's local time in the zone of `place`'s birthplace (as the list
/// shows it), cast for that place and named after the event. Other lines
/// are ignored.
pub fn event_charts(text: &str, place: &Chart) -> Vec<jyotish::BirthData> {
    let zone = Zone::of(place);
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let date: Vec<&str> = parts.next()?.split('/').collect();
            let time: Vec<&str> = parts.next()?.split(':').collect();
            let name = parts.collect::<Vec<_>>().join(" ");
            let ([d, m, y], [h, mi]) = (date.as_slice(), time.as_slice()) else { return None };
            let (d, m, y): (u32, u32, i32) = (d.parse().ok()?, m.parse().ok()?, y.parse().ok()?);
            let (h, mi): (u32, u32) = (h.parse().ok()?, mi.parse().ok()?);
            if name.is_empty()
                || !(1..=12).contains(&m)
                || d == 0
                || d > jyotish::time::days_in_month(y, m)
                || h > 23
                || mi > 59
            {
                return None;
            }
            let local = jyotish::time::julday(y, m, d, h as f64 + mi as f64 / 60.0);
            // Two passes: the offset depends on the instant.
            let mut jd = local - zone.offset_at(local) / 24.0;
            jd = local - zone.offset_at(jd) / 24.0;
            let offset = zone.offset_at(jd);
            let mut b = place.birth.clone();
            b.name = name;
            b.datetime = DateTime { year: y, month: m, day: d, hour: h, minute: mi, second: 0.0 };
            // Keep the place's standard zone; the rest is daylight saving.
            b.dst_hours = offset - b.tz_hours;
            Some(b)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Preferences saved before Asc and Mc keep their planets, with Asc and
    /// Mc unticked; new ones round-trip.
    #[test]
    fn natal_targets_in_prefs() {
        let old = "111111111111;111100000;101010101010;000000000000;100000;2";
        let sel = Selection::from_pref(old).unwrap();
        assert_eq!(&sel.to_natal[..12], &[true, false].repeat(6)[..]);
        assert!(!sel.to_natal[12] && !sel.to_natal[13] && !sel.to_natal[NATAL_CHIRON]);
        assert!(sel.transiting[..12].iter().all(|b| *b) && !sel.moving_chiron());
        // Saved with Asc and Mc, before Chiron.
        let asc = Selection::from_pref("111111111111;111100000;10101010101010;000000000000;100000;2").unwrap();
        assert!(asc.to_natal[12] && !asc.to_natal[13] && !asc.to_natal[NATAL_CHIRON]);
        let mut sel = sel;
        sel.to_natal[12] = true;
        sel.to_natal[NATAL_CHIRON] = true;
        sel.transiting[CHIRON] = true;
        assert_eq!(Selection::from_pref(&sel.to_pref()), Some(sel));
    }

    /// Eclipses conjunct or opposing Blair's Ascendant within 5° (1980–2026):
    /// only those eclipses are listed, each with its aspect; with no natal
    /// target every eclipse is.
    #[test]
    fn eclipses_follow_the_criteria() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
        let blair = jyotish::fileio::load(&dir.join("TonyBlair.jhd")).unwrap();
        let chart = Chart::compute(&blair, jyotish::Settings::default()).unwrap();
        let mut q = Query {
            eclipses: true,
            aspects: vec![Aspect::Conjunct, Aspect::Opposition],
            to_natal: vec![("Ascendant".into(), chart.lagna)],
            orb: 5.0,
            from: jyotish::time::julday(1980, 1, 1, 0.0),
            until: jyotish::time::julday(2026, 1, 1, 0.0),
            ..Default::default()
        };
        let events = search(chart.settings, &q);
        let eclipses: Vec<&Event> = events.iter().filter(|e| e.text.contains(" in ")).collect();
        let hits: Vec<&Event> = events.iter().filter(|e| e.text.contains("natal Ascendant")).collect();
        for e in &events {
            eprintln!("{:.3} {}", e.jd_ut, e.text);
        }
        assert!(!eclipses.is_empty());
        assert_eq!(eclipses.len() + hits.len(), events.len());
        // Each listed eclipse has its aspect line, within 5°.
        for e in &eclipses {
            assert!(hits.iter().any(|h| h.jd_ut == e.jd_ut), "{}", e.text);
        }
        for h in &hits {
            let orb: f64 = h.text.split("(orb ").nth(1).unwrap().split('°').next().unwrap().parse().unwrap();
            assert!(orb <= 5.0, "{}", h.text);
        }
        q.to_natal.clear();
        let all = search(chart.settings, &q);
        assert!(all.len() > 2 * eclipses.len(), "{} of {}", eclipses.len(), all.len());
    }

    /// The transiting Moon conjunct Blair's natal Ascendant and Midheaven, in
    /// two months.
    #[test]
    fn moon_to_natal_points() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
        let blair = jyotish::fileio::load(&dir.join("TonyBlair.jhd")).unwrap();
        let chart = Chart::compute(&blair, jyotish::Settings::default()).unwrap();
        let mut ticks = [false; NATAL_TARGETS];
        ticks[12] = true;
        ticks[13] = true;
        let targets = natal_targets(&ticks, &chart);
        assert_eq!(targets, vec![("Ascendant".to_string(), chart.lagna), ("Midheaven".to_string(), chart.mc)]);
        let q = Query {
            transiting: vec![Planet::Moon.into()],
            aspects: vec![Aspect::Conjunct],
            to_natal: targets,
            from: jyotish::time::julday(2026, 1, 1, 0.0),
            until: jyotish::time::julday(2026, 3, 1, 0.0),
            ..Default::default()
        };
        let events = search(chart.settings, &q);
        let texts: Vec<&str> = events.iter().map(|e| e.text.as_str()).collect();
        eprintln!("{texts:?}");
        assert!(texts.iter().any(|t| t.contains("natal Ascendant")));
        assert!(texts.iter().any(|t| t.contains("natal Midheaven")));
    }

    /// Chiron as a transiting body and as a natal and a transiting target:
    /// every exact aspect is one by the positions at that moment; it casts
    /// no graha drishti; outside its years only it is left out.
    #[test]
    fn chiron_in_the_list() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
        let blair = jyotish::fileio::load(&dir.join("TonyBlair.jhd")).unwrap();
        let chart = Chart::compute(&blair, jyotish::Settings::default()).unwrap();
        let mut ticks = [false; NATAL_TARGETS];
        ticks[NATAL_CHIRON] = true;
        let natal = natal_targets(&ticks, &chart);
        assert_eq!(natal, vec![("Chiron".to_string(), chart.settings.chiron(chart.jd_ut).unwrap().longitude)]);
        let jan = |y| jyotish::time::julday(y, 1, 1, 0.0);
        let mut q = Query {
            transiting: vec![Planet::Jupiter.into(), Point::Chiron],
            aspects: Aspect::ALL.to_vec(),
            to_natal: natal,
            to_transiting: vec![Planet::Sun.into(), Point::Chiron],
            rasi_ingress: true,
            nakshatra_ingress: true,
            retro_direct: true,
            stationary: true,
            from: jan(2026),
            until: jan(2028),
            ..Default::default()
        };
        let events = search(chart.settings, &q);
        let has = |s: &str| events.iter().filter(|e| e.text.contains(s)).count();
        for e in &events {
            eprintln!("{:.3} {}", e.jd_ut, e.text);
        }
        assert_eq!(has("Chiron full drishti"), 0);
        assert!(
            has("full drishti (7th) Chiron") + has("full drishti (5th) Chiron") + has("full drishti (9th) Chiron") > 0
        );
        // It meets the Sun once a year, and turns retrograde and direct once.
        assert_eq!(has("Chiron conjunct Sun exact"), 2);
        assert_eq!((has("Chiron retro"), has("Chiron direct")), (2, 2));
        // (The first station, on 2 January 2026, began before the period.)
        assert_eq!((has("Chiron stationary begins"), has("Chiron stationary ends")), (3, 4));
        for e in events.iter().filter(|e| e.text.starts_with("Chiron conjunct Sun exact")) {
            let s = chart.settings;
            let (a, b) = (s.chiron(e.jd_ut).unwrap(), s.planet(e.jd_ut, Planet::Sun).unwrap());
            assert!((a.longitude - b.longitude).abs() < 1e-6, "{}", e.text);
        }
        for e in events.iter().filter(|e| e.text.starts_with("Chiron retro") || e.text.starts_with("Chiron direct")) {
            assert!(chart.settings.chiron(e.jd_ut).unwrap().speed.abs() < 1e-6, "{}", e.text);
        }
        // 1700: Jupiter's events only.
        (q.from, q.until) = (jan(1700), jan(1701));
        let old = search(chart.settings, &q);
        assert!(!old.is_empty() && old.iter().all(|e| e.text.starts_with("Jupiter")));
        assert!(!old.iter().any(|e| e.text.contains("Chiron") && !e.text.contains("natal Chiron")));
    }

    /// Events copied from the list become charts at the chart's place, in
    /// its zone with the daylight saving in force then.
    #[test]
    fn events_from_the_list() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
        let blair = jyotish::fileio::load(&dir.join("TonyBlair.jhd")).unwrap();
        let chart = Chart::compute(&blair, jyotish::Settings::default()).unwrap();
        let text = "53 events · times in Europe/London (chart place)\n\
                    17/02/2026 12:12 Solar Eclipse in Dhanishtha 04°42′ Aquarius\n\
                    03/07/2026 10:03 Full Moon in Ardra 18°48′39″ Gemini\n\
                    not an event\n";
        let charts = event_charts(text, &chart);
        assert_eq!(charts.len(), 2);
        assert_eq!(charts[0].name, "Solar Eclipse in Dhanishtha 04°42′ Aquarius");
        assert_eq!((charts[0].datetime.day, charts[0].datetime.hour, charts[0].datetime.minute), (17, 12, 12));
        assert_eq!(charts[0].utc_offset(), 0.0); // GMT in February
        assert_eq!(charts[1].utc_offset(), 1.0); // BST in July
        assert_eq!((charts[1].latitude, charts[1].city.as_str()), (blair.latitude, blair.city.as_str()));
        // The eclipse chart has the Moon where the list put the eclipse (the
        // Moon's position at its maximum, 12:12 UT): within the minute.
        let eclipse = Chart::compute(&charts[0], jyotish::Settings::default()).unwrap();
        let moon = eclipse.pos(jyotish::Planet::Moon).lon;
        assert!((moon - (300.0 + 4.0 + 42.0 / 60.0)).abs() < 1.0 / 60.0, "Moon at {moon}");
    }
}
