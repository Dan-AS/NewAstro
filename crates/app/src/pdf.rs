//! PDF files from egui shapes. A page is drawn with the app's own painters
//! (charts, tables, the Western wheel) in an offscreen egui context, and its
//! shapes become PDF vector paths and real text, with the fonts embedded as
//! subsets. Only what the app draws is handled: rectangles, circles,
//! ellipses, lines, paths, Bézier curves, untextured meshes and text.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;

use eframe::egui::{self, epaint, Color32, FontFamily, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};
use epaint::{ClippedShape, ColorMode, PathStroke, TextShape};

/// What to write: pages of `size` points, drawn in egui points `scale` times
/// bigger (so the app's panels and text keep their proportions on paper).
pub struct Document<'a> {
    pub size: Vec2,
    pub scale: f32,
    /// Black and white: text and lines black, fills in shades of grey.
    pub grayscale: bool,
    pub title: String,
    pub producer: String,
    pub fonts: &'a egui::FontDefinitions,
}

/// The PDF file of `pages` (each a page's shapes, in egui points).
pub fn write(doc: &Document, pages: &[Vec<ClippedShape>]) -> Vec<u8> {
    let mut fonts = Fonts::new(doc.fonts);
    let mut objects = Objects::default();
    let catalog = objects.reserve();
    let page_tree = objects.reserve();
    let resources = objects.reserve();
    let mut alphas = BTreeSet::new();
    let mut page_ids = Vec::new();
    for shapes in pages {
        let mut c = Canvas { out: String::new(), doc, fonts: &mut fonts, alphas: &mut alphas };
        c.page(shapes);
        let content = objects.add(stream("", c.out.as_bytes()));
        let page = objects.add(
            format!(
                "<< /Type /Page /Parent {page_tree} 0 R /MediaBox [0 0 {} {}] /Resources {resources} 0 R /Contents {content} 0 R >>",
                num(doc.size.x),
                num(doc.size.y)
            )
            .into_bytes(),
        );
        page_ids.push(page);
    }
    // Fonts, then the resources every page shares.
    let mut font_refs = String::new();
    for (k, face) in fonts.faces.iter().enumerate() {
        if face.used.is_empty() {
            continue;
        }
        let id = embed_font(&mut objects, face, k);
        let _ = write!(font_refs, "/F{k} {id} 0 R ");
    }
    let mut gs = String::new();
    for a in &alphas {
        let v = num(*a as f32 / 255.0);
        let _ = write!(gs, "/A{a} << /Type /ExtGState /ca {v} /CA {v} >> ");
    }
    objects.set(resources, format!("<< /Font << {font_refs}>> /ExtGState << {gs}>> >>").into_bytes());
    let kids: Vec<String> = page_ids.iter().map(|id| format!("{id} 0 R")).collect();
    objects.set(
        page_tree,
        format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), page_ids.len()).into_bytes(),
    );
    objects.set(catalog, format!("<< /Type /Catalog /Pages {page_tree} 0 R >>").into_bytes());
    let info = objects.add(
        format!(
            "<< /Title {} /Producer {} /Creator {} >>",
            text_string(&doc.title),
            text_string(&doc.producer),
            text_string(&doc.producer)
        )
        .into_bytes(),
    );
    objects.finish(catalog, info)
}

/// The PDF's objects, numbered from 1.
#[derive(Default)]
struct Objects(Vec<Option<Vec<u8>>>);

impl Objects {
    fn reserve(&mut self) -> usize {
        self.0.push(None);
        self.0.len()
    }

    fn set(&mut self, id: usize, body: Vec<u8>) {
        self.0[id - 1] = Some(body);
    }

    fn add(&mut self, body: Vec<u8>) -> usize {
        self.0.push(Some(body));
        self.0.len()
    }

    fn finish(self, root: usize, info: usize) -> Vec<u8> {
        let mut out = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut offsets = Vec::with_capacity(self.0.len());
        for (i, body) in self.0.into_iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
            out.extend_from_slice(&body.unwrap_or_else(|| b"null".to_vec()));
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        let mut table = format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1);
        for o in &offsets {
            let _ = writeln!(table, "{o:010} 00000 n ");
        }
        let _ = write!(
            table,
            "trailer\n<< /Size {} /Root {root} 0 R /Info {info} 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            offsets.len() + 1
        );
        out.extend_from_slice(table.as_bytes());
        out
    }
}

/// A compressed stream object; `extra` goes into its dictionary.
fn stream(extra: &str, data: &[u8]) -> Vec<u8> {
    let packed = miniz_oxide::deflate::compress_to_vec_zlib(data, 6);
    let mut out = format!("<< /Length {} /Filter /FlateDecode {extra}>>\nstream\n", packed.len()).into_bytes();
    out.extend_from_slice(&packed);
    out.extend_from_slice(b"\nendstream");
    out
}

/// A number for a content stream: at most three decimals, no trailing zeros.
fn num(v: f32) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    let s = format!("{:.3}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() {
        "0".into()
    } else {
        s.to_string()
    }
}

/// A text string (UTF-16 with a byte order mark).
fn text_string(s: &str) -> String {
    let mut out = String::from("<FEFF");
    for u in s.encode_utf16() {
        let _ = write!(out, "{u:04X}");
    }
    out.push('>');
    out
}

/// One font file of the app's font definitions and the glyphs used from it.
struct Face<'a> {
    data: &'a [u8],
    index: u32,
    face: ttf_parser::Face<'a>,
    /// Glyph id → the character it was used for (for copying text).
    used: BTreeMap<u16, char>,
}

struct Fonts<'a> {
    faces: Vec<Face<'a>>,
    by_name: HashMap<&'a str, usize>,
    families: &'a BTreeMap<FontFamily, Vec<String>>,
    cache: HashMap<(FontFamily, char), Option<(usize, u16)>>,
}

impl<'a> Fonts<'a> {
    fn new(defs: &'a egui::FontDefinitions) -> Fonts<'a> {
        let mut faces = Vec::new();
        let mut by_name = HashMap::new();
        for (name, data) in &defs.font_data {
            let bytes: &'a [u8] = &data.font;
            if let Ok(face) = ttf_parser::Face::parse(bytes, data.index) {
                by_name.insert(name.as_str(), faces.len());
                faces.push(Face { data: bytes, index: data.index, face, used: BTreeMap::new() });
            }
        }
        Fonts { faces, by_name, families: &defs.families, cache: HashMap::new() }
    }

    /// The face and glyph egui would draw `c` with in `family`: the first
    /// font of the family that has it.
    fn glyph(&mut self, family: &FontFamily, c: char) -> Option<(usize, u16)> {
        if let Some(hit) = self.cache.get(&(family.clone(), c)) {
            return *hit;
        }
        let names = self.families.get(family).or_else(|| self.families.get(&FontFamily::Proportional));
        let hit = names.into_iter().flatten().find_map(|name| {
            let k = *self.by_name.get(name.as_str())?;
            let g = self.faces[k].face.glyph_index(c)?;
            (g.0 != 0).then_some((k, g.0))
        });
        self.cache.insert((family.clone(), c), hit);
        hit
    }
}

/// Where a color is used, for black and white.
#[derive(Clone, Copy, PartialEq)]
enum Ink {
    /// Text and lines: black (unless very light).
    Line,
    /// Areas: a grey as light as the color.
    Fill,
}

/// One page's content stream being written.
struct Canvas<'a, 'f> {
    out: String,
    doc: &'a Document<'a>,
    fonts: &'a mut Fonts<'f>,
    alphas: &'a mut BTreeSet<u8>,
}

impl Canvas<'_, '_> {
    fn page(&mut self, shapes: &[ClippedShape]) {
        let s = self.doc.scale.max(1e-3);
        // egui's points, y down, scaled to the paper.
        let _ = writeln!(self.out, "{} 0 0 {} 0 {} cm", num(1.0 / s), num(-1.0 / s), num(self.doc.size.y));
        let _ = writeln!(self.out, "1 J 1 j");
        let page = Rect::from_min_size(Pos2::ZERO, self.doc.size * s);
        let mut clip: Option<Rect> = None;
        for cs in shapes {
            let wanted = (!cs.clip_rect.contains_rect(page)).then_some(cs.clip_rect);
            if wanted != clip {
                if clip.is_some() {
                    self.out.push_str("Q\n");
                }
                if let Some(r) = wanted {
                    let r = r.intersect(page);
                    let _ = writeln!(
                        self.out,
                        "q {} {} {} {} re W n",
                        num(r.left()),
                        num(r.top()),
                        num(r.width().max(0.0)),
                        num(r.height().max(0.0))
                    );
                }
                clip = wanted;
            }
            self.shape(&cs.shape);
        }
        if clip.is_some() {
            self.out.push_str("Q\n");
        }
    }

    /// Set the fill (`rg`) or stroke (`RG`) color; false for an invisible one.
    fn color(&mut self, c: Color32, stroke: bool, ink: Ink) -> bool {
        match self.color_ops(c, stroke, ink) {
            Some(ops) => {
                self.out.push_str(&ops);
                true
            }
            None => false,
        }
    }

    /// The operators setting a color (and its transparency).
    fn color_ops(&mut self, c: Color32, stroke: bool, ink: Ink) -> Option<String> {
        let [r, g, b, a] = c.to_srgba_unmultiplied();
        if a == 0 {
            return None;
        }
        let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
        let mut out = if self.doc.grayscale {
            let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            let v = match ink {
                Ink::Line if lum < 0.8 => 0.0,
                _ => lum,
            };
            format!("{} {}\n", num(v), if stroke { "G" } else { "g" })
        } else {
            format!("{} {} {} {}\n", num(r), num(g), num(b), if stroke { "RG" } else { "rg" })
        };
        if a < 255 {
            // Steps of 1/51 are plenty, and keep the graphics states few.
            let a = ((a as u32 * 51 + 127) / 255 * 5).min(255) as u8;
            self.alphas.insert(a);
            let _ = writeln!(out, "/A{a} gs");
        }
        Some(out)
    }

    fn line_width(&mut self, w: f32) {
        let _ = writeln!(self.out, "{} w", num(w));
    }

    fn shape(&mut self, shape: &Shape) {
        match shape {
            Shape::Noop | Shape::Callback(_) => {}
            Shape::Vec(v) => v.iter().for_each(|s| self.shape(s)),
            Shape::Circle(c) => {
                self.ellipse(c.center, Vec2::splat(c.radius), 0.0, c.fill, c.stroke);
            }
            Shape::Ellipse(e) => self.ellipse(e.center, e.radius, e.angle, e.fill, e.stroke),
            Shape::LineSegment { points, stroke } => {
                if stroke.width > 0.0 {
                    self.out.push_str("q\n");
                    if self.color(stroke.color, true, Ink::Line) {
                        self.line_width(stroke.width);
                        let _ = writeln!(
                            self.out,
                            "{} {} m {} {} l S",
                            num(points[0].x),
                            num(points[0].y),
                            num(points[1].x),
                            num(points[1].y)
                        );
                    }
                    self.out.push_str("Q\n");
                }
            }
            Shape::Rect(r) => self.rect(r),
            Shape::Path(p) => self.path(&p.points, p.closed, p.fill, &p.stroke, None),
            Shape::QuadraticBezier(q) => {
                // As a cubic: control points two thirds of the way to the quadratic's.
                let [a, c, b] = q.points;
                let c1 = a + (c - a) * (2.0 / 3.0);
                let c2 = b + (c - b) * (2.0 / 3.0);
                self.path(&[a, c1, c2, b], q.closed, q.fill, &q.stroke, Some(()));
            }
            Shape::CubicBezier(c) => self.path(&c.points, c.closed, c.fill, &c.stroke, Some(())),
            Shape::Mesh(m) => self.mesh(m),
            Shape::Text(t) => self.text(t),
        }
    }

    /// A rectangle with rounded corners as a path (not yet painted).
    fn rect_path(&mut self, r: Rect, radii: [f32; 4]) {
        let max = (r.width().min(r.height()) / 2.0).max(0.0);
        let [nw, ne, sw, se] = radii.map(|v| v.clamp(0.0, max));
        let (x0, y0, x1, y1) = (r.left(), r.top(), r.right(), r.bottom());
        if nw + ne + sw + se == 0.0 {
            let _ = writeln!(self.out, "{} {} {} {} re", num(x0), num(y0), num(r.width()), num(r.height()));
            return;
        }
        const K: f32 = 0.552_284_8;
        let o = &mut self.out;
        let _ = writeln!(o, "{} {} m", num(x0 + nw), num(y0));
        let _ = writeln!(o, "{} {} l", num(x1 - ne), num(y0));
        let _ = writeln!(
            o,
            "{} {} {} {} {} {} c",
            num(x1 - ne + ne * K),
            num(y0),
            num(x1),
            num(y0 + ne - ne * K),
            num(x1),
            num(y0 + ne)
        );
        let _ = writeln!(o, "{} {} l", num(x1), num(y1 - se));
        let _ = writeln!(
            o,
            "{} {} {} {} {} {} c",
            num(x1),
            num(y1 - se + se * K),
            num(x1 - se + se * K),
            num(y1),
            num(x1 - se),
            num(y1)
        );
        let _ = writeln!(o, "{} {} l", num(x0 + sw), num(y1));
        let _ = writeln!(
            o,
            "{} {} {} {} {} {} c",
            num(x0 + sw - sw * K),
            num(y1),
            num(x0),
            num(y1 - sw + sw * K),
            num(x0),
            num(y1 - sw)
        );
        let _ = writeln!(o, "{} {} l", num(x0), num(y0 + nw));
        let _ = writeln!(
            o,
            "{} {} {} {} {} {} c h",
            num(x0),
            num(y0 + nw - nw * K),
            num(x0 + nw - nw * K),
            num(y0),
            num(x0 + nw),
            num(y0)
        );
    }

    fn rect(&mut self, r: &epaint::RectShape) {
        let cr = r.corner_radius;
        let radii = [cr.nw as f32, cr.ne as f32, cr.sw as f32, cr.se as f32];
        if r.fill.a() > 0 && r.brush.is_none() {
            self.out.push_str("q\n");
            if self.color(r.fill, false, Ink::Fill) {
                self.rect_path(r.rect, radii);
                self.out.push_str("f\n");
            }
            self.out.push_str("Q\n");
        }
        let Stroke { width, color } = r.stroke;
        if width > 0.0 && color.a() > 0 {
            let d = match r.stroke_kind {
                StrokeKind::Inside => -width / 2.0,
                StrokeKind::Middle => 0.0,
                StrokeKind::Outside => width / 2.0,
            };
            let rect = r.rect.expand(d);
            let radii = radii.map(|v| if v > 0.0 { (v + d).max(0.0) } else { 0.0 });
            self.out.push_str("q\n");
            if self.color(color, true, Ink::Line) {
                self.line_width(width);
                self.rect_path(rect, radii);
                self.out.push_str("S\n");
            }
            self.out.push_str("Q\n");
        }
    }

    fn ellipse(&mut self, c: Pos2, radius: Vec2, angle: f32, fill: Color32, stroke: Stroke) {
        const K: f32 = 0.552_284_8;
        let path = |o: &mut String, r: Vec2| {
            let (x, y) = (0.0f32, 0.0f32);
            let _ = writeln!(o, "{} {} m", num(x + r.x), num(y));
            let _ =
                writeln!(o, "{} {} {} {} {} {} c", num(r.x), num(r.y * K), num(r.x * K), num(r.y), num(0.0), num(r.y));
            let _ = writeln!(
                o,
                "{} {} {} {} {} {} c",
                num(-r.x * K),
                num(r.y),
                num(-r.x),
                num(r.y * K),
                num(-r.x),
                num(0.0)
            );
            let _ = writeln!(
                o,
                "{} {} {} {} {} {} c",
                num(-r.x),
                num(-r.y * K),
                num(-r.x * K),
                num(-r.y),
                num(0.0),
                num(-r.y)
            );
            let _ = writeln!(
                o,
                "{} {} {} {} {} {} c h",
                num(r.x * K),
                num(-r.y),
                num(r.x),
                num(-r.y * K),
                num(r.x),
                num(0.0)
            );
        };
        let (sin, cos) = angle.sin_cos();
        let transform = format!("{} {} {} {} {} {} cm\n", num(cos), num(sin), num(-sin), num(cos), num(c.x), num(c.y));
        if fill.a() > 0 {
            self.out.push_str("q\n");
            if self.color(fill, false, Ink::Fill) {
                self.out.push_str(&transform);
                path(&mut self.out, radius);
                self.out.push_str("f\n");
            }
            self.out.push_str("Q\n");
        }
        if stroke.width > 0.0 && stroke.color.a() > 0 {
            self.out.push_str("q\n");
            if self.color(stroke.color, true, Ink::Line) {
                self.line_width(stroke.width);
                self.out.push_str(&transform);
                path(&mut self.out, radius);
                self.out.push_str("S\n");
            }
            self.out.push_str("Q\n");
        }
    }

    /// A polyline, or (`bezier`) one cubic Bézier curve of four points.
    fn path(&mut self, points: &[Pos2], closed: bool, fill: Color32, stroke: &PathStroke, bezier: Option<()>) {
        if points.len() < 2 {
            return;
        }
        let write_path = |o: &mut String| {
            let _ = writeln!(o, "{} {} m", num(points[0].x), num(points[0].y));
            if bezier.is_some() && points.len() == 4 {
                let _ = writeln!(
                    o,
                    "{} {} {} {} {} {} c",
                    num(points[1].x),
                    num(points[1].y),
                    num(points[2].x),
                    num(points[2].y),
                    num(points[3].x),
                    num(points[3].y)
                );
            } else {
                for p in &points[1..] {
                    let _ = writeln!(o, "{} {} l", num(p.x), num(p.y));
                }
            }
        };
        if closed && fill.a() > 0 {
            self.out.push_str("q\n");
            if self.color(fill, false, Ink::Fill) {
                write_path(&mut self.out);
                self.out.push_str("h f\n");
            }
            self.out.push_str("Q\n");
        }
        if stroke.width > 0.0 {
            let color = match &stroke.color {
                ColorMode::Solid(c) => *c,
                ColorMode::UV(f) => {
                    let bounds = Rect::from_points(points);
                    f(bounds, bounds.center())
                }
            };
            self.out.push_str("q\n");
            if self.color(color, true, Ink::Line) {
                self.line_width(stroke.width);
                write_path(&mut self.out);
                self.out.push_str(if closed { "h S\n" } else { "S\n" });
            }
            self.out.push_str("Q\n");
        }
    }

    /// An untextured mesh as filled triangles (each in its first vertex's color).
    fn mesh(&mut self, m: &epaint::Mesh) {
        if m.vertices.iter().any(|v| v.uv != epaint::WHITE_UV) {
            return;
        }
        for tri in m.indices.as_chunks::<3>().0 {
            let v: Vec<&epaint::Vertex> = tri.iter().filter_map(|&i| m.vertices.get(i as usize)).collect();
            if v.len() < 3 {
                continue;
            }
            self.out.push_str("q\n");
            if self.color(v[0].color, false, Ink::Fill) {
                let _ = writeln!(
                    self.out,
                    "{} {} m {} {} l {} {} l h f",
                    num(v[0].pos.x),
                    num(v[0].pos.y),
                    num(v[1].pos.x),
                    num(v[1].pos.y),
                    num(v[2].pos.x),
                    num(v[2].pos.y)
                );
            }
            self.out.push_str("Q\n");
        }
    }

    fn text(&mut self, t: &TextShape) {
        let galley = &t.galley;
        let job = &galley.job;
        let text = job.text.as_str();
        // Glyphs follow the text's characters, but for the newlines between
        // rows: walk both to find each glyph's section (its format).
        let chars: Vec<(usize, char)> = text.char_indices().collect();
        let mut at = 0usize;
        let section_of = |byte: usize| {
            job.sections
                .iter()
                .position(|s| (s.byte_range.start.0..s.byte_range.end.0).contains(&byte))
                .unwrap_or(job.sections.len().saturating_sub(1))
        };
        let (sin, cos) = t.angle.sin_cos();
        let rotate = |p: Pos2| {
            let d = p - t.pos;
            t.pos + Vec2::new(d.x * cos - d.y * sin, d.x * sin + d.y * cos)
        };
        self.out.push_str("q BT\n");
        let mut current: Option<(usize, u32)> = None;
        let mut current_color: Option<Color32> = None;
        for row in &galley.rows {
            for g in &row.glyphs {
                let found = (at..(at + 4).min(chars.len())).find(|&k| chars[k].1 == g.chr);
                let byte = match found {
                    Some(k) => {
                        at = k + 1;
                        chars[k].0
                    }
                    None => chars.get(at).map_or(0, |c| c.0),
                };
                if g.chr.is_whitespace() || job.sections.is_empty() {
                    continue;
                }
                let format = &job.sections[section_of(byte)].format;
                let mut color = t.override_text_color.unwrap_or(format.color);
                if color == Color32::PLACEHOLDER {
                    color = t.fallback_color;
                }
                if t.opacity_factor < 1.0 {
                    color = color.gamma_multiply(t.opacity_factor);
                }
                let Some((face, gid)) = self.fonts.glyph(&format.font_id.family, g.chr) else { continue };
                self.fonts.faces[face].used.entry(gid).or_insert(g.chr);
                let size = format.font_id.size;
                if current != Some((face, size.to_bits())) {
                    let _ = writeln!(self.out, "/F{face} {} Tf", num(size));
                    current = Some((face, size.to_bits()));
                }
                if color.a() == 0 {
                    continue;
                }
                if current_color != Some(color) {
                    // Text is drawn opaque: its color alone.
                    let [r, g, b, _] = color.to_srgba_unmultiplied();
                    if let Some(ops) = self.color_ops(Color32::from_rgb(r, g, b), false, Ink::Line) {
                        self.out.push_str(&ops);
                    }
                    current_color = Some(color);
                }
                let p = rotate(t.pos + row.pos.to_vec2() + g.pos.to_vec2());
                let k = if format.italics { 0.2 } else { 0.0 };
                let _ = writeln!(
                    self.out,
                    "{} {} {} {} {} {} Tm <{gid:04X}> Tj",
                    num(cos),
                    num(sin),
                    num(k * cos + sin),
                    num(k * sin - cos),
                    num(p.x),
                    num(p.y)
                );
            }
            // A newline between this row and the next.
            if row.ends_with_newline && chars.get(at).is_some_and(|c| c.1 == '\n') {
                at += 1;
            }
        }
        self.out.push_str("ET Q\n");
    }
}

/// Write the font objects of face `k`; returns the Type0 font's id.
fn embed_font(objects: &mut Objects, face: &Face, k: usize) -> usize {
    let f = &face.face;
    let upem = f.units_per_em().max(1) as f32;
    let per_mille = |v: f32| (v * 1000.0 / upem).round() as i32;
    let used: BTreeSet<u16> = face.used.keys().copied().collect();
    let file = subset_truetype(face.data, face.index, &used).unwrap_or_else(|| face.data.to_vec());
    let file_id = objects.add(stream(&format!("/Length1 {} ", file.len()), &file));
    let ps_name: String = f
        .names()
        .into_iter()
        .find(|n| n.name_id == ttf_parser::name_id::POST_SCRIPT_NAME)
        .and_then(|n| n.to_string())
        .unwrap_or_else(|| format!("Font{k}"))
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    // A subset's name starts with six capitals of its own.
    let tag: String = (0..6).map(|i| (b'A' + ((k * 7 + i * 3) % 26) as u8) as char).collect();
    let name = format!("{tag}+{ps_name}");
    let bbox = f.global_bounding_box();
    let ascent = per_mille(f.ascender() as f32);
    let descent = per_mille(f.descender() as f32);
    let cap = per_mille(f.capital_height().unwrap_or(f.ascender()) as f32);
    let italic_angle = f.italic_angle();
    let descriptor = objects.add(
        format!(
            "<< /Type /FontDescriptor /FontName /{name} /Flags 4 /FontBBox [{} {} {} {}] /ItalicAngle {} /Ascent {ascent} /Descent {descent} /CapHeight {cap} /StemV 80 /FontFile2 {file_id} 0 R >>",
            per_mille(bbox.x_min as f32),
            per_mille(bbox.y_min as f32),
            per_mille(bbox.x_max as f32),
            per_mille(bbox.y_max as f32),
            num(italic_angle),
        )
        .into_bytes(),
    );
    let mut widths = String::new();
    for &gid in &used {
        let w = f.glyph_hor_advance(ttf_parser::GlyphId(gid)).unwrap_or(0) as f32;
        let _ = write!(widths, "{gid} [{}] ", per_mille(w));
    }
    let cid = objects.add(
        format!(
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{name} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {descriptor} 0 R /W [{widths}] /CIDToGIDMap /Identity >>"
        )
        .into_bytes(),
    );
    let to_unicode = objects.add(stream("", to_unicode_cmap(&face.used).as_bytes()));
    objects.add(
        format!(
            "<< /Type /Font /Subtype /Type0 /BaseFont /{name} /Encoding /Identity-H /DescendantFonts [{cid} 0 R] /ToUnicode {to_unicode} 0 R >>"
        )
        .into_bytes(),
    )
}

/// The glyph → text map that lets a reader copy and search the text.
fn to_unicode_cmap(used: &BTreeMap<u16, char>) -> String {
    let mut s = String::from(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
         /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
         /CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n\
         1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
    );
    let pairs: Vec<(&u16, &char)> = used.iter().collect();
    for chunk in pairs.chunks(100) {
        let _ = writeln!(s, "{} beginbfchar", chunk.len());
        for (gid, c) in chunk {
            let mut buf = [0u16; 2];
            let hex: String = c.encode_utf16(&mut buf).iter().map(|u| format!("{u:04X}")).collect();
            let _ = writeln!(s, "<{gid:04X}> <{hex}>");
        }
        s.push_str("endbfchar\n");
    }
    s.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    s
}

fn be16(d: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*d.get(at)?, *d.get(at + 1)?]))
}

fn be32(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes([*d.get(at)?, *d.get(at + 1)?, *d.get(at + 2)?, *d.get(at + 3)?]))
}

/// A TrueType font with only the glyphs `used` (and the parts of composite
/// glyphs they are built from); the other glyphs are left empty, so glyph
/// ids stay the same. None for a font this cannot subset (a collection, or
/// outlines that are not TrueType's).
fn subset_truetype(data: &[u8], index: u32, used: &BTreeSet<u16>) -> Option<Vec<u8>> {
    if index != 0 || data.get(0..4)? == b"ttcf" {
        return None;
    }
    let num_tables = be16(data, 4)? as usize;
    let mut tables: BTreeMap<[u8; 4], &[u8]> = BTreeMap::new();
    for i in 0..num_tables {
        let rec = 12 + 16 * i;
        let tag: [u8; 4] = data.get(rec..rec + 4)?.try_into().ok()?;
        let offset = be32(data, rec + 8)? as usize;
        let len = be32(data, rec + 12)? as usize;
        tables.insert(tag, data.get(offset..offset + len)?);
    }
    let head = *tables.get(b"head")?;
    let glyf = *tables.get(b"glyf")?;
    let loca = *tables.get(b"loca")?;
    let num_glyphs = be16(tables.get(b"maxp")?, 4)? as usize;
    let long = be16(head, 50)? != 0;
    let offset = |g: usize| -> Option<usize> {
        if long {
            be32(loca, 4 * g).map(|v| v as usize)
        } else {
            be16(loca, 2 * g).map(|v| v as usize * 2)
        }
    };
    let glyph = |g: usize| -> Option<&[u8]> { glyf.get(offset(g)?..offset(g + 1)?) };
    // The glyphs used, with the parts of composite glyphs.
    let mut keep: BTreeSet<u16> = used.clone();
    keep.insert(0);
    let mut todo: Vec<u16> = keep.iter().copied().collect();
    while let Some(g) = todo.pop() {
        let Some(d) = glyph(g as usize) else { continue };
        if d.len() < 10 || (be16(d, 0)? as i16) >= 0 {
            continue;
        }
        let mut at = 10;
        loop {
            let flags = be16(d, at)?;
            let part = be16(d, at + 2)?;
            if keep.insert(part) {
                todo.push(part);
            }
            at += 4 + if flags & 1 != 0 { 4 } else { 2 };
            at += if flags & 8 != 0 {
                2
            } else if flags & 0x40 != 0 {
                4
            } else if flags & 0x80 != 0 {
                8
            } else {
                0
            };
            if flags & 0x20 == 0 {
                break;
            }
        }
    }
    let mut new_glyf = Vec::new();
    let mut new_loca = Vec::with_capacity(4 * (num_glyphs + 1));
    for g in 0..num_glyphs {
        new_loca.extend_from_slice(&(new_glyf.len() as u32).to_be_bytes());
        if keep.contains(&(g as u16)) {
            if let Some(d) = glyph(g) {
                new_glyf.extend_from_slice(d);
                while new_glyf.len() % 4 != 0 {
                    new_glyf.push(0);
                }
            }
        }
    }
    new_loca.extend_from_slice(&(new_glyf.len() as u32).to_be_bytes());
    let mut new_head = head.to_vec();
    new_head.get_mut(8..12)?.copy_from_slice(&[0; 4]);
    new_head.get_mut(50..52)?.copy_from_slice(&1u16.to_be_bytes());
    let mut out_tables: BTreeMap<[u8; 4], Vec<u8>> = BTreeMap::new();
    for tag in [b"cmap", b"cvt ", b"fpgm", b"hhea", b"hmtx", b"maxp", b"OS/2", b"prep"] {
        if let Some(t) = tables.get(tag) {
            out_tables.insert(*tag, t.to_vec());
        }
    }
    out_tables.insert(*b"head", new_head);
    out_tables.insert(*b"glyf", new_glyf);
    out_tables.insert(*b"loca", new_loca);
    // The file: offset table, table records (sorted by tag), the tables.
    let n = out_tables.len() as u16;
    let entry_selector = 15 - n.leading_zeros() as u16;
    let search_range = (1u16 << entry_selector) * 16;
    let mut out = Vec::new();
    out.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    out.extend_from_slice(&n.to_be_bytes());
    out.extend_from_slice(&search_range.to_be_bytes());
    out.extend_from_slice(&entry_selector.to_be_bytes());
    out.extend_from_slice(&(n * 16 - search_range).to_be_bytes());
    let mut at = 12 + 16 * out_tables.len();
    let mut body = Vec::new();
    for (tag, t) in &out_tables {
        let sum = checksum(t);
        out.extend_from_slice(tag);
        out.extend_from_slice(&sum.to_be_bytes());
        out.extend_from_slice(&(at as u32).to_be_bytes());
        out.extend_from_slice(&(t.len() as u32).to_be_bytes());
        body.extend_from_slice(t);
        while body.len() % 4 != 0 {
            body.push(0);
        }
        at = 12 + 16 * out_tables.len() + body.len();
    }
    out.extend_from_slice(&body);
    Some(out)
}

fn checksum(t: &[u8]) -> u32 {
    t.chunks(4).fold(0u32, |sum, c| {
        let mut w = [0u8; 4];
        w[..c.len()].copy_from_slice(c);
        sum.wrapping_add(u32::from_be_bytes(w))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_short() {
        assert_eq!(num(1.0), "1");
        assert_eq!(num(0.5), "0.5");
        assert_eq!(num(-0.0001), "0");
        assert_eq!(num(12.34567), "12.346");
    }

    #[test]
    fn subset_keeps_used_glyphs() {
        let data: &[u8] = include_bytes!("../../../assets/fonts/TitilliumWeb-Regular.ttf");
        let face = ttf_parser::Face::parse(data, 0).unwrap();
        let used: BTreeSet<u16> = "NewAstro".chars().map(|c| face.glyph_index(c).unwrap().0).collect();
        let sub = subset_truetype(data, 0, &used).expect("subset");
        assert!(sub.len() < data.len() / 2);
        let small = ttf_parser::Face::parse(&sub, 0).expect("subset parses");
        let a = face.glyph_index('A').unwrap();
        let mut sink = Sink(0);
        assert!(small.outline_glyph(a, &mut sink).is_some());
        assert_eq!(small.number_of_glyphs(), face.number_of_glyphs());
    }

    struct Sink(usize);
    impl ttf_parser::OutlineBuilder for Sink {
        fn move_to(&mut self, _: f32, _: f32) {
            self.0 += 1;
        }
        fn line_to(&mut self, _: f32, _: f32) {
            self.0 += 1;
        }
        fn quad_to(&mut self, _: f32, _: f32, _: f32, _: f32) {
            self.0 += 1;
        }
        fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32) {
            self.0 += 1;
        }
        fn close(&mut self) {}
    }
}
