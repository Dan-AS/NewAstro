//! Western-style wheel, aspect grid and birth data block (Western page).

use crate::i18n::tr;
use std::f32::consts::PI;

use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, Vec2};
use jyotish::western::{Aspect, Asteroid, Found, Houses, Point, Sky};
use jyotish::{Chart, Planet, Rasi};

use crate::theme;

/// Glyph of a Western point (planets, nodes and the angles).
pub fn point_glyph(p: Point) -> &'static str {
    match p {
        Point::Planet(p) => planet_glyph(p),
        Point::Asteroid(a) => asteroid_glyph(a),
        Point::OtherNode => "NN",
        Point::Asc => "As",
        Point::Mc => "Mc",
        Point::Dsc => "Ds",
        Point::Ic => "Ic",
        Point::Fortune => "⊗",
    }
}

pub fn asteroid_glyph(a: Asteroid) -> &'static str {
    match a {
        Asteroid::Chiron => "⚷",
        Asteroid::Ceres => "⚳",
        Asteroid::Pallas => "⚴",
        Asteroid::Juno => "⚵",
        Asteroid::Vesta => "⚶",
    }
}

pub fn planet_glyph(p: Planet) -> &'static str {
    match p {
        Planet::Sun => "☉",
        Planet::Moon => "☽",
        Planet::Mercury => "☿",
        Planet::Venus => "♀",
        Planet::Mars => "♂",
        Planet::Jupiter => "♃",
        Planet::Saturn => "♄",
        Planet::Uranus => "♅",
        Planet::Neptune => "♆",
        Planet::Pluto => "♇",
        Planet::Rahu => "☊",
        Planet::Ketu => "☋",
    }
}

/// Size of a point's glyph relative to the others: DejaVu draws the Sun
/// large and Mercury small.
pub fn glyph_scale(p: Point) -> f32 {
    match p {
        Point::Planet(Planet::Sun) => 0.9,
        Point::Planet(Planet::Mercury) => 1.1,
        Point::Asteroid(_) => 1.25,
        Point::OtherNode => 0.7,
        Point::Asc | Point::Mc | Point::Dsc | Point::Ic => 0.8,
        _ => 1.0,
    }
}

pub fn point_color(p: Point) -> Color32 {
    match p {
        Point::Planet(p) => theme::planet_color(p),
        Point::OtherNode => theme::planet_color(Planet::Rahu),
        Point::Asteroid(a) => {
            let pal = theme::pal();
            match a {
                Asteroid::Chiron => pal.special,
                Asteroid::Ceres => pal.sign_aspect,
                Asteroid::Pallas => pal.argala,
                Asteroid::Juno => pal.virodha,
                Asteroid::Vesta => pal.lagna,
            }
        }
        Point::Asc | Point::Mc | Point::Dsc | Point::Ic | Point::Fortune => theme::pal().lagna,
    }
}

/// Sign colours by element, from the app's palette: fire red, earth green,
/// air teal, water blue.
pub fn sign_color(r: Rasi) -> Color32 {
    let pal = theme::pal();
    match r.idx() % 4 {
        0 => pal.virodha,
        1 => pal.special,
        2 => pal.sign_aspect,
        _ => pal.argala,
    }
}

/// Hard aspects red, soft ones blue, the conjunction in the lagna colour and
/// the quincunx and semisextile green.
pub fn aspect_color(a: Aspect) -> Color32 {
    let pal = theme::pal();
    match a {
        Aspect::Conjunction => pal.lagna,
        Aspect::Opposition | Aspect::Square | Aspect::Semisquare | Aspect::Sesquisquare => pal.virodha,
        Aspect::Trine | Aspect::Sextile => pal.argala,
        Aspect::Quincunx | Aspect::Semisextile => pal.special,
    }
}

/// Draw an aspect's symbol in a box of side `s` centred on `c` (drawn, as
/// the bundled fonts lack some of them).
pub fn draw_aspect_glyph(p: &Painter, c: Pos2, s: f32, a: Aspect, color: Color32) {
    let st = Stroke::new((s * 0.08).clamp(1.0, 2.2), color);
    let at = |x: f32, y: f32| c + Vec2::new(x * s, y * s);
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(pts.iter().map(|&(x, y)| at(x, y)).collect(), st));
    };
    match a {
        Aspect::Conjunction => {
            let o = at(-0.1, 0.12);
            let r = 0.2 * s;
            p.circle_stroke(o, r, st);
            let d = Vec2::new(1.0, -1.0).normalized();
            p.line_segment([o + d * r, at(0.32, -0.36)], st);
        }
        Aspect::Opposition => {
            let r = 0.14 * s;
            let (a1, a2) = (at(-0.24, 0.24), at(0.24, -0.24));
            p.circle_stroke(a1, r, st);
            p.circle_stroke(a2, r, st);
            let d = (a2 - a1).normalized();
            p.line_segment([a1 + d * r, a2 - d * r], st);
        }
        Aspect::Trine => line(&[(0.0, -0.36), (0.38, 0.3), (-0.38, 0.3), (0.0, -0.36)]),
        Aspect::Square => {
            p.rect_stroke(Rect::from_center_size(c, Vec2::splat(0.6 * s)), 0.0, st, egui::StrokeKind::Middle);
        }
        Aspect::Sextile => {
            for k in 0..3 {
                let ang = PI / 2.0 + k as f32 * PI / 3.0;
                let d = Vec2::new(ang.cos(), ang.sin()) * 0.38 * s;
                p.line_segment([c - d, c + d], st);
            }
        }
        Aspect::Quincunx => {
            line(&[(-0.3, 0.36), (0.0, -0.3), (0.3, 0.36)]);
            line(&[(-0.32, -0.3), (0.32, -0.3)]);
        }
        Aspect::Semisextile => {
            line(&[(-0.3, -0.36), (0.0, 0.3), (0.3, -0.36)]);
            line(&[(-0.32, 0.3), (0.32, 0.3)]);
        }
        Aspect::Semisquare => line(&[(0.36, -0.34), (-0.34, 0.3), (0.36, 0.3)]),
        Aspect::Sesquisquare => {
            line(&[(0.18, -0.12), (-0.36, 0.34), (0.3, 0.34)]);
            p.rect_stroke(Rect::from_min_size(at(0.02, -0.4), Vec2::splat(0.3 * s)), 0.0, st, egui::StrokeKind::Middle);
        }
    }
}

/// One chart drawn on the wheel.
struct Ring<'a> {
    sky: &'a Sky<'a>,
    /// Band for its planets: outer and inner radius.
    outer_r: f32,
    inner_r: f32,
    /// "Transit" etc. for tooltips in a bi-wheel.
    prefix: &'a str,
}

/// Degrees and minutes within the sign, as Western charts show them.
pub fn deg_min(lon: f64) -> (u32, u32) {
    let total = ((lon.rem_euclid(30.0)) * 60.0 + 1e-7).floor() as u32;
    (total / 60, total % 60)
}

fn fmt_pos(lon: f64) -> String {
    let (d, m) = deg_min(lon);
    let r = Rasi::of(lon);
    format!("{d}°{m:02}′ {} {}", r.glyph(), tr(r.name()))
}

/// Spread angles (radians, any order) so neighbours are at least `min` apart,
/// keeping each as close as it can to its own position.
fn spread(angles: &[f32], min: f32) -> Vec<f32> {
    let n = angles.len();
    if n < 2 {
        return angles.to_vec();
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| angles[a].total_cmp(&angles[b]));
    let mut pos: Vec<f32> = order.iter().map(|&i| angles[i]).collect();
    let min = min.min(2.0 * PI / n as f32);
    for _ in 0..200 {
        let mut moved = false;
        for k in 0..n {
            let j = (k + 1) % n;
            let mut gap = pos[j] - pos[k];
            if j == 0 {
                gap += 2.0 * PI;
            }
            if gap < min - 1e-4 {
                let push = (min - gap) / 2.0;
                pos[k] -= push;
                pos[j] += push;
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    let mut out = vec![0.0; n];
    for (k, &i) in order.iter().enumerate() {
        out[i] = pos[k];
    }
    out
}

/// A point whose aspects are highlighted, and whether it belongs to the
/// inner (or only) chart.
pub type Focus = Option<(Point, bool)>;

/// The points aspecting the focus point, with whether each is in the inner
/// chart. In a bi-wheel (`bi`) the aspects run from inner (`a`) to outer (`b`).
pub fn partners(aspects: &[Found], focus: Focus, bi: bool) -> Vec<(Point, bool)> {
    let Some((p, inner)) = focus else { return Vec::new() };
    aspects
        .iter()
        .filter_map(|f| match (bi, inner) {
            (false, _) if f.a == p => Some((f.b, true)),
            (false, _) if f.b == p => Some((f.a, true)),
            (true, true) if f.a == p => Some((f.b, false)),
            (true, false) if f.b == p => Some((f.a, true)),
            _ => None,
        })
        .collect()
}

/// What was drawn at a [`WheelHit`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WheelTarget {
    /// A point, and whether it is the inner (or only) chart's.
    Point(Point, bool),
    /// The number (1–12) of one of the inner chart's houses.
    House(usize),
}

/// A point or house number drawn on the wheel, for tooltips and its menu.
pub struct WheelHit {
    pub rect: Rect,
    pub tip: String,
    pub target: WheelTarget,
}

impl WheelHit {
    /// The point and whether it is the inner chart's, if it is a point.
    pub fn point(&self) -> Option<(Point, bool)> {
        match self.target {
            WheelTarget::Point(p, inner) => Some((p, inner)),
            WheelTarget::House(_) => None,
        }
    }
}

/// Draw the wheel: `inner` with its houses, and `outer` around it in a
/// bi-wheel. `aspects` are the natal ones (drawn as lines) or, in a bi-wheel,
/// inner × outer. With a `focus`, its aspect lines stand out and it and the
/// points it aspects are marked. Returns where the points were drawn.
pub fn draw_wheel(
    ui: &egui::Ui,
    rect: Rect,
    inner: &Sky,
    houses: &Houses,
    outer: Option<&Sky>,
    aspects: &[Found],
    focus: Focus,
) -> Vec<WheelHit> {
    let partners = partners(aspects, focus, outer.is_some());
    // Some(true) for the focus, Some(false) for a point it aspects.
    let marked = |p: Point, is_inner: bool| {
        if focus == Some((p, is_inner)) {
            Some(true)
        } else {
            partners.contains(&(p, is_inner)).then_some(false)
        }
    };
    let pal = theme::pal();
    let painter = ui.painter_at(rect);
    let c = rect.center();
    let big_r = rect.width().min(rect.height()) / 2.0 - 4.0;
    if big_r < 40.0 {
        return Vec::new();
    }
    let asc = inner.chart.lagna;
    // Longitude to screen: the ascendant on the left, longitude growing
    // counter-clockwise.
    let angle = |lon: f64| PI + ((lon - asc).to_radians() as f32);
    let at = |ang: f32, r: f32| c + Vec2::new(ang.cos() * r, -ang.sin() * r);

    let zodiac_in = big_r * 0.86;
    // A bi-wheel gives the planets more room and a smaller house ring.
    let (house_out, house_in) =
        if outer.is_some() { (big_r * 0.36, big_r * 0.28) } else { (big_r * 0.50, big_r * 0.41) };
    let ring_stroke = Stroke::new(1.5, pal.header_border);
    let thin = Stroke::new(1.0, pal.grid);

    // Zodiac and house rings.
    painter.circle_filled(c, big_r, pal.header_fill);
    painter.circle_filled(c, zodiac_in, pal.panel_bg);
    painter.circle_filled(c, house_out, pal.header_fill);
    painter.circle_filled(c, house_in, pal.panel_bg);
    for r in [big_r, zodiac_in, house_out, house_in] {
        painter.circle_stroke(c, r, ring_stroke);
    }
    let mid_r = outer.map(|_| big_r * 0.61);
    if let Some(r) = mid_r {
        painter.circle_stroke(c, r, Stroke::new(1.0, pal.header_border.gamma_multiply(0.6)));
    }
    // Ticks every 5° (longer at 10°) on the inside of the zodiac ring.
    for k in 0..72 {
        let lon = k as f64 * 5.0;
        let len = if k % 2 == 0 { 0.035 } else { 0.02 } * big_r;
        let a = angle(lon);
        painter.line_segment([at(a, zodiac_in), at(a, zodiac_in - len)], thin);
    }
    // Sign boundaries and glyphs; a cusp's label takes the space near it, so
    // a glyph moves aside when a cusp falls close to the middle of its sign.
    let ring_mid = (big_r + zodiac_in) / 2.0;
    let band = big_r - zodiac_in;
    let glyph_font = FontId::proportional(band * 0.62);
    for r in Rasi::ALL {
        let start = r.idx() as f64 * 30.0;
        painter
            .line_segment([at(angle(start), zodiac_in), at(angle(start), big_r)], Stroke::new(1.0, pal.header_border));
        // The place in the sign farthest from any cusp label (preferring the
        // middle when there is room).
        let clear = |lon: f64| houses.cusps.iter().map(|&x| jyotish::wrap180(x - lon).abs()).fold(f64::MAX, f64::min);
        let mid = (5..=25)
            .map(|d| start + d as f64)
            .max_by(|&a, &b| {
                let score = |x: f64| clear(x).min(11.0) * 10.0 - (x - start - 15.0).abs();
                score(a).total_cmp(&score(b))
            })
            .unwrap_or(start + 15.0);
        // Smaller where cusps crowd the sign.
        let fit = (clear(mid) / 11.0).clamp(0.55, 1.0) as f32;
        let font = FontId::proportional(glyph_font.size * fit);
        painter.text(at(angle(mid), ring_mid), Align2::CENTER_CENTER, r.glyph(), font, sign_color(r));
    }

    // House cusps: lines across the planet band(s), labels in the zodiac ring.
    let mut house_hits = Vec::new();
    let small = FontId::proportional((band * 0.30).max(8.0));
    let tiny = FontId::proportional((band * 0.24).max(7.0));
    for (i, &cusp) in houses.cusps.iter().enumerate() {
        let a = angle(cusp);
        let axis = i == 0 || i == 9 || i == 3 || i == 6;
        let quadrant =
            matches!(houses.system, jyotish::western::HouseSystem::Equal | jyotish::western::HouseSystem::WholeSign);
        let stroke = if axis && !quadrant { Stroke::new(1.6, pal.header_border) } else { thin };
        painter.line_segment([at(a, zodiac_in), at(a, house_in)], stroke);
        // Degree before the cusp, the sign at it, the minutes after it.
        let r = Rasi::of(cusp);
        let (d, m) = deg_min(cusp);
        let off = (band * 0.55) / ring_mid;
        painter.text(at(a - off, ring_mid), Align2::CENTER_CENTER, format!("{d}°"), small.clone(), pal.text);
        painter.text(at(a, ring_mid), Align2::CENTER_CENTER, r.glyph(), small.clone(), sign_color(r));
        painter.text(at(a + off, ring_mid), Align2::CENTER_CENTER, format!("{m:02}′"), tiny.clone(), pal.text);
        // House number in the middle of the house.
        let next = houses.cusps[(i + 1) % 12];
        let span = jyotish::norm360(next - cusp);
        let num_font = FontId::proportional(((house_out - house_in) * 0.5).clamp(8.0, (big_r * 0.04).max(18.0)));
        let num = painter.text(
            at(angle(cusp + span / 2.0), (house_out + house_in) / 2.0),
            Align2::CENTER_CENTER,
            format!("{}", i + 1),
            num_font,
            pal.text,
        );
        house_hits.push(WheelHit {
            rect: num.expand((house_out - house_in) * 0.15),
            tip: trf!("House {house}  cusp {position}", house = i + 1, position = fmt_pos(cusp)),
            target: WheelTarget::House(i + 1),
        });
    }
    let mut hits = Vec::new();
    // Ascendant and MC arrows (quadrant systems have them as cusps 1 and 10;
    // equal and whole signs get them drawn over the houses), and the
    // descendant's and IC's when they are shown as points.
    let arrows: Vec<Point> = [Point::Asc, Point::Mc]
        .into_iter()
        .chain([Point::Dsc, Point::Ic].into_iter().filter(|p| inner.points.contains(p)))
        .collect();
    for point in arrows {
        let lon = inner.lon(point);
        let a = angle(lon);
        let tip = at(a, zodiac_in);
        let base = at(a, house_in);
        painter.line_segment([base, tip], Stroke::new(1.8, pal.header_border));
        let dir = (tip - base).normalized();
        let side = Vec2::new(-dir.y, dir.x) * band * 0.14;
        let back = tip - dir * band * 0.3;
        if let Some(is_focus) = marked(point, true) {
            mark(&painter, back, band * 0.32, is_focus);
        }
        painter.add(Shape::convex_polygon(vec![tip, back + side, back - side], pal.header_border, Stroke::NONE));
        let house = if point == Point::Asc { "\nHouse 1".to_string() } else { String::new() };
        hits.push(WheelHit {
            rect: Rect::from_center_size(back, Vec2::splat(band * 0.6)),
            tip: format!("{}  {}{house}", tr(point.name()), fmt_pos(lon)),
            target: WheelTarget::Point(point, true),
        });
    }
    if outer.is_none() {
        // The descendant and IC complete the axes.
        for lon in [inner.chart.lagna + 180.0, inner.chart.mc + 180.0] {
            painter.line_segment(
                [at(angle(lon), zodiac_in), at(angle(lon), house_in)],
                Stroke::new(1.8, pal.header_border),
            );
        }
    }

    // Planets.
    let rings: Vec<Ring> = match outer {
        None => vec![Ring { sky: inner, outer_r: zodiac_in, inner_r: house_out, prefix: "" }],
        Some(o) => vec![
            Ring { sky: o, outer_r: zodiac_in, inner_r: mid_r.unwrap_or(zodiac_in), prefix: "Outer · " },
            Ring { sky: inner, outer_r: mid_r.unwrap_or(zodiac_in), inner_r: house_out, prefix: "Inner · " },
        ],
    };
    for ring in &rings {
        let sky = ring.sky;
        let is_inner = std::ptr::eq(sky, inner);
        let mut points: Vec<Point> = sky.points.clone();
        // The south node beside the north node.
        if let Some(k) = points.iter().position(|&p| p == Point::Planet(Planet::Rahu)) {
            points.insert(k + 1, Point::Planet(Planet::Ketu));
            if sky.has_other_node() {
                points.insert(k + 2, Point::OtherNode);
            }
        }
        // The angles are drawn as arrows on the inner chart; the outer
        // chart's angles are points like the planets.
        if outer.is_none() || is_inner {
            points.retain(|p| !p.is_angle());
        }
        let depth = ring.outer_r - ring.inner_r;
        // Bigger text in a bi-wheel's narrower bands.
        let (glyph_k, text_k) = if outer.is_some() { (0.27, 1.1) } else { (0.22, 1.0) };
        // Capped for big desktop wheels, but growing with a zoomed one.
        let glyph_size = (depth * glyph_k).clamp(10.0, (big_r * 0.07).max(34.0));
        let r_glyph = ring.outer_r - glyph_size * 0.85;
        let step = glyph_size * 0.78;
        let true_angles: Vec<f32> = points.iter().map(|&p| angle(sky.lon(p))).collect();
        let shown = spread(&true_angles, glyph_size * 1.15 / r_glyph);
        let tick = Stroke::new(1.2, pal.text);
        let font = |s: f32| FontId::proportional(s);
        for (k, &p) in points.iter().enumerate() {
            let lon = sky.lon(p);
            let (ta, sa) = (true_angles[k], shown[k]);
            let color = point_color(p);
            // A tick at the exact position on the band's outer edge.
            painter.line_segment([at(ta, ring.outer_r), at(ta, ring.outer_r - glyph_size * 0.25)], tick);
            if let Some(is_focus) = marked(p, is_inner) {
                mark(&painter, at(sa, r_glyph), glyph_size * 0.72, is_focus);
            }
            let g = painter.text(
                at(sa, r_glyph),
                Align2::CENTER_CENTER,
                point_glyph(p),
                font(glyph_size * glyph_scale(p)),
                color,
            );
            let (d, m) = deg_min(lon);
            let r = Rasi::of(lon);
            let retro = sky.retrograde(p);
            let deg_text = if retro { format!("{d}°℞") } else { format!("{d}°") };
            // Degree, sign and minutes inward from the glyph, each at least
            // its usual step from the one before, and further where the
            // labels run sideways (left and right) and their widths would
            // otherwise overlap.
            let (cos, sin) = (sa.cos().abs(), sa.sin().abs());
            // Half the extent along the radius of a w × h box (h the glyph's
            // visible height, not the font's taller line box).
            let half = |size: Vec2, font_size: f32| cos * size.x / 2.0 + sin * (font_size * 0.75).min(size.y) / 2.0;
            let gap = glyph_size * 0.1;
            let mut prev = (r_glyph, half(g.size(), glyph_size * glyph_scale(p)));
            let pieces = [
                (deg_text, glyph_size * 0.62 * text_k, pal.text, glyph_size * 0.55 + step * 0.55),
                (r.glyph().to_string(), glyph_size * 0.58 * text_k, sign_color(r), step),
                (format!("{m:02}′"), glyph_size * 0.5 * text_k, pal.text, step * 0.95),
            ];
            for (text, size, color, usual) in pieces {
                let galley = painter.layout_no_wrap(text, font(size), color);
                let h = half(galley.size(), size);
                let y = (prev.0 - usual).min(prev.0 - prev.1 - gap - h);
                painter.galley(at(sa, y) - galley.size() / 2.0, galley, color);
                prev = (y, h);
            }
            let mut tip = format!("{}{}  {}", ring.prefix, tr(p.name()), fmt_pos(lon));
            if retro {
                tip.push_str("  ℞");
            }
            if is_inner {
                tip.push_str(&trf!("\nHouse {house}", house = houses.house_of(lon)));
            }
            hits.push(WheelHit { rect: g.expand(2.0), tip, target: WheelTarget::Point(p, is_inner) });
        }
    }

    // Aspect lines inside the house ring (single wheel only).
    if outer.is_none() {
        let edge = house_in - 2.0;
        for f in aspects {
            if f.aspect == Aspect::Conjunction {
                continue;
            }
            let (a, b) = (at(angle(inner.lon(f.a)), edge), at(angle(inner.lon(f.b)), edge));
            // With a focus, its lines bold and the others faint.
            let (width, color, glyph) = match focus {
                Some((p, _)) if f.a == p || f.b == p => (2.4, aspect_color(f.aspect), true),
                Some(_) => (1.0, aspect_color(f.aspect).gamma_multiply(0.18), false),
                None => (1.2, aspect_color(f.aspect), f.aspect.is_major()),
            };
            if f.aspect.is_major() {
                painter.line_segment([a, b], Stroke::new(width, color));
            } else {
                painter.extend(Shape::dashed_line(
                    &[a, b],
                    Stroke::new(width * 0.85, color.gamma_multiply(0.8)),
                    4.0,
                    3.0,
                ));
            }
            let len = (b - a).length();
            let s = (house_in * 0.075).clamp(8.0, (big_r * 0.035).max(16.0));
            if len > s * 4.0 && glyph {
                let mid = a + (b - a) * 0.5;
                painter.rect_filled(Rect::from_center_size(mid, Vec2::splat(s)), 2.0, pal.panel_bg);
                draw_aspect_glyph(&painter, mid, s, f.aspect, color);
            }
        }
    }
    // The house numbers after the points, which win where they meet.
    hits.extend(house_hits);
    hits
}

/// A highlighted point: a disc behind its glyph, ringed for the focus.
fn mark(painter: &Painter, c: Pos2, r: f32, is_focus: bool) {
    let pal = theme::pal();
    painter.circle_filled(c, r, pal.highlight);
    if is_focus {
        painter.circle_stroke(c, r, Stroke::new(2.0, pal.lagna));
    }
}

/// What the aspect grid drew where: tooltips for its cells, and its point
/// labels (with whether each point is in the inner chart) to pick a focus.
#[derive(Default)]
pub struct GridHits {
    pub tips: Vec<(Rect, String)>,
    pub labels: Vec<(Rect, (Point, bool))>,
    /// Each aspect's cell, with its two points (inner, outer in a bi-wheel).
    pub cells: Vec<(Rect, (Point, Point))>,
}

impl GridHits {
    /// The tooltip, or for a label its point, under `pos`.
    pub fn at(&self, pos: Pos2) -> (Option<&str>, Option<(Point, bool)>) {
        let tip = self.tips.iter().find(|(r, _)| r.contains(pos)).map(|(_, t)| t.as_str());
        let label = self.labels.iter().find(|(r, _)| r.contains(pos)).map(|&(_, l)| l);
        (tip, label)
    }

    /// The aspect whose cell is under `pos`.
    pub fn cell_at(&self, pos: Pos2) -> Option<(Point, Point)> {
        self.cells.iter().find(|(r, _)| r.contains(pos)).map(|&(_, c)| c)
    }
}

/// The aspect grid: a triangle for one chart, a square (outer chart across
/// the top, inner chart down the side) for a bi-wheel. Returns tooltips.
pub fn draw_aspect_grid(
    ui: &egui::Ui,
    rect: Rect,
    aspects: &[Found],
    rows: &[Point],
    cols: Option<&[Point]>,
    focus: Focus,
    orbs: bool,
) -> GridHits {
    let bi_wheel = cols.is_some();
    let cols = cols.unwrap_or(rows);
    // The focus point's row (and column) shaded.
    let focus_row = focus.filter(|f| f.1).and_then(|(p, _)| rows.iter().position(|&q| q == p));
    let focus_col = focus.filter(|f| !f.1 || !bi_wheel).and_then(|(p, _)| cols.iter().position(|&q| q == p));
    let pal = theme::pal();
    let painter = ui.painter_at(rect);
    let n = rows.len().max(cols.len());
    let cells = n as f32 + 1.0;
    // Bigger cells, with each aspect's orb under its symbol, in the
    // expanded view.
    let cs = (rect.width() / cells).min(rect.height() / cells).min(if orbs { 72.0 } else { 44.0 });
    let orb_font = FontId::proportional(cs * 0.22);
    let draw_cell = |r: Rect, f: &Found| {
        let color = aspect_color(f.aspect);
        if orbs {
            draw_aspect_glyph(&painter, r.center() - Vec2::new(0.0, cs * 0.14), cs * 0.6, f.aspect, color);
            let (d, m) = (f.orb.floor() as u32, (f.orb.fract() * 60.0).floor() as u32);
            let text = format!("{d}°{m:02}′{}", if f.applying { "a" } else { "s" });
            painter.text(
                r.center_bottom() - Vec2::new(0.0, cs * 0.06),
                Align2::CENTER_BOTTOM,
                text,
                orb_font.clone(),
                pal.text,
            );
        } else {
            draw_aspect_glyph(&painter, r.center(), cs * 0.8, f.aspect, color);
        }
    };
    if cs < 8.0 {
        return GridHits::default();
    }
    let size = Vec2::splat(cs * cells);
    let origin = Pos2::new(rect.center().x - size.x / 2.0, rect.top() + ((rect.height() - size.y) / 2.0).min(8.0));
    let cell = |row: usize, col: usize| {
        Rect::from_min_size(origin + Vec2::new(col as f32 * cs, row as f32 * cs), Vec2::splat(cs))
    };
    let grid = Stroke::new(1.0, pal.grid);
    let mut tips = Vec::new();
    let mut cells = Vec::new();
    let mut labels = Vec::new();
    let name_of = |p: Point| tr(p.name());
    let fmt_orb = |f: &Found| {
        let (d, m) = (f.orb.floor() as u32, ((f.orb.fract()) * 60.0).floor() as u32);
        trf!(
            "orb {d}°{m}′ {phase}",
            d = d,
            m = format_args!("{:02}", m),
            phase = if f.applying { tr("applying") } else { tr("separating") }
        )
    };
    if bi_wheel {
        // Header row (outer chart) and column (inner chart).
        let font = |p: Point| FontId::proportional(cs * 0.62 * glyph_scale(p));
        for (j, &p) in cols.iter().enumerate() {
            painter.text(cell(0, j + 1).center(), Align2::CENTER_CENTER, point_glyph(p), font(p), point_color(p));
            labels.push((cell(0, j + 1), (p, false)));
        }
        for (i, &p) in rows.iter().enumerate() {
            painter.text(cell(i + 1, 0).center(), Align2::CENTER_CENTER, point_glyph(p), font(p), point_color(p));
            labels.push((cell(i + 1, 0), (p, true)));
            for j in 0..cols.len() {
                if focus_row == Some(i) || focus_col == Some(j) {
                    painter.rect_filled(cell(i + 1, j + 1), 0.0, pal.highlight);
                }
                painter.rect_stroke(cell(i + 1, j + 1), 0.0, grid, egui::StrokeKind::Middle);
            }
        }
        painter.text(cell(0, 0).center(), Align2::CENTER_CENTER, "↓ ⁄ →", FontId::proportional(cs * 0.32), pal.text);
        for f in aspects {
            let (Some(i), Some(j)) = (rows.iter().position(|&p| p == f.a), cols.iter().position(|&p| p == f.b)) else {
                continue;
            };
            let r = cell(i + 1, j + 1);
            draw_cell(r, f);
            cells.push((r, (f.a, f.b)));
            tips.push((
                r,
                trf!(
                    "Inner {inner} {aspect} outer {outer}\n{orb}",
                    inner = name_of(f.a),
                    aspect = tr(f.aspect.name()).to_lowercase(),
                    outer = name_of(f.b),
                    orb = fmt_orb(f)
                ),
            ));
        }
        let corner = cell(0, 0);
        tips.push((corner, tr("Columns: the outer chart. Rows: the inner chart.").to_string()));
    } else {
        // Lower triangle; each point's glyph on the diagonal.
        for (i, &p) in rows.iter().enumerate() {
            let d = cell(i, i + 1);
            labels.push((d, (p, true)));
            let font = FontId::proportional(cs * 0.62 * glyph_scale(p));
            painter.text(
                d.left_center() + Vec2::new(cs * 0.1, 0.0),
                Align2::LEFT_CENTER,
                point_glyph(p),
                font,
                point_color(p),
            );
            for j in 0..i {
                if focus_row == Some(i) || focus_row == Some(j) {
                    painter.rect_filled(cell(i, j + 1), 0.0, pal.highlight);
                }
                painter.rect_stroke(cell(i, j + 1), 0.0, grid, egui::StrokeKind::Middle);
            }
        }
        for f in aspects {
            let (Some(a), Some(b)) = (rows.iter().position(|&p| p == f.a), rows.iter().position(|&p| p == f.b)) else {
                continue;
            };
            let (row, col) = if a > b { (a, b) } else { (b, a) };
            let r = cell(row, col + 1);
            draw_cell(r, f);
            cells.push((r, (f.a, f.b)));
            tips.push((
                r,
                format!("{} {} {}\n{}", name_of(f.a), tr(f.aspect.name()).to_lowercase(), name_of(f.b), fmt_orb(f)),
            ));
        }
    }
    GridHits { tips, labels, cells }
}

/// Lines of birth data for one chart.
pub fn birth_lines(chart: &Chart, name: &str, kind: &str, houses: Option<&str>) -> Vec<String> {
    let b = &chart.birth;
    let off = b.utc_offset();
    let zone = if off > 0.0 { format!("+{}", jyotish::time::fmt_offset(off)) } else { jyotish::time::fmt_offset(off) };
    let zodiac =
        if chart.settings.tropical { tr("Tropical").to_string() } else { chart.settings.ayanamsa.label().to_string() };
    let mut lines = vec![
        name.to_string(),
        kind.to_string(),
        b.datetime.fmt_dmy_weekday(),
        format!("{} (UTC {zone})", b.datetime.fmt_hms()),
        b.place(),
        format!("{}, {}", b.fmt_latitude(), b.fmt_longitude()),
        zodiac,
    ];
    if let Some(h) = houses {
        lines.push(h.to_string());
    }
    lines.retain(|s| !s.trim().is_empty());
    lines
}

/// Birth data lines of a secondary progressed chart (`kind` names the date
/// it is for): the day after birth whose sky it is, then the place.
pub fn progressed_lines(chart: &Chart, name: &str, kind: &str, houses: Option<&str>) -> Vec<String> {
    let mut lines = birth_lines(chart, name, kind, houses);
    let at = lines.iter().position(|l| l == kind).map_or(1, |i| i + 1);
    if let Some(date) = lines.get_mut(at) {
        *date = trf!("Sky of {date}", date = date);
    }
    lines.push(tr("Angles by solar arc").to_string());
    lines
}

/// Blocks of birth data side by side (or stacked when narrow), the text
/// sized to fit `rect`. The first line of each block is its title.
pub fn draw_birth_blocks(ui: &egui::Ui, rect: Rect, blocks: &[Vec<String>]) {
    let pal = theme::pal();
    let painter = ui.painter_at(rect);
    let inner = rect.shrink(10.0);
    if blocks.is_empty() || inner.width() < 20.0 {
        return;
    }
    let measure =
        |text: &str, size: f32| painter.layout_no_wrap(text.to_string(), theme::serif(size), pal.text).size().x;
    // Side by side when each block gets at least 170 points, else stacked.
    let side = blocks.len() > 1 && inner.width() / blocks.len() as f32 >= 170.0;
    let (cols, rows) = if side { (blocks.len(), 1) } else { (1, blocks.len()) };
    let col_w = inner.width() / cols as f32 - if cols > 1 { 8.0 } else { 0.0 };
    let max_lines =
        if side { blocks.iter().map(Vec::len).max().unwrap_or(0) } else { blocks.iter().map(Vec::len).sum() };
    let gaps = (rows - 1) as f32 * 0.6;
    // Lines at 1.3× the text size; the title line 1.25× bigger.
    let mut size = (inner.height() / ((max_lines as f32 + 0.3 * rows as f32 + gaps) * 1.3)).min(20.0);
    for block in blocks {
        for (k, line) in block.iter().enumerate() {
            let s = if k == 0 { size * 1.25 } else { size };
            let w = measure(line, s);
            if w > col_w {
                size *= col_w / w;
            }
        }
    }
    // Shrink until the text fits the height too. Lines are spaced by the
    // text size, not the font's line box: Titillium Web's is tall (1.52 em)
    // and would spread the lines far apart.
    let font_of = |k: usize, size: f32| match k {
        0 => theme::serif(size * 1.25),
        1 => theme::italic(size),
        _ => theme::serif(size),
    };
    let stride = |k: usize, size: f32| font_of(k, size).size * 1.3;
    let height = |size: f32| {
        let block_h = |block: &Vec<String>| (0..block.len()).map(|k| stride(k, size)).sum::<f32>() + size * 0.6;
        if side {
            blocks.iter().map(block_h).fold(0.0, f32::max)
        } else {
            blocks.iter().map(block_h).sum()
        }
    };
    while size > 7.0 && height(size) > inner.height() {
        size *= 0.95;
    }
    let size = size.max(7.0);
    let mut y = inner.top();
    for (bi, block) in blocks.iter().enumerate() {
        let x = if side { inner.left() + bi as f32 * (col_w + 8.0) } else { inner.left() };
        if side {
            y = inner.top();
        }
        for (k, line) in block.iter().enumerate() {
            let color = if k == 1 { pal.lagna } else { pal.text };
            let h = stride(k, size);
            painter.text(Pos2::new(x, y + h / 2.0), Align2::LEFT_CENTER, line, font_of(k, size), color);
            y += h;
        }
        y += size * 0.6;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spread_keeps_order_and_gap() {
        let a = [0.1, 0.11, 0.12, 3.0];
        let s = spread(&a, 0.1);
        assert!(s[1] - s[0] >= 0.0999 && s[2] - s[1] >= 0.0999);
        assert!((s[3] - 3.0).abs() < 1e-6);
        // Centred on the cluster.
        assert!(((s[0] + s[2]) / 2.0 - 0.11).abs() < 1e-4);
    }
}
