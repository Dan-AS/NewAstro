//! Scrollable dasa period lists.

use crate::i18n::tr;
use eframe::egui::{Align2, FontId, Pos2, Rect, Stroke, StrokeKind, Ui};
use jyotish::chart::Body;
use jyotish::dasa::conditional::{Conditional, ConditionalDasa};
use jyotish::dasa::jaimini::{self, JaiminiDasa};
use jyotish::dasa::kalachakra::Kalachakra;
use jyotish::dasa::patyayini::Patyayini;
use jyotish::dasa::rasi_dasas::{self, RasiDasa};
use jyotish::dasa::{
    ashtottari::Ashtottari, narayana::Narayana, vimshottari::Vimshottari, yogini::Yogini, DasaLord, DasaSystem,
    NakStart, Period, Star,
};
use jyotish::time::DateTime;
use jyotish::Chart;

use crate::theme;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DasaChoice {
    Vimshottari,
    Ashtottari,
    TithiAshtottari,
    Yogini,
    /// Chara dasa as taught by K.N. Rao.
    CharaKnRao,
    /// A conditional nakshatra dasa (Rath ch. 8-15).
    Conditional(Conditional),
    /// Narayana dasa of a divisional chart.
    Narayana(u32),
    /// Lagna Kendradi Rasi, Sudasa, Drigdasa, Niryaana Shoola or Shoola dasa.
    Rasi(rasi_dasas::Kind),
    /// Caranavamsa, Aya, Chatushtaya, Manduka or Niryana dasa (Ernst
    /// Wilhelm's reading of Jaimini, as Kala computes them).
    Jaimini(jaimini::Kind),
    Kalachakra,
    /// Patyayini dasa: a Tajaka annual dasa, one year long.
    Patyayini,
}

/// The chart a dasa panel runs on.
#[derive(Clone, Copy)]
pub enum Annual<'a> {
    Natal,
    /// The tab's Tithi Pravesha chart.
    Tp(&'a Chart),
    /// The tab's Varshaphala (Tajaka annual) chart of `year`.
    Varsha {
        chart: &'a Chart,
        year: i32,
    },
    /// The natal dasa compressed into `years` (Time ▸ Dasha Compression).
    Compressed {
        years: f64,
    },
}

/// "4" or "2.5" years.
pub fn fmt_years(years: f64) -> String {
    let s = format!("{years:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Patyayini dasa of `chart`, laid on the Sun's year from its moment.
fn patyayini_on(chart: &Chart) -> Box<dyn DasaSystem> {
    let inner = Box::new(Patyayini::new(chart));
    match jyotish::tajaka::sun_compression(chart, 1.0) {
        Ok(map) => Box::new(jyotish::tp::Compressed::with_map(inner, map, chart.settings.dasa_year_days, "")),
        Err(_) => inner,
    }
}

impl DasaChoice {
    /// The "Other" submenu, in the book's chapter order.
    pub const OTHER: [DasaChoice; 7] = [
        DasaChoice::Rasi(rasi_dasas::Kind::LagnaKendradi),
        DasaChoice::Rasi(rasi_dasas::Kind::Sudasa),
        DasaChoice::Rasi(rasi_dasas::Kind::Drigdasa),
        DasaChoice::Rasi(rasi_dasas::Kind::NiryaanaShoola),
        DasaChoice::Rasi(rasi_dasas::Kind::Shoola),
        DasaChoice::Kalachakra,
        DasaChoice::Patyayini,
    ];

    /// Divisional charts offered for Narayana dasa, in menu order: all the
    /// app's vargas except D2 (hora charts hold only Cancer and Leo).
    /// Mandooka dasa, listed with the conditional dasas.
    pub const MANDOOKA: DasaChoice = DasaChoice::Rasi(rasi_dasas::Kind::Mandooka);

    /// Whether a conditional dasa's condition holds for `chart` (None for
    /// the unconditional dasas).
    pub fn applies(self, chart: &Chart) -> Option<bool> {
        match self {
            DasaChoice::Conditional(c) => Some(c.applies(chart)),
            DasaChoice::MANDOOKA => Some(rasi_dasas::mandooka_applies(chart)),
            _ => None,
        }
    }

    /// The condition of a conditional dasa.
    pub fn condition(self) -> Option<&'static str> {
        match self {
            DasaChoice::Conditional(c) => Some(c.condition()),
            DasaChoice::MANDOOKA => Some(rasi_dasas::Kind::MANDOOKA_CONDITION),
            _ => None,
        }
    }

    /// Whether the dasa runs from a nakshatra (the Moon's, unless the
    /// panel's Option window chooses another start).
    pub fn is_nakshatra(self) -> bool {
        matches!(
            self,
            DasaChoice::Vimshottari | DasaChoice::Ashtottari | DasaChoice::Yogini | DasaChoice::Conditional(_)
        )
    }

    /// Whether the panel's Option window has anything for the dasa: the
    /// start of a nakshatra dasa, or Tithi Ashtottari's divisional chart.
    pub fn has_options(self) -> bool {
        self.is_nakshatra() || self == DasaChoice::TithiAshtottari
    }

    /// Every dasa the panels offer, in their menu's order.
    pub fn all() -> Vec<DasaChoice> {
        use jyotish::dasa::{conditional::Conditional, jaimini};
        let mut v =
            vec![DasaChoice::Vimshottari, DasaChoice::Ashtottari, DasaChoice::TithiAshtottari, DasaChoice::Yogini];
        v.extend(Conditional::ALL.into_iter().map(DasaChoice::Conditional));
        v.push(DasaChoice::MANDOOKA);
        v.extend(DasaChoice::narayana_vargas().map(DasaChoice::Narayana));
        v.push(DasaChoice::CharaKnRao);
        v.extend(jaimini::Kind::ALL.into_iter().map(DasaChoice::Jaimini));
        v.extend(DasaChoice::OTHER);
        v
    }

    pub fn narayana_vargas() -> impl Iterator<Item = u32> {
        jyotish::varga::VARGAS.into_iter().filter(|&n| n != 2)
    }

    pub fn title(self) -> String {
        match self {
            DasaChoice::Vimshottari => "Vimshottari".into(),
            DasaChoice::Ashtottari => "Ashtottari".into(),
            DasaChoice::TithiAshtottari => "Tithi Ashtottari".into(),
            DasaChoice::CharaKnRao => "Chara (K.N. Rao)".into(),
            DasaChoice::Conditional(c) => c.name().into(),
            DasaChoice::Yogini => "Yogini".into(),
            DasaChoice::Narayana(1) => "Narayana (D1)".into(),
            DasaChoice::Narayana(n) => format!("Narayana ({})", jyotish::varga::short_name(n)),
            DasaChoice::Rasi(k) => k.name().into(),
            DasaChoice::Jaimini(k) => k.name().into(),
            DasaChoice::Kalachakra => "Kalachakra".into(),
            DasaChoice::Patyayini => "Patyayini".into(),
        }
    }

    /// Extra line for the panel's tooltip: for Narayana, the stronger lords of
    /// Aquarius and Scorpio in its chart.
    pub fn hint(self, chart: &Chart) -> Option<String> {
        match self {
            DasaChoice::Conditional(_) | DasaChoice::MANDOOKA => Some(format!(
                "{} — {}",
                if self.applies(chart) == Some(true) {
                    tr("Applies to this chart")
                } else {
                    tr("Does not apply to this chart")
                },
                self.condition().map_or("", tr)
            )),
            DasaChoice::Vimshottari
            | DasaChoice::Ashtottari
            | DasaChoice::TithiAshtottari
            | DasaChoice::Yogini
            | DasaChoice::CharaKnRao
            | DasaChoice::Rasi(_) => None,
            DasaChoice::Jaimini(k) => Some(tr(k.rule()).into()),
            DasaChoice::Patyayini => Some(tr("One year from the chart's moment (a Tajaka annual dasa)").into()),
            DasaChoice::Kalachakra => {
                let kc = Kalachakra::new(chart);
                let (deha, jeeva) = kc.deha_jeeva();
                Some(trf!("Paramayush {years} years (the nine dasas from the one at birth)\nDeha rasi {deha}, Jeeva rasi {jeeva}", years = kc.paramayush(), deha = tr(deha.name()), jeeva = tr(jeeva.name())))
            }
            DasaChoice::Narayana(n) => {
                let (aq, sc) = Narayana::new(chart, n).stronger_lords();
                Some(trf!("Stronger {first}, {second}", first = tr(aq.name()), second = tr(sc.name())))
            }
        }
    }

    /// Years of one full cycle, which a TP dasa compresses into the lunar
    /// months to the next TP (Jagannatha Hora: Vimshottari, Narayana and
    /// Chara (K.N. Rao) 120, Tithi Ashtottari 108, Yogini 36; Kalachakra its
    /// paramayush).
    pub fn cycle_years(self, chart: &Chart) -> f64 {
        match self {
            DasaChoice::Vimshottari | DasaChoice::Narayana(_) | DasaChoice::CharaKnRao => 120.0,
            DasaChoice::Ashtottari | DasaChoice::TithiAshtottari => 108.0,
            DasaChoice::Yogini => 36.0,
            DasaChoice::Conditional(c) => c.lords().iter().map(|l| l.1).sum(),
            DasaChoice::MANDOOKA => RasiDasa::new(chart, rasi_dasas::Kind::Mandooka).cycle_years(),
            DasaChoice::Rasi(k) => k.tp_cycle_years(),
            DasaChoice::Jaimini(k) => JaiminiDasa::new(chart, k).cycle_years(),
            DasaChoice::Kalachakra => Kalachakra::new(chart).paramayush(),
            DasaChoice::Patyayini => 1.0,
        }
    }

    /// Days in a year of this dasa (rasi dasas have their own setting).
    fn year_days(self, chart: &Chart) -> f64 {
        match self {
            DasaChoice::Narayana(_) | DasaChoice::CharaKnRao | DasaChoice::Rasi(_) | DasaChoice::Jaimini(_) => {
                chart.settings.rasi_dasa_year_days
            }
            _ => chart.settings.dasa_year_days,
        }
    }

    /// The dasa on `tp` (a Tithi Pravesha chart), compressed into its year.
    pub fn build_tp(self, tp: &Chart, natal: &Chart, start: &NakStart) -> Box<dyn DasaSystem> {
        if self == DasaChoice::Patyayini {
            return patyayini_on(tp);
        }
        let year = self.year_days(tp);
        let inner: Box<dyn DasaSystem> = match self {
            // Sudasa keeps the natal Sree Lagna (as Jagannatha Hora).
            DasaChoice::Rasi(k) => Box::new(RasiDasa::with_natal(tp, natal, k)),
            _ => self.build_from(tp, start),
        };
        match jyotish::tp::Compressed::new(inner, tp, self.cycle_years(tp), year) {
            Ok(c) => Box::new(c),
            Err(_) => self.build_from(tp, start),
        }
    }

    /// The dasa of `chart` as usual (nakshatra dasas from the Moon).
    #[cfg(test)]
    pub fn build(self, chart: &Chart) -> Box<dyn DasaSystem> {
        self.build_from(chart, &NakStart::default())
    }

    /// The dasa of `chart`, a nakshatra dasa from `start`.
    pub fn build_from(self, chart: &Chart, start: &NakStart) -> Box<dyn DasaSystem> {
        match self {
            DasaChoice::Vimshottari => Box::new(Vimshottari::from_start(chart, start)),
            DasaChoice::Ashtottari => Box::new(Ashtottari::from_start(chart, start)),
            DasaChoice::TithiAshtottari => Box::new(Ashtottari::from_tithi_in(chart, start.varga.max(1))),
            DasaChoice::CharaKnRao => Box::new(jyotish::dasa::chara::CharaKnRao::new(chart)),
            DasaChoice::Conditional(c) => Box::new(ConditionalDasa::from_start(chart, c, start)),
            DasaChoice::Yogini => Box::new(Yogini::from_start(chart, start)),
            DasaChoice::Narayana(n) => Box::new(Narayana::new(chart, n)),
            DasaChoice::Rasi(k) => Box::new(RasiDasa::new(chart, k)),
            DasaChoice::Jaimini(k) => Box::new(JaiminiDasa::new(chart, k)),
            DasaChoice::Kalachakra => Box::new(Kalachakra::new(chart)),
            DasaChoice::Patyayini => patyayini_on(chart),
        }
    }

    /// The dasa of a Varshaphala (Tajaka annual) chart of `year`, compressed
    /// by the Sun's motion (30.3-30.5): Vimshottari becomes Mudda dasa (the
    /// natal Moon's star moved on a star a year), Narayana takes the muntha
    /// as lagna, and a full cycle takes the Sun round once.
    /// (Mudda dasa always runs from the natal Moon's star.)
    pub fn build_varsha(self, annual: &Chart, natal: &Chart, year: i32, start: &NakStart) -> Box<dyn DasaSystem> {
        use jyotish::tajaka;
        if self == DasaChoice::Patyayini {
            return patyayini_on(annual);
        }
        let inner: Box<dyn DasaSystem> = match self {
            DasaChoice::Vimshottari => Box::new(tajaka::mudda(natal, annual, year)),
            DasaChoice::Narayana(n) => {
                let muntha = jyotish::Rasi::of(tajaka::muntha(natal, year));
                Box::new(Narayana::with_lagna(annual, n, muntha))
            }
            DasaChoice::Rasi(k) => Box::new(RasiDasa::with_natal(annual, natal, k)),
            _ => self.build_from(annual, start),
        };
        let cycle = match self {
            DasaChoice::Vimshottari | DasaChoice::Narayana(_) => 120.0,
            _ => self.cycle_years(annual),
        };
        match tajaka::sun_compression(annual, cycle) {
            Ok(map) => Box::new(jyotish::tp::Compressed::with_map(inner, map, self.year_days(annual), "Varsha")),
            Err(_) => self.build_from(annual, start),
        }
    }

    /// The dasa on the chart `annual` says.
    pub fn build_for(self, natal: &Chart, annual: Annual) -> Box<dyn DasaSystem> {
        self.build_for_from(natal, annual, &NakStart::default())
    }

    /// The dasa on the chart `annual` says, a nakshatra dasa from `start`.
    pub fn build_for_from(self, natal: &Chart, annual: Annual, start: &NakStart) -> Box<dyn DasaSystem> {
        match annual {
            Annual::Natal => self.build_from(natal, start),
            Annual::Tp(tp) => self.build_tp(tp, natal, start),
            Annual::Varsha { chart, year } => self.build_varsha(chart, natal, year, start),
            Annual::Compressed { years } => self.build_compressed(natal, years, start),
        }
    }

    /// The natal dasa with a full cycle squeezed into `years` tropical years
    /// about the birth moment, as Jagannatha Hora compresses dasas (checked
    /// for Vimshottari, Narayana and Yogini in 4 years).
    pub fn build_compressed(self, natal: &Chart, years: f64, start: &NakStart) -> Box<dyn DasaSystem> {
        let inner = self.build_from(natal, start);
        let cycle = self.cycle_years(natal);
        if self == DasaChoice::Patyayini || years <= 0.0 || cycle <= 0.0 {
            return inner;
        }
        let map =
            jyotish::tp::Linear { origin: natal.jd_ut, days_per_year: jyotish::tp::TROPICAL_YEAR * years / cycle };
        Box::new(jyotish::tp::Compressed::with_map(inner, std::sync::Arc::new(map), self.year_days(natal), ""))
    }
}

pub struct DasaPanel {
    pub choice: DasaChoice,
    /// 1 = mahadasas, 2 = antardasas, …
    pub level: usize,
    /// Rows scrolled relative to the period running at `anchor` (negative =
    /// earlier).
    pub offset: i64,
    /// The list starts from the period running at this moment (Go to date,
    /// or where it was before switching dasa or level); None = now.
    pub anchor: Option<f64>,
    /// Computed on the tab's Tithi Pravesha chart and compressed into its year.
    pub tp: bool,
    /// Computed on the tab's Varshaphala chart and compressed into its year.
    pub varsha: bool,
    /// Phone tree view: periods (by their lords) whose sub-periods are shown.
    pub expanded: Vec<Vec<DasaLord>>,
    /// Show the native's age at the start of each period.
    pub age: bool,
    /// Start of the top row last drawn (desktop), so a copy reaches as far
    /// as the panel was scrolled.
    pub shown: Option<f64>,
    /// Where a nakshatra dasa starts (the Option window): the Moon's own
    /// star in the rasi chart unless changed.
    pub start: NakStart,
    /// The period last right-clicked (desktop), for its Entry chart.
    pub clicked: Option<Period>,
}

/// Age at `jd` of a native born at `birth` ("52y 4m"); None before birth.
pub fn age_text(birth: f64, jd: f64) -> Option<String> {
    const YEAR: f64 = 365.2425;
    // A second's slack so a period starting at birth shows 0y 0m.
    let days = jd - birth + 1.0 / 86400.0;
    if days < 0.0 {
        return None;
    }
    let years = (days / YEAR).floor();
    let months = ((days - years * YEAR) / (YEAR / 12.0)).floor().min(11.0);
    Some(trf!("{years}y {months}m", years = years, months = months))
}

impl DasaPanel {
    /// Start the list at the period running at `jd`.
    pub fn go_to(&mut self, jd: f64) {
        self.anchor = Some(jd);
        self.offset = 0;
    }

    /// Back to the running period.
    pub fn go_to_now(&mut self) {
        self.anchor = None;
        self.offset = 0;
    }

    /// Before switching dasa or level: keep the place the list is at (the
    /// top row's start) instead of going back to now.
    pub fn keep_place(&mut self) {
        match self.shown {
            Some(t) => self.go_to(t),
            None => self.go_to_now(),
        }
    }

    pub fn new(choice: DasaChoice) -> Self {
        DasaPanel {
            choice,
            level: 2,
            offset: 0,
            anchor: None,
            tp: false,
            varsha: false,
            expanded: Vec::new(),
            age: true,
            shown: None,
            start: NakStart::default(),
            clicked: None,
        }
    }

    /// The start the dasa uses: the chosen one for a nakshatra dasa, its
    /// divisional chart only for Tithi Ashtottari.
    pub fn start(&self) -> NakStart {
        if self.choice.is_nakshatra() {
            self.start
        } else if self.choice == DasaChoice::TithiAshtottari {
            NakStart { varga: self.start.varga, ..NakStart::default() }
        } else {
            NakStart::default()
        }
    }

    /// The dasa as the panel shows it.
    pub fn system(&self, natal: &Chart, annual: Annual) -> Box<dyn DasaSystem> {
        self.choice.build_for_from(natal, annual, &self.start())
    }

    /// The dasa's name, with a start other than the Moon's own star:
    /// "Vimshottari (from Sun, D-9, Kshema star)".
    pub fn title(&self) -> String {
        let title = self.choice.title();
        match start_text(&self.start()) {
            Some(t) => format!("{title} ({t})"),
            None => title,
        }
    }
}

/// "from Sun, D-9, Kshema star" for a start other than the default.
pub fn start_text(start: &NakStart) -> Option<String> {
    if start.is_default() {
        return None;
    }
    let mut parts = Vec::new();
    match start.body {
        Body::Planet(jyotish::Planet::Moon) => {}
        Body::Planet(p) => parts.push(trf!("from {planet}", planet = tr(p.name()))),
        Body::Lagna => parts.push(tr("from Ascendant").to_string()),
    }
    if start.varga > 1 {
        parts.push(jyotish::varga::short_name(start.varga).replacen('D', "D-", 1));
    }
    if start.star != Star::Janma {
        let name = start.star.name();
        parts.push(trf!("{star} star", star = name.split(' ').next().unwrap_or(name)));
    }
    Some(parts.join(", "))
}

/// The chart the dasa is computed on.
fn annual_chart<'a>(natal: &'a Chart, annual: Annual<'a>) -> &'a Chart {
    match annual {
        Annual::Natal | Annual::Compressed { .. } => natal,
        Annual::Tp(c) | Annual::Varsha { chart: c, .. } => c,
    }
}

/// A period lord's colour: its planet's, or the text's for a sign.
fn lord_color(lord: DasaLord) -> eframe::egui::Color32 {
    match lord {
        DasaLord::Planet(p) => theme::planet_color(p),
        DasaLord::Rasi(_) => theme::pal().text,
        DasaLord::Lagna => theme::pal().lagna,
    }
}

fn next_period(sys: &dyn DasaSystem, p: &Period, level: usize) -> Option<Period> {
    sys.running(p.end + 1e-7, level).into_iter().nth(level - 1)
}

fn prev_period(sys: &dyn DasaSystem, p: &Period, level: usize) -> Option<Period> {
    sys.running(p.start - 1e-7, level).into_iter().nth(level - 1)
}

/// Draw the list. `utc_offset` is the zone used to display dates.
/// Returns the panel body's response (hover hint, wheel and right-click).
pub fn draw(
    ui: &mut Ui,
    rect: Rect,
    state: &mut DasaPanel,
    natal: &Chart,
    annual: Annual,
    utc_offset: f64,
    now: f64,
) -> eframe::egui::Response {
    crate::widgets::content_box(ui, rect);
    let (sys, chart) = (state.system(natal, annual), annual_chart(natal, annual));
    let level = state.level.clamp(1, 6);

    // Mouse wheel scrolls one row per notch; clickable for the caller's
    // right-click menu (a second widget on top would take the hover).
    let resp = ui.interact(rect, ui.id().with(("dasa", state.choice.title())), eframe::egui::Sense::click());
    if resp.hovered() {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if dy.abs() > 0.5 {
            state.offset -= (dy / 18.0).round() as i64;
        }
    }

    // Start at the period running at the chosen date, else at the running
    // period; an annual dasa outside its year starts at the annual chart (and
    // so does a dasa that has ended, e.g. Patyayini, or a date before birth).
    let anchor = match (state.anchor, annual) {
        (Some(t), _) => t.max(chart.jd_ut),
        (None, Annual::Tp(_) | Annual::Varsha { .. }) if now < chart.jd_ut || now > chart.jd_ut + 366.0 => chart.jd_ut,
        _ if now >= chart.jd_ut => now,
        _ => chart.jd_ut,
    };
    let Some(mut top) = sys
        .running(anchor, level)
        .into_iter()
        .nth(level - 1)
        .or_else(|| sys.running(chart.jd_ut, level).into_iter().nth(level - 1))
    else {
        return resp;
    };
    let mut moved = 0i64;
    while moved < state.offset {
        match next_period(&*sys, &top, level) {
            Some(n) => top = n,
            None => break,
        }
        moved += 1;
    }
    while moved > state.offset {
        match prev_period(&*sys, &top, level) {
            Some(p) => top = p,
            None => break,
        }
        moved -= 1;
    }
    state.offset = moved;
    state.shown = Some(top.start);

    let inner = rect.shrink2(eframe::egui::vec2(10.0, 4.0));
    let line_h = (inner.height() / 10.0).clamp(18.0, 34.0);
    let rows = (inner.height() / line_h).floor() as usize;
    let painter = ui.painter_at(rect);
    let mut periods = Vec::with_capacity(rows);
    let mut p = Some(top);
    while periods.len() < rows {
        let Some(period) = p.take() else { break };
        p = next_period(&*sys, &period, level);
        periods.push(period);
    }
    // Kept while the menu is open; None below the last period.
    if resp.secondary_clicked() {
        state.clicked = resp
            .interact_pointer_pos()
            .filter(|p| p.y >= inner.top())
            .and_then(|p| periods.get(((p.y - inner.top()) / line_h) as usize).cloned());
    }
    let notes: Vec<Option<String>> = periods.iter().map(|p| sys.annotation(p)).collect();
    let starts: Vec<DateTime> = periods.iter().map(|p| DateTime::from_jd_ut(p.start, utc_offset)).collect();
    let ages: Vec<Option<String>> =
        periods.iter().map(|p| state.age.then(|| age_text(natal.jd_ut, p.start)).flatten()).collect();
    // Column widths at a given text size: lords (+ annotation), date, time, age.
    let widths =
        |size: f32| {
            let (font, note_font) = (theme::serif(size), theme::serif(size * 0.8));
            let w = |t: String, f: &FontId| painter.layout_no_wrap(t, f.clone(), theme::pal().text).size().x;
            let widest = |it: &mut dyn Iterator<Item = f32>| it.fold(0.0, f32::max);
            let label =
                widest(&mut periods.iter().zip(&notes).map(|(p, n)| {
                    w(p.label(), &font) + n.as_ref().map_or(0.0, |n| size * 0.3 + w(n.clone(), &note_font))
                }));
            let date = widest(&mut starts.iter().map(|d| w(d.fmt_date_long(), &font)));
            let time = widest(&mut starts.iter().map(|d| w(d.fmt_hm(), &font)));
            let age = widest(&mut ages.iter().flatten().map(|a| w(a.clone(), &font)));
            (label, date, time, age)
        };
    // Gaps between columns: roomy when the panel is wide, tighter when it's
    // narrow (tablets in portrait); the text shrinks only if even that
    // doesn't fit.
    // Widths per unit of text size (text scales linearly), in text sizes.
    let base = line_h * 0.9;
    let (label, date, time, age) = widths(base);
    let (label, date, time, age) = (label / base, date / base, time / base, age / base);
    let age_part = |gap: f32| if age > 0.0 { gap + age } else { 0.0 };
    let need = |gap: f32| 0.5 + label + date + time + 2.0 * gap + age_part(gap) + 0.3;
    let gap = if need(1.0) * base <= inner.width() { 1.0 } else { 0.5 };
    let size = base * (inner.width() / (need(gap) * base)).clamp(0.6, 1.0);
    let font = theme::serif(size);
    let note_font = theme::serif(size * 0.8);
    // The date column starts after the widest label so the rows line up, but
    // not so far right that the time and age no longer fit.
    let label_end = inner.left() + size * (0.5 + label + gap);
    let date_x = (inner.left() + inner.width() * (0.12 + 0.07 * level as f32).min(0.5))
        .min(inner.right() - size * (date + time + gap + age_part(gap) + 0.3))
        .max(label_end);
    let date_w = date * size;
    let time_x = date_x + date_w + gap * size;
    for (i, ((period, note), (dt, age))) in periods.iter().zip(notes).zip(starts.iter().zip(ages)).enumerate() {
        let y = inner.top() + line_h * i as f32;
        let row_rect = Rect::from_min_max(Pos2::new(rect.left() + 1.5, y), Pos2::new(rect.right() - 1.5, y + line_h));
        if period.contains(now) {
            painter.rect_filled(row_rect, 0.0, theme::pal().highlight);
            painter.rect_stroke(row_rect, 0.0, Stroke::new(1.0, theme::pal().panel_border), StrokeKind::Inside);
        }
        let mid = y + line_h / 2.0;
        // Lord labels, each coloured by its planet.
        let mut x = inner.left() + size * 0.5;
        for (k, lord) in period.path.iter().enumerate() {
            if k > 0 {
                let g = painter.text(Pos2::new(x, mid), Align2::LEFT_CENTER, "-", font.clone(), theme::pal().text);
                x = g.right();
            }
            let g = painter.text(Pos2::new(x, mid), Align2::LEFT_CENTER, lord.label(), font.clone(), lord_color(*lord));
            x = g.right();
        }
        if let Some(note) = &note {
            painter.text(
                Pos2::new(x + size * 0.3, mid),
                Align2::LEFT_CENTER,
                note,
                note_font.clone(),
                theme::pal().text,
            );
        }
        painter.text(Pos2::new(date_x, mid), Align2::LEFT_CENTER, dt.fmt_date_long(), font.clone(), theme::pal().text);
        let t = painter.text(Pos2::new(time_x, mid), Align2::LEFT_CENTER, dt.fmt_hm(), font.clone(), theme::pal().text);
        if let Some(age) = age {
            let pos = Pos2::new((inner.right() - size * 0.3).max(t.right() + gap * size), mid);
            painter.text(pos, Align2::RIGHT_CENTER, age, font.clone(), theme::pal().text.gamma_multiply(0.7));
        }
    }

    resp.on_hover_ui(|ui| {
        ui.label(trf!("{dasa} — level {level} ({name})\n−/+ change level, ⇧/⇩ or wheel to scroll, click title for options, right-click to copy", dasa = sys.name(), level = level, name = jyotish::dasa::LEVEL_NAMES[level - 1]));
        if let Some(hint) = state.choice.hint(chart) {
            ui.label(hint);
        }
    })
}

/// "Entry chart" in a period's right-click menu; true when picked.
pub fn entry_button(ui: &mut Ui) -> bool {
    let picked = ui
        .button(tr("Entry chart"))
        .on_hover_text(tr("Open a chart for the moment this period starts, at the birth place"))
        .clicked();
    if picked {
        ui.close();
    }
    picked
}

/// "Me-Rahu", "Sag-Cap"; a mahadasa in full: "Mercury", "Sagittarius".
fn entry_name(p: &Period) -> String {
    let mut parts: Vec<&str> = p.path.iter().map(|l| l.label()).collect();
    if parts.len() == 1 || !matches!(p.lord(), DasaLord::Rasi(_)) {
        *parts.last_mut().expect("period path is never empty") = lord_name(p.lord());
    }
    parts.join("-")
}

/// The chart of the moment `p` starts, at the birth place and in the birth's
/// time zone, so its time is the one the dasa list shows.
pub fn entry_chart(p: &Period, birth: &jyotish::BirthData) -> jyotish::BirthData {
    jyotish::BirthData {
        name: trf!("Entry {period}", period = entry_name(p)),
        datetime: DateTime::from_jd_ut(p.start, birth.utc_offset()),
        rodden: 0,
        gender: None,
        ..birth.clone()
    }
}

/// Phone view: the mahadasas as a tree. Tapping a period shows its
/// sub-periods (and so on down); tapping it again hides them. Returns the
/// period whose Entry chart was picked (long press).
pub fn draw_tree(
    ui: &mut Ui,
    state: &mut DasaPanel,
    natal: &Chart,
    annual: Annual,
    utc_offset: f64,
    now: f64,
) -> Option<Period> {
    use eframe::egui;
    let (sys, chart) = (state.system(natal, annual), annual_chart(natal, annual));
    // A lifetime (or the annual chart's year): from birth to 120 years on,
    // and for someone born long ago on to 50 years past today.
    let until = match annual {
        Annual::Natal => (chart.jd_ut + 120.0 * 365.25).max(now + 50.0 * 365.25),
        Annual::Compressed { years } => chart.jd_ut + years * jyotish::tp::TROPICAL_YEAR,
        _ => chart.jd_ut + 400.0,
    };
    let mds: Vec<Period> = sys.mahadasas().into_iter().filter(|p| p.end > chart.jd_ut && p.start < until).collect();
    let size = 17.0;
    let mut toggle = None;
    let mut entry = None;
    #[allow(clippy::too_many_arguments)]
    fn rows(
        ui: &mut egui::Ui,
        sys: &dyn DasaSystem,
        periods: &[Period],
        expanded: &[Vec<DasaLord>],
        now: f64,
        off: f64,
        size: f32,
        age_from: Option<f64>,
        toggle: &mut Option<Vec<DasaLord>>,
        entry: &mut Option<Period>,
    ) {
        for p in periods {
            let depth = p.path.len() - 1;
            let open = expanded.contains(&p.path);
            let font = theme::serif(size);
            let lord = p.lord();
            let color = lord_color(lord);
            let note = sys.annotation(p).map(|n| {
                // Only this level's yogini, not the whole path.
                n.trim_matches(|c| c == '(' || c == ')').rsplit('-').next().unwrap_or("").to_string()
            });
            let row_h = size * 1.6;
            let (rect, r) = ui.allocate_exact_size(egui::vec2(ui.available_width(), row_h), egui::Sense::click());
            let painter = ui.painter_at(rect);
            if p.contains(now) {
                painter.rect_filled(rect, 3.0, theme::pal().highlight);
            }
            let indent = depth as f32 * size * 1.1;
            let mid = rect.center().y;
            let x0 = rect.left() + 4.0 + indent;
            let marker = if depth < 5 {
                if open {
                    "▾"
                } else {
                    "▸"
                }
            } else {
                ""
            };
            painter.text(Pos2::new(x0, mid), Align2::LEFT_CENTER, marker, font.clone(), theme::pal().text);
            let g =
                painter.text(Pos2::new(x0 + size * 0.9, mid), Align2::LEFT_CENTER, lord.label(), font.clone(), color);
            let mut x = g.right();
            if let Some(n) = &note {
                let g = painter.text(
                    Pos2::new(x + size * 0.3, mid),
                    Align2::LEFT_CENTER,
                    format!("({n})"),
                    theme::serif(size * 0.8),
                    theme::pal().text,
                );
                x = g.right();
            }
            // Dates in a column (further right when yogini names are shown).
            let col = if note.is_some() { 8.5 } else { 3.6 };
            let date_x = (rect.left() + 4.0 + indent + size * col).max(x + size * 0.5);
            let dt = DateTime::from_jd_ut(p.start, off);
            let d = painter.text(
                Pos2::new(date_x, mid),
                Align2::LEFT_CENTER,
                format!("{}  {}", dt.fmt_date_long(), dt.fmt_hm()),
                font.clone(),
                theme::pal().text,
            );
            if let Some(age) = age_from.and_then(|b| age_text(b, p.start)) {
                let pos = Pos2::new((rect.right() - 4.0).max(d.right() + size * 0.6), mid);
                painter.text(pos, Align2::RIGHT_CENTER, age, font, theme::pal().text.gamma_multiply(0.7));
            }
            egui::Popup::context_menu(&r).show(|ui| {
                crate::theme::menu(ui, |ui| {
                    if entry_button(ui) {
                        *entry = Some(p.clone());
                    }
                })
            });
            if r.clicked() && depth < 5 {
                *toggle = Some(p.path.clone());
            }
            if open && depth < 5 {
                rows(ui, sys, &sys.subdivide(p), expanded, now, off, size, age_from, toggle, entry);
            }
        }
    }
    ui.spacing_mut().item_spacing.y = 2.0;
    let age_from = state.age.then_some(natal.jd_ut);
    rows(ui, &*sys, &mds, &state.expanded, now, utc_offset, size, age_from, &mut toggle, &mut entry);
    if let Some(path) = toggle {
        if let Some(i) = state.expanded.iter().position(|p| *p == path) {
            // Closing a period also closes everything under it.
            state.expanded.remove(i);
            state.expanded.retain(|p| !p.starts_with(&path));
        } else {
            state.expanded.push(path);
        }
    }
    entry
}

#[cfg(test)]
mod age_tests {
    #[test]
    fn ages() {
        let b = 2_434_868.5;
        assert_eq!(super::age_text(b, b).as_deref(), Some("0y 0m"));
        assert_eq!(super::age_text(b, b - 1.0), None);
        assert_eq!(super::age_text(b, b + 52.0 * 365.2425 + 130.0).as_deref(), Some("52y 4m"));
        assert_eq!(super::age_text(b, b + 365.2425 - 1.0).as_deref(), Some("0y 11m"));
    }
}

/// The "Copy" submenu of a dasa panel: text kinds always, the image only
/// where `image` (not on Android). Returns what was picked.
pub fn copy_menu(ui: &mut eframe::egui::Ui, image: bool) -> Option<Option<CopyKind>> {
    let mut picked = None;
    ui.menu_button(tr("Copy"), |ui| {
        crate::theme::menu(ui, |ui| {
            if image && ui.button(tr("Copy as image")).on_hover_text(tr("This dasa panel as a PNG")).clicked() {
                picked = Some(None);
            }
            let items = [
                (CopyKind::Main, tr("Copy main periods"), tr("The mahadasas, as text")),
                (
                    CopyKind::Current,
                    tr("Copy current"),
                    tr("The running period at each level down to the one shown, as text"),
                ),
                (
                    CopyKind::All,
                    tr("Copy all periods"),
                    tr("Every period down to the level shown, from birth to 120 years, as text"),
                ),
            ];
            for (kind, label, tip) in items {
                if ui.button(label).on_hover_text(tip).clicked() {
                    picked = Some(Some(kind));
                }
            }
            if picked.is_some() {
                ui.close();
            }
        })
    });
    picked
}

/// What "Copy" puts on the clipboard from a dasa panel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CopyKind {
    /// The mahadasas.
    Main,
    /// The running period and those above it, down to the panel's level.
    Current,
    /// Every period down to the panel's level.
    All,
}

/// A lord written in full: "Mercury", "Scorpio", "Lagna".
pub(crate) fn lord_name(l: DasaLord) -> &'static str {
    match l {
        DasaLord::Planet(p) => tr(p.name()),
        DasaLord::Rasi(r) => tr(r.name()),
        DasaLord::Lagna => "Lagna",
    }
}

/// "06/05/1953 (6:10:00)", day first as the app shows dates.
fn copy_date(jd: f64, utc_offset: f64) -> String {
    // To the nearest second, then a hair over it so it cannot show as :60.
    let jd = (jd * 86400.0).round() / 86400.0 + 0.01 / 86400.0;
    let dt = DateTime::from_jd_ut(jd, utc_offset);
    format!(
        "{:02}/{:02}/{:04} ({}:{:02}:{:02})",
        dt.day,
        dt.month,
        dt.year,
        dt.hour,
        dt.minute,
        dt.second.floor() as u32
    )
}

/// When the periods to copy end: 120 years from birth, or later until now
/// (someone older) or until the period the panel was scrolled to; for an
/// annual chart, the end of its year.
pub(crate) fn copy_until(natal: &Chart, annual: Annual, shown: Option<f64>) -> f64 {
    match annual {
        Annual::Natal => {
            // Just past the shown period's start, so that period is included.
            let shown = shown.map_or(f64::MIN, |t| t + 1.0 / 86400.0);
            (natal.jd_ut + 120.0 * 365.2425).max(jyotish::time::now_jd_ut()).max(shown)
        }
        // One compressed cycle, or on to the period scrolled to.
        Annual::Compressed { years } => {
            let shown = shown.map_or(f64::MIN, |t| t + 1.0 / 86400.0);
            (natal.jd_ut + years * jyotish::tp::TROPICAL_YEAR).max(shown)
        }
        Annual::Tp(c) => {
            let (y, _, _, _) = jyotish::time::revjul(c.jd_ut);
            jyotish::tp::tp_moment(natal, y + 1).unwrap_or(c.jd_ut + 366.0)
        }
        Annual::Varsha { chart, year } => {
            jyotish::tajaka::annual_moment(natal, year + 1).unwrap_or(chart.jd_ut + 365.26)
        }
    }
}

/// The panel's dasa as text for the clipboard, in Jagannatha Hora's layout
/// with names in full and the native's age at the start of each period.
/// `name` heads the text; `title` is the panel's ("Vimshottari (TP 2026)").
#[allow(clippy::too_many_arguments)]
pub fn copy_text(
    kind: CopyKind,
    state: &DasaPanel,
    natal: &Chart,
    annual: Annual,
    utc_offset: f64,
    now: f64,
    name: &str,
    title: &str,
) -> String {
    let sys = state.system(natal, annual);
    let chart = annual_chart(natal, annual);
    let level = state.level.clamp(1, 6);
    let birth = natal.jd_ut;
    let line = |p: &Period, label: &str| {
        let age = age_text(birth, p.start).map_or_else(|| tr("  before birth").into(), |a| trf!("  age {a}", a = a));
        format!("{label}: {} - {}{age}", copy_date(p.start, utc_offset), copy_date(p.end, utc_offset))
    };
    // A period's own lord, with its yogini or Kalachakra pada if any.
    let own = |p: &Period| {
        let lord = lord_name(p.lord());
        match sys.annotation(p) {
            Some(n) => {
                let n = n.trim_matches(|c| c == '(' || c == ')').rsplit('-').next().unwrap_or("").to_string();
                format!("{lord} ({n})")
            }
            None => lord.to_string(),
        }
    };
    let mut out = format!("{name}\n{title} dasa:\n\n");
    let (from, until) = (chart.jd_ut, copy_until(natal, annual, state.shown));
    let mds: Vec<Period> = sys.mahadasas().into_iter().filter(|p| p.end > from && p.start < until).collect();
    match kind {
        CopyKind::Main => {
            out += " Maha Dasas:\n\n";
            for p in &mds {
                out += &format!(" {}\n", line(p, &own(p)));
            }
        }
        CopyKind::Current => {
            out += " Current periods:\n\n";
            for (i, p) in sys.running(now, level).iter().enumerate() {
                let path: Vec<&str> = p.path.iter().map(|l| lord_name(*l)).collect();
                let label = format!("{}: {}", jyotish::dasa::LEVEL_NAMES[i], path.join("-"));
                let label = match sys.annotation(p) {
                    Some(n) => format!("{label} {n}"),
                    None => label,
                };
                out += &format!(" {}\n", line(p, &label));
            }
        }
        CopyKind::All => {
            out += " Maha Dasas:\n\n";
            fn tree(
                out: &mut String,
                sys: &dyn DasaSystem,
                periods: &[Period],
                level: usize,
                line: &dyn Fn(&Period, &str) -> String,
                own: &dyn Fn(&Period) -> String,
            ) {
                for p in periods {
                    let depth = p.path.len();
                    let pad = " ".repeat(depth);
                    *out += &format!("{pad}{}\n", line(p, &own(p)));
                    if depth < level {
                        let (this, below) = (jyotish::dasa::LEVEL_NAMES[depth - 1], jyotish::dasa::LEVEL_NAMES[depth]);
                        *out +=
                            &format!("\n{pad} {}\n\n", trf!("{below}s in this {this}:", below = below, this = this));
                        tree(out, sys, &sys.subdivide(p), level, line, own);
                        *out += "\n";
                    }
                }
            }
            tree(&mut out, &*sys, &mds, level, &line, &own);
        }
    }
    out
}

#[cfg(test)]
mod copy_tests {
    use super::*;

    fn blair() -> Chart {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../jyotish/tests/TonyBlair.jhd");
        Chart::compute(&jyotish::fileio::load(&path).unwrap(), jyotish::Settings::default()).unwrap()
    }

    /// Draw the panel once (headless) and return the top row's start.
    fn top_row(state: &mut DasaPanel, c: &Chart, now: f64) -> f64 {
        let ctx = eframe::egui::Context::default();
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let rect =
                eframe::egui::Rect::from_min_size(eframe::egui::pos2(0.0, 0.0), eframe::egui::vec2(400.0, 300.0));
            draw(ui, rect, state, c, Annual::Natal, c.birth.utc_offset(), now);
        });
        out.textures_delta.clear();
        state.shown.unwrap()
    }

    /// The Option window's start: used by nakshatra dasas and named in the
    /// title; other dasas keep their usual calculation.
    #[test]
    fn panel_start() {
        let c = blair();
        let mut v = DasaPanel::new(DasaChoice::Vimshottari);
        assert_eq!(v.title(), "Vimshottari");
        v.start = NakStart { body: Body::Planet(jyotish::Planet::Sun), varga: 9, star: Star::Kshema };
        assert_eq!(v.title(), "Vimshottari (from Sun, D-9, Kshema star)");
        let expected = Vimshottari::from_start(&c, &v.start).mahadasas();
        assert_eq!(v.system(&c, Annual::Natal).mahadasas(), expected);
        assert_ne!(expected, DasaChoice::Vimshottari.build(&c).mahadasas());
        v.start = NakStart { star: Star::Adhana, ..NakStart::default() };
        assert_eq!(v.title(), "Vimshottari (Adhana star)");
        // Tithi Ashtottari takes only its divisional chart.
        v.start = NakStart { body: Body::Planet(jyotish::Planet::Sun), varga: 10, star: Star::Kshema };
        v.choice = DasaChoice::TithiAshtottari;
        assert_eq!(v.title(), "Tithi Ashtottari (D-10)");
        let expected = jyotish::dasa::ashtottari::Ashtottari::from_tithi_in(&c, 10).mahadasas();
        assert_eq!(v.system(&c, Annual::Natal).mahadasas(), expected);
        assert_ne!(expected, DasaChoice::TithiAshtottari.build(&c).mahadasas());
        v.start = NakStart { star: Star::Adhana, ..NakStart::default() };
        assert_eq!(v.title(), "Tithi Ashtottari");
        // Narayana ignores it.
        v.choice = DasaChoice::Narayana(1);
        assert_eq!(v.title(), "Narayana (D1)");
        assert_eq!(v.system(&c, Annual::Natal).mahadasas(), DasaChoice::Narayana(1).build(&c).mahadasas());
    }

    /// The Entry chart's name, and its moment to the second.
    #[test]
    fn entry_charts() {
        use jyotish::{Planet, Rasi};
        let (me, ra) = (DasaLord::Planet(Planet::Mercury), DasaLord::Planet(Planet::Rahu));
        let (sag, cap) = (DasaLord::Rasi(Rasi(8)), DasaLord::Rasi(Rasi(9)));
        let name = |path: &[DasaLord]| entry_name(&Period { path: path.to_vec(), start: 0.0, end: 1.0 });
        assert_eq!(name(&[me]), "Mercury");
        assert_eq!(name(&[me, ra]), "Me-Rahu");
        assert_eq!(name(&[sag]), "Sagittarius");
        assert_eq!(name(&[sag, cap]), "Sag-Cap");

        let c = blair();
        let p = DasaChoice::Vimshottari.build(&c).running(c.jd_ut + 9000.0, 2).pop().unwrap();
        let b = entry_chart(&p, &c.birth);
        assert!(b.name.starts_with("Entry "));
        assert!((b.jd_ut() - p.start).abs() * 86400.0 < 0.51);
        assert_eq!(
            (b.latitude, b.longitude, b.utc_offset()),
            (c.birth.latitude, c.birth.longitude, c.birth.utc_offset())
        );
    }

    /// The start of the period running at `jd` at `level`.
    fn running_start(choice: DasaChoice, c: &Chart, jd: f64, level: usize) -> f64 {
        choice.build(c).running(jd, level)[level - 1].start
    }

    /// Go to date starts the list at the period running then; switching level
    /// or dasa keeps it there, and "Go to current period" goes back to now.
    #[test]
    fn go_to_date_and_keep_place() {
        let c = blair();
        let now = jyotish::time::julday(2026, 10, 26, 12.0);
        let mut state = DasaPanel::new(DasaChoice::Vimshottari);
        assert_eq!(top_row(&mut state, &c, now), running_start(DasaChoice::Vimshottari, &c, now, 2));

        let jd = jyotish::time::julday(1990, 1, 1, 0.0);
        state.go_to(jd);
        let top = top_row(&mut state, &c, now);
        assert_eq!(top, running_start(DasaChoice::Vimshottari, &c, jd, 2));
        assert!(top <= jd);

        // Antardasas → mahadasas: the mahadasa holding that antardasa.
        state.keep_place();
        state.level = 1;
        assert_eq!(top_row(&mut state, &c, now), running_start(DasaChoice::Vimshottari, &c, top, 1));

        // Another dasa: its period running at the date shown.
        let shown = state.shown.unwrap();
        state.keep_place();
        state.choice = DasaChoice::Narayana(1);
        assert_eq!(top_row(&mut state, &c, now), running_start(DasaChoice::Narayana(1), &c, shown, 1));

        // Scrolling still works from there, and "now" goes back.
        state.offset = 2;
        assert!(top_row(&mut state, &c, now) > shown);
        state.go_to_now();
        assert_eq!(top_row(&mut state, &c, now), running_start(DasaChoice::Narayana(1), &c, now, 1));

        // A date before birth starts at the first period.
        state.go_to(jyotish::time::julday(1900, 1, 1, 0.0));
        assert_eq!(top_row(&mut state, &c, now), running_start(DasaChoice::Narayana(1), &c, c.jd_ut, 1));
    }

    #[test]
    fn dates_typed() {
        assert_eq!(parse_dmy("01/01/2026"), Some((2026, 1, 1)));
        assert_eq!(parse_dmy(" 17-2-2077 "), Some((2077, 2, 17)));
        assert_eq!(parse_dmy("29.02.2024"), Some((2024, 2, 29)));
        assert_eq!(parse_dmy("29/02/2023"), None);
        assert_eq!(parse_dmy("31/04/2026"), None);
        assert_eq!(parse_dmy("1/13/2026"), None);
        assert_eq!(parse_dmy("2026"), None);
        assert_eq!(parse_dmy(""), None);
    }

    /// JH's Mandooka lines for Blair (`crates/jyotish/tests/mandooka_check.txt`),
    /// with full names and ages.
    #[test]
    fn copy_like_jh() {
        let c = blair();
        let off = c.birth.utc_offset();
        let mut state = DasaPanel::new(DasaChoice::MANDOOKA);
        let now = jyotish::time::julday(2026, 10, 26, 12.0);
        let text = copy_text(CopyKind::Main, &state, &c, Annual::Natal, off, now, "Tony Blair", "Mandooka (K.N. Rao)");
        eprintln!("{text}");
        assert!(text.starts_with("Tony Blair\nMandooka (K.N. Rao) dasa:\n\n Maha Dasas:\n\n"));
        assert!(text.contains(" Scorpio: 06/05/1953 (6:10:00) - 06/05/1963 (19:41:38)  age 0y 0m\n"));
        assert!(text.contains(" Pisces: 07/05/2023 (4:51:29) - 07/05/2034 (0:32:18)  age 70y 0m\n"));
        // JH's 12, then the next cycle up to 120 years from birth.
        assert!(text.contains(" Scorpio: 06/05/2040 (13:27:17) - 07/05/2050 (2:58:55)  age 87y 0m\n"));
        assert_eq!(text.lines().filter(|l| l.contains(" - ")).count(), 17);

        let cur = copy_text(CopyKind::Current, &state, &c, Annual::Natal, off, now, "Tony Blair", "Mandooka");
        eprintln!("{cur}");
        assert!(cur.contains(" Mahadasa: Pisces: 07/05/2023 (4:51:29)"));
        assert!(cur.contains(" Antardasa: Pisces-Gemini: 04/02/2026 (15:46:42) - 05/01/2027 (11:25:06)"));

        state.level = 2;
        let all = copy_text(CopyKind::All, &state, &c, Annual::Natal, off, now, "Tony Blair", "Mandooka");
        assert!(
            all.contains("\n  Antardasas in this Mahadasa:\n\n  Pisces: 07/05/2023 (4:51:29) - 06/04/2024 (0:29:54)")
        );
        assert_eq!(all.lines().filter(|l| l.contains(" - ")).count(), 17 + 17 * 12);

        // Vimshottari from birth to 120 years, mahadasas only.
        let v = DasaPanel { level: 1, ..DasaPanel::new(DasaChoice::Vimshottari) };
        let all = copy_text(CopyKind::All, &v, &c, Annual::Natal, off, now, "Tony Blair", "Vimshottari");
        eprintln!("{all}");
        assert!(all.contains(" Moon: 17/02/1947 (14:02:05) - 17/02/1957 (3:33:43)  before birth\n"));
        assert!(!all.contains(" Mars: 17/02/2077"));
        // Scrolled down to the second Mars dasa: the copy reaches it.
        let mars = v.choice.build(&c).mahadasas().into_iter().filter(|p| p.label() == "Ma").nth(1).unwrap();
        let v = DasaPanel { shown: Some(mars.start), ..v };
        let all = copy_text(CopyKind::All, &v, &c, Annual::Natal, off, now, "Tony Blair", "Vimshottari");
        assert!(all.lines().last().unwrap().starts_with(" Mars: 17/02/2077"), "{all}");
        assert!(all.lines().filter(|l| l.contains(" - ")).count() >= 9);
    }
}

/// "Go to date" (a dasa panel's right-click menu): the date to start the
/// list from.
// i18n: translated where shown.
pub const OPTIONS_TITLE: &str = "Dasha Options";

/// The Option window of a dasa panel: where a nakshatra dasa starts.
#[derive(Default)]
pub struct DasaOptionsTool {
    pub open: bool,
    /// The dasa panel (index into the tab's panels) it changes.
    pub panel: usize,
}

impl DasaOptionsTool {
    pub fn show(&mut self, panel: usize) {
        self.open = true;
        self.panel = panel;
    }
}

/// The Option window for `state`: the divisional chart, body and star the
/// first dasa is counted from, and Reset (the Moon's own star in the rasi
/// chart). The list stays at the date it shows when they change.
pub fn options_window(ctx: &eframe::egui::Context, tool: &mut DasaOptionsTool, state: &mut DasaPanel) {
    use eframe::egui;
    let mut open = tool.open;
    crate::widgets::window(ctx, OPTIONS_TITLE).open(&mut open).resizable(false).show(ctx, |ui| {
        ui.set_max_width(420.0);
        ui.label(egui::RichText::new(state.title()).strong());
        if !state.choice.has_options() {
            ui.add(
                egui::Label::new(tr(
                    "These options are for the nakshatra dasas (Vimshottari, Ashtottari, Yogini and the \
                     conditional dasas) and Tithi Ashtottari. Choose one of them for this panel to use them.",
                ))
                .wrap(),
            );
            return;
        }
        let tithi = state.choice == DasaChoice::TithiAshtottari;
        let intro = if tithi {
            tr("The tithi is found from the Moon-Sun angle in this chart:")
        } else {
            tr("The first dasa is counted from the nakshatra of:")
        };
        ui.add(egui::Label::new(egui::RichText::new(intro).weak()).wrap());
        ui.add_space(4.0);
        let mut start = state.start;
        let label_w = 60.0;
        let label = |ui: &mut egui::Ui, text: &str| {
            ui.add_sized([label_w, ui.spacing().interact_size.y], egui::Label::new(text));
        };
        crate::widgets::row(ui, |ui| {
            label(ui, tr("Chart"));
            let name = |n: u32| if n == 1 { tr("D1 (rasi chart)").to_string() } else { jyotish::varga::varga_title(n) };
            egui::ComboBox::from_id_salt("dasa_opt_varga").width(200.0).selected_text(name(start.varga)).show_ui(
                ui,
                |ui| {
                    for n in jyotish::varga::VARGAS {
                        ui.selectable_value(&mut start.varga, n, name(n));
                    }
                },
            );
        });
        if !tithi {
            crate::widgets::row(ui, |ui| {
                label(ui, tr("Body"));
                let name = |b: Body| match b {
                    Body::Lagna => tr("Ascendant"),
                    Body::Planet(p) => tr(p.name()),
                };
                egui::ComboBox::from_id_salt("dasa_opt_body").width(200.0).selected_text(name(start.body)).show_ui(
                    ui,
                    |ui| {
                        let bodies = std::iter::once(Body::Lagna).chain(jyotish::Planet::GRAHAS.map(Body::Planet));
                        for b in bodies {
                            ui.selectable_value(&mut start.body, b, name(b));
                        }
                    },
                );
            });
            crate::widgets::row(ui, |ui| {
                label(ui, tr("Star"));
                egui::ComboBox::from_id_salt("dasa_opt_star")
                    .width(200.0)
                    .selected_text(tr(start.star.name()))
                    .show_ui(ui, |ui| {
                        for s in Star::ALL {
                            ui.selectable_value(&mut start.star, s, tr(s.name()));
                        }
                    });
            });
        }
        ui.add_space(6.0);
        let (changed, usual) = if tithi {
            (start.varga > 1, tr("Back to the usual calculation: the tithi of the rasi chart"))
        } else {
            (!start.is_default(), tr("Back to the usual calculation: the Moon's own star in the rasi chart"))
        };
        if ui.add_enabled(changed, egui::Button::new(tr("Reset"))).on_hover_text(usual).clicked() {
            if tithi {
                start.varga = 1;
            } else {
                start = NakStart::default();
            }
        }
        if start != state.start {
            state.keep_place();
            state.start = start;
        }
    });
    tool.open = open;
}

pub struct GoToDateTool {
    pub open: bool,
    /// The dasa panel (index into the tab's panels) it moves.
    pub panel: usize,
    pub text: String,
    error: Option<String>,
}

impl Default for GoToDateTool {
    fn default() -> Self {
        let (year, _, _, _) = jyotish::time::revjul(jyotish::time::now_jd_ut());
        GoToDateTool { open: false, panel: 0, text: format!("01/01/{year}"), error: None }
    }
}

impl GoToDateTool {
    pub fn show(&mut self, panel: usize) {
        self.open = true;
        self.panel = panel;
        self.error = None;
    }
}

/// "dd/mm/yyyy" (or with - or .) as a valid calendar date.
pub fn parse_dmy(text: &str) -> Option<(i32, u32, u32)> {
    let parts: Vec<&str> = text.trim().split(['/', '-', '.']).map(str::trim).collect();
    let [d, m, y] = parts[..] else { return None };
    let (d, m, y) = (d.parse::<u32>().ok()?, m.parse::<u32>().ok()?, y.parse::<i32>().ok()?);
    // Rejects 31/02 and the like: the date must come back unchanged.
    let (y2, m2, d2, _) = jyotish::time::revjul(jyotish::time::julday(y, m, d, 12.0));
    ((1..=12).contains(&m) && (y2, m2, d2) == (y, m, d)).then_some((y, m, d))
}

/// The window; returns the date to go to when Go (or Enter) is pressed.
pub fn go_to_date_window(ctx: &eframe::egui::Context, tool: &mut GoToDateTool) -> Option<(i32, u32, u32)> {
    use eframe::egui;
    let mut open = tool.open;
    let mut go_to = None;
    crate::widgets::window(ctx, "Go to Date").open(&mut open).resizable(false).show(ctx, |ui| {
        ui.label(tr("The dasa list moves to the period running on this date."));
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(tr("Date:"));
            let edit = ui.add(egui::TextEdit::singleline(&mut tool.text).desired_width(120.0).hint_text("dd/mm/yyyy"));
            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.button(tr("Go")).clicked() || enter {
                match parse_dmy(&tool.text) {
                    Some(date) => {
                        go_to = Some(date);
                        tool.error = None;
                    }
                    None => tool.error = Some(tr("Enter a date as dd/mm/yyyy.").into()),
                }
            }
        });
        if let Some(e) = &tool.error {
            ui.colored_label(egui::Color32::RED, e);
        }
    });
    tool.open = open && go_to.is_none();
    go_to
}
