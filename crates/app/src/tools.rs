//! Tool windows: Ashtakavarga, Shadbala, Vimsopaka, Time Change, Sign Change
//! and Planet Return.

use crate::i18n::tr;
use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use jyotish::ashtakavarga::Ashtakavarga;
use jyotish::chart::Body;
use jyotish::ephemeris::NodeType;
use jyotish::shadbala::Shadbala;
use jyotish::transit::{Returns, SignStay};
use jyotish::{varga, Chart, Planet, Rasi};

use crate::chart_view::{cell_of, Layout};
use crate::theme;

pub struct AshtakavargaTool {
    pub open: bool,
    pub varga: u32,
    /// The window's Natal / TP / Varshaphala choice (a phone's section
    /// follows its screen instead).
    pub chart: AnnualPicker,
}

impl Default for AshtakavargaTool {
    fn default() -> Self {
        AshtakavargaTool { open: false, varga: 1, chart: Default::default() }
    }
}

/// The Shadbala or Bhava Bala window: the natal, Tithi Pravesha or
/// Varshaphala chart's.
#[derive(Default)]
pub struct ShadbalaTool {
    pub open: bool,
    pub chart: AnnualPicker,
    /// Shadbala of the chart last shown.
    cache: Option<(ChartKey, [Shadbala; 7])>,
}

impl ShadbalaTool {
    fn shadbala(&mut self, chart: &Chart) -> [Shadbala; 7] {
        let key = chart_key(chart);
        let sb = match self.cache {
            Some((k, sb)) if k == key => sb,
            _ => jyotish::shadbala::shadbala(chart),
        };
        self.cache = Some((key, sb));
        sb
    }
}

/// The Vimsopaka Bala window: the natal, Tithi Pravesha or Varshaphala chart's.
#[derive(Default)]
pub struct VimsopakaTool {
    pub open: bool,
    pub chart: AnnualPicker,
}

/// What a chart is computed from: its moment, place and time zone, and settings.
type ChartKey = ([u64; 4], jyotish::Settings);

fn chart_key(chart: &Chart) -> ChartKey {
    let b = &chart.birth;
    ([chart.jd_ut, b.latitude, b.longitude, b.utc_offset()].map(f64::to_bits), chart.settings)
}

/// The bindus of one ashtakavarga chart, by sign.
pub(crate) struct Bindus {
    values: [u8; 12],
    label: &'static str,
    color: Color32,
    /// The sign its planet (or the lagna) is in.
    position: Option<Rasi>,
}

/// The charts of an ashtakavarga: SAV, the lagna's and the seven planets'.
pub(crate) fn bindu_charts(av: &Ashtakavarga, rasi_of: impl Fn(Body) -> Rasi) -> Vec<Bindus> {
    let pal = theme::pal();
    let lagna = Some(rasi_of(Body::Lagna));
    let mut charts = vec![
        Bindus { values: av.sav, label: "SAV", color: pal.text, position: None },
        Bindus { values: av.lagna_bav, label: "As", color: pal.lagna, position: lagna },
    ];
    charts.extend(Planet::SEVEN.map(|p| Bindus {
        values: av.bav[p.idx()],
        label: p.abbr(),
        color: theme::planet_color(p),
        position: Some(rasi_of(Body::Planet(p))),
    }));
    charts
}

/// The line above the charts in the North Indian layout.
pub(crate) fn north_bindus_note(lagna: Rasi, n: u32) -> String {
    trf!("Bhinna ashtakavarga (BAV) with reference to {sign}. Positions in {chart} are highlighted; totals beside the names.", sign = tr(lagna.name()), chart = varga::short_name(n).replace('D', "D-"))
}

/// One chart of bindus in the South or North Indian layout.
pub(crate) fn draw_bindus(ui: &egui::Ui, rect: Rect, b: &Bindus, layout: Layout, lagna: Rasi) {
    match layout {
        Layout::South => south_bindus(ui, rect, b),
        Layout::North => north_bindus(ui, rect, b, lagna),
    }
}

/// Bindus by house from `lagna` (the 1st first).
fn by_house(values: &[u8; 12], lagna: Rasi) -> [u8; 12] {
    std::array::from_fn(|h| values[lagna.nth(h as i32 + 1).idx()])
}

/// A North Indian chart of bindus, the lagna's house at the top; its name and
/// total above it. As in JH, the SAV has the lagna's sign number.
fn north_bindus(ui: &egui::Ui, rect: Rect, b: &Bindus, lagna: Rasi) {
    use crate::chart_view::{north_house, north_inner_corner};
    let pal = theme::pal();
    let p = ui.painter_at(rect.expand(1.0));
    let title_h = rect.height() * 0.14;
    let side = rect.height() - title_h;
    let area = Rect::from_min_size(Pos2::new(rect.center().x - side / 2.0, rect.top() + title_h), Vec2::splat(side));
    let at = |q: Pos2| area.min + q.to_vec2() * side;
    let mid = area.min.y - title_h / 2.0;
    p.text(Pos2::new(area.center().x, mid), Align2::CENTER_CENTER, b.label, theme::serif(title_h * 0.85), b.color);
    let total: u32 = b.values.iter().map(|&v| v as u32).sum();
    p.text(
        Pos2::new(area.right(), mid),
        Align2::RIGHT_CENTER,
        total.to_string(),
        theme::serif(title_h * 0.6),
        pal.arudha,
    );

    p.rect_filled(area, 0.0, pal.panel_bg);
    let house = |h: i32| north_house(h).into_iter().map(at).collect::<Vec<_>>();
    if let Some(r) = b.position {
        p.add(egui::Shape::convex_polygon(house(lagna.count_to(r)), pal.highlight, Stroke::NONE));
    }
    let stroke = Stroke::new(1.0, pal.grid);
    p.rect_stroke(area, 0.0, stroke, StrokeKind::Inside);
    p.line_segment([area.left_top(), area.right_bottom()], stroke);
    p.line_segment([area.right_top(), area.left_bottom()], stroke);
    let diamond = vec![area.center_top(), area.right_center(), area.center_bottom(), area.left_center()];
    p.add(egui::Shape::closed_line(diamond, stroke));

    for (h, v) in (1..).zip(by_house(&b.values, lagna)) {
        let pts = house(h);
        let centre = pts.iter().fold(Vec2::ZERO, |a, q| a + q.to_vec2()) / pts.len() as f32;
        p.text(centre.to_pos2(), Align2::CENTER_CENTER, v.to_string(), theme::serif(side * 0.105), pal.text);
    }
    if b.position.is_none() {
        let corner = house(1)[north_inner_corner(1)];
        let number = (lagna.0 + 1).to_string();
        let size = side * 0.075;
        p.text(corner - Vec2::new(0.0, size * 0.95), Align2::CENTER_CENTER, number, theme::serif(size), pal.lagna);
    }
}

/// A South Indian grid of bindus with its name and total in the middle.
fn south_bindus(ui: &egui::Ui, rect: Rect, b: &Bindus) {
    let Bindus { values, label, color, position } = *b;
    let p = ui.painter_at(rect.expand(1.0));
    let cell = rect.width() / 4.0;
    let stroke = Stroke::new(1.0, theme::pal().grid);
    let font = theme::serif(cell * 0.5);
    for r in Rasi::ALL {
        let (row, col) = cell_of(r);
        let cr = Rect::from_min_size(rect.min + Vec2::new(col as f32 * cell, row as f32 * cell), Vec2::splat(cell));
        let fill = if position == Some(r) { theme::pal().highlight } else { theme::pal().panel_bg };
        p.rect_filled(cr, 0.0, fill);
        p.rect_stroke(cr, 0.0, stroke, StrokeKind::Inside);
        p.text(cr.center(), Align2::CENTER_CENTER, values[r.idx()].to_string(), font.clone(), theme::pal().text);
    }
    let centre = Rect::from_min_size(rect.min + Vec2::splat(cell), Vec2::splat(cell * 2.0));
    p.rect_filled(centre, 0.0, theme::pal().panel_bg);
    p.rect_stroke(centre, 0.0, stroke, StrokeKind::Inside);
    p.text(centre.center(), Align2::CENTER_CENTER, label, theme::serif(cell * 0.55), color);
    let total: u32 = values.iter().map(|&v| v as u32).sum();
    p.text(
        centre.center_bottom() - Vec2::new(0.0, cell * 0.12),
        Align2::CENTER_BOTTOM,
        total.to_string(),
        theme::serif(cell * 0.3),
        theme::pal().arudha,
    );
}

/// `tp_year` and `varsha_year` are the tab's, used until a year is chosen here.
pub fn ashtakavarga_window(
    ctx: &egui::Context,
    tool: &mut AshtakavargaTool,
    natal: &Chart,
    tp_year: i32,
    varsha_year: i32,
    layout: Layout,
) {
    let mut open = tool.open;
    crate::widgets::window(ctx, "Ashtakavarga").open(&mut open).default_size([620.0, 720.0]).resizable(true).show(
        ctx,
        |ui| {
            if let Some((chart, _)) = tool.chart.ui(ui, natal, tp_year, varsha_year) {
                ashtakavarga_contents(ui, tool, &chart, layout);
            }
        },
    );
    tool.open = open;
}

/// The Ashtakavarga grids (window and phone section).
pub fn ashtakavarga_contents(ui: &mut egui::Ui, tool: &mut AshtakavargaTool, chart: &Chart, layout: Layout) {
    let n = tool.varga;
    crate::widgets::row(ui, |ui| {
        ui.label(tr("Divisional chart"));
        egui::ComboBox::from_id_salt("av_varga")
            .selected_text(if n == 1 {
                "D-1 Rasi".to_string()
            } else {
                format!("{} {}", varga::short_name(n).replace('D', "D-"), varga::varga_name(n))
            })
            .show_ui(ui, |ui| {
                for v in varga::VARGAS {
                    let name =
                        if v == 1 { "D-1 Rasi".to_string() } else { varga::varga_title(v).replacen('D', "D-", 1) };
                    ui.selectable_value(&mut tool.varga, v, name);
                }
            });
    });
    let rasi_of = |b: Body| chart.varga_rasi(b, n);
    let lagna = rasi_of(Body::Lagna);
    let av = Ashtakavarga::compute(|p| rasi_of(Body::Planet(p)), lagna);
    let note = match layout {
        Layout::South => trf!("Bhinna ashtakavarga (BAV) with reference to {sign}. Positions in {chart} are highlighted; totals in the center.", sign = tr(lagna.name()), chart = varga::short_name(n).replace('D', "D-")),
        Layout::North => north_bindus_note(lagna, n),
    };
    ui.label(note);
    ui.add_space(6.0);

    let grids = bindu_charts(&av, rasi_of);
    let gap = 14.0;
    let avail = ui.available_size();
    let size = ((avail.x - 2.0 * gap) / 3.0).min((avail.y - 2.0 * gap) / 3.0).max(90.0);
    let (area, _) = ui.allocate_exact_size(Vec2::new(size * 3.0 + gap * 2.0, size * 3.0 + gap * 2.0), Sense::hover());
    for (i, bindus) in grids.iter().enumerate() {
        let (row, col) = (i / 3, i % 3);
        let r = Rect::from_min_size(area.min + Vec2::new(col as f32, row as f32) * (size + gap), Vec2::splat(size));
        draw_bindus(ui, r, bindus, layout, lagna);
    }
}

/// `tp_year` and `varsha_year` are the tab's, used until a year is chosen here.
/// Returns true when "Consider Yuddha" (`yuddha`) was changed.
pub fn shadbala_window(
    ctx: &egui::Context,
    tool: &mut ShadbalaTool,
    natal: &Chart,
    tp_year: i32,
    varsha_year: i32,
    yuddha: &mut bool,
) -> bool {
    let mut open = tool.open;
    let changed = crate::widgets::window(ctx, "Shadbala")
        .open(&mut open)
        .resizable(true)
        .default_size([760.0, 860.0])
        .show(ctx, |ui| {
            let Some((chart, _)) = tool.chart.ui(ui, natal, tp_year, varsha_year) else { return false };
            let sb = tool.shadbala(&chart);
            shadbala_contents(ui, &sb, yuddha)
        })
        .and_then(|r| r.inner)
        .unwrap_or(false);
    tool.open = open;
    changed
}

/// The Shadbala table's rows: name, whether it is a total (shown strong),
/// and the value for each of the seven planets.
pub fn shadbala_rows(sb: &[Shadbala; 7]) -> Vec<(&'static str, bool, [String; 7])> {
    type Getter = fn(&Shadbala) -> f64;
    let rows: [(&str, Getter, bool); 28] = [
        (tr("Uchcha (exaltation)"), |s| s.uchcha, false),
        (tr("Saptavargaja"), |s| s.saptavargaja, false),
        (tr("Ojayugma (odd/even)"), |s| s.ojayugma, false),
        ("Kendra", |s| s.kendra, false),
        ("Drekkana", |s| s.drekkana, false),
        ("Sthana bala", |s| s.sthana(), true),
        ("Dig bala", |s| s.dig, true),
        (tr("Nathonnatha (day/night)"), |s| s.nathonnatha, false),
        ("Paksha", |s| s.paksha, false),
        ("Tribhaga", |s| s.tribhaga, false),
        (tr("Abda (year)"), |s| s.abda, false),
        (tr("Masa (month)"), |s| s.masa, false),
        (tr("Vara (weekday)"), |s| s.vara, false),
        ("Hora", |s| s.hora, false),
        ("Ayana", |s| s.ayana, false),
        (tr("Yuddha (war)"), |s| s.yuddha, false),
        ("Kala bala", |s| s.kala(), true),
        ("Chesta bala", |s| s.chesta, true),
        ("Naisargika bala", |s| s.naisargika, true),
        ("Drik bala", |s| s.drik, true),
        (tr("Total (virupas)"), |s| s.total(), true),
        (tr("Total (rupas)"), |s| s.rupas(), true),
        (tr("Required (rupas)"), |_| f64::NAN, false),
        (tr("% Strength"), |_| f64::NAN, true),
        ("Ishta phala", |s| s.ishta_phala(), false),
        ("Kashta phala", |s| s.kashta_phala(), false),
        (tr("Ratio"), |_| f64::NAN, true),
        (tr("Rank"), |_| f64::NAN, false),
    ];
    let ratios: Vec<f64> = sb.iter().map(Shadbala::ratio).collect();
    let mut order: Vec<usize> = (0..7).collect();
    order.sort_by(|&a, &b| ratios[b].partial_cmp(&ratios[a]).unwrap_or(std::cmp::Ordering::Equal));
    rows.iter()
        .map(|(name, get, strong)| {
            let values = std::array::from_fn(|i| match *name {
                n if n == tr("Required (rupas)") => format!("{:.2}", sb[i].required()),
                n if n == tr("Ratio") => format!("{:.2}", ratios[i]),
                n if n == tr("% Strength") => format!("{:.2}", ratios[i] * 100.0),
                n if n == tr("Rank") => format!("{}", order.iter().position(|&j| j == i).unwrap_or(0) + 1),
                _ => format!("{:.2}", get(&sb[i])),
            });
            (*name, *strong, values)
        })
        .collect()
}

/// The line above the Shadbala table: the units and the method.
pub fn shadbala_note(sb: &[Shadbala; 7]) -> &'static str {
    if sb[0].method2 {
        let war = sb.iter().any(|s| s.yuddha != 0.0);
        match (war, sb[0].yuddha_counted()) {
            (true, true) => {
                tr("Virupas (60 virupas = 1 rupa), method 2 (Settings), following BPHS. Yuddha bala is added to the totals.")
            }
            (true, false) => {
                tr("Virupas (60 virupas = 1 rupa), method 2 (Settings), following BPHS. Yuddha bala is shown but not added.")
            }
            _ => tr("Virupas (60 virupas = 1 rupa), method 2 (Settings), following BPHS."),
        }
    } else {
        tr("Virupas (60 virupas = 1 rupa), following BPHS / B.V. Raman's Graha and Bhava Balas.")
    }
}

/// The Shadbala table (window and phone section). With method 2 and a
/// planetary war in the chart, a checkbox for `yuddha`
/// ([`jyotish::Settings::shadbala2_yuddha`]); returns true when it was changed.
pub fn shadbala_contents(ui: &mut egui::Ui, sb: &[Shadbala; 7], yuddha: &mut bool) -> bool {
    ui.label(shadbala_note(sb));
    let changed = sb[0].method2
        && sb.iter().any(|s| s.yuddha != 0.0)
        && ui
            .checkbox(yuddha, tr("Consider Yuddha"))
            .on_hover_text(tr("Add the planetary war's gain and loss to Kala bala and the totals"))
            .changed();
    ui.add_space(4.0);
    let rows = shadbala_rows(sb);
    egui::ScrollArea::vertical().show(ui, |ui| {
        egui::Grid::new("shadbala_grid").striped(true).spacing([18.0, 4.0]).show(ui, |ui| {
            ui.label("");
            for p in Planet::SEVEN {
                ui.label(egui::RichText::new(p.abbr()).color(theme::planet_color(p)).strong());
            }
            ui.end_row();
            for (name, strong, values) in &rows {
                let text = |s: &str| if *strong { egui::RichText::new(s).strong() } else { egui::RichText::new(s) };
                ui.label(text(name));
                for v in values {
                    ui.label(text(v));
                }
                ui.end_row();
            }
        });
    });
    changed
}

/// `tp_year` and `varsha_year` are the tab's, used until a year is chosen here.
pub fn bhavabala_window(ctx: &egui::Context, tool: &mut ShadbalaTool, natal: &Chart, tp_year: i32, varsha_year: i32) {
    let mut open = tool.open;
    crate::widgets::window(ctx, "Bhava Bala").open(&mut open).resizable(true).default_width(860.0).show(ctx, |ui| {
        if let Some((chart, _)) = tool.chart.ui(ui, natal, tp_year, varsha_year) {
            let sb = tool.shadbala(&chart);
            bhavabala_contents(ui, &chart, &sb);
        }
    });
    tool.open = open;
}

/// The Bhava Bala table's rows: name, whether it is shown strong, and the
/// value for each house.
pub fn bhavabala_rows(chart: &Chart, sb: &[Shadbala; 7]) -> Vec<(&'static str, bool, [String; 12])> {
    let houses = jyotish::bhavabala::bhava_bala(chart, sb);
    let row = |f: &dyn Fn(&jyotish::bhavabala::BhavaBala) -> String| std::array::from_fn(|h| f(&houses[h]));
    // "-0.0" reads as an error.
    let tenths = |v: f64| format!("{:.1}", (v * 10.0).round() / 10.0 + 0.0);
    vec![
        ("Rashi", true, row(&|b| b.rasi.abbr().into())),
        (tr("From lord"), false, row(&|b| tenths(b.lord))),
        ("Dig bala", false, row(&|b| format!("{:.0}", b.dig))),
        ("Drishti", false, row(&|b| tenths(b.drishti))),
        (tr("Planets in"), false, row(&|b| format!("{:.0}", b.planets + 0.0))),
        (tr("Day-Night"), false, row(&|b| format!("{:.0}", b.day_night))),
        (tr("Bhava Bala Total"), true, row(&|b| tenths(b.total()))),
        // 1 = the strongest house.
        (tr("Rank"), true, row(&|b| (1 + houses.iter().filter(|o| o.total() > b.total()).count()).to_string())),
    ]
}

/// The line above the Bhava Bala table.
pub fn bhavabala_note(sb: &[Shadbala; 7]) -> &'static str {
    if sb[0].method2 {
        tr("Virupas, houses counted from the lagna's sign. \"From lord\" is its total Shadbala (method 2, Settings). Rank 1 is the strongest house.")
    } else {
        tr("Virupas, houses counted from the lagna's sign. \"From lord\" is its total Shadbala (method 1, Settings). Rank 1 is the strongest house.")
    }
}

/// The Bhava Bala table (window and phone section).
pub fn bhavabala_contents(ui: &mut egui::Ui, chart: &Chart, sb: &[Shadbala; 7]) {
    ui.label(bhavabala_note(sb));
    ui.add_space(4.0);
    let rows = bhavabala_rows(chart, sb);
    let text = |s: &str, strong: bool| if strong { egui::RichText::new(s).strong() } else { egui::RichText::new(s) };
    egui::Grid::new("bhavabala_grid").striped(true).spacing([14.0, 6.0]).show(ui, |ui| {
        ui.label("");
        for h in 1..=12 {
            ui.label(text(crate::chart_view::house_ordinal(h), true));
        }
        ui.end_row();
        for (name, strong, values) in &rows {
            ui.label(text(name, *strong));
            for v in values {
                ui.label(text(v, *strong));
            }
            ui.end_row();
        }
    });
}

/// Vimsopaka bala of the nine grahas in all four varga groups, laid out like
/// Jagannatha Hora's table: value out of 20 and percentage. `tp_year` and
/// `varsha_year` are the tab's, used until a year is chosen here.
pub fn vimsopaka_window(ctx: &egui::Context, tool: &mut VimsopakaTool, natal: &Chart, tp_year: i32, varsha_year: i32) {
    let mut open = tool.open;
    crate::widgets::window(ctx, "Vimsopaka Bala").open(&mut open).resizable(true).default_width(720.0).show(
        ctx,
        |ui| {
            if let Some((chart, _)) = tool.chart.ui(ui, natal, tp_year, varsha_year) {
                vimsopaka_contents(ui, &chart);
            }
        },
    );
    tool.open = open;
}

/// The Vimsopaka table (window and phone section).
pub fn vimsopaka_contents(ui: &mut egui::Ui, chart: &Chart) {
    use jyotish::vimsopaka::{vimsopaka, VargaGroup};
    const GROUPS: [(VargaGroup, &str); 4] = [
        (VargaGroup::Dasavarga, "Dasa Varga (10)"),
        (VargaGroup::Shodasavarga, "Shodasa Varga (16)"),
        (VargaGroup::Saptavarga, "Sapta Varga (7)"),
        (VargaGroup::Shadvarga, "Shad Varga (6)"),
    ];
    ui.label(tr("Strength out of 20 from the planet's dignity in each group of divisional charts."));
    ui.add_space(4.0);
    egui::Grid::new("vimsopaka_grid").striped(true).spacing([28.0, 6.0]).show(ui, |ui| {
        ui.label(egui::RichText::new(tr("Planet")).strong());
        for (_, name) in GROUPS {
            ui.label(egui::RichText::new(name).strong());
        }
        ui.end_row();
        for p in Planet::GRAHAS {
            ui.label(egui::RichText::new(tr(p.name())).color(theme::planet_color(p)));
            for (g, _) in GROUPS {
                let v = vimsopaka(chart, p, g);
                ui.label(format!("{}  ({}%)", round_half_up(v, 2), round_half_up(v * 5.0, 2)));
            }
            ui.end_row();
        }
    });
    ui.add_space(4.0);
    ui.small(tr(
        "Own sign 20; otherwise by compound relationship with the sign lord within each varga (18/15/10/7/5).",
    ));
}

/// Format with `decimals` places like Jagannatha Hora (Windows C runtime):
/// round the stored binary value, exact ties away from zero (Rust's formatting
/// sends exact ties such as 11.125 to even). Values that sit exactly on a
/// .xx5 boundary can still differ from JH by one in the last digit, because
/// which side of the tie a value lands on depends on JH's own arithmetic.
pub fn round_half_up(v: f64, decimals: usize) -> String {
    // Rust prints the exact decimal expansion of the binary value when asked
    // for enough digits; round that string.
    let exact = format!("{:.40}", v.abs());
    let (int, frac) = exact.split_once('.').unwrap_or((&exact, ""));
    let kept = &frac[..decimals];
    let rest = &frac[decimals..];
    let round_up = rest.as_bytes().first().is_some_and(|&d| d >= b'5');
    let mut digits: Vec<u8> = format!("{int}{kept}").into_bytes();
    if round_up {
        let mut i = digits.len();
        loop {
            if i == 0 {
                digits.insert(0, b'1');
                break;
            }
            i -= 1;
            if digits[i] == b'9' {
                digits[i] = b'0';
            } else {
                digits[i] += 1;
                break;
            }
        }
    }
    let s = String::from_utf8(digits).unwrap_or_default();
    let (i, f) = s.split_at(s.len() - decimals);
    let i = if i.is_empty() { "0" } else { i };
    let sign = if v < 0.0 && s.bytes().any(|b| b != b'0') { "-" } else { "" };
    if decimals == 0 {
        format!("{sign}{i}")
    } else {
        format!("{sign}{i}.{f}")
    }
}

/// State of the Time Change tool: step sizes per unit and the unit used by the
/// Shift+←/→ shortcut.
pub struct TimeTool {
    pub open: bool,
    /// Step size per unit (Second … Year), as typed by the user.
    pub amounts: [String; 6],
    pub shortcut: jyotish::time::TimeUnit,
}

impl Default for TimeTool {
    fn default() -> Self {
        TimeTool {
            open: false,
            amounts: ["10", "10", "1", "1", "1", "1"].map(String::from),
            shortcut: jyotish::time::TimeUnit::Second,
        }
    }
}

// i18n: translated in `unit_name`.
const UNITS: [[&str; 2]; 6] = [
    ["second", "seconds"],
    ["minute", "minutes"],
    ["hour", "hours"],
    ["day", "days"],
    ["month", "months"],
    ["year", "years"],
];

/// "day" or, for `n` other than 1, "days", in the language in use.
fn unit_name(unit: jyotish::time::TimeUnit, n: i64) -> &'static str {
    let i = jyotish::time::TimeUnit::ALL.iter().position(|u| *u == unit).unwrap_or(0);
    tr(UNITS[i][(n != 1) as usize])
}

impl TimeTool {
    /// The step size for a unit (at least 1).
    pub fn amount(&self, unit: jyotish::time::TimeUnit) -> i64 {
        let i = jyotish::time::TimeUnit::ALL.iter().position(|u| *u == unit).unwrap_or(0);
        self.amounts[i].trim().parse::<i64>().ok().filter(|v| *v > 0).unwrap_or(1)
    }

    /// Short description of what the keyboard shortcut does.
    pub fn shortcut_text(&self) -> String {
        let n = self.amount(self.shortcut);
        let unit = unit_name(self.shortcut, n);
        trf!("Shift+← / Shift+→ step by {n} {unit}", n = n, unit = unit)
    }
}

/// The Time Change window. Returns a requested step (unit, signed amount).
pub fn time_window(
    ctx: &egui::Context,
    tool: &mut TimeTool,
    current: Option<&jyotish::BirthData>,
    outer: Option<(&mut bool, &str, &str)>,
) -> (Option<(jyotish::time::TimeUnit, i64)>, bool) {
    use crate::widgets::{step_button, HeaderButton};
    use jyotish::time::TimeUnit;
    let mut request = None;
    let mut changed = false;
    let mut open = tool.open;
    crate::widgets::window(ctx, "Time Change").open(&mut open).resizable(false).show(ctx, |ui| {
        // A bi-wheel (Western page): which of its charts the steps move.
        if let Some((on, inner, outer)) = outer {
            ui.horizontal(|ui| {
                ui.label(tr("Change:"));
                changed |= ui.selectable_value(on, false, trf!("Inner · {inner}", inner = inner)).changed();
                changed |= ui.selectable_value(on, true, trf!("Outer · {outer}", outer = outer)).changed();
            });
            ui.add_space(4.0);
        }
        match current {
            Some(b) => {
                ui.label(
                    egui::RichText::new(format!("{}  {}", b.datetime.fmt_dmy_weekday(), b.datetime.fmt_hms()))
                        .strong()
                        .size(20.0),
                );
                ui.weak(tr("Alter birth time by steps."));
            }
            None => {
                ui.weak(tr("No chart open"));
            }
        }
        ui.add_space(6.0);
        egui::Grid::new("time_change").num_columns(4).spacing([10.0, 8.0]).show(ui, |ui| {
            for (i, unit) in TimeUnit::ALL.iter().copied().enumerate() {
                let selected = tool.shortcut == unit;
                let text = egui::RichText::new(tr(unit.name())).size(18.0);
                let text = if selected { text.strong().color(theme::pal().text) } else { text };
                let label = egui::Button::selectable(selected, text).min_size(egui::vec2(90.0, 24.0));
                if ui.add(label).on_hover_text(tr("Click to use this unit for stepping the time")).clicked() {
                    tool.shortcut = unit;
                }
                let edit = egui::TextEdit::singleline(&mut tool.amounts[i]).desired_width(70.0).char_limit(7);
                let edit = ui.add(edit);
                if edit.changed() {
                    tool.amounts[i].retain(|c| c.is_ascii_digit());
                }
                if edit.lost_focus() && tool.amounts[i].trim().parse::<i64>().map_or(true, |v| v < 1) {
                    tool.amounts[i] = "1".into();
                }
                let n = tool.amount(unit);
                let enabled = current.is_some();
                ui.add_enabled_ui(enabled, |ui| {
                    if step_button(ui, HeaderButton::Minus)
                        .on_hover_text(trf!("Back {n} {unit}", n = n, unit = unit_name(unit, n)))
                        .clicked()
                    {
                        request = Some((unit, -n));
                    }
                });
                ui.add_enabled_ui(enabled, |ui| {
                    if step_button(ui, HeaderButton::Plus)
                        .on_hover_text(trf!("Forward {n} {unit}", n = n, unit = unit_name(unit, n)))
                        .clicked()
                    {
                        request = Some((unit, n));
                    }
                });
                ui.end_row();
            }
        });
        ui.add_space(6.0);
        #[cfg(not(target_os = "android"))]
        ui.small(trf!("{shortcut} (click any unit to change).", shortcut = tool.shortcut_text()));
        #[cfg(target_os = "android")]
        ui.small(trf!(
            "◀ ▶ in the header step by {n} {unit} (tap a unit to change).",
            n = tool.amount(tool.shortcut),
            unit = unit_name(tool.shortcut, tool.amount(tool.shortcut))
        ));
    });
    tool.open = open;
    (request, changed)
}

/// What the Sign Change and Planet Return windows follow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    Planet(Planet),
    /// Rahu by the node type not chosen in the settings ("NN" on the charts).
    OtherNode,
}

impl Subject {
    /// The planet and node type to compute with.
    fn resolve(self, chart: &Chart) -> (Planet, NodeType) {
        match self {
            Subject::Planet(p) => (p, chart.settings.node),
            Subject::OtherNode => (Planet::Rahu, chart.settings.node.other()),
        }
    }

    fn label(self, chart: &Chart) -> egui::RichText {
        let name = match self {
            Subject::Planet(p) => tr(p.name()).to_string(),
            Subject::OtherNode => format!("{} (NN)", crate::chart_view::node_title(chart.settings.node.other())),
        };
        egui::RichText::new(name).color(theme::planet_color(self.resolve(chart).0))
    }
}

/// Chart moment, settings, subject and varga a Sign Change result is for.
type SignChangeKey = (f64, jyotish::Settings, Subject, u32);

/// Sign Change window: when a planet entered and will leave its current sign.
pub struct SignChangeTool {
    pub open: bool,
    pub subject: Subject,
    pub varga: u32,
    /// Last result, keyed by the chart moment and settings it was computed for.
    cache: Option<(SignChangeKey, Result<SignStay, String>)>,
    /// The same for the nakshatra.
    nak_cache: Option<(SignChangeKey, Result<jyotish::transit::NakshatraStay, String>)>,
}

impl Default for SignChangeTool {
    fn default() -> Self {
        SignChangeTool { open: false, subject: Subject::Planet(Planet::Sun), varga: 1, cache: None, nak_cache: None }
    }
}

impl SignChangeTool {
    pub fn show(&mut self, subject: Subject, varga: u32) {
        self.open = true;
        self.subject = subject;
        self.varga = varga;
    }

    fn stay(&mut self, chart: &Chart) -> Result<SignStay, String> {
        let key = (chart.jd_ut, chart.settings, self.subject, self.varga);
        match &self.cache {
            Some((k, r)) if *k == key => r.clone(),
            _ => {
                let (p, node) = self.subject.resolve(chart);
                let r = jyotish::transit::sign_stay_with_node(chart, p, self.varga, node);
                self.cache = Some((key, r.clone()));
                r
            }
        }
    }

    fn nakshatra_stay(&mut self, chart: &Chart) -> Result<jyotish::transit::NakshatraStay, String> {
        let key = (chart.jd_ut, chart.settings, self.subject, self.varga);
        match &self.nak_cache {
            Some((k, r)) if *k == key => r.clone(),
            _ => {
                let (p, node) = self.subject.resolve(chart);
                let r = jyotish::transit::nakshatra_stay_with_node(chart, p, self.varga, node);
                self.nak_cache = Some((key, r.clone()));
                r
            }
        }
    }
}

pub fn sign_change_window(ctx: &egui::Context, tool: &mut SignChangeTool, chart: &Chart) {
    let mut open = tool.open;
    crate::widgets::window(ctx, "Sign Change").open(&mut open).resizable(false).show(ctx, |ui| {
        let off = chart.birth.utc_offset();
        let when = |jd: f64| fmt_when(jd, off);
        crate::widgets::row(ui, |ui| {
            subject_combo(ui, "sign_change_planet", &mut tool.subject, chart);
            let name = |n: u32| if n == 1 { tr("D1 (rasi chart)").to_string() } else { varga::varga_title(n) };
            egui::ComboBox::from_id_salt("sign_change_varga").selected_text(name(tool.varga)).show_ui(ui, |ui| {
                for n in varga::VARGAS {
                    ui.selectable_value(&mut tool.varga, n, name(n));
                }
            });
        });
        ui.add_space(4.0);
        // Short labels on the left, values on the right (as Planet Return), so
        // the window fits a phone.
        let stays = tool.stay(chart).and_then(|s| tool.nakshatra_stay(chart).map(|k| (s, k)));
        match stays {
            Err(e) => {
                ui.colored_label(Color32::RED, e);
            }
            Ok((s, k)) => {
                let nak = |i: usize| jyotish::nakshatra::NAMES[i];
                // (what, name, entered: (moment, from), left: (moment, to))
                let rows = [
                    (
                        tr("Sign"),
                        tr(s.rasi.name()),
                        s.entered.map(|i| (i.jd_ut, tr(i.from.name()))),
                        s.left.map(|i| (i.jd_ut, tr(i.to.name()))),
                    ),
                    (
                        "Nakshatra",
                        nak(k.nakshatra),
                        k.entered.map(|(jd, from)| (jd, nak(from))),
                        k.left.map(|(jd, to)| (jd, nak(to))),
                    ),
                ];
                egui::Grid::new("sign_change_grid").spacing([16.0, 6.0]).show(ui, |ui| {
                    for (n, (what, name, entered, left)) in rows.into_iter().enumerate() {
                        if n > 0 {
                            // An empty row between the two blocks.
                            ui.end_row();
                        }
                        ui.label(tr(what));
                        ui.label(egui::RichText::new(name).strong());
                        ui.end_row();
                        ui.label(tr("Entered"));
                        match entered {
                            Some((jd, _)) => ui.monospace(when(jd)),
                            None => ui.weak(tr("more than 40 years earlier")),
                        };
                        ui.end_row();
                        ui.label(tr("Leaves"));
                        match left {
                            Some((jd, _)) => ui.monospace(when(jd)),
                            None => ui.weak(tr("more than 40 years later")),
                        };
                        ui.end_row();
                        if let (Some((a, _)), Some((b, _))) = (entered, left) {
                            ui.label(if n == 0 { tr("Time in sign") } else { tr("Time in nakshatra") });
                            ui.label(fmt_span(b - a));
                            ui.end_row();
                        }
                        ui.label(tr("From / to"));
                        let from = entered.map_or("—", |e| e.1);
                        let to = left.map_or("—", |l| l.1);
                        ui.label(format!("{from} → {to}"));
                        ui.end_row();
                    }
                });
                ui.add_space(4.0);
                zone_note(ui, off);
            }
        }
    });
    tool.open = open;
}

fn subject_combo(ui: &mut egui::Ui, id: &str, subject: &mut Subject, chart: &Chart) {
    egui::ComboBox::from_id_salt(id).selected_text(subject.label(chart)).show_ui(ui, |ui| {
        for s in Planet::ALL.map(Subject::Planet).into_iter().chain([Subject::OtherNode]) {
            ui.selectable_value(subject, s, s.label(chart));
        }
    });
}

/// `05/07/2026 03:47:08` in a zone `off` hours east of UT.
fn fmt_when(jd_ut: f64, off: f64) -> String {
    let d = jyotish::time::DateTime::from_jd_ut(jd_ut, off);
    format!("{:02}/{:02}/{:04} {}", d.day, d.month, d.year, d.fmt_hms())
}

fn zone_note(ui: &mut egui::Ui, off: f64) {
    use jyotish::time::fmt_offset;
    let zone = match off {
        0.0 => "UTC".to_string(),
        o if o > 0.0 => format!("UTC+{}", fmt_offset(o)),
        o => format!("UTC{}", fmt_offset(o)),
    };
    ui.small(trf!("Times in the chart's time zone ({zone}), to the nearest second.", zone = zone));
}

/// Chart moment, settings, subject and the minute a Planet Return result is for.
type PlanetReturnKey = (f64, jyotish::Settings, Subject, i64);

/// Planet Return window: the planet's returns to its natal longitude either
/// side of the present moment.
pub struct PlanetReturnTool {
    pub open: bool,
    pub subject: Subject,
    cache: Option<(PlanetReturnKey, Result<Returns, String>)>,
}

impl Default for PlanetReturnTool {
    fn default() -> Self {
        PlanetReturnTool { open: false, subject: Subject::Planet(Planet::Sun), cache: None }
    }
}

impl PlanetReturnTool {
    pub fn show(&mut self, subject: Subject) {
        self.open = true;
        self.subject = subject;
    }

    fn returns(&mut self, chart: &Chart) -> Result<Returns, String> {
        // Recomputed once a minute so "previous" and "next" follow the clock.
        let minute = (jyotish::time::now_jd_ut() * 1440.0).floor() as i64;
        let key = (chart.jd_ut, chart.settings, self.subject, minute);
        match &self.cache {
            Some((k, r)) if *k == key => r.clone(),
            _ => {
                let (p, node) = self.subject.resolve(chart);
                let r = jyotish::transit::planet_returns_with_node(chart, p, minute as f64 / 1440.0, node);
                self.cache = Some((key, r.clone()));
                r
            }
        }
    }
}

pub fn planet_return_window(ctx: &egui::Context, tool: &mut PlanetReturnTool, chart: &Chart) {
    let mut open = tool.open;
    crate::widgets::window(ctx, "Planet Return").open(&mut open).resizable(false).show(ctx, |ui| {
        let off = chart.birth.utc_offset();
        subject_combo(ui, "planet_return_planet", &mut tool.subject, chart);
        ui.add_space(4.0);
        match tool.returns(chart) {
            Err(e) => {
                ui.colored_label(Color32::RED, e);
            }
            Ok(r) => {
                egui::Grid::new("planet_return_grid").spacing([16.0, 6.0]).show(ui, |ui| {
                    ui.label(tr("Natal position"));
                    let rasi = Rasi::of(r.natal);
                    ui.monospace(format!("{} {}", rasi.abbr(), jyotish::fmt_dms(r.natal - rasi.0 as f64 * 30.0)));
                    ui.end_row();
                    ui.label(tr("Previous return"));
                    match r.previous {
                        Some(jd) => ui.monospace(fmt_when(jd, off)),
                        None => ui.weak(tr("none since birth")),
                    };
                    ui.end_row();
                    ui.label(tr("Next return"));
                    match r.next {
                        Some(jd) => ui.monospace(fmt_when(jd, off)),
                        None => ui.weak(tr("beyond the ephemeris (2399)")),
                    };
                    ui.end_row();
                    if let (Some(a), Some(b)) = (r.previous, r.next) {
                        ui.label(tr("Time between returns"));
                        ui.label(fmt_span(b - a));
                        ui.end_row();
                    }
                    ui.label(tr("Now"));
                    ui.monospace(fmt_when(r.around, off));
                    ui.end_row();
                    if let Some(a) = r.previous {
                        ui.label(tr("Since previous return"));
                        ui.label(fmt_span(r.around - a));
                        ui.end_row();
                    }
                    if let Some(b) = r.next {
                        ui.label(tr("Until next return"));
                        ui.label(fmt_span(b - r.around));
                        ui.end_row();
                    }
                });
                ui.add_space(4.0);
                ui.small(tr("A retrograde planet can cross its natal degree up to three times in a row; each counts."));
                zone_note(ui, off);
            }
        }
    });
    tool.open = open;
}

/// The units of [`fmt_span`] (years, months, days, hours, minutes), in minutes.
// i18n: translated where shown.
const SPAN_UNITS: [(&str, i64); 5] = [("y", 525_960), ("mo", 43_830), ("d", 1440), ("h", 60), ("m", 1)];

/// `1y 2mo 3d`-style length of a time span given in days: the three largest
/// units (years and months approximate: 365.25 and 30.44 days).
fn fmt_span(days: f64) -> String {
    let mut mins = (days * 1440.0).round() as i64;
    let mut parts = Vec::new();
    for (unit, len) in SPAN_UNITS {
        let n = mins / len;
        mins -= n * len;
        if (n > 0 || !parts.is_empty()) && parts.len() < 3 {
            parts.push(format!("{n}{}", tr(unit)));
        }
    }
    if parts.is_empty() {
        parts.push(format!("0{}", tr("m")));
    }
    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use super::round_half_up;
    use jyotish::vimsopaka::{vimsopaka, VargaGroup};
    use jyotish::{fileio, Chart, Planet, Settings};

    #[test]
    fn yoga_search() {
        let y = |name: &'static str, givers: &str| jyotish::yogas::Yoga {
            index: 1,
            source: jyotish::yogas::YogaSource::Main,
            chapter: 0,
            category: "",
            name,
            definition: "",
            results: "",
            givers: givers.into(),
        };
        let nipuna = y("Nipuna (Budha-Aditya)", "Su, Me");
        let paasa = y("Paasa", "Naabhasa yoga - throughout life");
        let m = super::yoga_matches;
        assert!(m(&nipuna, ""));
        assert!(m(&nipuna, "budha aditya") && m(&nipuna, "BudhaAditya") && m(&nipuna, "nipuna"));
        assert!(m(&nipuna, "Me") && m(&nipuna, "mercury") && m(&nipuna, "sun"));
        assert!(m(&nipuna, "nipuna su"));
        assert!(!m(&nipuna, "Ju") && !m(&nipuna, "nipuna ju"));
        assert!(m(&paasa, "paasa") && !m(&paasa, "Sa") && !m(&paasa, "saturn"));
        // A planet-name prefix finds the planet's yogas and names alike.
        assert!(m(&nipuna, "merc") && m(&y("Sasa", "Sa"), "sat") && m(&y("Saraswati", "Ju"), "sar"));
    }

    #[test]
    fn rounding() {
        assert_eq!(round_half_up(11.125, 2), "11.13");
        assert_eq!(round_half_up(10.774_999, 2), "10.77");
        assert_eq!(round_half_up(9.999, 2), "10.00");
        assert_eq!(round_half_up(-1.005, 2), "-1.00");
    }

    /// Displayed Vimsopaka values against JH's tables: identical except for
    /// values on an exact .xx5 tie, which may differ by one in the last digit.
    #[test]
    fn vimsopaka_strings_match_jh() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../jyotish/tests");
        let groups = [VargaGroup::Dasavarga, VargaGroup::Shodasavarga, VargaGroup::Saptavarga, VargaGroup::Shadvarga];
        #[rustfmt::skip]
        let cases: [(&str, [[&str; 4]; 9]); 2] = [
            ("TonyBlair.jhd", [
                ["11.95", "11.78", "13.15", "13.45"], ["10.68", "11.60", "10.55", "11.15"], ["11.13", "13.05", "10.77", "13.05"],
                ["11.65", "11.67", "11.17", "10.80"], ["13.35", "12.60", "11.48", "9.60"], ["15.57", "14.73", "13.93", "13.40"],
                ["8.90", "8.95", "8.88", "9.50"], ["10.75", "9.93", "10.82", "10.35"], ["8.05", "8.22", "7.15", "6.80"],
            ]),
            ("AMerkel.jhd", [
                ["11.88", "11.35", "13.30", "12.95"], ["14.20", "13.93", "17.05", "17.45"], ["11.00", "10.98", "13.35", "13.85"],
                ["15.00", "14.60", "15.65", "16.20"], ["12.00", "12.82", "9.38", "11.25"], ["11.28", "10.10", "11.45", "10.10"],
                ["17.40", "16.33", "17.32", "16.75"], ["8.80", "9.93", "9.70", "10.95"], ["9.18", "9.05", "10.75", "9.75"],
            ]),
        ];
        let mut mismatches = Vec::new();
        for (file, jh) in cases {
            let c = Chart::compute(&fileio::load(&dir.join(file)).unwrap(), Settings::default()).unwrap();
            for (i, p) in Planet::GRAHAS.iter().enumerate() {
                for (g, want) in groups.iter().zip(jh[i]) {
                    let v = vimsopaka(&c, *p, *g);
                    let got = round_half_up(v, 2);
                    let on_tie = ((v * 1000.0).round() as i64) % 10 == 5;
                    let diff = (got.parse::<f64>().unwrap() - want.parse::<f64>().unwrap()).abs();
                    if got != want && !(on_tie && diff < 0.0101) {
                        mismatches.push(format!("{file} {p} {g:?}: {got} vs {want}"));
                    }
                }
            }
        }
        assert!(mismatches.is_empty(), "{mismatches:#?}");
    }

    #[test]
    fn spans() {
        assert_eq!(super::fmt_span(5.0 / 24.0 + 45.0 / 1440.0), "5h 45m");
        assert_eq!(super::fmt_span(45.0), "1mo 14d 13h");
    }
}

/// Label/value rows of the Birth Panchanga window.
type PanchangaRows = Result<Vec<(String, String)>, String>;

/// Birth Panchanga window: the panchanga at birth, laid out like Jagannatha Hora's.
#[derive(Default)]
pub struct PanchangaTool {
    pub open: bool,
    /// The panchanga for the chart moment and settings it was computed for
    /// (not its rows, which follow the language).
    cache: Option<((f64, jyotish::Settings), Result<jyotish::panchanga::Panchanga, String>)>,
}

impl PanchangaTool {
    fn lines(&mut self, chart: &Chart) -> PanchangaRows {
        let key = (chart.jd_ut, chart.settings);
        if self.cache.as_ref().map(|(k, _)| *k) != Some(key) {
            self.cache = Some((key, jyotish::panchanga::panchanga(chart)));
        }
        let (_, r) = self.cache.as_ref().expect("just set");
        r.as_ref().map(|p| panchanga_lines(chart, p)).map_err(Clone::clone)
    }
}

/// `6:10:00` (hours without a leading zero).
fn hms(hours: f64) -> String {
    let total = (hours.rem_euclid(24.0) * 3600.0).round() as i64 % 86400;
    format!("{}:{:02}:{:02}", total / 3600, (total / 60) % 60, total % 60)
}

/// Label/value rows; an empty label continues the previous row, and an empty
/// pair is a blank line.
pub(crate) fn panchanga_lines(chart: &Chart, p: &jyotish::panchanga::Panchanga) -> Vec<(String, String)> {
    use jyotish::time::DateTime;
    // i18n: translated where shown.
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let b = &chart.birth;
    let dt = &b.datetime;
    let off = b.utc_offset();
    let local = |jd: f64| {
        let d = DateTime::from_jd_ut(jd, off);
        hms(d.hours())
    };
    let angle = |v: f64, pos: char, neg: char| {
        let total = (v.abs() * 3600.0).round() as i64;
        let h = if v < 0.0 { neg } else { pos };
        format!("{} {h} {:02}' {:02}\"", total / 3600, (total / 60) % 60, total % 60)
    };
    let limb = |l: &jyotish::panchanga::Limb| {
        trf!(
            "{name} ({lord}) ({left}% left)",
            name = l.name,
            lord = l.lord.abbr(),
            left = format_args!("{:.2}", l.left * 100.0)
        )
    };
    let place = [b.city.as_str(), b.country.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>();
    // As in the middle of the South Indian chart, the same value: "-23:12:32".
    let ayan = format!("-{}", jyotish::fmt_dms(chart.ayanamsa));
    let mut rows = vec![
        (
            tr("Date").into(),
            trf!("{month} {day}, {year}", month = tr(MONTHS[(dt.month - 1) as usize]), day = dt.day, year = dt.year),
        ),
        (tr("Time").into(), hms(dt.hours())),
        (
            tr("Time Zone").into(),
            format!("{} ({})", hms(off.abs()), if off < 0.0 { tr("West of GMT") } else { tr("East of GMT") }),
        ),
        (tr("Place").into(), format!("{}, {}", angle(b.longitude, 'E', 'W'), angle(b.latitude, 'N', 'S'))),
    ];
    if !place.is_empty() {
        rows.push((String::new(), place.join(", ")));
    }
    let hora = p.hora_lord.map_or("—".into(), |h| tr(h.name()).to_string());
    let yogi_point = {
        let l = jyotish::panchanga::yogi_point(chart);
        let r = jyotish::Rasi::of(l);
        let total = ((l - r.0 as f64 * 30.0) * 360000.0).round() as i64; // 0.01"
        let (d, m, cs) = (total / 360000, (total / 6000) % 60, total % 6000);
        format!("{d}° {m:02}' {:02}.{:02}\" {}", cs / 100, cs % 100, tr(r.name()))
    };
    let (yogi, dup, avayogi) = jyotish::panchanga::yogi_avayogi(chart);
    let dagdha = {
        let (t, _) = jyotish::panchanga::birth_tithi(chart);
        let rs = jyotish::panchanga::dagdha_rashis(t);
        if rs.is_empty() {
            tr("none").to_string()
        } else {
            rs.iter().map(|r| tr(r.name())).collect::<Vec<_>>().join(", ")
        }
    };
    // "Aries/Sagittarius": from the lagna and from the Moon.
    let pair = |f: fn(&Chart, jyotish::chart::Body) -> jyotish::Rasi| {
        let (a, m) = (f(chart, jyotish::chart::Body::Lagna), f(chart, jyotish::chart::Body::Planet(Planet::Moon)));
        format!("{}/{}", tr(a.name()), tr(m.name()))
    };
    rows.extend([
        (String::new(), String::new()),
        (tr("Lunar Yr-Mo").into(), format!("{} - {}", p.year, p.month)),
        ("Tithi".into(), limb(&p.tithi)),
        // A sub-item of the tithi: indented under it.
        ("    Dagdha Rashis".into(), dagdha),
        (tr("Vedic Weekday").into(), format!("{} ({})", tr(p.weekday_name()), p.weekday_lord().abbr())),
        ("Nakshatra".into(), limb(&p.nakshatra)),
        ("Yoga".into(), limb(&p.yoga)),
        (tr("    Yogi Point").into(), yogi_point),
        (tr("    Yogi/Duplicate Yogi").into(), format!("{}/{}", tr(yogi.name()), tr(dup.name()))),
        ("    Avayogi".into(), tr(avayogi.name()).to_string()),
        ("Karana".into(), limb(&p.karana)),
        (tr("Hora Lord").into(), hora),
        (String::new(), String::new()),
        (tr("22nd Drekkana As/Mo").into(), pair(jyotish::panchanga::drekkana_22)),
        (tr("64th Navamsha As/Mo").into(), pair(jyotish::panchanga::navamsa_64)),
        (String::new(), String::new()),
        (tr("Sunrise").into(), p.sunrise.map(local).unwrap_or_else(|| "—".into())),
        (tr("Sunset").into(), p.sunset.map(local).unwrap_or_else(|| "—".into())),
        ("Janma Ghatis".into(), p.janma_ghatis.map(|g| format!("{g:.4}")).unwrap_or_else(|| "—".into())),
        (String::new(), String::new()),
        ("Ayanamsa".into(), ayan),
        (String::new(), chart.settings.ayanamsa.label().to_string()),
        (tr("Sidereal Time").into(), hms(p.sidereal_time)),
    ]);
    rows
}

pub fn panchanga_window(ctx: &egui::Context, tool: &mut PanchangaTool, chart: &Chart) {
    let mut open = tool.open;
    // Resizable (up to the screen's height) and scrolling; it opens as tall
    // as its rows need, up to 90% of the screen (a laptop at a large zoom
    // has less room).
    let rows = tool.lines(chart).map_or(1, |r| r.len());
    let row_h = ctx.global_style().text_styles.get(&egui::TextStyle::Body).map_or(16.0, |f| f.size) * 1.25 + 4.0;
    let height = (rows as f32 * row_h + 60.0).min(ctx.content_rect().height() * 0.9);
    crate::widgets::window(ctx, "Birth Panchanga")
        .open(&mut open)
        .resizable(true)
        .vscroll(true)
        .default_height(height)
        .max_height(ctx.content_rect().height() - 40.0)
        .show(ctx, |ui| panchanga_contents(ui, tool, chart));
    tool.open = open;
}

/// The Birth Panchanga rows and Copy button (window and phone section).
pub fn panchanga_contents(ui: &mut egui::Ui, tool: &mut PanchangaTool, chart: &Chart) {
    match tool.lines(chart) {
        Err(e) => {
            ui.colored_label(Color32::RED, e);
        }
        Ok(rows) => {
            egui::Grid::new("panchanga_grid").num_columns(2).spacing([18.0, 4.0]).show(ui, |ui| {
                for (label, value) in &rows {
                    if label.is_empty() && value.is_empty() {
                        ui.label("");
                    } else {
                        ui.label(
                            egui::RichText::new(if label.is_empty() { String::new() } else { format!("{label}:") })
                                .strong(),
                        );
                        ui.label(value);
                    }
                    ui.end_row();
                }
            });
            ui.add_space(6.0);
            if ui.button(tr("Copy")).on_hover_text(tr("Copy the panchanga as text")).clicked() {
                let text = rows
                    .iter()
                    .map(|(l, v)| {
                        let label = if l.is_empty() { String::new() } else { format!("{l}:") };
                        format!("{label:<22}{v}").trim_end().to_string()
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                ui.ctx().copy_text(text + "\n");
            }
        }
    }
}

/// Natal moment, settings and year a TP moment was found for.
type TpYearKey = (u64, jyotish::Settings, i32);

/// TP Year / Varshaphala Year window: the year of the tab's Tithi Pravesha
/// or Varshaphala (Tajaka annual) chart.
#[derive(Default)]
pub struct TpYearTool {
    pub open: bool,
    /// The Varshaphala year instead of the TP year.
    pub varsha: bool,
    /// TP moment for (natal moment, settings, year).
    cache: Option<(TpYearKey, Result<f64, String>)>,
}

impl TpYearTool {
    /// The Varshaphala Year window.
    pub fn varsha() -> TpYearTool {
        TpYearTool { varsha: true, ..Default::default() }
    }

    fn moment(&mut self, natal: &Chart, year: i32) -> Result<f64, String> {
        let key = (natal.jd_ut.to_bits(), natal.settings, year);
        if let Some((k, r)) = &self.cache {
            if *k == key {
                return r.clone();
            }
        }
        let r =
            if self.varsha { jyotish::tajaka::annual_moment(natal, year) } else { jyotish::tp::tp_moment(natal, year) };
        self.cache = Some((key, r.clone()));
        r
    }
}

pub fn tp_year_window(ctx: &egui::Context, tool: &mut TpYearTool, natal: &Chart, year: &mut i32) {
    use crate::widgets::{step_button, HeaderButton};
    let mut open = tool.open;
    // i18n: translated where shown.
    let (title, what, short) = if tool.varsha {
        ("Varshaphala Year", tr("Varshaphala (Tajaka annual) chart"), "Varshaphala")
    } else {
        ("TP Year", tr("Tithi Pravesha (annual) chart"), "TP")
    };
    crate::widgets::window(ctx, title).open(&mut open).resizable(false).show(ctx, |ui| {
        ui.label(trf!("Year of the {what} for this tab:", what = what));
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if step_button(ui, HeaderButton::Minus).on_hover_text(tr("Previous year")).clicked() {
                *year -= 1;
            }
            ui.add(egui::DragValue::new(year).range(1801..=2398).speed(0.2));
            if step_button(ui, HeaderButton::Plus).on_hover_text(tr("Next year")).clicked() {
                *year += 1;
            }
            if ui.button(tr("Running now")).on_hover_text(tr("The year running today")).clicked() {
                let now = jyotish::time::now_jd_ut();
                let y = if tool.varsha {
                    jyotish::tajaka::year_at(natal, now)
                } else {
                    jyotish::tp::tp_year_at(natal, now)
                };
                if let Ok(y) = y {
                    *year = y;
                }
            }
        });
        ui.add_space(4.0);
        match tool.moment(natal, *year) {
            Ok(jd) => {
                let d = jyotish::time::DateTime::from_jd_ut(jd, natal.birth.utc_offset());
                ui.label(format!("{short} {}: {} {}", *year, d.fmt_dmy_weekday(), d.fmt_hms()));
                if tool.varsha {
                    let years = jyotish::tajaka::completed_years(natal, *year);
                    let m = jyotish::tajaka::muntha(natal, *year);
                    ui.label(trf!(
                        "Year {year} of life · Muntha {sign} {degree}",
                        year = years + 1,
                        sign = tr(Rasi::of(m).name()),
                        degree = jyotish::fmt_dms(m.rem_euclid(30.0))
                    ));
                }
                ui.small(trf!(
                    "Birthplace and birth time zone. Charts, dasas and the table with {short} ticked follow it.",
                    short = short
                ));
            }
            Err(e) => {
                ui.colored_label(Color32::RED, e);
            }
        }
    });
    tool.open = open;
}

/// Sahams window (28.8): the 36 sahams of the natal chart or of a
/// Varshaphala (Tajaka annual) chart.
#[derive(Default)]
pub struct SahamsTool {
    pub open: bool,
    /// Show the Varshaphala chart of `year` instead of the natal chart.
    pub varsha: bool,
    pub year: Option<i32>,
    /// Annual chart for (natal moment, settings, year).
    cache: Option<(TpYearKey, Result<Chart, String>)>,
}

impl SahamsTool {
    fn annual(&mut self, natal: &Chart, year: i32) -> Result<Chart, String> {
        let key = (natal.jd_ut.to_bits(), natal.settings, year);
        if let Some((k, r)) = &self.cache {
            if *k == key {
                return r.clone();
            }
        }
        let r = jyotish::tajaka::annual_chart(natal, year).map(|(c, _)| c);
        self.cache = Some((key, r.clone()));
        r
    }
}

/// `default_year` is the tab's Varshaphala year, used until one is chosen here.
pub fn sahams_window(ctx: &egui::Context, tool: &mut SahamsTool, natal: &Chart, default_year: i32) {
    use crate::widgets::{step_button, HeaderButton};
    let mut open = tool.open;
    let mut year = tool.year.unwrap_or(default_year);
    crate::widgets::window(ctx, "Sahams").open(&mut open).resizable(false).vscroll(false).show(ctx, |ui| {
        // On a phone, the screen's width (wrapping content would let it shrink).
        if crate::widgets::narrow(ctx) {
            ui.set_min_width(ctx.content_rect().width() - 48.0);
        }
        crate::widgets::wrapped_row(ui, |ui| {
            ui.selectable_value(&mut tool.varsha, false, tr("Natal"));
            ui.selectable_value(&mut tool.varsha, true, "Varshaphala");
            if tool.varsha {
                if step_button(ui, HeaderButton::Minus).on_hover_text(tr("Previous year")).clicked() {
                    year -= 1;
                }
                ui.add(egui::DragValue::new(&mut year).range(1801..=2398).speed(0.2));
                if step_button(ui, HeaderButton::Plus).on_hover_text(tr("Next year")).clicked() {
                    year += 1;
                }
            }
        });
        let chart = if tool.varsha { tool.annual(natal, year) } else { Ok(natal.clone()) };
        let chart = match chart {
            Ok(c) => c,
            Err(e) => {
                ui.colored_label(Color32::RED, e);
                return;
            }
        };
        let off = natal.birth.utc_offset();
        let d = jyotish::time::DateTime::from_jd_ut(chart.jd_ut, off);
        let day = chart.is_day_birth();
        ui.small(format!(
            "{} {} · {}",
            d.fmt_dmy_weekday(),
            d.fmt_hms(),
            if day { tr("day chart") } else { tr("night chart (most formulas reversed)") }
        ));
        ui.separator();
        let sahams = jyotish::tajaka::sahams(&chart);
        let pos = |lon: f64| format!("{} {}", Rasi::of(lon).abbr(), jyotish::fmt_dms(lon.rem_euclid(30.0)));
        let max_h = ctx.content_rect().height() * 0.6;
        if crate::widgets::narrow(ctx) {
            // Phone: two lines a saham (position and nakshatra, then the meaning).
            egui::ScrollArea::vertical().max_height(max_h).show(ui, |ui| {
                egui::Grid::new("sahams").num_columns(2).striped(true).spacing([10.0, 2.0]).show(ui, |ui| {
                    for s in &sahams {
                        ui.label(egui::RichText::new(s.name).strong());
                        ui.vertical(|ui| {
                            crate::widgets::wrapped_row(ui, |ui| {
                                ui.monospace(pos(s.longitude));
                                ui.label(jyotish::tajaka::nakshatra_name(chart.nak_point(s.longitude, 1)));
                            });
                            ui.label(egui::RichText::new(tr(s.meaning)).weak().small());
                        });
                        ui.end_row();
                    }
                });
            });
        } else {
            egui::ScrollArea::vertical().max_height(max_h).show(ui, |ui| {
                egui::Grid::new("sahams").num_columns(4).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for h in ["Saham", tr("Position"), "Nakshatra", tr("Meaning")] {
                        ui.label(egui::RichText::new(h).strong());
                    }
                    ui.end_row();
                    for s in &sahams {
                        ui.label(s.name);
                        ui.monospace(pos(s.longitude));
                        ui.label(jyotish::tajaka::nakshatra_name(chart.nak_point(s.longitude, 1)));
                        ui.label(egui::RichText::new(tr(s.meaning)).weak());
                        ui.end_row();
                    }
                });
            });
        }
        ui.separator();
        if ui.button(tr("Copy")).on_hover_text(tr("Copy the list as text")).clicked() {
            let head = if tool.varsha { format!("Sahams (Varshaphala {year})") } else { tr("Sahams (natal)").into() };
            let rows: Vec<String> = sahams
                .iter()
                .map(|s| {
                    format!(
                        "{:<12} {:>16}  {:<12} {}",
                        s.name,
                        pos(s.longitude),
                        jyotish::tajaka::nakshatra_name(chart.nak_point(s.longitude, 1)),
                        tr(s.meaning)
                    )
                })
                .collect();
            ui.ctx().copy_text(format!("{head}\n{}", rows.join("\n")));
        }
    });
    if tool.varsha {
        tool.year = Some(year);
    }
    tool.open = open;
}

/// Yogas window (chapter 11): the yogas of a divisional chart.
pub struct YogasTool {
    pub open: bool,
    pub varga: u32,
    pub chart: AnnualPicker,
    /// Search: yoga names or planets among the givers.
    pub query: String,
    /// Only the yogas of one source (Main Yogas, Saravali, Garga Hora).
    pub from: Option<jyotish::yogas::YogaSource>,
    /// Yogas for a chart and varga.
    cache: Option<((ChartKey, u32), Vec<jyotish::yogas::Yoga>)>,
}

/// Whether a yoga matches every word of `query`. A planet's abbreviation or
/// full name ("Ju", "Jupiter") matches the yogas it gives; any other word
/// matches yoga names containing it (case, spaces and punctuation ignored,
/// so "budhaaditya" finds "Nipuna (Budha-Aditya)"), and a word starting a
/// planet's name ("jup") also matches that planet's yogas.
fn yoga_matches(y: &jyotish::yogas::Yoga, query: &str) -> bool {
    let squash = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    // By its name in the language in use or in English.
    let names = [squash(tr(y.name)), squash(y.name)];
    let givers: Vec<&str> = y.givers.split([',', ';']).map(str::trim).collect();
    let gives = |p: Planet| givers.contains(&p.abbr());
    query.split_whitespace().all(|word| {
        let w = squash(word);
        let called = |p: Planet| [squash(tr(p.name())), squash(p.name())];
        if let Some(p) = Planet::ALL.into_iter().find(|&p| squash(p.abbr()) == w || called(p).contains(&w)) {
            return gives(p);
        }
        let starts = |p: Planet| called(p).iter().any(|name| name.starts_with(&w));
        let prefix = w.chars().count() >= 3 && Planet::ALL.into_iter().any(|p| starts(p) && gives(p));
        prefix || names.iter().any(|name| name.contains(&w))
    })
}

/// A yoga's results, then "(Saravali, Ch 15)" for the books' yogas; the
/// Main Yogas name their book in the yoga's name.
pub(crate) fn yoga_results(y: &jyotish::yogas::Yoga) -> String {
    let results = tr(y.results);
    if y.source == jyotish::yogas::YogaSource::Main {
        return results.to_string();
    }
    format!("{results} {}", trf!("({book}, Ch {chapter})", book = tr(y.source.name()), chapter = y.chapter))
}

impl Default for YogasTool {
    fn default() -> Self {
        YogasTool { open: false, varga: 1, chart: Default::default(), query: String::new(), from: None, cache: None }
    }
}

impl YogasTool {
    /// Open on the natal chart (Tools menu, Alt+2).
    pub fn open_natal(&mut self) {
        self.open = true;
        self.chart.source = crate::planet_info::Source::Natal;
        self.chart.year = None;
    }

    /// Open on a chart panel's chart (its menu's "Search Yogas"), in the tab's
    /// TP / Varshaphala year for an annual chart.
    pub fn show(&mut self, varga: u32, source: crate::planet_info::Source) {
        self.open = true;
        self.varga = varga;
        self.chart.source = source;
        self.chart.year = None;
    }

    fn list(&mut self, chart: &Chart) -> &[jyotish::yogas::Yoga] {
        let key = (chart_key(chart), self.varga);
        if self.cache.as_ref().map(|c| c.0) != Some(key) {
            self.cache = Some((key, jyotish::yogas::yogas(chart, self.varga)));
        }
        &self.cache.as_ref().expect("just set").1
    }
}

/// `tp_year` and `varsha_year` are the tab's, used until a year is chosen here.
pub fn yogas_window(ctx: &egui::Context, tool: &mut YogasTool, natal: &Chart, tp_year: i32, varsha_year: i32) {
    let mut open = tool.open;
    // The four-column table needs 860 points: narrower screens (phones,
    // portrait tablets) get one card per yoga.
    const TABLE_W: f32 = 860.0;
    let narrow = crate::widgets::narrow(ctx) || ctx.content_rect().width() < TABLE_W + 64.0;
    crate::widgets::window(ctx, "Yogas").open(&mut open).resizable(false).vscroll(false).show(ctx, |ui| {
        if narrow {
            // Exactly the screen's width: a long chart name ("D3-JN
            // Jagannatha Drekkana") must not widen the window past the screen.
            ui.set_width(ctx.content_rect().width() - 48.0);
        } else {
            ui.set_width(TABLE_W);
        }
        let Some((chart, note)) = tool.chart.ui(ui, natal, tp_year, varsha_year) else { return };
        // On a phone each choice has a row of its own, the chart's name
        // shortened to fit; elsewhere both share one row.
        let varga_combo = |ui: &mut egui::Ui, varga: &mut u32| {
            let combo = egui::ComboBox::from_id_salt("yogas_varga").selected_text(varga::varga_title(*varga));
            let combo = if narrow { combo.width(ui.available_width() - 8.0).truncate() } else { combo };
            combo.show_ui(ui, |ui| {
                for n in varga::VARGAS {
                    ui.selectable_value(varga, n, varga::varga_title(n));
                }
            });
        };
        let source_combo = |ui: &mut egui::Ui, from: &mut Option<jyotish::yogas::YogaSource>| {
            let label = from.map_or(tr("All"), |s| tr(s.name()));
            egui::ComboBox::from_id_salt("yogas_source").selected_text(label).show_ui(ui, |ui| {
                ui.selectable_value(from, None, tr("All"));
                for s in jyotish::yogas::YogaSource::ALL {
                    ui.selectable_value(from, Some(s), tr(s.name()));
                }
            });
        };
        if narrow {
            crate::widgets::row(ui, |ui| {
                ui.label(tr("Chart:"));
                varga_combo(ui, &mut tool.varga);
            });
            crate::widgets::row(ui, |ui| {
                ui.label(tr("Source:"));
                source_combo(ui, &mut tool.from);
            });
        } else {
            crate::widgets::wrapped_row(ui, |ui| {
                ui.label(tr("Chart:"));
                varga_combo(ui, &mut tool.varga);
                ui.label(tr("Source:"));
                source_combo(ui, &mut tool.from);
            });
        }
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut tool.query)
                    .hint_text(tr("Search by yoga or planet…"))
                    .desired_width(if narrow { ui.available_width() - 40.0 } else { 320.0 }),
            );
            if !tool.query.is_empty() && ui.button("✕").on_hover_text(tr("Clear the search")).clicked() {
                tool.query.clear();
            }
        });
        let dn = varga::short_name(tool.varga).replacen('D', "D-", 1);
        let query = tool.query.clone();
        let from = tool.from;
        let all: Vec<_> = tool.list(&chart).iter().filter(|y| from.is_none_or(|s| y.source == s)).cloned().collect();
        let yogas: Vec<_> = all.iter().filter(|y| yoga_matches(y, &query)).cloned().collect();
        if query.trim().is_empty() {
            ui.small(trf!("{count} yogas in {dn}", count = yogas.len(), dn = dn) + &note);
        } else {
            ui.small(trf!("{count} of {total} yogas in {dn}", count = yogas.len(), total = all.len(), dn = dn) + &note);
        }
        ui.separator();
        let max_h = ctx.content_rect().height() * if narrow { 0.6 } else { 0.65 };
        egui::ScrollArea::vertical().max_height(max_h).show(ui, |ui| {
            if all.is_empty() {
                ui.label(tr("No yogas in this chart."));
            } else if yogas.is_empty() {
                ui.weak(tr("No yoga matches the search."));
            }
            if narrow {
                for y in &yogas {
                    crate::widgets::wrapped_row(ui, |ui| {
                        ui.label(egui::RichText::new(tr(y.name)).strong());
                        if !y.givers.is_empty() {
                            ui.label(&y.givers);
                        }
                    });
                    ui.add(egui::Label::new(yoga_results(y)).wrap());
                    ui.add(egui::Label::new(egui::RichText::new(tr(y.definition)).weak().small()).wrap());
                    ui.add_space(6.0);
                }
            } else {
                egui::Grid::new("yogas_grid").num_columns(4).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for h in ["Yoga", tr("Yoga givers"), tr("Results ascribed to yoga"), tr("Brief definition of yoga")]
                    {
                        ui.label(egui::RichText::new(h).strong());
                    }
                    ui.end_row();
                    for y in &yogas {
                        ui.label(egui::RichText::new(tr(y.name)).strong());
                        ui.add(egui::Label::new(&y.givers).wrap());
                        ui.add(egui::Label::new(yoga_results(y)).wrap());
                        ui.add(egui::Label::new(egui::RichText::new(tr(y.definition)).weak()).wrap());
                        ui.end_row();
                    }
                });
            }
        });
        ui.separator();
        if ui.button(tr("Copy")).on_hover_text(tr("Copy the list as text")).clicked() {
            let rows: Vec<String> = yogas
                .iter()
                .map(|y| {
                    format!("{:<26}{:<6}{:<32}{:<52}{}", tr(y.name), dn, y.givers, yoga_results(y), tr(y.definition))
                })
                .collect();
            ui.ctx().copy_text(format!("Yogas ({dn}{note})\n{}\n", rows.join("\n")));
        }
    });
    tool.open = open;
}

/// The Nakshatra Table window: navatara and nadi nakshatras of the natal
/// chart, counted from the Moon, the lagna or a planet.
pub struct NakshatraTableTool {
    pub open: bool,
    pub from: Body,
}

impl Default for NakshatraTableTool {
    fn default() -> Self {
        NakshatraTableTool { open: false, from: Body::Planet(Planet::Moon) }
    }
}

pub(crate) fn body_name(b: Body) -> &'static str {
    match b {
        Body::Lagna => "Lagna",
        Body::Planet(p) => p.name(),
    }
}

/// "Shravana – Moon, Rahu" (the lagna as "Lagna").
fn nakshatra_cell_text(cell: &jyotish::navatara::Cell) -> String {
    let name = jyotish::nakshatra::NAMES[cell.nakshatra];
    if cell.bodies.is_empty() {
        name.into()
    } else {
        let names: Vec<&str> = cell.bodies.iter().map(|b| tr(body_name(*b))).collect();
        format!("{name} – {}", names.join(", "))
    }
}

pub fn nakshatra_table_window(ctx: &egui::Context, tool: &mut NakshatraTableTool, chart: &Chart) {
    use jyotish::navatara::{Table, TARAS};
    let mut open = tool.open;
    let narrow = crate::widgets::narrow(ctx);
    crate::widgets::window(ctx, "Nakshatra Table").open(&mut open).resizable(false).vscroll(false).show(ctx, |ui| {
        if narrow {
            ui.set_min_width(ctx.content_rect().width() - 48.0);
        }
        crate::widgets::row(ui, |ui| {
            ui.label(tr("From:"));
            egui::ComboBox::from_id_salt("nakshatra_table_from").selected_text(tr(body_name(tool.from))).show_ui(
                ui,
                |ui| {
                    let choices = [Body::Planet(Planet::Moon), Body::Lagna]
                        .into_iter()
                        .chain(Planet::GRAHAS.into_iter().filter(|&p| p != Planet::Moon).map(Body::Planet));
                    for b in choices {
                        ui.selectable_value(&mut tool.from, b, tr(body_name(b)));
                    }
                },
            );
        });
        let table = Table::new(chart, tool.from);
        let title = trf!("Navatara and Nadi Nakshatras from {body}", body = tr(body_name(tool.from)));
        ui.label(egui::RichText::new(&title).strong());
        ui.separator();
        let accent = theme::pal().special;
        // A cell: the nakshatra with what occupies it, and its nadi role.
        // Wide enough for the longest names (Shatabishak, Abhishekha).
        let cell_width = if narrow { ((ctx.content_rect().width() - 160.0) / 3.0).max(84.0) } else { 160.0 };
        let cell_ui = |ui: &mut egui::Ui, cell: &jyotish::navatara::Cell, number: bool| {
            ui.vertical(|ui| {
                ui.set_width(cell_width);
                let font = egui::TextStyle::Body.resolve(ui.style());
                let text = ui.visuals().text_color();
                let mut name = egui::text::LayoutJob::default();
                if number {
                    let small = egui::TextStyle::Small.resolve(ui.style());
                    let weak = ui.visuals().weak_text_color();
                    name.append(&format!("{} ", cell.count), 0.0, egui::TextFormat::simple(small, weak));
                }
                let nak = jyotish::nakshatra::NAMES[cell.nakshatra];
                name.append(nak, 0.0, egui::TextFormat::simple(font.clone(), text));
                ui.add(egui::Label::new(name).extend());
                let mut job = egui::text::LayoutJob::default();
                for (i, b) in cell.bodies.iter().enumerate() {
                    let color = match b {
                        Body::Lagna => theme::pal().lagna,
                        Body::Planet(p) => theme::planet_color(*p),
                    };
                    if i > 0 {
                        job.append(", ", 0.0, egui::TextFormat::simple(font.clone(), text));
                    }
                    let name = if narrow { b.abbr() } else { tr(body_name(*b)) };
                    job.append(name, 0.0, egui::TextFormat::simple(font.clone(), color));
                }
                if !cell.bodies.is_empty() {
                    ui.add(egui::Label::new(job).wrap());
                }
                if let Some(n) = cell.nadi {
                    ui.label(egui::RichText::new(n).italics().color(accent));
                }
            });
        };
        let max_h = ctx.content_rect().height() * if narrow { 0.6 } else { 0.7 };
        // Phones may need to scroll sideways too; on desktop the window fits the table.
        let scroll = if narrow { egui::ScrollArea::both() } else { egui::ScrollArea::vertical() };
        scroll.max_height(max_h).show(ui, |ui| {
            let columns = if narrow { 4 } else { 8 };
            egui::Grid::new("nakshatra_table").num_columns(columns).striped(true).spacing([12.0, 6.0]).show(ui, |ui| {
                let head = |ui: &mut egui::Ui, s: &str| {
                    ui.label(egui::RichText::new(s).strong());
                };
                head(ui, tr("Nakshatra type"));
                if !narrow {
                    head(ui, "Pl");
                }
                for p in [tr("1st Paryay"), tr("2nd Paryay"), tr("3rd Paryay")] {
                    if !narrow {
                        ui.label("");
                    }
                    head(ui, p);
                }
                ui.end_row();
                for (t, row) in table.rows.iter().enumerate() {
                    let (name, meaning) = (TARAS[t].0, tr(TARAS[t].1));
                    if narrow {
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(name).strong());
                            ui.small(format!("{meaning} · {}", table.lord(t).abbr()));
                        });
                    } else {
                        ui.label(egui::RichText::new(format!("{name} – {meaning}")).strong());
                        ui.label(egui::RichText::new(table.lord(t).abbr()).color(theme::planet_color(table.lord(t))));
                    }
                    for cell in row {
                        if !narrow {
                            ui.label(cell.count.to_string());
                        }
                        cell_ui(ui, cell, narrow);
                    }
                    ui.end_row();
                }
            });
        });
        ui.separator();
        if ui.button(tr("Copy")).on_hover_text(tr("Copy the table as text")).clicked() {
            let mut out = format!("{title}\n");
            for (t, row) in table.rows.iter().enumerate() {
                let (name, meaning) = (TARAS[t].0, tr(TARAS[t].1));
                let cells: Vec<String> = row
                    .iter()
                    .map(|c| {
                        let nadi = c.nadi.map(|n| format!(" – {}", n.to_lowercase())).unwrap_or_default();
                        format!("{:>2} {}{nadi}", c.count, nakshatra_cell_text(c))
                    })
                    .collect();
                out += &format!(
                    "{:<26}{:<4}{:<34}{:<34}{}\n",
                    format!("{name} – {meaning}"),
                    table.lord(t).abbr(),
                    cells[0],
                    cells[1],
                    cells[2]
                );
            }
            ui.ctx().copy_text(out);
        }
    });
    tool.open = open;
}

/// The Upagrahas window: the upagrahas of the natal, Tithi Pravesha or
/// Varshaphala chart in a divisional chart of the user's choice.
pub struct UpagrahasTool {
    pub open: bool,
    pub varga: u32,
    pub chart: AnnualPicker,
}

impl UpagrahasTool {
    /// Open on a chart panel's chart (right-click an upagraha), in the tab's
    /// TP / Varshaphala year for an annual chart.
    pub fn show(&mut self, varga: u32, source: crate::planet_info::Source) {
        self.open = true;
        self.varga = if varga::VARGAS.contains(&varga) { varga } else { varga::base_of(varga) };
        self.chart.source = source;
        self.chart.year = None;
    }
}

impl Default for UpagrahasTool {
    fn default() -> Self {
        UpagrahasTool { open: false, varga: 1, chart: Default::default() }
    }
}

/// Natal chart and year of an annual chart, and whether it is the TP one.
type AnnualKey = (ChartKey, i32, bool);

/// A Natal / TP / Varshaphala switch with a year, for tool windows.
#[derive(Default)]
pub struct AnnualPicker {
    pub source: crate::planet_info::Source,
    /// The annual chart's year; the tab's TP / Varshaphala year until chosen here.
    pub year: Option<i32>,
    /// The annual chart last computed.
    cache: Option<(AnnualKey, Result<Chart, String>)>,
}

impl AnnualPicker {
    fn annual(&mut self, natal: &Chart, tp: bool, year: i32) -> Result<Chart, String> {
        let key = (chart_key(natal), year, tp);
        if let Some((k, r)) = &self.cache {
            if *k == key {
                return r.clone();
            }
        }
        let r = if tp {
            jyotish::tp::tp_chart(natal, year).map(|(c, _)| c)
        } else {
            jyotish::tajaka::annual_chart(natal, year).map(|(c, _)| c)
        };
        self.cache = Some((key, r.clone()));
        r
    }

    /// The switch, the year and (for an annual chart) its moment; returns
    /// the chart chosen and a note for titles (" · TP 2026"), or shows the
    /// error and returns None.
    fn ui(&mut self, ui: &mut egui::Ui, natal: &Chart, tp_year: i32, varsha_year: i32) -> Option<(Chart, String)> {
        use crate::planet_info::Source;
        use crate::widgets::{step_button, HeaderButton};
        crate::widgets::wrapped_row(ui, |ui| {
            let before = self.source;
            ui.selectable_value(&mut self.source, Source::Natal, tr("Natal"));
            ui.selectable_value(&mut self.source, Source::Tp, "TP");
            ui.selectable_value(&mut self.source, Source::Varsha, "Varshaphala");
            if self.source != before {
                self.year = None;
            }
            if self.source != Source::Natal {
                let shown = self.year.unwrap_or(if self.source == Source::Tp { tp_year } else { varsha_year });
                let mut year = shown;
                if step_button(ui, HeaderButton::Minus).on_hover_text(tr("Previous year")).clicked() {
                    year -= 1;
                }
                ui.add(egui::DragValue::new(&mut year).range(1801..=2398).speed(0.2));
                if step_button(ui, HeaderButton::Plus).on_hover_text(tr("Next year")).clicked() {
                    year += 1;
                }
                // Until a year is chosen, the tab's is followed.
                if year != shown {
                    self.year = Some(year);
                }
            }
        });
        let year = self.year.unwrap_or(if self.source == Source::Tp { tp_year } else { varsha_year });
        let chart = match self.source {
            Source::Natal => Ok(natal.clone()),
            Source::Tp => self.annual(natal, true, year),
            Source::Varsha => self.annual(natal, false, year),
        };
        let chart = match chart {
            Ok(c) => c,
            Err(e) => {
                ui.colored_label(Color32::RED, e);
                return None;
            }
        };
        let note = match self.source {
            Source::Natal => String::new(),
            Source::Tp => format!(" · TP {year}"),
            Source::Varsha => format!(" · Varshaphala {year}"),
        };
        if self.source != Source::Natal {
            let d = jyotish::time::DateTime::from_jd_ut(chart.jd_ut, natal.birth.utc_offset());
            ui.small(format!("{} {}", d.fmt_dmy_weekday(), d.fmt_hms()));
        }
        Some((chart, note))
    }
}

/// One upagraha in D-`n`: (name with abbreviation, position, nakshatra, house).
pub(crate) fn upagraha_row(chart: &Chart, sp: jyotish::special::SpecialPoint, n: u32) -> [String; 4] {
    let name = format!("{} ({})", sp.name(), sp.abbr());
    let Some(lon) = jyotish::special::longitude(chart, sp) else {
        return [name, "—".into(), String::new(), String::new()];
    };
    let r = varga::varga_rasi(lon, n);
    let deg = varga::varga_degree(lon, n);
    let nak = jyotish::nakshatra::NakshatraInfo::of(chart.nak_point(lon, n));
    let house = chart.varga_rasi(Body::Lagna, n).count_to(r);
    [
        name,
        format!("{} {}", r.abbr(), jyotish::fmt_dms(deg)),
        format!("{} ({})", nak.name(), nak.pada),
        house.to_string(),
    ]
}

/// `tp_year` and `varsha_year` are the tab's, used until a year is chosen here.
pub fn upagrahas_window(ctx: &egui::Context, tool: &mut UpagrahasTool, natal: &Chart, tp_year: i32, varsha_year: i32) {
    use jyotish::special::SpecialPoint;
    let mut open = tool.open;
    let narrow = crate::widgets::narrow(ctx);
    crate::widgets::window(ctx, "Upagrahas").open(&mut open).resizable(false).vscroll(false).show(ctx, |ui| {
        if narrow {
            ui.set_min_width(ctx.content_rect().width() - 48.0);
        }
        let Some((chart, note)) = tool.chart.ui(ui, natal, tp_year, varsha_year) else { return };
        let chart = &chart;
        crate::widgets::row(ui, |ui| {
            ui.label(tr("Chart:"));
            egui::ComboBox::from_id_salt("upagrahas_varga").selected_text(varga::varga_title(tool.varga)).show_ui(
                ui,
                |ui| {
                    for n in varga::VARGAS {
                        ui.selectable_value(&mut tool.varga, n, varga::varga_title(n));
                    }
                },
            );
        });
        let n = tool.varga;
        let dn = varga::short_name(n).replacen('D', "D-", 1);
        ui.small(trf!("Positions in {dn}; houses from its lagna", dn = dn) + &note);
        ui.separator();
        let rows: Vec<[String; 4]> = SpecialPoint::UPAGRAHAS.iter().map(|&sp| upagraha_row(chart, sp, n)).collect();
        let max_h = ctx.content_rect().height() * 0.6;
        egui::ScrollArea::vertical().max_height(max_h).show(ui, |ui| {
            if narrow {
                // Phone: the name, then the position, nakshatra and house.
                egui::Grid::new("upagrahas").num_columns(2).striped(true).spacing([10.0, 2.0]).show(ui, |ui| {
                    for r in &rows {
                        ui.label(egui::RichText::new(&r[0]).strong());
                        ui.vertical(|ui| {
                            ui.monospace(&r[1]);
                            if !r[2].is_empty() {
                                ui.label(
                                    egui::RichText::new(trf!(
                                        "{position} · house {house}",
                                        position = r[2],
                                        house = r[3]
                                    ))
                                    .weak()
                                    .small(),
                                );
                            }
                        });
                        ui.end_row();
                    }
                });
            } else {
                egui::Grid::new("upagrahas").num_columns(4).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for h in ["Upagraha", tr("Position"), "Nakshatra (pada)", tr("House")] {
                        ui.label(egui::RichText::new(h).strong());
                    }
                    ui.end_row();
                    for r in &rows {
                        ui.label(&r[0]);
                        ui.monospace(&r[1]);
                        ui.label(&r[2]);
                        ui.label(&r[3]);
                        ui.end_row();
                    }
                });
            }
        });
        ui.separator();
        if ui.button(tr("Copy")).on_hover_text(tr("Copy the list as text")).clicked() {
            let lines: Vec<String> = rows
                .iter()
                .map(|r| format!("{:<20} {:>14}  {:<18} {}", r[0], r[1], r[2], r[3]).trim_end().to_string())
                .collect();
            ui.ctx().copy_text(format!("Upagrahas ({dn}{note})\n{}\n", lines.join("\n")));
        }
    });
    tool.open = open;
}

/// The Varnadas window: the varnadas of the twelve houses and the hora lagna
/// of the natal, Tithi Pravesha or Varshaphala chart in a divisional chart of
/// the user's choice.
pub struct VarnadasTool {
    pub open: bool,
    pub varga: u32,
    pub chart: AnnualPicker,
}

impl VarnadasTool {
    /// Open on a chart panel's chart (right-click a varnada), in the tab's
    /// TP / Varshaphala year for an annual chart.
    pub fn show(&mut self, varga: u32, source: crate::planet_info::Source) {
        self.open = true;
        self.varga = if varga::VARGAS.contains(&varga) { varga } else { varga::base_of(varga) };
        self.chart.source = source;
        self.chart.year = None;
    }
}

impl Default for VarnadasTool {
    fn default() -> Self {
        VarnadasTool { open: false, varga: 1, chart: Default::default() }
    }
}

/// The varnadas and the hora lagna in D-`n`: (name, position, nakshatra,
/// house) each; empty in polar regions (no hora lagna).
pub(crate) fn varnada_rows(chart: &Chart, n: u32) -> Vec<[String; 4]> {
    use jyotish::special::{self, SpecialPoint};
    let Some((vs, hl)) = special::varga_varnadas(chart, n) else { return Vec::new() };
    let lagna = chart.varga_rasi(Body::Lagna, n);
    // Each varnada keeps the lagna's degree: its nakshatra is the lagna's
    // place in its sign, taken to the varnada's sign.
    let nak_deg = chart.nak_varga_lon(Body::Lagna, n).rem_euclid(30.0);
    let row = |name: String, lon: f64, nak_lon: f64| {
        let r = Rasi::of(lon);
        let nak = jyotish::nakshatra::NakshatraInfo::of(nak_lon);
        [
            name,
            format!("{} {}", r.abbr(), jyotish::fmt_dms(lon.rem_euclid(30.0))),
            format!("{} ({})", nak.name(), nak.pada),
            lagna.count_to(r).to_string(),
        ]
    };
    let mut rows: Vec<[String; 4]> = vs
        .iter()
        .enumerate()
        .map(|(k, &v)| {
            let name =
                if k == 0 { "Varnada Lagna (VL)".to_string() } else { format!("Varnada {} (V{})", k + 1, k + 1) };
            row(name, v, Rasi::of(v).0 as f64 * 30.0 + nak_deg)
        })
        .collect();
    let hl_d1 = special::longitude(chart, SpecialPoint::HoraLagna).unwrap_or(0.0);
    rows.push(row("Hora Lagna (HL)".into(), hl, chart.nak_point(hl_d1, n)));
    rows
}

/// `tp_year` and `varsha_year` are the tab's, used until a year is chosen here.
pub fn varnadas_window(ctx: &egui::Context, tool: &mut VarnadasTool, natal: &Chart, tp_year: i32, varsha_year: i32) {
    let mut open = tool.open;
    let narrow = crate::widgets::narrow(ctx);
    crate::widgets::window(ctx, "Varnadas").open(&mut open).resizable(false).vscroll(false).show(ctx, |ui| {
        if narrow {
            ui.set_min_width(ctx.content_rect().width() - 48.0);
        }
        let Some((chart, note)) = tool.chart.ui(ui, natal, tp_year, varsha_year) else { return };
        let chart = &chart;
        crate::widgets::row(ui, |ui| {
            ui.label(tr("Chart:"));
            egui::ComboBox::from_id_salt("varnadas_varga").selected_text(varga::varga_title(tool.varga)).show_ui(
                ui,
                |ui| {
                    for n in varga::VARGAS {
                        ui.selectable_value(&mut tool.varga, n, varga::varga_title(n));
                    }
                },
            );
        });
        let n = tool.varga;
        let dn = varga::short_name(n).replacen('D', "D-", 1);
        ui.small(trf!("From the lagna and hora lagna of {dn}; houses from its lagna", dn = dn) + &note);
        ui.separator();
        let rows = varnada_rows(chart, n);
        if rows.is_empty() {
            ui.label(tr("No hora lagna: sunrise could not be found here."));
            return;
        }
        let max_h = ctx.content_rect().height() * 0.6;
        egui::ScrollArea::vertical().max_height(max_h).show(ui, |ui| {
            if narrow {
                egui::Grid::new("varnadas").num_columns(2).striped(true).spacing([10.0, 2.0]).show(ui, |ui| {
                    for r in &rows {
                        ui.label(egui::RichText::new(&r[0]).strong());
                        ui.vertical(|ui| {
                            ui.monospace(&r[1]);
                            ui.label(
                                egui::RichText::new(trf!("{position} · house {house}", position = r[2], house = r[3]))
                                    .weak()
                                    .small(),
                            );
                        });
                        ui.end_row();
                    }
                });
            } else {
                egui::Grid::new("varnadas").num_columns(4).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for h in ["Varnada", tr("Position"), "Nakshatra (pada)", tr("House")] {
                        ui.label(egui::RichText::new(h).strong());
                    }
                    ui.end_row();
                    for (i, r) in rows.iter().enumerate() {
                        if i == rows.len() - 1 {
                            // The hora lagna, for reference, set apart.
                            for _ in 0..4 {
                                ui.separator();
                            }
                            ui.end_row();
                        }
                        ui.label(&r[0]);
                        ui.monospace(&r[1]);
                        ui.label(&r[2]);
                        ui.label(&r[3]);
                        ui.end_row();
                    }
                });
            }
        });
        ui.separator();
        if ui.button(tr("Copy")).on_hover_text(tr("Copy the list as text")).clicked() {
            let lines: Vec<String> = rows
                .iter()
                .map(|r| format!("{:<20} {:>14}  {:<18} {}", r[0], r[1], r[2], r[3]).trim_end().to_string())
                .collect();
            ui.ctx().copy_text(format!("Varnadas ({dn}{note})\n{}\n", lines.join("\n")));
        }
    });
    tool.open = open;
}

/// The Chart Deities window: the ruling deity of every point's part of its
/// sign in a divisional chart (D-2 … D-60; D-5, D-6, D-8 and D-11 have none).
pub struct DeitiesTool {
    pub open: bool,
    pub varga: u32,
    pub chart: AnnualPicker,
}

impl Default for DeitiesTool {
    fn default() -> Self {
        DeitiesTool { open: false, varga: 9, chart: Default::default() }
    }
}

/// (group, name in English, longitude) of the points shown: lagna and planets, the
/// special lagnas and the upagrahas.
pub(crate) fn deity_points(chart: &Chart) -> Vec<(&'static str, &'static str, Option<f64>)> {
    use jyotish::special::{self, SpecialPoint};
    let mut out = vec![(tr("Planets"), "Lagna", Some(chart.lagna))];
    out.extend(Planet::ALL.iter().map(|p| (tr("Planets"), p.name(), Some(chart.pos(*p).lon))));
    for (group, list) in
        [(tr("Special lagnas"), &SpecialPoint::LAGNAS[..]), ("Upagrahas", &SpecialPoint::UPAGRAHAS[..])]
    {
        out.extend(list.iter().map(|&sp| (group, sp.name(), special::longitude(chart, sp))));
    }
    out
}

/// `tp_year` and `varsha_year` are the tab's, used until a year is chosen here.
pub fn deities_window(ctx: &egui::Context, tool: &mut DeitiesTool, natal: &Chart, tp_year: i32, varsha_year: i32) {
    use jyotish::deities::{deity, VARGAS};
    let mut open = tool.open;
    let narrow = crate::widgets::narrow(ctx);
    crate::widgets::window(ctx, "Chart Deities").open(&mut open).resizable(false).vscroll(false).show(ctx, |ui| {
        if narrow {
            ui.set_min_width(ctx.content_rect().width() - 48.0);
        }
        let Some((chart, note)) = tool.chart.ui(ui, natal, tp_year, varsha_year) else { return };
        let chart = &chart;
        if !VARGAS.contains(&tool.varga) {
            tool.varga = 9;
        }
        crate::widgets::row(ui, |ui| {
            ui.label(tr("Chart:"));
            egui::ComboBox::from_id_salt("deities_varga").selected_text(varga::varga_title(tool.varga)).show_ui(
                ui,
                |ui| {
                    for n in VARGAS {
                        ui.selectable_value(&mut tool.varga, n, varga::varga_title(n));
                    }
                },
            );
        });
        let n = tool.varga;
        let dn = varga::short_name(n).replacen('D', "D-", 1);

        let what = if n == 30 {
            trf!("The deity ruling each point's part (the degree in the sign) in {dn}.", dn = dn)
        } else {
            trf!("The deity ruling each point's part of the sign in {dn}.", dn = dn)
        };
        ui.small(format!("{}{note}", what.trim_end_matches('.')));
        ui.separator();
        // (group, name, position in D-n, part, deity)
        let rows: Vec<(&str, &'static str, String, String, String)> = deity_points(chart)
            .into_iter()
            .map(|(group, name, lon)| match lon.and_then(|l| deity(l, n).map(|d| (l, d))) {
                Some((lon, d)) => {
                    let r = varga::varga_rasi(lon, n);
                    let pos = format!("{} {}", r.abbr(), jyotish::fmt_dms(varga::varga_degree(lon, n)));
                    (group, name, pos, d.part.to_string(), tr(d.name).to_string())
                }
                None => (group, name, "—".into(), String::new(), String::new()),
            })
            .collect();
        let max_h = ctx.content_rect().height() * if narrow { 0.6 } else { 0.7 };
        egui::ScrollArea::vertical().max_height(max_h).show(ui, |ui| {
            let columns = if narrow { 2 } else { 4 };
            egui::Grid::new("deities").num_columns(columns).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                if !narrow {
                    for h in [tr("Point"), tr("Position"), tr("Part"), tr("Deity")] {
                        ui.label(egui::RichText::new(h).strong());
                    }
                    ui.end_row();
                }
                let mut group = "";
                for (g, name, pos, part, deity) in &rows {
                    if *g != group {
                        group = g;
                        if *g != tr("Planets") {
                            ui.label(egui::RichText::new(*g).italics().weak());
                            ui.end_row();
                        }
                    }
                    let planet = Planet::ALL.into_iter().find(|p| p.name() == *name);
                    let label = egui::RichText::new(tr(name));
                    let label = match (planet, *name) {
                        (Some(p), _) => label.color(theme::planet_color(p)),
                        (None, "Lagna") => label.color(theme::pal().lagna),
                        _ => label,
                    };
                    if narrow {
                        ui.label(label.strong());
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(deity.as_str()).strong());
                            ui.label(
                                egui::RichText::new(trf!("{pos} · part {part}", pos = pos, part = part)).weak().small(),
                            );
                        });
                    } else {
                        ui.label(label);
                        ui.monospace(pos);
                        ui.label(part);
                        ui.label(egui::RichText::new(deity.as_str()).strong());
                    }
                    ui.end_row();
                }
            });
        });
        ui.separator();
        if ui.button(tr("Copy")).on_hover_text(tr("Copy the list as text")).clicked() {
            let lines: Vec<String> = rows
                .iter()
                .map(|(_, name, pos, part, deity)| {
                    format!("{:<16} {pos:>14}  {part:>3}  {deity}", tr(name)).trim_end().to_string()
                })
                .collect();
            ui.ctx().copy_text(format!("Chart deities ({dn}{note})\n{}\n", lines.join("\n")));
        }
    });
    tool.open = open;
}

/// Tools ▸ Avasthas: every graha's age, alertness, mood, activity and the
/// activity's intensity for each group of name sounds (rasi chart).
#[derive(Default)]
pub struct AvasthasTool {
    pub open: bool,
    pub chart: AnnualPicker,
}

pub fn avasthas_window(ctx: &egui::Context, tool: &mut AvasthasTool, natal: &Chart, tp_year: i32, varsha_year: i32) {
    use jyotish::avastha::{avasthas, Intensity, ACTIVITIES, SOUND_GROUPS};
    let mut open = tool.open;
    let narrow = crate::widgets::narrow(ctx);
    crate::widgets::window(ctx, "Avasthas").open(&mut open).resizable(false).vscroll(false).show(ctx, |ui| {
        if narrow {
            ui.set_min_width(ctx.content_rect().width() - 48.0);
        }
        let Some((chart, note)) = tool.chart.ui(ui, natal, tp_year, varsha_year) else { return };
        let rows = avasthas(&chart);
        ui.small(tr("Planetary states in the rasi chart (D-1)").to_string() + &note);
        ui.separator();
        let strong = |t: &str| egui::RichText::new(t).strong();
        let planet = |p: Planet| egui::RichText::new(tr(p.name())).color(theme::planet_color(p));
        let max_h = ctx.content_rect().height() * if narrow { 0.6 } else { 0.7 };
        // Wide tables: scroll sideways on a phone, take their width elsewhere.
        let scroll = if narrow { egui::ScrollArea::both() } else { egui::ScrollArea::vertical() };
        scroll.max_height(max_h).show(ui, |ui| {
            egui::Grid::new("avasthas_states").num_columns(4).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                ui.label(strong(tr("Planet")));
                ui.label(strong(tr("Age")))
                    .on_hover_text(tr("Baladi: the degree in the sign (reversed in even signs)"));
                ui.label(strong(tr("Alertness")))
                    .on_hover_text(tr("Jagradadi: exalted or own sign, friend's or neutral's, enemy's or debilitated"));
                ui.label(strong(tr("Mood"))).on_hover_text(tr("Deeptadi states, with Lajjita and Garvita"));
                ui.end_row();
                for a in &rows {
                    ui.label(planet(a.planet));
                    ui.label(tr(a.age.name()));
                    ui.label(tr(a.alertness.name()));
                    let moods: Vec<&str> = a.moods.iter().map(|m| tr(m.name())).collect();
                    ui.label(moods.join(", "));
                    ui.end_row();
                }
            });
            ui.add_space(10.0);
            egui::Grid::new("avasthas_activity").num_columns(7).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                ui.label(strong(tr("Planet")));
                ui.label(strong(tr("Activity"))).on_hover_text(tr("Sayanaadi: the most important of the states"));
                for (i, sounds) in SOUND_GROUPS.iter().enumerate() {
                    ui.label(strong(&trf!("Intensity {i}", i = i + 1)))
                        .on_hover_text(trf!("For a name whose first sound is one of: {sounds}", sounds = sounds));
                }
                ui.end_row();
                let weak = ui.visuals().weak_text_color();
                for a in &rows {
                    ui.label(planet(a.planet));
                    ui.label(tr(ACTIVITIES[a.activity - 1]));
                    for i in a.intensity {
                        let t = egui::RichText::new(tr(i.name()));
                        ui.label(match i {
                            Intensity::Cheshta => t.strong(),
                            Intensity::Drishti => t,
                            Intensity::Vicheshta => t.color(weak),
                        });
                    }
                    ui.end_row();
                }
            });
        });
        ui.separator();
        if ui.button(tr("Copy")).on_hover_text(tr("Copy the tables as text")).clicked() {
            let mut t =
                format!("Avasthas (D-1{note})\n{:<8} {:<20} {:<18} Mood\n", tr("Planet"), tr("Age"), tr("Alertness"));
            for a in &rows {
                let moods: Vec<&str> = a.moods.iter().map(|m| tr(m.name())).collect();
                t.push_str(&format!(
                    "{:<8} {:<20} {:<18} {}\n",
                    tr(a.planet.name()),
                    tr(a.age.name()),
                    tr(a.alertness.name()),
                    moods.join(", ")
                ));
            }
            t.push_str(&format!("\n{:<8} {:<20}", tr("Planet"), tr("Activity")));
            for i in 1..=5 {
                t.push_str(&format!(" {:<18}", trf!("Intensity {i}", i = i)));
            }
            t.push('\n');
            for a in &rows {
                t.push_str(&format!("{:<8} {:<20}", tr(a.planet.name()), tr(ACTIVITIES[a.activity - 1])));
                for i in a.intensity {
                    t.push_str(&format!(" {:<18}", tr(i.name())));
                }
                t = t.trim_end().to_string() + "\n";
            }
            ui.ctx().copy_text(t);
        }
    });
    tool.open = open;
}

/// Time ▸ Dasha Compression: squeeze the current tab's natal dasas into a
/// number of years.
#[derive(Default)]
pub struct CompressionTool {
    pub open: bool,
    pub text: String,
    error: Option<String>,
}

impl CompressionTool {
    /// Open, showing the tab's current compression (if any).
    pub fn show(&mut self, current: Option<f64>) {
        self.open = true;
        self.text = current.map(crate::dasa_view::fmt_years).unwrap_or_default();
        self.error = None;
    }
}

/// `years` is the current tab's compression (None = off).
pub fn compression_window(ctx: &egui::Context, tool: &mut CompressionTool, years: &mut Option<f64>) {
    let mut open = tool.open;
    crate::widgets::window(ctx, "Dasha Compression").open(&mut open).resizable(false).show(ctx, |ui| {
        ui.set_max_width((ctx.content_rect().width() - 48.0).min(420.0));
        ui.add(
            egui::Label::new(tr(
                "This tool compresses dashas for shorter life-spans, useful for mundane charts or inaugurations.",
            ))
            .wrap(),
        );
        ui.add_space(6.0);
        let mut apply = false;
        ui.horizontal(|ui| {
            ui.label(tr("Years:"));
            let edit = ui.add(egui::TextEdit::singleline(&mut tool.text).desired_width(60.0).hint_text("e.g. 4"));
            apply = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            apply |= ui.button(tr("Apply")).clicked();
            if ui.add_enabled(years.is_some(), egui::Button::new(tr("Off"))).clicked() {
                *years = None;
                tool.text.clear();
                tool.error = None;
            }
        });
        if apply {
            match tool.text.trim().replace(',', ".").parse::<f64>() {
                Ok(y) if y > 0.0 && y <= 1000.0 => {
                    *years = Some(y);
                    tool.error = None;
                }
                _ => tool.error = Some(tr("Enter a number of years greater than 0.").into()),
            }
        }
        if let Some(e) = &tool.error {
            ui.colored_label(Color32::RED, e);
        }
        ui.small(match years {
            Some(y) => trf!("This chart's dasas now run a full cycle in {years} years from birth (TP and Varshaphala panels unchanged).", years = crate::dasa_view::fmt_years(*y)),
            None => tr("Off: dasas run at their normal length.").into(),
        });
    });
    tool.open = open;
}

#[cfg(test)]
mod annual_picker_tests {
    use super::*;
    use crate::planet_info::Source;

    fn blair() -> Chart {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/TonyBlair.jhd");
        let birth = jyotish::fileio::load(std::path::Path::new(file)).unwrap();
        Chart::compute(&birth, Default::default()).unwrap()
    }

    /// The picker's chart and note after one frame.
    fn pick(picker: &mut AnnualPicker, natal: &Chart, tp_year: i32, varsha_year: i32) -> (Chart, String) {
        let mut out = None;
        let mut frame = egui::Context::default().run_ui(Default::default(), |ui| {
            out = picker.ui(ui, natal, tp_year, varsha_year);
        });
        frame.textures_delta.clear();
        out.unwrap()
    }

    #[test]
    fn follows_the_tab_until_a_year_is_chosen() {
        let natal = blair();
        let mut p = AnnualPicker::default();
        assert_eq!(pick(&mut p, &natal, 2000, 2001).0.jd_ut, natal.jd_ut);
        p.source = Source::Tp;
        assert_eq!(pick(&mut p, &natal, 2000, 2001).1, " · TP 2000");
        assert_eq!(pick(&mut p, &natal, 2003, 2001).1, " · TP 2003");
        p.source = Source::Varsha;
        let (chart, note) = pick(&mut p, &natal, 2003, 2001);
        assert_eq!(note, " · Varshaphala 2001");
        assert_eq!(chart.jd_ut, jyotish::tajaka::annual_moment(&natal, 2001).unwrap());
        p.year = Some(2010);
        assert_eq!(pick(&mut p, &natal, 2003, 2001).1, " · Varshaphala 2010");
    }

    #[test]
    fn a_change_of_place_alone_gives_another_chart() {
        let natal = blair();
        let mut birth = natal.birth.clone();
        birth.latitude = -birth.latitude;
        let moved = Chart::compute(&birth, natal.settings).unwrap();
        assert_eq!(moved.jd_ut, natal.jd_ut);
        let mut p = AnnualPicker { source: Source::Varsha, ..Default::default() };
        let first = pick(&mut p, &natal, 2001, 2001).0;
        assert_ne!(pick(&mut p, &moved, 2001, 2001).0.lagna, first.lagna);
    }
}

#[cfg(test)]
mod bindu_tests {
    use super::*;
    use crate::planet_info::Source;

    /// JH's North Indian SAV of Blair's natal, TP and Varshaphala charts
    /// (`TP_Varsha_Check/northAsh_*.png`), by house from the lagna.
    #[test]
    fn north_sav_as_jh() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/TonyBlair.jhd");
        let birth = jyotish::fileio::load(std::path::Path::new(file)).unwrap();
        let natal = Chart::compute(&birth, Default::default()).unwrap();
        for (source, jh) in [
            (Source::Natal, [24, 29, 26, 26, 24, 26, 29, 26, 30, 39, 36, 22]),
            (Source::Tp, [25, 27, 28, 33, 26, 39, 26, 29, 27, 25, 33, 19]),
            (Source::Varsha, [27, 28, 39, 32, 26, 31, 23, 25, 20, 26, 32, 28]),
        ] {
            let c = match source {
                Source::Natal => natal.clone(),
                _ => AnnualPicker::default().annual(&natal, source == Source::Tp, 2026).unwrap(),
            };
            let av = Ashtakavarga::compute(|p| c.rasi(p), c.lagna_rasi());
            assert_eq!(by_house(&av.sav, c.lagna_rasi()), jh, "{source:?}");
        }
    }
}
