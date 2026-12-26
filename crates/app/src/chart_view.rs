//! Chart rendering: South Indian (rasi-based) and North Indian (house-based).

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Stroke, Ui, Vec2};
use jyotish::chart::Body;
use jyotish::ephemeris::NodeType;
use jyotish::karaka::{karaka_of, Karaka};
use jyotish::special::{self, SpecialPoint};
use jyotish::strength::Positions;
use jyotish::western::HouseSystem;
use jyotish::{arudha, varga, Chart, Planet, Rasi};

use crate::theme;

/// How the 12 signs are laid out; one setting for the whole app.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layout {
    /// Signs in fixed boxes around a 4×4 grid.
    South,
    /// Houses in fixed places (lagna at the top centre), signs as numbers.
    North,
}

impl Layout {
    pub fn key(self) -> &'static str {
        match self {
            Layout::South => "south",
            Layout::North => "north",
        }
    }

    pub fn from_key(s: &str) -> Option<Layout> {
        [Layout::South, Layout::North].into_iter().find(|l| l.key() == s)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ChartStyle {
    /// Planet abbreviations with degrees and karaka marks (D-1/D-9 panels).
    Detailed,
    /// Sign and house numbers in the corners, planets only (D-3 panel).
    Compact,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ChartOptions {
    pub varga: u32,
    pub style: ChartStyle,
    pub show_outer: bool,
    pub show_arudhas: bool,
    pub show_special_lagnas: bool,
    pub show_upagrahas: bool,
    /// The varnadas of the twelve houses (VL, V2 … V12) and the hora lagna.
    pub show_varnadas: bool,
    /// Aspects to highlight, if any.
    pub highlight: Option<Highlight>,
    /// Count houses from a planet's sign or a house instead of the lagna
    /// (display only).
    pub rotate_to: Option<Rotation>,
    /// Show the birth data in the centre of the chart.
    pub show_birth_data: bool,
    /// Show chara karaka abbreviations next to planets.
    pub show_karakas: bool,
    /// Mark the birth hora lord with "HL".
    pub show_hora_lord: bool,
    /// Mark the yogi, duplicate yogi and avayogi planets ("Yg", "2Yg", "Av").
    pub show_yogi: bool,
    /// Draw the dagdha rashis' sign glyphs (numbers in North Indian charts) in red.
    pub show_dagdha: bool,
    /// Also show Rahu by the other node type (true if the settings use mean,
    /// and vice versa) as "NN". Display only.
    pub show_other_node: bool,
    /// Show the Bhrigu Bindu as "BB".
    pub show_bhrigu_bindu: bool,
    /// Show the Tithi Pravesha (annual) chart of the tab's TP year.
    pub tp: bool,
    /// Show the Varshaphala (Tajaka annual) chart of the tab's year, with muntha.
    pub varsha: bool,
    /// Bhava chalit (D-1 only): bodies in the houses of `chalit_houses`
    /// whose middles are the cusps, each house drawn in the sign counted
    /// from the lagna's.
    pub chalit: bool,
    pub chalit_houses: HouseSystem,
}

/// An aspect highlight on a chart.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Highlight {
    /// Signs aspected by a planet (graha drishti), from its sign in this chart.
    PlanetAspects(Planet),
    /// Signs aspected by a sign (rasi drishti).
    SignAspects(Rasi),
    /// Signs with argala (blue) and virodhaargala (red) on a sign and the
    /// planets in it.
    Argala(Rasi),
    /// Signs holding planets that aspect a sign by graha drishti, each in
    /// the aspecting planet's colour.
    ReceivedAspects(Rasi),
}

/// Signs to highlight, each set in its colour, and the sign they relate to
/// (outlined thinly).
struct SignHighlight {
    sets: Vec<(Vec<Rasi>, Color32)>,
    source: (Rasi, Color32),
}

fn highlight_signs(chart: &Chart, n: u32, h: Highlight) -> SignHighlight {
    match h {
        Highlight::PlanetAspects(p) => {
            let from = varga::varga_rasi(chart.pos(p).lon, n);
            let color = theme::planet_color(p);
            SignHighlight { sets: vec![(p.aspected_rasis(from), color)], source: (from, color) }
        }
        Highlight::SignAspects(src) => {
            let color = theme::pal().sign_aspect;
            let signs = Rasi::ALL.into_iter().filter(|r| src.aspects(*r)).collect();
            SignHighlight { sets: vec![(signs, color)], source: (src, color) }
        }
        Highlight::ReceivedAspects(target) => {
            let sets = Planet::GRAHAS
                .into_iter()
                .filter_map(|p| {
                    let from = varga::varga_rasi(chart.pos(p).lon, n);
                    p.aspected_rasis(from).contains(&target).then(|| (vec![from], theme::planet_color(p)))
                })
                .collect();
            SignHighlight { sets, source: (target, theme::pal().text) }
        }
        Highlight::Argala(target) => {
            let a = jyotish::argala::argala_on(&Positions::from_chart(chart, n), target);
            let pal = theme::pal();
            SignHighlight { sets: vec![(a.argala, pal.argala), (a.virodha, pal.virodha)], source: (target, pal.text) }
        }
    }
}

/// What a rotated chart counts its houses from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rotation {
    /// The sign the planet is in.
    Planet(Planet),
    /// A sign (picked as a house: "Rotate Chart to 7th").
    Sign(Rasi),
}

impl Rotation {
    /// The sign that becomes the 1st house in D-`n`.
    pub fn first(self, chart: &Chart, n: u32) -> Rasi {
        match self {
            Rotation::Planet(p) => varga::varga_rasi(chart.pos(p).lon, n),
            Rotation::Sign(r) => r,
        }
    }

    /// "Mars", or "7th house" (from the lagna in D-`n`).
    pub fn name(self, chart: &Chart, n: u32) -> String {
        match self {
            Rotation::Planet(p) => crate::i18n::tr(p.name()).to_string(),
            Rotation::Sign(r) => trf!(
                "{house} house",
                house = crate::chart_view::house_ordinal(chart.varga_rasi(Body::Lagna, n).count_to(r))
            ),
        }
    }
}

/// Something that can be right-clicked on a chart.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Body(Body),
    Sign(Rasi),
    /// The house a sign is (its house number; in a North Indian chart, the
    /// house's empty space).
    House(Rasi),
    /// Rahu by the node type not chosen in the settings ("NN").
    OtherNode(NodeType),
    /// A special lagna or an upagraha, when shown.
    Special(SpecialPoint),
    /// A varnada (VL, V2 … V12) or the hora lagna shown with them.
    Varnada,
}

impl ChartOptions {
    pub fn new(varga: u32, style: ChartStyle) -> Self {
        ChartOptions {
            varga,
            style,
            show_outer: true,
            show_arudhas: false,
            show_special_lagnas: false,
            show_upagrahas: false,
            show_varnadas: false,
            highlight: None,
            rotate_to: None,
            show_birth_data: varga == 1,
            show_karakas: varga == 1,
            show_hora_lord: varga == 1,
            show_yogi: false,
            show_dagdha: false,
            show_other_node: false,
            show_bhrigu_bindu: false,
            tp: false,
            varsha: false,
            chalit: false,
            chalit_houses: HouseSystem::Porphyry,
        }
    }

    /// Whether the chart is drawn as a bhava chalit.
    pub fn shows_chalit(&self) -> bool {
        self.chalit && self.varga == 1
    }

    /// Which of the tab's charts this panel shows.
    pub fn source(&self) -> crate::planet_info::Source {
        crate::planet_info::Source::from_flags(self.tp, self.varsha)
    }
}

struct Item {
    /// The chart body behind a label (None for arudhas etc.).
    target: Option<Target>,
    label: String,
    color: Color32,
    degree: Option<String>,
    /// Order in the cell (degrees from the start of its sign or bhava).
    order: f64,
    /// Small marks above the degree (karaka, hora lord), each with its colour.
    sup: Vec<(String, Color32)>,
}

/// Grid cell (row, column) of each rasi in the South Indian layout.
pub fn cell_of(r: Rasi) -> (usize, usize) {
    match r.0 {
        11 => (0, 0),
        0 => (0, 1),
        1 => (0, 2),
        2 => (0, 3),
        3 => (1, 3),
        4 => (2, 3),
        5 => (3, 3),
        6 => (3, 2),
        7 => (3, 1),
        8 => (3, 0),
        9 => (2, 0),
        _ => (1, 0),
    }
}

/// "1st", "2nd", "11th"…
pub fn ordinal(n: i32) -> String {
    let suffix = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

// i18n: translated where shown.
const HOUSE_ORDINALS: [&str; 12] =
    ["1st", "2nd", "3rd", "4th", "5th", "6th", "7th", "8th", "9th", "10th", "11th", "12th"];

/// [`ordinal`] of a house (or a rank) as displayed, in the language in use;
/// `ordinal` itself is the English one, a key of the descriptions.
pub fn house_ordinal(n: i32) -> &'static str {
    crate::i18n::tr(HOUSE_ORDINALS[(n - 1).rem_euclid(12) as usize])
}

/// "Mean Node" or "True Node".
pub fn node_title(node: jyotish::ephemeris::NodeType) -> &'static str {
    match node {
        jyotish::ephemeris::NodeType::Mean => crate::i18n::tr("Mean Node"),
        jyotish::ephemeris::NodeType::True => crate::i18n::tr("True Node"),
    }
}

/// "mean node" or "true node", inside a sentence.
pub fn node_lower(node: jyotish::ephemeris::NodeType) -> &'static str {
    match node {
        jyotish::ephemeris::NodeType::Mean => crate::i18n::tr("mean node"),
        jyotish::ephemeris::NodeType::True => crate::i18n::tr("true node"),
    }
}

/// Draw `chart` in `rect` in the South or North Indian layout. `karakas` labels
/// planets; `center` lines are written in the middle (South Indian only: the
/// North Indian centre is taken by the houses).
/// Returns the screen rectangles of body labels and sign glyphs for
/// hit-testing (bodies first, so they win where they overlap).
#[allow(clippy::too_many_arguments)]
pub fn draw(
    ui: &Ui,
    rect: Rect,
    chart: &Chart,
    opts: &ChartOptions,
    karakas: &[(Planet, Karaka)],
    center: &[String],
    layout: Layout,
    muntha: Option<f64>,
) -> Vec<(Rect, Target)> {
    let mut hits: Vec<(Rect, Target)> = Vec::new();
    let mut sign_hits: Vec<(Rect, Target)> = Vec::new();
    let painter = ui.painter_at(rect.expand(1.0));
    let n = opts.varga;
    let cell = Vec2::new(rect.width() / 4.0, rect.height() / 4.0);
    let cell_rect = |r: Rasi| {
        let (row, col) = cell_of(r);
        Rect::from_min_size(rect.min + Vec2::new(col as f32 * cell.x, row as f32 * cell.y), cell)
    };

    // Collect items per rasi.
    let mut items: Vec<Vec<Item>> = (0..12).map(|_| Vec::new()).collect();
    let lagna_lon = chart.lagna;
    let lagna_rasi = varga::varga_rasi(lagna_lon, n);
    // Houses are counted from the lagna, or from a planet when the chart is
    // rotated (display only; arudhas etc. still use the lagna).
    let house_ref = opts.rotate_to.map_or(lagna_rasi, |rot| rot.first(chart, n));
    let hora_lord = if opts.show_hora_lord { jyotish::shadbala::birth_hora_lord(chart) } else { None };
    let yogis = opts.show_yogi.then(|| jyotish::panchanga::yogi_avayogi(chart));
    // Dagdha rashis come from the birth tithi, so they are the same in every varga.
    let dagdha: Vec<Rasi> = if opts.show_dagdha {
        jyotish::panchanga::dagdha_rashis(jyotish::panchanga::birth_tithi(chart).0).to_vec()
    } else {
        Vec::new()
    };
    let sign_color = |r: Rasi| if dagdha.contains(&r) { theme::pal().virodha } else { theme::pal().text };
    // Bhava chalit: a body goes to the sign that is its house from the
    // lagna's sign, with its own sign after the degree when that differs.
    let chalit = opts.shows_chalit().then(|| jyotish::western::chalit(chart, opts.chalit_houses));
    let place = |lon: f64| -> (Rasi, f64) {
        match &chalit {
            Some(c) => {
                let h = c.house_of(lon);
                (lagna_rasi.nth(h as i32), jyotish::norm360(lon - c.starts[h - 1]))
            }
            None => (varga::varga_rasi(lon, n), varga::varga_degree(lon, n)),
        }
    };
    let degree_text = |lon: f64, cell: Rasi| {
        let d = jyotish::fmt_dm(varga::varga_degree(lon, n));
        let own = Rasi::of(lon);
        if chalit.is_some() && own != cell {
            format!("{d}{}", own.glyph())
        } else {
            d
        }
    };
    let push_body = |items: &mut Vec<Vec<Item>>, body: Body| {
        let lon = chart.lon(body);
        let (r, order) = place(lon);
        let (label, color, sup) = match body {
            Body::Lagna => ("As".to_string(), theme::pal().lagna, Vec::new()),
            Body::Planet(p) => {
                let retro = !p.is_node() && chart.pos(p).retrograde();
                let label = format!("{}{}", p.abbr(), if retro { "R" } else { "" });
                let mut sup = Vec::new();
                if opts.show_karakas {
                    if let Some(k) = karaka_of(karakas, p) {
                        sup.push((k.abbr(karakas.len() == 8).to_string(), theme::pal().text));
                    }
                }
                if opts.show_hora_lord && hora_lord == Some(p) {
                    sup.push(("HL".to_string(), theme::planet_color(p)));
                }
                if let Some((yogi, dup, avayogi)) = yogis {
                    for (q, mark) in [(yogi, "Yg"), (dup, "2Yg"), (avayogi, "Av")] {
                        if q == p {
                            sup.push((mark.to_string(), theme::planet_color(p)));
                        }
                    }
                }
                (label, theme::planet_color(p), sup)
            }
        };
        let degree = Some(degree_text(lon, r));
        items[r.idx()].push(Item { target: Some(Target::Body(body)), label, color, degree, order, sup });
    };
    push_body(&mut items, Body::Lagna);
    for p in Planet::ALL {
        if p.is_outer() && !opts.show_outer {
            continue;
        }
        push_body(&mut items, Body::Planet(p));
    }
    if opts.show_other_node {
        let s = chart.settings;
        let other = s.node.other();
        if let Ok(pos) = (jyotish::Settings { node: other, ..s }).planet(chart.jd_ut, Planet::Rahu) {
            let (r, order) = place(pos.longitude);
            items[r.idx()].push(Item {
                target: Some(Target::OtherNode(other)),
                label: "NN".into(),
                color: theme::planet_color(Planet::Rahu),
                degree: Some(degree_text(pos.longitude, r)),
                order,
                sup: Vec::new(),
            });
        }
    }
    if opts.show_bhrigu_bindu {
        let lon = special::bhrigu_bindu(chart);
        let (r, order) = place(lon);
        items[r.idx()].push(Item {
            target: None,
            label: "BB".into(),
            color: theme::pal().special,
            degree: Some(degree_text(lon, r)),
            order,
            sup: Vec::new(),
        });
    }
    // Sort each cell by degree within the varga sign, like JH.
    for list in items.iter_mut() {
        list.sort_by(|a, b| a.order.total_cmp(&b.order));
    }

    let mut extras: Vec<Vec<Item>> = (0..12).map(|_| Vec::new()).collect();
    // Special lagnas and upagrahas can be right-clicked (Lagna Info, Upagrahas).
    let mut add_special = |sp: SpecialPoint, color: Color32| {
        if let Some(lon) = special::longitude(chart, sp) {
            // A varga's own Varnada lagna (not the D-1 one taken there).
            let r = match special::varga_longitude(chart, sp, n) {
                Some(v) if sp == SpecialPoint::VarnadaLagna && n != 1 => Rasi::of(v),
                _ => place(lon).0,
            };
            extras[r.idx()].push(Item {
                target: Some(Target::Special(sp)),
                label: sp.abbr().into(),
                color,
                degree: None,
                order: 0.0,
                sup: Vec::new(),
            });
        }
    };
    if opts.show_special_lagnas {
        // The Varnada lagna is among the varnadas when they are shown.
        SpecialPoint::LAGNAS
            .into_iter()
            .filter(|&sp| !(opts.show_varnadas && sp == SpecialPoint::VarnadaLagna))
            .for_each(|sp| add_special(sp, theme::pal().special));
    }
    if opts.show_upagrahas {
        SpecialPoint::UPAGRAHAS.into_iter().for_each(|sp| add_special(sp, theme::pal().upagraha));
    }
    // Varnadas: from this chart's own lagna and hora lagna, so in their own
    // signs, not the D-1 varnadas' signs here (JH); the bhava chalit does not
    // move them. The hora lagna is shown with them unless already shown.
    if opts.show_varnadas {
        if let Some((vs, hl)) = special::varga_varnadas(chart, n) {
            let mut push = |lon: f64, label: String, color: Color32| {
                extras[Rasi::of(lon).idx()].push(Item {
                    target: Some(Target::Varnada),
                    label,
                    color,
                    degree: None,
                    order: 0.0,
                    sup: Vec::new(),
                });
            };
            for (k, &v) in vs.iter().enumerate() {
                push(v, special::varnada_label(k + 1), theme::pal().varnada);
            }
            if !opts.show_special_lagnas {
                push(hl, SpecialPoint::HoraLagna.abbr().into(), theme::pal().special);
            }
        }
    }
    // Varshaphala charts: the muntha, in the lagna's colour.
    if let Some(m) = muntha {
        let (r, _) = place(m);
        extras[r.idx()].push(Item {
            target: None,
            label: "Mu".into(),
            color: theme::pal().lagna,
            degree: None,
            order: 0.0,
            sup: Vec::new(),
        });
    }
    // Arudhas keep their usual signs: the bhava chalit does not move them.
    if opts.show_arudhas {
        let pos = Positions::from_chart(chart, n);
        for (i, r) in
            arudha::bhava_arudhas(&pos, lagna_rasi, arudha::ArudhaRules::of(&chart.settings)).iter().enumerate()
        {
            extras[r.idx()].push(Item {
                target: None,
                label: arudha::arudha_label(i + 1),
                color: theme::pal().arudha,
                degree: None,
                order: 0.0,
                sup: Vec::new(),
            });
        }
    }

    let highlight = opts.highlight.map(|h| highlight_signs(chart, n, h));

    if layout == Layout::North {
        crate::widgets::content_box(ui, rect);
        return draw_north(&painter, rect, opts, &items, &extras, house_ref, highlight, &sign_color);
    }

    crate::widgets::content_box(ui, rect);
    // Aspect highlight underneath everything else.
    if let Some(h) = highlight {
        for (signs, color) in h.sets {
            for r in signs {
                let cr = cell_rect(r);
                painter.rect_filled(cr, 0.0, color.gamma_multiply(0.18));
                painter.rect_stroke(cr.shrink(1.5), 0.0, Stroke::new(2.5, color), egui::StrokeKind::Inside);
            }
        }
        // Mark the aspecting sign (or the aspecting planet's sign) with a thin outline.
        let (src, color) = h.source;
        painter.rect_stroke(cell_rect(src).shrink(4.0), 0.0, Stroke::new(1.2, color), egui::StrokeKind::Inside);
    }
    let grid = Stroke::new(1.2, theme::pal().grid);
    for i in 1..4 {
        let x = rect.left() + i as f32 * cell.x;
        let y = rect.top() + i as f32 * cell.y;
        if i == 2 {
            painter.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.top() + cell.y)], grid);
            painter.line_segment([Pos2::new(x, rect.bottom() - cell.y), Pos2::new(x, rect.bottom())], grid);
            painter.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.left() + cell.x, y)], grid);
            painter.line_segment([Pos2::new(rect.right() - cell.x, y), Pos2::new(rect.right(), y)], grid);
        } else {
            painter.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], grid);
            painter.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], grid);
        }
    }

    let base = cell.y.min(cell.x * 1.05);
    for r in Rasi::ALL {
        let cr = cell_rect(r).shrink(3.0);
        let house = house_ref.count_to(r);
        // Arudhas etc. in the bottom-left corner first: the planets keep above them.
        let floor = draw_extras(&painter, cr, base, opts.style, &extras[r.idx()], &mut hits);
        match opts.style {
            ChartStyle::Detailed => {
                let size = base * 0.15;
                let g = painter.text(
                    cr.right_top() + Vec2::new(-4.0, -theme::ascent_slack(size)),
                    Align2::RIGHT_TOP,
                    r.glyph(),
                    theme::serif(size),
                    sign_color(r),
                );
                sign_hits.push((g.expand(4.0), Target::Sign(r)));
                let size = base * 0.155;
                let h = painter.text(
                    cr.right_bottom() + Vec2::new(0.0, theme::descent_slack(size)),
                    Align2::RIGHT_BOTTOM,
                    house_ordinal(house),
                    theme::serif(size),
                    theme::pal().text,
                );
                sign_hits.push((h.expand(4.0), Target::House(r)));
                draw_detailed(&painter, cr, base, &items[r.idx()], floor, &mut hits);
            }
            ChartStyle::Compact => {
                let f = theme::serif(base * 0.15);
                let at = cr.right_top() - Vec2::new(0.0, theme::ascent_slack(f.size));
                let g = painter.text(at, Align2::RIGHT_TOP, r.glyph(), f.clone(), sign_color(r));
                sign_hits.push((g.expand(4.0), Target::Sign(r)));
                let at = cr.right_bottom() + Vec2::new(0.0, theme::descent_slack(f.size));
                let h = painter.text(at, Align2::RIGHT_BOTTOM, house.to_string(), f, theme::pal().text);
                sign_hits.push((h.expand(4.0), Target::House(r)));
                draw_compact(&painter, cr, base, &items[r.idx()], floor, &mut hits);
            }
        }
    }

    if !center.is_empty() {
        let c = Rect::from_min_size(rect.min + cell, cell * 2.0).shrink(4.0);
        // Fit the block to the centre square: limited by its height, the widest
        // line, and the size used in a full-size chart.
        let mut size = (c.height() / (center.len() as f32 * 1.2 + 0.2)).min(base * 0.17);
        let widest = center
            .iter()
            .map(|l| painter.layout_no_wrap(l.clone(), theme::serif(size), theme::pal().text).size().x)
            .fold(0.0, f32::max);
        if widest > c.width() {
            size *= c.width() / widest;
        }
        let font = theme::serif(size);
        // Each line centred on its slot: the font's line box puts more room
        // above the capitals than below the baseline, so top-aligned lines
        // sat low in the square.
        let line_h = font.size * 1.2;
        let mut y = c.center().y - line_h * (center.len() as f32 - 1.0) / 2.0;
        for line in center {
            painter.text(Pos2::new(c.center().x, y), Align2::CENTER_CENTER, line, font.clone(), theme::pal().text);
            y += line_h;
        }
    }
    hits.into_iter().chain(sign_hits).collect()
}

/// The planets of a cell (detailed style), kept above `floor` (the top of the
/// arudha labels) when centring them would reach it.
fn draw_detailed(
    painter: &eframe::egui::Painter,
    cr: Rect,
    base: f32,
    items: &[Item],
    floor: f32,
    hits: &mut Vec<(Rect, Target)>,
) {
    if items.is_empty() {
        return;
    }
    // Keep clear of the sign glyph (top) and house label (bottom), and shrink
    // fonts when a cell is crowded.
    let n = items.len() as f32;
    let fit = |cr: Rect| {
        let avail_h = cr.height() * 0.95;
        let label_size = (base * 0.21).min(avail_h / (1.05 * n));
        let top = cr.center().y - label_size * 1.05 * n / 2.0 + label_size * 0.05;
        (label_size, top, top + label_size * 1.05 * n)
    };
    let mut cr = Rect::from_min_max(cr.min + Vec2::new(0.0, base * 0.08), cr.max - Vec2::new(0.0, base * 0.17));
    let (mut label_size, mut y, bottom) = fit(cr);
    if bottom > floor {
        cr.max.y = floor.max(cr.top() + base * 0.1);
        (label_size, y, _) = fit(cr);
    }
    let deg_size = label_size * 0.7;
    let sup_size = label_size * 0.42;
    let line_h = label_size * 1.05;

    let label_font = theme::serif(label_size);
    let deg_font = theme::serif(deg_size);
    let sup_font = theme::serif(sup_size);
    let widths: Vec<(f32, f32)> = items
        .iter()
        .map(|it| {
            let lw = painter.layout_no_wrap(it.label.clone(), label_font.clone(), it.color).size().x;
            let dw = it
                .degree
                .as_ref()
                .map(|d| painter.layout_no_wrap(d.clone(), deg_font.clone(), theme::pal().text).size().x)
                .unwrap_or(0.0);
            (lw, dw)
        })
        .collect();
    let max_l = widths.iter().map(|w| w.0).fold(0.0, f32::max);
    let max_d = widths.iter().map(|w| w.1).fold(0.0, f32::max);
    let block_w = max_l + label_size * 0.25 + max_d;
    let x0 = (cr.center().x - block_w / 2.0).max(cr.left() + 2.0);
    let dx = x0 + max_l + label_size * 0.25;
    for it in items {
        let row_mid = y + line_h * 0.55;
        let r = painter.text(Pos2::new(x0, row_mid), Align2::LEFT_CENTER, &it.label, label_font.clone(), it.color);
        if let Some(b) = it.target {
            hits.push((r, b));
        }
        if let Some(d) = &it.degree {
            painter.text(
                Pos2::new(dx, row_mid + label_size * 0.12),
                Align2::LEFT_CENTER,
                d,
                deg_font.clone(),
                theme::pal().text,
            );
        }
        if !it.sup.is_empty() {
            // Centre the marks over the degree, with a thin gap between them.
            let gap = sup_size * 0.3;
            let widths: Vec<f32> =
                it.sup.iter().map(|(t, c)| painter.layout_no_wrap(t.clone(), sup_font.clone(), *c).size().x).collect();
            let total = widths.iter().sum::<f32>() + gap * (widths.len() as f32 - 1.0);
            let mut x = dx + deg_size * 0.9 - total / 2.0;
            for ((t, c), w) in it.sup.iter().zip(widths) {
                painter.text(Pos2::new(x, row_mid - label_size * 0.3), Align2::LEFT_CENTER, t, sup_font.clone(), *c);
                x += w + gap;
            }
        }
        y += line_h;
    }
}

/// The planets of a cell (compact style), kept above `floor` (the top of the
/// arudha labels) when centring them would reach it.
fn draw_compact(
    painter: &eframe::egui::Painter,
    cr: Rect,
    base: f32,
    items: &[Item],
    floor: f32,
    hits: &mut Vec<(Rect, Target)>,
) {
    if items.is_empty() {
        return;
    }
    // Text size and lines that fit `fill` of the area's height, centred in it.
    let fit = |area: Rect, fill: f32| {
        let mut size = base * 0.3;
        let lines = flow(painter, items, size, cr.width() * 0.85);
        if lines.len() as f32 * size * 1.1 > area.height() * fill {
            size *= area.height() * fill / (lines.len() as f32 * size * 1.1);
        }
        let lines = flow(painter, items, size, cr.width() * 0.85);
        let top = area.center().y - size * 1.1 * lines.len() as f32 / 2.0;
        (size, lines, top)
    };
    let (mut size, mut lines, mut y) = fit(cr, 0.8);
    if y + size * 1.1 * lines.len() as f32 > floor {
        let area = Rect::from_min_max(cr.min, Pos2::new(cr.right(), floor.max(cr.top() + base * 0.1)));
        (size, lines, y) = fit(area, 0.95);
    }
    let line_h = size * 1.1;
    let font = theme::serif(size);
    let sup_font = theme::serif(size * 0.45);
    for line in lines {
        let w: f32 = line.iter().map(|(_, w)| *w).sum::<f32>() + size * 0.3 * (line.len() as f32 - 1.0);
        let mut x = cr.center().x - w / 2.0;
        for (it, iw) in line {
            let r =
                painter.text(Pos2::new(x, y + line_h / 2.0), Align2::LEFT_CENTER, &it.label, font.clone(), it.color);
            let mut sx = r.right() + size * 0.05;
            for (t, c) in &it.sup {
                let g = painter.text(Pos2::new(sx, r.top()), Align2::LEFT_TOP, t, sup_font.clone(), *c);
                sx = g.right() + size * 0.1;
            }
            if let Some(b) = it.target {
                hits.push((r, b));
            }
            x += iw + size * 0.3;
        }
        y += line_h;
    }
}

fn flow<'a>(painter: &eframe::egui::Painter, items: &'a [Item], size: f32, max_w: f32) -> Vec<Vec<(&'a Item, f32)>> {
    let font = theme::serif(size);
    let mut lines: Vec<Vec<(&Item, f32)>> = vec![Vec::new()];
    let mut w = 0.0;
    for it in items {
        let sup_font = theme::serif(size * 0.45);
        let marks: f32 = it
            .sup
            .iter()
            .map(|(t, c)| painter.layout_no_wrap(t.clone(), sup_font.clone(), *c).size().x + size * 0.1)
            .sum();
        let iw = painter.layout_no_wrap(it.label.clone(), font.clone(), it.color).size().x + marks;
        let last = lines.last_mut().unwrap();
        if !last.is_empty() && w + iw > max_w {
            lines.push(vec![(it, iw)]);
            w = iw + size * 0.3;
        } else {
            last.push((it, iw));
            w += iw + size * 0.3;
        }
    }
    lines
}

/// Arudha padas etc. are drawn this many pixels larger on the small
/// (compact) charts, where they would otherwise be hard to read.
const COMPACT_EXTRA_BONUS: f32 = 4.0;

/// Arudhas etc. in the bottom-left corner of a cell; returns the top of the
/// labels (the cell's bottom when there are none).
fn draw_extras(
    painter: &eframe::egui::Painter,
    cr: Rect,
    base: f32,
    style: ChartStyle,
    items: &[Item],
    hits: &mut Vec<(Rect, Target)>,
) -> f32 {
    if items.is_empty() {
        return cr.bottom();
    }
    let bonus = if style == ChartStyle::Compact { COMPACT_EXTRA_BONUS } else { 0.0 };
    let size = base * 0.095 + bonus;
    let font = theme::serif(size);
    // Each label in its own colour.
    let mut job = eframe::egui::text::LayoutJob::default();
    job.wrap.max_width = cr.width() * 0.62;
    for (i, it) in items.iter().enumerate() {
        let text = if i == 0 { it.label.clone() } else { format!(" {}", it.label) };
        job.append(&text, 0.0, eframe::egui::TextFormat::simple(font.clone(), it.color));
    }
    let galley = painter.layout_job(job);
    let pos = Pos2::new(cr.left() + 2.0, cr.bottom() - galley.size().y);
    // Each label's rectangle, from its glyphs (the labels have no spaces, so
    // the non-space glyphs are the labels' characters in order).
    let mut owner =
        items.iter().enumerate().flat_map(|(i, it)| it.label.chars().filter(|c| !c.is_whitespace()).map(move |_| i));
    let mut rects: Vec<Option<Rect>> = vec![None; items.len()];
    for row in &galley.rows {
        for g in row.row.glyphs.iter().filter(|g| !g.chr.is_whitespace()) {
            let Some(i) = owner.next() else { break };
            let r = g.logical_rect().translate(pos.to_vec2() + row.pos.to_vec2());
            rects[i] = Some(rects[i].map_or(r, |last| last.union(r)));
        }
    }
    for (it, r) in items.iter().zip(rects) {
        if let (Some(t), Some(r)) = (it.target, r) {
            hits.push((r, t));
        }
    }
    painter.galley(pos, galley, items[0].color);
    pos.y
}

/// Corners of house `h` (1-12) of a North Indian chart in unit coordinates:
/// house 1 is the top diamond and the houses run anticlockwise.
pub(crate) fn north_house(h: i32) -> Vec<Pos2> {
    let p = |x: f32, y: f32| Pos2::new(x, y);
    let (tl, tr, br, bl) = (p(0.0, 0.0), p(1.0, 0.0), p(1.0, 1.0), p(0.0, 1.0));
    let (t, r, b, l, c) = (p(0.5, 0.0), p(1.0, 0.5), p(0.5, 1.0), p(0.0, 0.5), p(0.5, 0.5));
    let (q_tl, q_tr, q_br, q_bl) = (p(0.25, 0.25), p(0.75, 0.25), p(0.75, 0.75), p(0.25, 0.75));
    match h {
        1 => vec![t, q_tl, c, q_tr],
        2 => vec![tl, t, q_tl],
        3 => vec![tl, q_tl, l],
        4 => vec![l, q_tl, c, q_bl],
        5 => vec![l, q_bl, bl],
        6 => vec![bl, q_bl, b],
        7 => vec![b, q_bl, c, q_br],
        8 => vec![b, br, q_br],
        9 => vec![br, r, q_br],
        10 => vec![r, q_tr, c, q_br],
        11 => vec![r, tr, q_tr],
        _ => vec![tr, t, q_tr],
    }
}

/// The corner of house `h` nearest the chart's centre (where its sign number
/// goes), as an index into `north_house(h)`.
pub(crate) fn north_inner_corner(h: i32) -> usize {
    let c = Pos2::new(0.5, 0.5);
    let pts = north_house(h);
    (0..pts.len()).min_by(|&a, &b| pts[a].distance(c).total_cmp(&pts[b].distance(c))).unwrap_or(0)
}

/// Horizontal extent of a convex polygon at height `y`.
fn span_at(poly: &[Pos2], y: f32) -> Option<(f32, f32)> {
    let mut lo = f32::INFINITY;
    let mut hi = f32::NEG_INFINITY;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        if (a.y - y) * (b.y - y) > 0.0 || a.y == b.y {
            if a.y == y {
                lo = lo.min(a.x);
                hi = hi.max(a.x);
            }
            continue;
        }
        let x = a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y);
        lo = lo.min(x);
        hi = hi.max(x);
    }
    (lo <= hi).then_some((lo, hi))
}

/// Usable width of a convex polygon over a band of heights (the narrower end).
fn band_span(poly: &[Pos2], y0: f32, y1: f32) -> Option<(f32, f32)> {
    let (a, b) = (span_at(poly, y0)?, span_at(poly, y1)?);
    let (lo, hi) = (a.0.max(b.0), a.1.min(b.1));
    (hi > lo).then_some((lo, hi))
}

/// One item of a North Indian house, measured at a font size.
struct Placed<'a> {
    item: &'a Item,
    width: f32,
    /// Font size relative to the planets' (extras are smaller), plus pixels.
    scale: f32,
    bonus: f32,
}

#[allow(clippy::too_many_arguments)]
fn draw_north(
    painter: &egui::Painter,
    rect: Rect,
    opts: &ChartOptions,
    items: &[Vec<Item>],
    extras: &[Vec<Item>],
    house_ref: Rasi,
    highlight: Option<SignHighlight>,
    sign_color: &dyn Fn(Rasi) -> Color32,
) -> Vec<(Rect, Target)> {
    let mut hits = Vec::new();
    let mut sign_hits = Vec::new();
    let mut house_hits = Vec::new();
    let to_screen = |p: Pos2| rect.min + Vec2::new(p.x * rect.width(), p.y * rect.height());
    let house_of = |r: Rasi| house_ref.count_to(r);
    let sign_of = |h: i32| house_ref.nth(h);
    let poly = |h: i32| north_house(h).into_iter().map(to_screen).collect::<Vec<_>>();
    // Same scale as a South Indian cell, so both layouts use similar text sizes.
    let base = (rect.height() / 4.0).min(rect.width() / 4.0 * 1.05);

    if let Some(h) = highlight {
        for (signs, color) in h.sets {
            for r in signs {
                let pts = poly(house_of(r));
                painter.add(egui::Shape::convex_polygon(pts.clone(), color.gamma_multiply(0.18), Stroke::NONE));
                painter.add(egui::Shape::closed_line(shrink_poly(&pts, 2.0), Stroke::new(2.5, color)));
            }
        }
        let (src, color) = h.source;
        painter.add(egui::Shape::closed_line(shrink_poly(&poly(house_of(src)), 6.0), Stroke::new(1.2, color)));
    }

    let grid = Stroke::new(1.2, theme::pal().grid);
    let c = |x: f32, y: f32| to_screen(Pos2::new(x, y));
    painter.line_segment([c(0.0, 0.0), c(1.0, 1.0)], grid);
    painter.line_segment([c(1.0, 0.0), c(0.0, 1.0)], grid);
    painter.add(egui::Shape::closed_line(vec![c(0.5, 0.0), c(1.0, 0.5), c(0.5, 1.0), c(0.0, 0.5)], grid));

    let num_size = base * if opts.style == ChartStyle::Compact { 0.2 } else { 0.16 };
    for h in 1..=12 {
        let r = sign_of(h);
        let pts = poly(h);
        // Sign number just inside the corner pointing at the centre.
        let corner = pts[north_inner_corner(h)];
        let centroid = pts.iter().fold(Vec2::ZERO, |a, p| a + p.to_vec2()) / pts.len() as f32;
        let towards = (centroid.to_pos2() - corner).normalized();
        let num_pos = corner + towards * num_size * 0.95;
        let g =
            painter.text(num_pos, Align2::CENTER_CENTER, (r.0 + 1).to_string(), theme::serif(num_size), sign_color(r));
        sign_hits.push((g.expand(4.0), Target::Sign(r)));

        // Text area: the house without its corner near the centre (where the
        // number is), inset from the lines.
        let mut area = Vec::new();
        let k = north_inner_corner(h);
        for (i, p) in pts.iter().enumerate() {
            if i == k {
                let prev = pts[(i + pts.len() - 1) % pts.len()];
                let next = pts[(i + 1) % pts.len()];
                let cut = if pts.len() == 4 { 0.3 } else { 0.38 };
                area.push(*p + (prev - *p) * cut);
                area.push(*p + (next - *p) * cut);
            } else {
                area.push(*p);
            }
        }
        let area = shrink_poly(&area, base * 0.06);
        // The house itself (no house numbers here): a square at its middle,
        // under the planets and sign numbers.
        let bbox = Rect::from_points(&area);
        let centre = area.iter().fold(Vec2::ZERO, |a, p| a + p.to_vec2()) / area.len() as f32;
        let half = 0.3 * bbox.width().min(bbox.height());
        house_hits.push((Rect::from_center_size(centre.to_pos2(), Vec2::splat(2.0 * half)), Target::House(r)));
        draw_north_house(painter, &area, base, opts.style, &items[r.idx()], &extras[r.idx()], &mut hits);
    }
    hits.into_iter().chain(sign_hits).chain(house_hits).collect()
}

/// Move each corner of a convex polygon `d` pixels towards its centroid
/// (scaled so the edges move in by roughly `d`).
fn shrink_poly(pts: &[Pos2], d: f32) -> Vec<Pos2> {
    let c = pts.iter().fold(Vec2::ZERO, |a, p| a + p.to_vec2()) / pts.len() as f32;
    pts.iter()
        .map(|p| {
            let v = *p - c.to_pos2();
            let len = v.length().max(1e-3);
            c.to_pos2() + v * ((len - d * 1.6).max(len * 0.2) / len)
        })
        .collect()
}

/// Lay out a house's labels inside `area` at the largest size that fits: lines
/// as wide as the polygon allows at their height, one item per line when there
/// is room, centred on the polygon.
fn draw_north_house(
    painter: &egui::Painter,
    area: &[Pos2],
    base: f32,
    style: ChartStyle,
    items: &[Item],
    extras: &[Item],
    hits: &mut Vec<(Rect, Target)>,
) {
    if items.is_empty() && extras.is_empty() {
        return;
    }
    let detailed = style == ChartStyle::Detailed;
    let (ymin, ymax) = area.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), p| (a.min(p.y), b.max(p.y)));
    let cy = area.iter().map(|p| p.y).sum::<f32>() / area.len() as f32;
    let measure = |size: f32| -> Vec<Placed> {
        let extra_bonus = if detailed { 0.0 } else { COMPACT_EXTRA_BONUS };
        let all = items.iter().map(|it| (it, 1.0, 0.0)).chain(extras.iter().map(|it| (it, 0.55, extra_bonus)));
        all.map(|(item, scale, bonus)| {
            let s = size * scale + bonus;
            let label = painter.layout_no_wrap(item.label.clone(), theme::serif(s), item.color).size().x;
            let width = if detailed && item.degree.is_some() {
                let deg = painter
                    .layout_no_wrap(item.degree.clone().unwrap_or_default(), theme::serif(s * 0.7), Color32::BLACK)
                    .size()
                    .x;
                label + s * 0.2 + deg
            } else {
                let sup_font = theme::serif(s * 0.45);
                let marks: f32 = item
                    .sup
                    .iter()
                    .map(|(t, c)| painter.layout_no_wrap(t.clone(), sup_font.clone(), *c).size().x + s * 0.1)
                    .sum();
                label + marks
            };
            Placed { item, width, scale, bonus }
        })
        .collect()
    };
    // Try sizes from large to small; at each, prefer more lines (one item per
    // line), then fewer. Rows hold (x, index into the measured items).
    let mut size = base * if detailed { 0.21 } else { 0.3 };
    let min_size = 5.0;
    let fit = loop {
        let placed = measure(size);
        let line_h = size * if detailed { 1.08 } else { 1.12 };
        let gap = size * 0.3;
        let mut found = None;
        for lines in (1..=placed.len()).rev() {
            let block = line_h * lines as f32;
            if block > ymax - ymin {
                continue;
            }
            let top = (cy - block / 2.0).clamp(ymin, ymax - block);
            let mut rows: Vec<Vec<(f32, usize)>> = Vec::new();
            let mut next = 0;
            for i in 0..lines {
                let y0 = top + line_h * i as f32;
                let Some((lo, hi)) = band_span(area, y0, y0 + line_h) else { break };
                let mut row = Vec::new();
                let mut w = 0.0;
                // Share the remaining items evenly over the remaining lines.
                let per_line = (placed.len() - next).div_ceil(lines - i);
                while next < placed.len() && row.len() < per_line {
                    let add = placed[next].width + if row.is_empty() { 0.0 } else { gap };
                    if w + add > hi - lo {
                        break;
                    }
                    row.push((0.0, next));
                    w += add;
                    next += 1;
                }
                // Centre the row within the polygon's width at this height.
                let mut x = (lo + hi) / 2.0 - w / 2.0;
                for (rx, k) in row.iter_mut() {
                    *rx = x;
                    x += placed[*k].width + gap;
                }
                let empty = row.is_empty();
                rows.push(row);
                if empty {
                    break;
                }
            }
            if next == placed.len() && rows.iter().all(|r| !r.is_empty()) {
                found = Some((rows, top, line_h));
                break;
            }
        }
        if let Some(f) = found {
            break Some((f, placed, size));
        }
        if size <= min_size {
            break None;
        }
        size = (size * 0.9).max(min_size);
    };
    let Some(((rows, top, line_h), placed, size)) = fit else { return };
    for (i, row) in rows.iter().enumerate() {
        let mid = top + line_h * (i as f32 + 0.55);
        for &(x, k) in row {
            let pl = &placed[k];
            let s = size * pl.scale + pl.bonus;
            let it = pl.item;
            let r = painter.text(Pos2::new(x, mid), Align2::LEFT_CENTER, &it.label, theme::serif(s), it.color);
            if let Some(t) = it.target {
                hits.push((r, t));
            }
            if detailed && it.degree.is_some() {
                let dx = r.right() + s * 0.2;
                let deg_size = s * 0.7;
                if let Some(d) = &it.degree {
                    painter.text(
                        Pos2::new(dx, mid + s * 0.12),
                        Align2::LEFT_CENTER,
                        d,
                        theme::serif(deg_size),
                        theme::pal().text,
                    );
                }
                // Karaka/HL marks centred over the degree.
                let sup_font = theme::serif(s * 0.42);
                let gap = s * 0.42 * 0.3;
                let widths: Vec<f32> = it
                    .sup
                    .iter()
                    .map(|(t, c)| painter.layout_no_wrap(t.clone(), sup_font.clone(), *c).size().x)
                    .collect();
                let total = widths.iter().sum::<f32>() + gap * (widths.len().max(1) as f32 - 1.0);
                let mut sx = dx + deg_size * 0.9 - total / 2.0;
                for ((t, c), w) in it.sup.iter().zip(widths) {
                    painter.text(Pos2::new(sx, mid - s * 0.3), Align2::LEFT_CENTER, t, sup_font.clone(), *c);
                    sx += w + gap;
                }
            } else {
                let sup_font = theme::serif(s * 0.45);
                let mut sx = r.right() + s * 0.05;
                for (t, c) in &it.sup {
                    let g = painter.text(Pos2::new(sx, r.top()), Align2::LEFT_TOP, t, sup_font.clone(), *c);
                    sx = g.right() + s * 0.1;
                }
            }
        }
    }
}
