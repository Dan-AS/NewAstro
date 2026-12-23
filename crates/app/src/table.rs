//! The planet table under the charts (JH's "Birth Chart" table), with
//! user-selectable columns.

use crate::i18n::tr;
use eframe::egui::{Align2, Pos2, Rect, Ui};
use jyotish::ashtakavarga::Ashtakavarga;
use jyotish::avastha::AgeAvastha;
use jyotish::chart::Body;
use jyotish::dignity::dignity;
use jyotish::functional::functional_nature;
use jyotish::karaka::{karaka_of, Karaka};
use jyotish::nakshatra::{sub_lords, NakshatraInfo};
use jyotish::shadbala::Shadbala;
use jyotish::vimsopaka::{vimsopaka, VargaGroup};
use jyotish::{Chart, Planet, Rasi};

use crate::theme;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Column {
    Degree,
    RetroCombust,
    Rashi,
    Nakshatra,
    Nama,
    PadaLords,
    Dignity,
    ShadbalaRatio,
    ShadbalaRupas,
    ShadbalaRank,
    Vimsopaka,
    Ashtakavarga,
    AgeAvastha,
    Karaka,
    Functional,
    Houses,
}

impl Column {
    pub const ALL: [Column; 16] = [
        Column::Degree,
        Column::RetroCombust,
        Column::Rashi,
        Column::Nakshatra,
        Column::Nama,
        Column::PadaLords,
        Column::Dignity,
        Column::ShadbalaRatio,
        Column::ShadbalaRupas,
        Column::ShadbalaRank,
        Column::Vimsopaka,
        Column::Ashtakavarga,
        Column::AgeAvastha,
        Column::Karaka,
        Column::Functional,
        Column::Houses,
    ];

    /// Stable key for saving preferences.
    pub fn key(self) -> &'static str {
        match self {
            Column::Degree => "degree",
            Column::RetroCombust => "rc",
            Column::Rashi => "rashi",
            Column::Nakshatra => "nakshatra",
            Column::Nama => "nama",
            Column::PadaLords => "lords",
            Column::Dignity => "dignity",
            Column::ShadbalaRatio => "sb_ratio",
            Column::ShadbalaRupas => "sb_rupas",
            Column::ShadbalaRank => "sb_rank",
            Column::Vimsopaka => "vb",
            Column::Ashtakavarga => "av",
            Column::AgeAvastha => "av5",
            Column::Karaka => "karaka",
            Column::Functional => "func",
            Column::Houses => "in",
        }
    }

    pub fn header(self, karakas: usize) -> String {
        match self {
            Column::Degree => tr("Degree").into(),
            Column::RetroCombust => "RC".into(),
            Column::Rashi => "Rashi".into(),
            Column::Nakshatra => "Nakshatra".into(),
            Column::Nama => "Nama".into(),
            Column::PadaLords => "p#,lrd/sb/ssb".into(),
            Column::Dignity => tr("Dignity").into(),
            Column::ShadbalaRatio => "SB%".into(),
            Column::ShadbalaRupas => "SB".into(),
            Column::ShadbalaRank => tr("Rank").into(),
            Column::Vimsopaka => "VB".into(),
            Column::Ashtakavarga => "AV".into(),
            Column::AgeAvastha => "Av5".into(),
            Column::Karaka => format!("K{karakas}"),
            Column::Functional => tr("Func.").into(),
            Column::Houses => "In".into(),
        }
    }

    /// Description shown in the column menu.
    pub fn description(self) -> &'static str {
        match self {
            Column::Degree => tr("Degree in rasi"),
            Column::RetroCombust => tr("Retrograde / combust"),
            Column::Rashi => "Rashi",
            Column::Nakshatra => "Nakshatra",
            Column::Nama => tr("Nama (name syllable)"),
            Column::PadaLords => tr("Pada and star / sub / sub-sub lords"),
            Column::Dignity => tr("Dignity"),
            Column::ShadbalaRatio => tr("Shadbala, % of required strength"),
            Column::ShadbalaRupas => tr("Shadbala in rupas"),
            Column::ShadbalaRank => tr("Shadbala rank (1 = strongest by % of required strength)"),
            Column::Vimsopaka => tr("Vimsopaka bala (out of 20)"),
            Column::Ashtakavarga => tr("Ashtakavarga bindus (own BAV)"),
            Column::AgeAvastha => tr("Age avastha"),
            Column::Karaka => "Chara karaka",
            Column::Functional => tr("Functional nature"),
            Column::Houses => tr("House from lagna / Moon / Sun"),
        }
    }

    pub fn from_key(k: &str) -> Option<Column> {
        Column::ALL.into_iter().find(|c| c.key() == k)
    }
}

/// Which columns are shown and how Vimsopaka bala is computed.
#[derive(Clone, PartialEq, Debug)]
pub struct TableOptions {
    pub hidden: Vec<Column>,
    pub vimsopaka_group: VargaGroup,
}

impl Default for TableOptions {
    fn default() -> Self {
        TableOptions {
            hidden: vec![Column::ShadbalaRupas, Column::ShadbalaRank],
            vimsopaka_group: VargaGroup::Shodasavarga,
        }
    }
}

impl TableOptions {
    /// The phone's compact table: Degree, RC, Rashi, Nakshatra, SB% and the
    /// karakas.
    pub fn compact() -> Self {
        let shown = [
            Column::Degree,
            Column::RetroCombust,
            Column::Rashi,
            Column::Nakshatra,
            Column::ShadbalaRatio,
            Column::Karaka,
        ];
        TableOptions { hidden: Column::ALL.into_iter().filter(|c| !shown.contains(c)).collect(), ..Self::default() }
    }

    pub fn visible(&self) -> impl Iterator<Item = Column> + '_ {
        Column::ALL.into_iter().filter(|c| !self.hidden.contains(c))
    }

    pub fn set_visible(&mut self, c: Column, visible: bool) {
        self.hidden.retain(|h| *h != c);
        if !visible {
            self.hidden.push(c);
        }
    }

    /// `hidden=nama,av;known=degree,…;vb=Dasavarga`. `known` lists the
    /// columns that existed when saved, so a column added later starts with
    /// its default visibility. The Vimsopaka group is only stored when it
    /// differs from the default, so a later default change takes effect.
    pub fn to_pref(&self) -> String {
        let hidden: Vec<&str> = self.hidden.iter().map(|c| c.key()).collect();
        let known: Vec<&str> = Column::ALL.iter().map(|c| c.key()).collect();
        let mut s = format!("hidden={};known={}", hidden.join(","), known.join(","));
        if self.vimsopaka_group != TableOptions::default().vimsopaka_group {
            s += &format!(";vb={:?}", self.vimsopaka_group);
        }
        s
    }

    pub fn from_pref(s: &str) -> TableOptions {
        let mut o = TableOptions::default();
        let mut known: Vec<Column> = Column::ALL.into_iter().filter(|c| *c != Column::ShadbalaRank).collect();
        for part in s.split(';') {
            match part.split_once('=') {
                Some(("hidden", v)) => o.hidden = v.split(',').filter_map(Column::from_key).collect(),
                Some(("known", v)) => known = v.split(',').filter_map(Column::from_key).collect(),
                Some(("vb", v)) => {
                    if let Some(g) = VargaGroup::ALL.into_iter().find(|g| format!("{g:?}") == v) {
                        o.vimsopaka_group = g;
                    }
                }
                _ => {}
            }
        }
        // Columns newer than the saved preference keep their default.
        for c in TableOptions::default().hidden {
            if !known.contains(&c) && !o.hidden.contains(&c) {
                o.hidden.push(c);
            }
        }
        o
    }
}

/// Combustion orbs (degrees from the Sun); retrograde Mercury/Venus use smaller orbs.
fn combust(chart: &Chart, p: Planet) -> bool {
    let orb = match p {
        Planet::Moon => 12.0,
        Planet::Mars => 17.0,
        Planet::Mercury if chart.pos(p).retrograde() => 12.0,
        Planet::Mercury => 14.0,
        Planet::Jupiter => 11.0,
        Planet::Venus if chart.pos(p).retrograde() => 8.0,
        Planet::Venus => 10.0,
        Planet::Saturn => 15.0,
        _ => return false,
    };
    let d = (chart.pos(p).lon - chart.pos(Planet::Sun).lon).rem_euclid(360.0);
    d.min(360.0 - d) < orb
}

pub struct TableData<'a> {
    pub chart: &'a Chart,
    /// Chosen chara karaka list (7 or 8 scheme).
    pub karakas: &'a [(Planet, Karaka)],
    pub av: &'a Ashtakavarga,
    pub shadbala: &'a [Shadbala; 7],
    /// Rows for Uranus, Neptune and Pluto.
    pub show_outer: bool,
}

fn cell(d: &TableData, opts: &TableOptions, body: Body, col: Column) -> String {
    let chart = d.chart;
    let lon = chart.lon(body);
    let r = Rasi::of(lon);
    // Nakshatra, nama and lords: sidereal, also with tropical signs.
    let nak_lon = chart.nak_lon(body);
    let n = NakshatraInfo::of(nak_lon);
    let planet = match body {
        Body::Planet(p) => Some(p),
        Body::Lagna => None,
    };
    let seven = planet.filter(|p| p.idx() < 7);
    match col {
        Column::Degree => jyotish::fmt_dms(lon.rem_euclid(30.0)),
        Column::RetroCombust => planet
            .map(|p| {
                let mut s = String::new();
                if !p.is_node() && chart.pos(p).retrograde() {
                    s.push('R');
                }
                if combust(chart, p) {
                    s.push('C');
                }
                s
            })
            .unwrap_or_default(),
        Column::Rashi => r.short().into(),
        Column::Nakshatra => n.name().into(),
        Column::Nama => n.syllable().into(),
        Column::PadaLords => {
            let (a, b, c) = sub_lords(nak_lon);
            format!("{},{a}/{b}/{c}", n.pada)
        }
        Column::Dignity => planet
            .and_then(|p| dignity(p, lon, |q| chart.rasi(q)))
            .map(|x| tr(x.label()).to_string())
            .unwrap_or_default(),
        Column::ShadbalaRatio => {
            seven.map(|p| format!("{:.0}", 100.0 * d.shadbala[p.idx()].ratio())).unwrap_or_default()
        }
        Column::ShadbalaRupas => seven.map(|p| format!("{:.2}", d.shadbala[p.idx()].rupas())).unwrap_or_default(),
        Column::ShadbalaRank => seven
            .map(|p| {
                let ratio = |q: Planet| d.shadbala[q.idx()].ratio();
                (1 + Planet::SEVEN.iter().filter(|&&q| ratio(q) > ratio(p)).count()).to_string()
            })
            .unwrap_or_default(),
        Column::Vimsopaka => planet
            .filter(|p| !p.is_outer())
            .map(|p| crate::tools::round_half_up(vimsopaka(chart, p, opts.vimsopaka_group), 2))
            .unwrap_or_default(),
        Column::Ashtakavarga => planet.and_then(|p| d.av.own_bindus(p, r)).map(|b| b.to_string()).unwrap_or_default(),
        Column::AgeAvastha => planet.map(|_| tr(AgeAvastha::of(lon).label()).to_string()).unwrap_or_default(),
        Column::Karaka => planet
            .and_then(|p| karaka_of(d.karakas, p))
            .map(|k| k.abbr(d.karakas.len() == 8).to_string())
            .unwrap_or_default(),
        Column::Functional => planet
            .and_then(|p| functional_nature(p, chart.lagna_rasi(), |q| chart.rasi(q)))
            .map(|f| tr(f.label()).to_string())
            .unwrap_or_default(),
        Column::Houses => planet
            .map(|_| {
                let (l, m, s) = (chart.lagna_rasi(), chart.rasi(Planet::Moon), chart.rasi(Planet::Sun));
                format!("{}/{}/{}", l.count_to(r), m.count_to(r), s.count_to(r))
            })
            .unwrap_or_default(),
    }
}

/// The table's rows: the lagna, then the planets (outer ones when shown).
fn bodies(data: &TableData) -> Vec<Body> {
    let planets = Planet::ALL.into_iter().filter(|p| data.show_outer || !p.is_outer());
    std::iter::once(Body::Lagna).chain(planets.map(Body::Planet)).collect()
}

/// "Copy basic": degree to pada and lords, without the nama.
pub const BASIC_COLUMNS: [Column; 5] =
    [Column::Degree, Column::RetroCombust, Column::Rashi, Column::Nakshatra, Column::PadaLords];

/// The rows of the table for columns `cols` as text, in aligned columns
/// under a header line.
pub fn as_text(data: &TableData, opts: &TableOptions, cols: &[Column]) -> String {
    let mut lines: Vec<Vec<String>> =
        vec![std::iter::once(String::new()).chain(cols.iter().map(|c| c.header(data.karakas.len()))).collect()];
    for b in bodies(data) {
        let label = match b {
            Body::Lagna => "As".to_string(),
            Body::Planet(p) => p.abbr().to_string(),
        };
        lines.push(std::iter::once(label).chain(cols.iter().map(|c| cell(data, opts, b, *c))).collect());
    }
    let widths: Vec<usize> =
        (0..=cols.len()).map(|i| lines.iter().map(|l| l[i].chars().count()).max().unwrap_or(0)).collect();
    let mut out = String::new();
    for l in lines {
        let row: Vec<String> = l.iter().zip(&widths).map(|(t, w)| format!("{t:<w$}")).collect();
        out.push_str(row.join("  ").trim_end());
        out.push('\n');
    }
    out
}

pub fn draw(ui: &Ui, rect: Rect, data: &TableData, opts: &TableOptions) {
    crate::widgets::content_box(ui, rect);
    let painter = ui.painter_at(rect);
    let inner = rect.shrink2(eframe::egui::vec2(12.0, 6.0));
    let bodies = bodies(data);
    let cols: Vec<Column> = opts.visible().collect();
    let headers: Vec<String> = cols.iter().map(|c| c.header(data.karakas.len())).collect();
    let rows: Vec<Vec<String>> =
        bodies.iter().map(|b| cols.iter().map(|c| cell(data, opts, *b, *c)).collect()).collect();

    // Measure at a reference size, then scale to fit both width and height.
    let line_h = inner.height() / (bodies.len() as f32 + 1.0);
    let ref_size = 20.0;
    let width_of = |t: &str| painter.layout_no_wrap(t.to_string(), theme::serif(ref_size), theme::pal().text).size().x;
    let label_w = width_of("As") * 1.4;
    let gap = ref_size * 1.1;
    let col_w: Vec<f32> = (0..cols.len())
        .map(|i| rows.iter().map(|r| width_of(&r[i])).chain(std::iter::once(width_of(&headers[i]))).fold(0.0, f32::max))
        .collect();
    let total_w = label_w + col_w.iter().map(|w| w + gap).sum::<f32>();
    let size = (ref_size * inner.width() / total_w).min(line_h * 0.95).min(26.0);
    let k = size / ref_size;
    // Spread spare width between columns when the font is height-limited.
    let spare = (inner.width() - total_w * k).max(0.0) / (cols.len().max(1) as f32);
    let mut xs = Vec::with_capacity(cols.len());
    let mut x = inner.left() + label_w * k;
    for w in &col_w {
        xs.push(x);
        x += (w + gap) * k + spare.min(gap * k * 2.0);
    }

    let font = theme::serif(size);
    let y0 = inner.top() + line_h / 2.0;
    for (i, h) in headers.iter().enumerate() {
        painter.text(Pos2::new(xs[i], y0), Align2::LEFT_CENTER, h, theme::italic(size), theme::pal().text);
    }
    for (ri, body) in bodies.iter().enumerate() {
        let y = y0 + line_h * (ri as f32 + 1.0);
        let (label, color) = match body {
            Body::Lagna => ("As", theme::pal().lagna),
            Body::Planet(p) => (p.abbr(), theme::planet_color(*p)),
        };
        painter.text(Pos2::new(inner.left(), y), Align2::LEFT_CENTER, label, font.clone(), color);
        for (ci, text) in rows[ri].iter().enumerate() {
            if !text.is_empty() {
                painter.text(Pos2::new(xs[ci], y), Align2::LEFT_CENTER, text, font.clone(), theme::pal().text);
            }
        }
    }
}

/// Menu for choosing columns (opened by right-clicking the table).
/// "Reset to default" goes back to `default`.
pub fn options_menu(ui: &mut Ui, opts: &mut TableOptions, karakas: usize, default: TableOptions) {
    ui.label(tr("Show columns"));
    for c in Column::ALL {
        let mut shown = !opts.hidden.contains(&c);
        let label = format!("{} — {}", c.header(karakas), c.description());
        if ui.checkbox(&mut shown, label).changed() {
            opts.set_visible(c, shown);
        }
    }
    ui.separator();
    ui.label(tr("Vimsopaka bala from"));
    for g in VargaGroup::ALL {
        ui.radio_value(&mut opts.vimsopaka_group, g, g.name());
    }
    ui.separator();
    if ui.button(tr("Show all")).clicked() {
        opts.hidden.clear();
    }
    if ui.button(tr("Reset to default")).clicked() {
        *opts = default;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_roundtrip() {
        let mut o = TableOptions::default();
        o.set_visible(Column::Nama, false);
        o.set_visible(Column::ShadbalaRupas, true);
        o.vimsopaka_group = VargaGroup::Dasavarga;
        assert_eq!(TableOptions::from_pref(&o.to_pref()), o);
        o.vimsopaka_group = TableOptions::default().vimsopaka_group;
        assert!(!o.to_pref().contains("vb="));
        assert_eq!(TableOptions::from_pref(&o.to_pref()), o);
    }

    /// A preference saved before Rank existed leaves it hidden; one saved
    /// after keeps whatever was chosen.
    #[test]
    fn new_columns_start_hidden() {
        let old = TableOptions::from_pref("hidden=nama");
        assert!(old.hidden.contains(&Column::ShadbalaRank));
        assert!(!old.hidden.contains(&Column::ShadbalaRupas));
        let mut o = TableOptions::default();
        o.set_visible(Column::ShadbalaRank, true);
        assert_eq!(TableOptions::from_pref(&o.to_pref()), o);
    }

    #[test]
    fn table_as_text() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../jyotish/tests/TonyBlair.jhd");
        let chart = Chart::compute(&jyotish::fileio::load(&path).unwrap(), jyotish::Settings::default()).unwrap();
        let karakas = jyotish::karaka::chara_karakas(&chart, true);
        let av = Ashtakavarga::compute(|p| chart.rasi(p), chart.lagna_rasi());
        let shadbala = jyotish::shadbala::shadbala(&chart);
        let data = TableData { chart: &chart, karakas: &karakas, av: &av, shadbala: &shadbala, show_outer: false };
        let opts = TableOptions::default();
        let text = as_text(&data, &opts, &BASIC_COLUMNS);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 11, "{text}"); // header, lagna, nine planets
        assert!(lines[0].trim_start().starts_with("Degree") && lines[0].ends_with("p#,lrd/sb/ssb"));
        assert!(lines[1].starts_with("As  11:39:37") && lines[1].contains("Rohini"), "{}", lines[1]);
        assert!(lines[3].starts_with("Mo  18:17:07") && lines[3].contains("Shravana"), "{}", lines[3]);
        assert!(!lines[0].contains("Nama") && !lines[3].contains("Khe"), "{text}");
        let cols: Vec<Column> = opts.visible().collect();
        let all = as_text(&data, &opts, &cols);
        assert!(all.lines().next().unwrap().ends_with("In") && all.contains("Exalt."));
    }

    #[test]
    fn compact_roundtrip() {
        let c = TableOptions::compact();
        let shown: Vec<Column> = c.visible().collect();
        assert_eq!(shown.len(), 6);
        assert_eq!(TableOptions::from_pref(&c.to_pref()), c);
        // "Show all" is remembered as nothing hidden.
        let all = TableOptions { hidden: Vec::new(), ..c };
        assert_eq!(TableOptions::from_pref(&all.to_pref()), all);
    }
}
