//! Planet Info window (a planet's right-click menu): where the planet is in
//! the chart's divisional chart, its strengths, and reference notes
//! (`PlanetInfo_Mockup.txt`, `KarakasList_Info.txt`).

use crate::i18n::tr;
use eframe::egui;
use jyotish::chart::Body;
use jyotish::dignity::{dignity, Dignity};
use jyotish::functional::functional_nature;
use jyotish::karaka::Karaka;
use jyotish::nakshatra::NakshatraInfo;
use jyotish::shadbala::Shadbala;
use jyotish::vimsopaka::{vimsopaka, VargaGroup};
use jyotish::{varga, Chart, Planet};

/// Which of the tab's charts the info is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Source {
    #[default]
    Natal,
    /// The Tithi Pravesha chart of the tab's TP year.
    Tp,
    /// The Varshaphala chart of the tab's Varshaphala year.
    Varsha,
}

impl Source {
    /// The chart a panel shows, from its "TP" and "Varshaphala" ticks (TP wins).
    pub fn from_flags(tp: bool, varsha: bool) -> Source {
        match (tp, varsha) {
            (true, _) => Source::Tp,
            (_, true) => Source::Varsha,
            _ => Source::Natal,
        }
    }
}

pub struct PlanetInfoTool {
    pub open: bool,
    pub planet: Planet,
    /// Divisional chart the planet was picked in.
    pub varga: u32,
    pub source: Source,
}

impl Default for PlanetInfoTool {
    fn default() -> Self {
        PlanetInfoTool { open: false, planet: Planet::Sun, varga: 1, source: Source::Natal }
    }
}

impl PlanetInfoTool {
    pub fn show(&mut self, planet: Planet, varga: u32, source: Source) {
        *self = PlanetInfoTool { open: true, planet, varga, source };
    }
}

/// The chart the info is computed on, with the values it needs.
pub struct InfoChart<'a> {
    pub chart: &'a Chart,
    pub shadbala: &'a [Shadbala; 7],
    /// Chara karakas in the chosen scheme, in karaka order.
    pub karakas: &'a [(Planet, Karaka)],
    /// "TP 2026", "Varshaphala 2026" or empty for the natal chart.
    pub note: String,
}

fn dignity_name(d: Dignity) -> &'static str {
    match d {
        Dignity::Exalted => tr("Exalted"),
        Dignity::Moolatrikona => "Moolatrikona",
        Dignity::Own => tr("Own sign"),
        Dignity::GreatFriend => tr("Great friend's sign (AdhiMitra)"),
        Dignity::Friend => tr("Friend's sign"),
        Dignity::Neutral => tr("Neutral sign"),
        Dignity::Enemy => tr("Enemy's sign"),
        Dignity::GreatEnemy => tr("Great enemy's sign (AdhiSatru)"),
        Dignity::Debilitated => tr("Debilitated"),
    }
}

fn natural_karakas(p: Planet) -> &'static str {
    match p {
        Planet::Sun => tr("Self, physical constitution, soul, health, vitality. Leaders, rulers and politicians. Power, fame and glory. Creativity, specially musicians. Red, orange or gold."),
        Planet::Moon => tr("Mother, mind, emotions. Nurturing, taking care. Cooking, garment production, usage of herbal medicine. Water. The masses, the general public and popularity. White or silver."),
        Planet::Mars => tr("Younger siblings, courage. Passion and vitality. Muscles, athletes and strength. Accidents, injuries and troubles. Property and real-estate. Engineering and problem solving. Strategy and logic. Guns, weapons, army, police and criminals. Conflict. Inflammation, surgeries and blood. Fire. Red."),
        Planet::Mercury => tr("Intelligence and communication. Sales and commerce. Ideas and thoughts. Adaptability. Sense of humor and trickery. Joker. Finicky or mercurial behavior. Televisions, phones, computers, etc. Aunts, uncles, neighbors and twins. Analytical or rational mind. Green."),
        Planet::Jupiter => tr("Wealth/sustenance, family, husband, guru. Faith, religion, ideology and beliefs. Long distance travel. Education, specially higher education like college. Optimism, generosity, benevolence and donations. Law, courts and judges. Luck. Yellow."),
        Planet::Venus => tr("Wealth/luxury. Beauty, charm, enjoyment. Love nature. Romance and desires. Wife. Luxury and wealth. Cars and vehicles. Art, music, theater. Pleasures. Sugar and sweets. Flowers. Sensual pleasures. Gourmet food, haute couture and sophistication. Agreements, contracts and deals. Diplomacy. Peace and harmony. White as a main color, pink as a secondary."),
        Planet::Saturn => tr("Work and Karma. Decay, obstruction and delay. Bad luck and troubles. Poverty. Pessimism. Phobias or fears. Degenerative disease. Solitude. Paralysis. Dark blue or black."),
        Planet::Rahu => tr("Strange rises and highs. Technology. Foreigners and outsiders. Shady characters, mafia or criminals. Obsessive behavior or addictions. Occultism. Politicians. Collective trends. Poison. Healing techniques, vaccines, drugs and alcohol. Cancer and tumors. Wordly desires and life's great obsessions."),
        Planet::Ketu => tr("Innate talents. Hidden or reduced things. Self-doubt. Indecision. Fire and injuries. Radicalism or extremism. Intuition or perception. Past life. Downward trends. Liberation and soul ascension."),
        Planet::Uranus => tr("Change and rebellion. Earthquakes, lightning and shocks. Electricity and computers. Aviation and space travel. Astrology. Eccentric behavior. Innovation. High technology."),
        Planet::Neptune => tr("Illusions, deception and confusion. Drugs, alcohol and poisons. Oil, petrol or fuel. Water supplies. Spirituality. Romance and love. Higher octave of Venus. The ocean. Sensitivity. Psychic trends or intuition."),
        Planet::Pluto => tr("Power, control, manipulation and dominant behavior. Power grabs. Dictators. Mafia and secrecy. Backdoor deals and corruption. Revenge. Obsession. Big money. Sex. Atomic energy. Life and death. Transformation."),
    }
}

fn maturity_age(p: Planet) -> &'static str {
    match p {
        Planet::Sun => "21-22",
        Planet::Moon => "23-24",
        Planet::Mars => "27-28",
        Planet::Mercury => "31-32",
        Planet::Jupiter => "15-16",
        Planet::Venus => "24-25",
        Planet::Saturn => "35-36",
        Planet::Rahu => "42",
        Planet::Ketu => "48",
        _ => "—",
    }
}

fn direction(p: Planet) -> &'static str {
    match p {
        Planet::Sun => tr("East"),
        Planet::Moon => tr("Northwest"),
        Planet::Mars => tr("South"),
        Planet::Mercury => tr("North"),
        Planet::Jupiter => tr("Northeast"),
        Planet::Venus => tr("Southeast"),
        Planet::Saturn => tr("West"),
        Planet::Rahu | Planet::Ketu => tr("Southwest"),
        _ => "—",
    }
}

fn dosha(p: Planet) -> &'static str {
    match p {
        Planet::Sun | Planet::Mars | Planet::Ketu => tr("Pitta"),
        Planet::Moon | Planet::Venus => tr("Vata and Kapha"),
        Planet::Mercury => tr("Vata, Pitta and Kapha"),
        Planet::Jupiter => "Kapha",
        Planet::Saturn | Planet::Rahu => "Vata",
        _ => "—",
    }
}

/// The chara karaka's label and meaning; in the 7-karaka scheme the 5th
/// (Pitri) stands for Putra too and is called PK.
fn chara_karaka_text(k: Karaka, eight: bool) -> (&'static str, &'static str) {
    match k {
        Karaka::Atma => ("AK", tr("Atma Karaka: the self and soul.")),
        Karaka::Amatya => {
            ("AmK", tr("Amatya Karaka: those that help or provide; profession and sustenance. Minister."))
        }
        Karaka::Bhratri => {
            ("BK", tr("Bhratri Karaka: siblings, friends and 3rd house matters. Can be related to creativity."))
        }
        Karaka::Matri => ("MK", tr("Matri Karaka: mother.")),
        Karaka::Pitri if !eight => {
            ("PK", tr("Pitri/Putra Karaka: father or boss; children, subordinates and followers."))
        }
        Karaka::Pitri => ("PiK", tr("Pitri Karaka: father or boss.")),
        Karaka::Putra => ("PuK", tr("Putra Karaka: children, subordinates and followers.")),
        Karaka::Jnati => ("GK", tr("Gnaati Karaka: rivals, relatives and 6th house meanings.")),
        Karaka::Dara => ("DK", tr("Dara Karaka: spouse.")),
    }
}

/// Rows (label, value); an empty label and value is a blank line.
pub(crate) fn rows(tool: &PlanetInfoTool, c: &InfoChart) -> (String, String, Vec<(String, String)>) {
    let p = tool.planet;
    let n = tool.varga;
    let chart = c.chart;
    let lon = chart.pos(p).lon;
    let vr = varga::varga_rasi(lon, n);
    let vdeg = varga::varga_degree(lon, n);
    let vlon = vr.0 as f64 * 30.0 + vdeg;
    let dn = varga::short_name(n).replacen('D', "D-", 1);
    // The chart's special roles of the planet (the same in every varga).
    let (yogi, dup, avayogi) = jyotish::panchanga::yogi_avayogi(chart);
    let roles: Vec<&str> = [
        (jyotish::shadbala::birth_hora_lord(chart) == Some(p), tr("Hora Lord")),
        (yogi == p, "Yogi"),
        (dup == p, tr("Duplicate Yogi")),
        (avayogi == p, "Avayogi"),
    ]
    .into_iter()
    .filter_map(|(is, name)| is.then_some(name))
    .collect();
    let heading = if roles.is_empty() {
        trf!("{planet} in {sign}", planet = tr(p.name()), sign = tr(vr.name()))
    } else {
        trf!("{planet} in {sign} ({roles})", planet = tr(p.name()), sign = tr(vr.name()), roles = roles.join(", "))
    };
    let sub = if c.note.is_empty() {
        format!("{} - ({dn})", tr("Planet Info"))
    } else {
        format!("{} - ({dn}) · {}", tr("Planet Info"), c.note)
    };
    let dash = || "—".to_string();
    let seven = (p.idx() < 7).then_some(p);
    // Nakshatras are sidereal, also with tropical signs.
    let nak = NakshatraInfo::of(chart.nak_varga_lon(Body::Planet(p), n));
    let lagna = chart.varga_rasi(Body::Lagna, n);
    let dig = dignity(p, vlon, |q| chart.varga_rasi(Body::Planet(q), n)).map(dignity_name);
    let func = functional_nature(p, lagna, |q| chart.varga_rasi(Body::Planet(q), n)).map(|f| tr(f.label()));
    let natural = jyotish::functional::natural_nature(chart, p);
    let ratio = |q: Planet| c.shadbala[q.idx()].ratio();
    let shadbala = seven.map(|q| format!("{:.0}% ({:.1} virupas)", 100.0 * ratio(q), c.shadbala[q.idx()].total()));
    let rank = seven.map(|q| {
        let r = 1 + Planet::SEVEN.iter().filter(|&&o| ratio(o) > ratio(q)).count();
        trf!("{rank} of 7", rank = crate::chart_view::house_ordinal(r as i32))
    });
    let vb = (!p.is_outer())
        .then(|| format!("{} / 20", crate::tools::round_half_up(vimsopaka(chart, p, VargaGroup::Shodasavarga), 2)));
    let mut out: Vec<(String, String)> = vec![
        (trf!("Degree ({dn})", dn = dn), format!("{} {}", vr.abbr(), jyotish::fmt_dms(vdeg))),
        (trf!("Sign ({dn})", dn = dn), tr(vr.name()).into()),
        (
            format!("Nakshatra ({dn})"),
            trf!(
                "{nakshatra} (pada {pada}), lord {lord}",
                nakshatra = nak.name(),
                pada = nak.pada,
                lord = tr(nak.lord().name())
            ),
        ),
        (trf!("Dignity ({dn})", dn = dn), dig.map_or_else(dash, String::from)),
        (trf!("Functional nature ({dn})", dn = dn), func.map_or_else(dash, String::from)),
        (
            tr("Nature").into(),
            natural.map_or_else(dash, |f| trf!("Natural {nature}", nature = tr(f.label()).to_lowercase())),
        ),
        ("Shadbala (%)".into(), shadbala.unwrap_or_else(dash)),
        (tr("Shadbala Rank").into(), rank.unwrap_or_else(dash)),
        ("Vimsopaka Bala (16)".into(), vb.unwrap_or_else(dash)),
    ];
    // Planetary wars, won and lost as in the Shadbala table.
    let wars: Vec<String> = jyotish::shadbala::wars(chart, c.shadbala)
        .into_iter()
        .filter_map(|(won, lost)| match p {
            _ if p == won => Some(trf!("Wins against {planet}", planet = tr(lost.name()))),
            _ if p == lost => Some(trf!("Loses to {planet}", planet = tr(won.name()))),
            _ => None,
        })
        .collect();
    if !wars.is_empty() {
        out.push((tr("Yuddha (War)").into(), wars.join(", ")));
    }
    // The stronger co-lord of the sign this planet co-rules (15.5.1): Mars and
    // Ketu for Scorpio, Saturn and Rahu for Aquarius.
    let co_ruled = [jyotish::Rasi(7), jyotish::Rasi(10)].into_iter().find(|r| r.lord() == p || r.co_lord() == Some(p));
    if let Some(r) = co_ruled {
        let pos = jyotish::strength::Positions::from_chart(chart, n);
        out.push((
            trf!("Stronger Lord {sign} ({dn})", sign = r.abbr(), dn = dn),
            tr(pos.stronger_lord(r, None).name()).into(),
        ));
    }
    out.extend([
        (String::new(), String::new()),
        (tr("Maturity age").into(), maturity_age(p).into()),
        (tr("Direction").into(), direction(p).into()),
        (tr("Ayurveda dosha").into(), dosha(p).into()),
    ]);
    let eight = c.karakas.len() == 8;
    out.push((String::new(), String::new()));
    out.push(("Karakas".into(), String::new()));
    out.push((tr("  Natural").into(), natural_karakas(p).into()));
    if let Some(i) = c.karakas.iter().position(|(q, _)| *q == p) {
        let (abbr, text) = chara_karaka_text(c.karakas[i].1, eight);
        out.push((
            trf!("  as {abbr}", abbr = abbr),
            trf!("{text} ({rank} chara karaka)", text = text, rank = crate::chart_view::house_ordinal(i as i32 + 1)),
        ));
    }
    (heading, sub, out)
}

pub fn planet_info_window(ctx: &egui::Context, tool: &mut PlanetInfoTool, c: &InfoChart) {
    let (heading, sub, rows) = rows(tool, c);
    let color = crate::theme::planet_color(tool.planet);
    info_window(ctx, "Planet Info", &mut tool.open, &heading, color, &sub, &rows, tr("Copy the planet info as text"));
}

/// A window of a heading, a subtitle and label/value rows (labels above
/// values on a phone), with a Copy button.
#[allow(clippy::too_many_arguments)]
fn info_window(
    ctx: &egui::Context,
    title: &'static str,
    is_open: &mut bool,
    heading: &str,
    color: egui::Color32,
    sub: &str,
    rows: &[(String, String)],
    copy_tip: &str,
) {
    let mut open = *is_open;
    let max_h = ctx.content_rect().height() * 0.85;
    let window = crate::widgets::window(ctx, title).open(&mut open).resizable(false);
    window.vscroll(false).show(ctx, |ui| {
        // On a phone each label goes above its value.
        let narrow = crate::widgets::narrow(ctx);
        if narrow {
            ui.set_min_width(ctx.content_rect().width() - 48.0);
        }
        ui.set_max_width((ctx.content_rect().width() - 40.0).min(480.0));
        ui.label(egui::RichText::new(heading).strong().size(20.0).color(color));
        ui.label(egui::RichText::new(sub).weak());
        ui.add_space(6.0);
        let label_text = |label: &String, value: &String| {
            if value.is_empty() || label.starts_with("  ") {
                label.trim_start().to_string()
            } else {
                format!("{label}:")
            }
        };
        egui::ScrollArea::vertical().max_height(max_h * 0.75).show(ui, |ui| {
            if narrow {
                for (label, value) in rows {
                    if label.is_empty() && value.is_empty() {
                        ui.add_space(6.0);
                        continue;
                    }
                    ui.label(egui::RichText::new(label_text(label, value)).strong());
                    if !value.is_empty() {
                        ui.add(egui::Label::new(value).wrap());
                    }
                    ui.add_space(2.0);
                }
            } else {
                egui::Grid::new(("info_grid", title)).num_columns(2).spacing([18.0, 4.0]).show(ui, |ui| {
                    for (label, value) in rows {
                        if label.is_empty() && value.is_empty() {
                            ui.label("");
                        } else {
                            ui.label(egui::RichText::new(label_text(label, value)).strong());
                            ui.add(egui::Label::new(value).wrap());
                        }
                        ui.end_row();
                    }
                });
            }
        });
        ui.add_space(6.0);
        if ui.button(tr("Copy")).on_hover_text(copy_tip).clicked() {
            let mut text = format!("{heading}\n{sub}\n\n");
            for (l, v) in rows {
                let label =
                    if l.is_empty() || v.is_empty() || l.starts_with("  ") { l.clone() } else { format!("{l}:") };
                text.push_str(format!("{label:<28}{v}").trim_end());
                text.push('\n');
            }
            ui.ctx().copy_text(text);
        }
    });
    *is_open = open;
}

/// The Lagna Info window (the lagna's right-click menu).
#[derive(Default)]
pub struct LagnaInfoTool {
    pub open: bool,
    /// Divisional chart the lagna was picked in.
    pub varga: u32,
    pub source: Source,
}

impl LagnaInfoTool {
    pub fn show(&mut self, varga: u32, source: Source) {
        *self = LagnaInfoTool { open: true, varga, source };
    }
}

pub(crate) fn lagna_rows(tool: &LagnaInfoTool, c: &InfoChart) -> (String, String, Vec<(String, String)>) {
    use jyotish::special::{self, SpecialPoint};
    let n = tool.varga.max(1);
    let chart = c.chart;
    let vr = chart.varga_rasi(Body::Lagna, n);
    let vdeg = varga::varga_degree(chart.lagna, n);
    let nak = NakshatraInfo::of(chart.nak_varga_lon(Body::Lagna, n));
    let dn = varga::short_name(n).replacen('D', "D-", 1);
    let heading = trf!("Lagna in {sign}", sign = tr(vr.name()));
    let sub = if c.note.is_empty() {
        format!("{} - ({dn})", tr("Lagna Info"))
    } else {
        format!("{} - ({dn}) · {}", tr("Lagna Info"), c.note)
    };
    // Rahu and Ketu have no shadbala: the strengths are the classic lord's.
    let lord = vr.lord();
    let ratio = |q: Planet| c.shadbala[q.idx()].ratio();
    let rank = 1 + Planet::SEVEN.iter().filter(|&&o| ratio(o) > ratio(lord)).count();
    let ruler = match vr.co_lord() {
        Some(co) => trf!("{lord} (co-lord {co_lord})", lord = tr(lord.name()), co_lord = tr(co.name())),
        None => tr(lord.name()).into(),
    };
    let mut out: Vec<(String, String)> = vec![
        (trf!("Degree ({dn})", dn = dn), format!("{} {}", vr.abbr(), jyotish::fmt_dms(vdeg))),
        (trf!("Sign ({dn})", dn = dn), tr(vr.name()).into()),
        (
            format!("Nakshatra ({dn})"),
            trf!(
                "{nakshatra} (pada {pada}), lord {lord}",
                nakshatra = nak.name(),
                pada = nak.pada,
                lord = tr(nak.lord().name())
            ),
        ),
        (String::new(), String::new()),
        (trf!("Ruler ({dn})", dn = dn), ruler),
    ];
    if vr.co_lord().is_some() {
        // The stronger co-lord by the rules for Scorpio and Aquarius (15.5.1).
        let pos = jyotish::strength::Positions::from_chart(chart, n);
        out.push((trf!("Stronger ({dn})", dn = dn), tr(pos.stronger_lord(vr, None).name()).into()));
    }
    out.extend([
        (
            tr("Ruler's Shadbala (%)").into(),
            format!("{:.0}% ({:.1} virupas)", 100.0 * ratio(lord), c.shadbala[lord.idx()].total()),
        ),
        (tr("Ruler's Shadbala Rank").into(), trf!("{rank} of 7", rank = crate::chart_view::house_ordinal(rank as i32))),
        (
            tr("Ruler's Vimsopaka (16)").into(),
            format!("{} / 20", crate::tools::round_half_up(vimsopaka(chart, lord, VargaGroup::Shodasavarga), 2)),
        ),
        (String::new(), String::new()),
        (tr("Special lagnas").into(), String::new()),
    ]);
    for sp in SpecialPoint::LAGNAS {
        let value = match (special::varga_longitude(chart, sp, n), special::varga_nak_point(chart, sp, n)) {
            (Some(lon), Some(nak)) => {
                let nak = NakshatraInfo::of(nak);
                format!(
                    "{} {}, {} (pada {})",
                    jyotish::Rasi::of(lon).abbr(),
                    jyotish::fmt_dms(lon.rem_euclid(30.0)),
                    nak.name(),
                    nak.pada
                )
            }
            _ => "—".to_string(),
        };
        out.push((format!("  {} ({})", sp.name(), sp.abbr()), value));
    }
    (heading, sub, out)
}

pub fn lagna_info_window(ctx: &egui::Context, tool: &mut LagnaInfoTool, c: &InfoChart) {
    let (heading, sub, rows) = lagna_rows(tool, c);
    let color = crate::theme::pal().lagna;
    info_window(ctx, "Lagna Info", &mut tool.open, &heading, color, &sub, &rows, tr("Copy the lagna info as text"));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chart(file: &str) -> Chart {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../jyotish/tests").join(file);
        Chart::compute(&jyotish::fileio::load(&path).unwrap(), jyotish::Settings::default()).unwrap()
    }

    fn lagna_info(file: &str, varga: u32) -> (String, Vec<(String, String)>) {
        let c = chart(file);
        let sb = jyotish::shadbala::shadbala(&c);
        let info = InfoChart { chart: &c, shadbala: &sb, karakas: &[], note: String::new() };
        let (heading, _, rows) = lagna_rows(&LagnaInfoTool { open: true, varga, source: Source::Natal }, &info);
        for (l, v) in &rows {
            eprintln!("{l:<28}{v}");
        }
        (heading, rows)
    }

    fn value<'a>(rows: &'a [(String, String)], label: &str) -> Option<&'a str> {
        rows.iter().find(|r| r.0 == label).map(|r| r.1.as_str())
    }

    /// Parton's Mars and Saturn are at war (Mars, the more northerly, wins by
    /// method 2); no other planet has the row.
    #[test]
    fn planetary_war() {
        let c = chart("DollyParton.jhd");
        let settings = jyotish::Settings { shadbala_method2: true, ..c.settings };
        let c = Chart::compute(&c.birth, settings).unwrap();
        let sb = jyotish::shadbala::shadbala(&c);
        let info = InfoChart { chart: &c, shadbala: &sb, karakas: &[], note: String::new() };
        for planet in Planet::ALL {
            let tool = PlanetInfoTool { open: true, planet, varga: 9, source: Source::Natal };
            let (_, _, rows) = rows(&tool, &info);
            let expected = match planet {
                Planet::Mars => Some("Wins against Saturn"),
                Planet::Saturn => Some("Loses to Mars"),
                _ => None,
            };
            assert_eq!(value(&rows, "Yuddha (War)"), expected, "{planet}");
        }
    }

    /// Mars, Saturn, Rahu and Ketu show the stronger lord of the sign they
    /// co-rule; the others do not.
    #[test]
    fn stronger_lord_rows() {
        let c = chart("TonyBlair.jhd");
        let sb = jyotish::shadbala::shadbala(&c);
        let info = InfoChart { chart: &c, shadbala: &sb, karakas: &[], note: String::new() };
        for (p, label) in [
            (Planet::Mars, Some("Stronger Lord Sc (D-1)")),
            (Planet::Ketu, Some("Stronger Lord Sc (D-1)")),
            (Planet::Saturn, Some("Stronger Lord Aq (D-1)")),
            (Planet::Rahu, Some("Stronger Lord Aq (D-1)")),
            (Planet::Sun, None),
            (Planet::Pluto, None),
        ] {
            let tool = PlanetInfoTool { open: true, planet: p, varga: 1, source: Source::Natal };
            let (_, _, rows) = rows(&tool, &info);
            let i = rows.iter().position(|r| r.0.starts_with("Stronger Lord"));
            assert_eq!(i.map(|i| rows[i].0.as_str()), label, "{}", p.name());
            if let Some(i) = i {
                assert_eq!(rows[i - 1].0, "Vimsopaka Bala (16)");
                let pair = if label.unwrap().contains("Sc") { ["Mars", "Ketu"] } else { ["Saturn", "Rahu"] };
                assert!(pair.contains(&rows[i].1.as_str()));
            }
        }
    }

    /// Scorpio lagna (Merkel): Mars is the ruler whose strengths are shown,
    /// with Ketu as co-lord and a "Stronger" row; seven special lagnas.
    #[test]
    fn lagna_info_rows() {
        let (heading, rows) = lagna_info("AMerkel.jhd", 1);
        assert_eq!(heading, "Lagna in Scorpio");
        assert_eq!(value(&rows, "Ruler (D-1)"), Some("Mars (co-lord Ketu)"));
        assert!(matches!(value(&rows, "Stronger (D-1)"), Some("Mars" | "Ketu")));
        assert!(value(&rows, "Ruler's Shadbala (%)").unwrap().contains("virupas"));
        assert_eq!(rows.iter().filter(|r| r.0.contains("Lagna (")).count(), 7);

        // Taurus lagna (Blair): no co-lord, no "Stronger".
        let (heading, rows) = lagna_info("TonyBlair.jhd", 1);
        assert_eq!(heading, "Lagna in Taurus");
        assert_eq!(value(&rows, "Ruler (D-1)"), Some("Venus"));
        assert!(value(&rows, "Stronger (D-1)").is_none());
    }
}
