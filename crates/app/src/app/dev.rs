//! Development aids (`--features screenshot`): environment variables that
//! set the app up in some state, and saving a PNG of the window.
//!
//! `NEWASTRO_SCREENSHOT=out.png cargo run -p newastro --features screenshot`
//! renders a few frames, saves the window and exits.

use super::*;

/// Preferences and the page to show, before the charts are opened.
pub(super) fn before_charts(app: &mut NewAstroApp) {
    if let Some(t) = std::env::var("NEWASTRO_THEME").ok().and_then(|s| ThemeChoice::from_key(&s)) {
        app.prefs.theme = t;
    }
    // `NEWASTRO_AYANAMSA=DhruvaMula2` (and `NEWASTRO_DHRUVA_EQ`) picks the ayanamsa.
    if let Ok(code) = std::env::var("NEWASTRO_LANG") {
        app.prefs.language = code;
    }
    if let Ok(v) = std::env::var("NEWASTRO_AYANAMSA") {
        if let Some(a) = jyotish::ephemeris::Ayanamsa::ALL.into_iter().find(|a| format!("{a:?}") == v) {
            app.settings.ayanamsa = a;
        }
    }
    app.settings.dhruva_equatorial |= std::env::var("NEWASTRO_DHRUVA_EQ").is_ok();
    // `NEWASTRO_SHADBALA2=1` is Shadbala method 2, `=yuddha` with the war counted.
    if let Ok(v) = std::env::var("NEWASTRO_SHADBALA2") {
        app.settings.shadbala_method2 = true;
        app.settings.shadbala2_yuddha = v == "yuddha";
    }
    if let Ok(k) = std::env::var("NEWASTRO_KARAKAS") {
        app.prefs.karakas8 = k == "8";
    }
    if let Some(n) = std::env::var("NEWASTRO_PHONE_SCREEN").ok().and_then(|v| v.parse().ok()) {
        app.phone.screen = n;
    }
    app.phone.menu_open = std::env::var("NEWASTRO_PHONE_MENU").is_ok();
    // `NEWASTRO_PHONE_MENU=recents` also shows its Recents list.
    app.phone.recents_open = std::env::var("NEWASTRO_PHONE_MENU").is_ok_and(|v| v == "recents");
    if std::env::var("NEWASTRO_PHONE_TP").is_ok() {
        app.phone.prompt = Some((phone::PhoneMode::Tp, 2026));
    }
    if std::env::var("NEWASTRO_PHONE_VARSHA").is_ok() {
        app.phone.prompt = Some((phone::PhoneMode::Varsha, 2026));
    }
    if let Ok(p) = std::env::var("NEWASTRO_PAGE") {
        app.page = Page::ALL.into_iter().find(|x| x.name().eq_ignore_ascii_case(&p)).unwrap_or(app.page);
    }
    if std::env::var("NEWASTRO_LAYOUT").as_deref() == Ok("north") {
        app.prefs.chart_layout = chart_view::Layout::North;
    }
    // `NEWASTRO_PAGES=home,western,vargas` sets the page list (and opens Edit Pages).
    if let Ok(v) = std::env::var("NEWASTRO_PAGES") {
        app.pages = super::pages_from_pref(&v);
        app.pages_edit_open = true;
    }
    // `NEWASTRO_SETTINGS_DIR=dir` opens Import Settings (Android's list) on `dir`.
    if let Ok(d) = std::env::var("NEWASTRO_SETTINGS_DIR") {
        app.settings_files = Some(super::windows::settings_files(std::path::Path::new(&d)));
    }
    // `NEWASTRO_YOGA_SOURCE=Saravali` opens Yogas on one source.
    if let Ok(v) = std::env::var("NEWASTRO_YOGA_SOURCE") {
        app.yogas.from = jyotish::yogas::YogaSource::ALL.into_iter().find(|s| s.name().starts_with(&v));
        app.yogas.open_natal();
    }
    // `NEWASTRO_READINGS=Venus` (a point), `transits`, or `Venus,Uranus` (one
    // aspect) opens the Western readings; `NEWASTRO_READINGS_OPEN` opens the
    // first reading.
    if let Ok(v) = std::env::var("NEWASTRO_READINGS") {
        let point = |n: &str| jyotish::western::Point::ALL.into_iter().find(|p| p.name().eq_ignore_ascii_case(n));
        app.readings = match v.split_once(',') {
            _ if v == "transits" => Some(western::Readings::Transits),
            Some((a, b)) => point(a).zip(point(b)).map(|(a, b)| western::Readings::Aspect(a, b)),
            None => point(&v).map(|p| western::Readings::Point(p, true)),
        };
    }
    // `NEWASTRO_RECENT=a.jhd;b.jhd` fills File ▸ Open Recent.
    if let Ok(v) = std::env::var("NEWASTRO_RECENT") {
        app.recent = v.split(';').map(PathBuf::from).collect();
    }
    // `NEWASTRO_LIBRARY=dir` opens the Chart Browser on `dir`;
    // `NEWASTRO_FILTER=Moon:house:7,Mars:nak:5` filters it (and opens the
    // filter window; `any:` first for any of them). `4+` (at least), `4-`
    // (at most) or `4` (exactly) for a number of planets, `kendras` for the
    // houses (or `trikonas`, `dusthanas`, `moksha`), `!` before the kind for
    // "not in", and `:d9` after one for the navamsa (`:d1mo`, `:d9mo` for
    // houses from the Moon; `:w` for the Western chart, `:5w` with the orb of a
    // western aspect): `4+:sign:8:d9`, `Rahu:!kendras`. `L1` for the lord of the
    // 1st, `AK` (as in the 8-karaka scheme) for a karaka: `L1:house:8`.
    // Aspects: `Jupiter:drishti:Moon`, `AK:!rasi:L7` (or `conj`, `opp`);
    // western ones with the orb: `Mars:w-square:Saturn:2.5` (degrees).
    if let Ok(d) = std::env::var("NEWASTRO_LIBRARY") {
        app.browser_dir = Some(PathBuf::from(d));
        app.library_open = true;
    }
    if let Ok(v) = std::env::var("NEWASTRO_FILTER") {
        use crate::chart_index::{Aspect, Cmp, Condition, Place, Subject};
        let v = match v.strip_prefix("any:") {
            Some(rest) => {
                app.library.filter.any = true;
                rest.to_string()
            }
            None => v,
        };
        for part in v.split(',') {
            let mut f: Vec<&str> = part.split(':').collect();
            let not = f.get(1).is_some_and(|k| k.starts_with('!'));
            if not {
                f[1] = &f[1][1..];
            }
            let groups = ["kendras", "trikonas", "dusthanas", "moksha"];
            let (body, kind, n, v) = match f.as_slice() {
                [b, g] if groups.contains(g) => (*b, *g, "0", ""),
                [b, g, v] if groups.contains(g) => (*b, *g, "0", *v),
                [b, k, n] => (*b, *k, *n, ""),
                [b, k, n, v] => (*b, *k, *n, *v),
                _ => continue,
            };
            let lords = if v.ends_with('w') { crate::descriptions::WESTERN } else { 1 };
            let (varga, moon) = (if v.starts_with("d9") { 9 } else { lords }, v.ends_with("mo"));
            let count = |s: &str, cmp| s.parse::<u8>().ok().map(|n| Subject::Count(cmp, n));
            let point = |b: &str| match b {
                "Lagna" => Some(Subject::Body(Body::Lagna)),
                "Chiron" => Some(Subject::Chiron),
                b if b.starts_with('L') && b[1..].parse::<u8>().is_ok() => b[1..].parse().ok().map(Subject::Lord),
                b if jyotish::karaka::order(true).iter().any(|k| k.abbr8() == b) => {
                    jyotish::karaka::order(true).iter().find(|k| k.abbr8() == b).map(|&k| Subject::Karaka(k))
                }
                b => Planet::ALL.into_iter().find(|p| p.name() == b).map(|p| Subject::Body(Body::Planet(p))),
            };
            let subject = match body {
                b if b.ends_with('+') => count(&b[..b.len() - 1], Cmp::AtLeast),
                b if b.ends_with('-') => count(&b[..b.len() - 1], Cmp::AtMost),
                b if b.parse::<u8>().is_ok() => count(b, Cmp::Exactly),
                b => point(b),
            };
            let aspect = match kind {
                "conj" => Some(Aspect::Conjunction),
                "opp" => Some(Aspect::Opposition),
                "drishti" => Some(Aspect::Drishti),
                "rasi" => Some(Aspect::RasiDrishti),
                _ => None,
            };
            let western = kind
                .strip_prefix("w-")
                .and_then(|w| jyotish::western::Aspect::ALL.into_iter().find(|a| a.name().eq_ignore_ascii_case(w)));
            if let Some(a) = western {
                if let (Some(subject), Some(t)) = (subject, point(n)) {
                    let place = Place::Western(
                        a,
                        t,
                        v.trim_end_matches('w').parse::<f64>().map_or(10, |o| (o * 2.0).round() as u8),
                    );
                    app.library.filter.conditions.push(Condition { subject, place, not, varga: lords, moon: false });
                }
                continue;
            }
            if let Some(a) = aspect {
                if let (Some(subject), Some(t)) = (subject, point(n)) {
                    let place = Place::Aspect(a, t);
                    app.library.filter.conditions.push(Condition { subject, place, not, varga, moon });
                }
                continue;
            }
            let Ok(n) = n.parse::<u8>() else { continue };
            let place = match kind {
                "house" => Place::House(n),
                "kendras" => Place::Kendras,
                "trikonas" => Place::Trikonas,
                "dusthanas" => Place::Dusthanas,
                "moksha" => Place::Moksha,
                "sign" => Place::Sign(jyotish::Rasi(n)),
                _ => Place::Nakshatra(n),
            };
            if let Some(subject) = subject {
                app.library.filter.conditions.push(Condition { subject, place, not, varga, moon });
            }
        }
        app.library.filter_open = true;
        app.library.arrange = true;
    }
    // `NEWASTRO_LIBRARY_QUERY=grandma` searches the Saved charts window.
    if let Ok(q) = std::env::var("NEWASTRO_LIBRARY_QUERY") {
        app.library.query = q;
    }
    // `NEWASTRO_VARGA_DEFAULTS=2:110` makes D2-US what D2 opens.
    if let Ok(v) = std::env::var("NEWASTRO_VARGA_DEFAULTS") {
        for (base, n) in v.split(',').filter_map(|p| {
            let (a, b) = p.split_once(':')?;
            Some((a.parse::<u32>().ok()?, b.parse::<u32>().ok()?))
        }) {
            if let Some(k) = jyotish::varga::VARIANT_BASES.iter().position(|&b| b == base) {
                app.prefs.varga_defaults[k] = n;
            }
        }
    }
    if let Some(v) = std::env::var("NEWASTRO_POPUP_SCALE").ok().and_then(|v| v.parse().ok()) {
        app.prefs.popup_text_scale = v;
    }
}

/// Chart options, open tools and time changes, once the charts are open.
pub(super) fn after_charts(app: &mut NewAstroApp) {
    // Western page: `NEWASTRO_BIWHEEL=1` shows transits in a bi-wheel,
    // `NEWASTRO_HOUSES=K` picks the house system, `NEWASTRO_PHONE_WESTERN`
    // opens the phone's Western screen.
    if let Some(h) = std::env::var("NEWASTRO_HOUSES").ok().and_then(|s| jyotish::western::HouseSystem::from_key(&s)) {
        app.prefs.house_system = h;
    }
    if std::env::var("NEWASTRO_ASTEROIDS").is_ok() {
        app.prefs.western_extras = jyotish::western::Extras { other_node: true, ..jyotish::western::Extras::ALL };
    }
    // `NEWASTRO_PROG_DATE=2026-12-05T11:42:02` (UT) dates the progressions;
    // `NEWASTRO_PROG_DATE_WINDOW` opens their Date window.
    if let (Some((y, mo, d, h)), Some(tab)) = (
        std::env::var("NEWASTRO_PROG_DATE").ok().and_then(|v| {
            let (date, time) = v.split_once('T').unwrap_or((&v, "12:00:00"));
            let d: Vec<i64> = date.split('-').filter_map(|x| x.parse().ok()).collect();
            let t: Vec<f64> = time.split(':').filter_map(|x| x.parse().ok()).collect();
            let hours = t.iter().zip([1.0, 60.0, 3600.0]).map(|(v, k)| v / k).sum::<f64>();
            (d.len() == 3).then(|| (d[0] as i32, d[1] as u32, d[2] as u32, hours))
        }),
        app.tabs.get_mut(app.current),
    ) {
        tab.prog_target = Some(jyotish::time::julday(y, mo, d, h));
    }
    app.prog_date_open = std::env::var("NEWASTRO_PROG_DATE_WINDOW").is_ok();
    // `NEWASTRO_BIWHEEL=sr` puts the solar return around the natal chart
    // (`=prog` the progressions); `NEWASTRO_WESTERN_SR` shows the solar
    // return alone (`NEWASTRO_WESTERN_PROG` the progressions).
    if std::env::var("NEWASTRO_WESTERN_PROG").is_ok() {
        app.bi_wheel_action(western::BiWheelAction::ProgressedAlone);
    }
    match std::env::var("NEWASTRO_BIWHEEL").as_deref() {
        Ok("sr") => app.bi_wheel_action(western::BiWheelAction::SolarReturn),
        Ok("prog") => app.bi_wheel_action(western::BiWheelAction::Progressed),
        Ok(_) => app.bi_wheel_action(western::BiWheelAction::Transits),
        Err(_) => {}
    }
    // `NEWASTRO_TIME_OUTER` makes time changes move the outer chart.
    if let (true, Some(tab)) = (std::env::var("NEWASTRO_TIME_OUTER").is_ok(), app.tabs.get_mut(app.current)) {
        tab.western_time_outer = true;
    }
    if std::env::var("NEWASTRO_WESTERN_SR").is_ok() {
        app.bi_wheel_action(western::BiWheelAction::SolarReturnAlone);
    }
    app.phone.western = std::env::var("NEWASTRO_PHONE_WESTERN").is_ok();
    app.aspects_open = std::env::var("NEWASTRO_ASPECTS_WINDOW").is_ok();
    app.settings_open = std::env::var("NEWASTRO_SETTINGS_WINDOW").is_ok();
    app.info_open = std::env::var("NEWASTRO_INFO_TABLE").is_ok();
    // `NEWASTRO_PRINT` opens File ▸ Print (`=all`: every page ticked).
    app.print.open = std::env::var("NEWASTRO_PRINT").is_ok();
    if std::env::var("NEWASTRO_PRINT").is_ok_and(|v| v == "all") {
        app.print.tick_all();
    }
    app.phone.western_grid = std::env::var("NEWASTRO_PHONE_WESTERN_GRID").is_ok();
    if let Some(z) = std::env::var("NEWASTRO_WHEEL_ZOOM").ok().and_then(|v| v.parse().ok()) {
        app.phone.wheel_zoom = z;
    }
    // `NEWASTRO_WESTERN_FOCUS=Mars` (or `outer:Mars` in a bi-wheel) highlights its aspects.
    if let Ok(v) = std::env::var("NEWASTRO_WESTERN_FOCUS") {
        let (inner, name) = v.strip_prefix("outer:").map_or((true, v.as_str()), |n| (false, n));
        let point = jyotish::western::Point::ALL.into_iter().find(|p| p.name().eq_ignore_ascii_case(name));
        if let (Some(p), Some(tab)) = (point, app.tabs.get_mut(app.current)) {
            tab.western_focus = Some((p, inner));
        }
    }
    // `NEWASTRO_SLOT_VARGA=1:106` shows D-106 (D3-Iyer) in chart slot 1.
    if let Some((slot, n)) = std::env::var("NEWASTRO_SLOT_VARGA").ok().and_then(|v| {
        let (s, n) = v.split_once(':')?;
        Some((s.parse::<usize>().ok()?, n.parse::<u32>().ok()?))
    }) {
        for tab in &mut app.tabs {
            if let Some(o) = tab.slots.get_mut(slot) {
                o.varga = n;
            }
        }
    }
    // `NEWASTRO_CHALIT=O` shows chart slot 0 as a bhava chalit (house system key).
    if let Some(h) = std::env::var("NEWASTRO_CHALIT").ok().and_then(|k| jyotish::western::HouseSystem::from_key(&k)) {
        for tab in &mut app.tabs {
            if let Some(o) = tab.slots.get_mut(0) {
                o.chalit = true;
                o.chalit_houses = h;
            }
        }
    }
    if let Ok(a) = std::env::var("NEWASTRO_ASPECT") {
        // "Ma" for a planet's aspects, "sign:Ta" for a sign's, "argala:Ge" for argala on a sign.
        let rasi = |s: &str| jyotish::Rasi::ALL.into_iter().find(|r| r.abbr() == s);
        let h = if let Some(sign) = a.strip_prefix("sign:") {
            rasi(sign).map(Highlight::SignAspects)
        } else if let Some(sign) = a.strip_prefix("argala:") {
            rasi(sign).map(Highlight::Argala)
        } else if let Some(sign) = a.strip_prefix("received:") {
            rasi(sign).map(Highlight::ReceivedAspects)
        } else {
            Planet::ALL.into_iter().find(|p| p.abbr() == a).map(Highlight::PlanetAspects)
        };
        for tab in &mut app.tabs {
            for s in &mut tab.slots {
                s.highlight = h;
            }
        }
    }
    if let Ok(d) = std::env::var("NEWASTRO_DASA") {
        let choice = match d.as_str() {
            "ashtottari" => Some(DasaChoice::Ashtottari),
            "tithi" => Some(DasaChoice::TithiAshtottari),
            "yogini" => Some(DasaChoice::Yogini),
            "chara" => Some(DasaChoice::CharaKnRao),
            "mandooka" => Some(DasaChoice::MANDOOKA),
            "kalachakra" => Some(DasaChoice::Kalachakra),
            // "rasi:Sudasa" etc. (names as in the menu).
            d if d.starts_with("jaimini:") => jyotish::dasa::jaimini::Kind::ALL
                .into_iter()
                .find(|k| k.name().eq_ignore_ascii_case(&d[8..]))
                .map(DasaChoice::Jaimini),
            d if d.starts_with("rasi:") => {
                DasaChoice::OTHER.into_iter().find(|c| c.title().eq_ignore_ascii_case(&d[5..]))
            }
            d => Conditional::ALL.into_iter().find(|c| c.name().eq_ignore_ascii_case(d)).map(DasaChoice::Conditional),
        };
        for tab in &mut app.tabs {
            if let Some(c) = choice {
                tab.dasa[0].choice = c;
            }
        }
    }
    if std::env::var("NEWASTRO_PHONE_OPEN").is_ok() {
        for tab in &mut app.tabs {
            let now = jyotish::time::now_jd_ut();
            let sys = tab.dasa[PHONE_DASA].system(&tab.doc.chart, crate::dasa_view::Annual::Natal);
            if let Some(md) = sys.running(now, 1).pop() {
                tab.dasa[PHONE_DASA].expanded.push(md.path);
            }
        }
    }
    if std::env::var("NEWASTRO_CENTER").is_ok() {
        for tab in &mut app.tabs {
            for s in &mut tab.slots {
                s.show_birth_data = true;
                s.show_karakas = true;
                s.show_hora_lord = true;
                s.show_other_node = true;
            }
        }
    }
    // `NEWASTRO_COMPRESS=4` compresses every tab's dasas into 4 years.
    if let Some(y) = std::env::var("NEWASTRO_COMPRESS").ok().and_then(|v| v.parse().ok()) {
        for tab in &mut app.tabs {
            tab.doc.compress_years = Some(y);
        }
        app.compression.show(Some(y));
    }
    // Ages on every dasa panel.
    if std::env::var("NEWASTRO_AGE").is_ok() {
        for tab in &mut app.tabs {
            for d in &mut tab.dasa {
                d.age = true;
            }
        }
    }
    // Yogi marks and dagdha rashis on every chart.
    if std::env::var("NEWASTRO_YOGI").is_ok() {
        for tab in &mut app.tabs {
            for s in &mut tab.slots {
                s.show_yogi = true;
                s.show_dagdha = true;
            }
        }
    }
    // `NEWASTRO_SPECIALS` shows the special lagnas and upagrahas in every chart panel.
    if std::env::var("NEWASTRO_SPECIALS").is_ok() {
        for s in app.tabs.iter_mut().flat_map(|t| &mut t.slots) {
            (s.show_special_lagnas, s.show_upagrahas) = (true, true);
        }
    }
    // `NEWASTRO_VARNADAS` shows the varnadas in every chart panel (`=arudhas`:
    // the arudhas too).
    if std::env::var("NEWASTRO_VARNADAS").is_ok() {
        for tab in &mut app.tabs {
            for s in &mut tab.slots {
                s.show_varnadas = true;
                s.show_arudhas |= std::env::var("NEWASTRO_VARNADAS").is_ok_and(|v| v == "arudhas");
            }
        }
    }
    if let Ok(r) = std::env::var("NEWASTRO_ROTATE") {
        // A planet ("Ma") or a sign ("Sc").
        let p = Planet::ALL.into_iter().find(|p| p.abbr() == r).map(crate::chart_view::Rotation::Planet);
        let rot =
            p.or_else(|| jyotish::Rasi::ALL.into_iter().find(|s| s.abbr() == r).map(crate::chart_view::Rotation::Sign));
        for tab in &mut app.tabs {
            for s in &mut tab.slots {
                s.rotate_to = rot;
            }
        }
    }
    if let Ok(t) = std::env::var("NEWASTRO_TOOLS") {
        app.av_tool.open = t.split(',').any(|x| x == "av");
        app.shadbala_tool.open = t.contains("sb");
        app.vimsopaka_tool.open = t.contains("vb");
        app.bhavabala_tool.open = t.contains("bhava");
        app.panchanga.open = t.contains("pan");
        app.shortcuts_open = t.contains("keys");
        app.time_tool.open = t.contains("time");
        app.settings_open = t.contains("settings");
        app.about_open = t.contains("about");
        // "dasaopt" opens the first dasa panel's Option window, the dasa
        // started from the Sun's Kshema star in D-9.
        if t.split(',').any(|x| x == "dasaopt") {
            for tab in &mut app.tabs {
                tab.dasa[0].start = jyotish::dasa::NakStart {
                    body: jyotish::chart::Body::Planet(Planet::Sun),
                    varga: 9,
                    star: jyotish::dasa::Star::Kshema,
                };
            }
            app.dasa_options.show(0);
        }
        // "info:Me" or "info:Me:9" opens Planet Info for a planet (and varga).
        if let Some(rest) = t.split(',').find_map(|x| x.strip_prefix("info:")) {
            let mut it = rest.split(':');
            if let Some(p) = it.next().and_then(|a| Planet::ALL.into_iter().find(|p| p.abbr() == a)) {
                let n = it.next().and_then(|n| n.parse().ok()).unwrap_or(1);
                app.planet_info.show(p, n, crate::planet_info::Source::Natal);
            }
        }
        // "lagna" or "lagna:9" opens Lagna Info (in a varga).
        if let Some(rest) = t.split(',').find_map(|x| x.strip_prefix("lagna")) {
            let n = rest.strip_prefix(':').and_then(|n| n.parse().ok()).unwrap_or(1);
            app.lagna_info.show(n, crate::planet_info::Source::Natal);
        }
        // "desc:place:Ge", "desc:lord:Ta", "desc:planet:Ma" or "desc:lagna"
        // opens a description window (D-1); "desc:place:Ge:house" on its
        // house page.
        if let Some(rest) = t.split(',').find_map(|x| x.strip_prefix("desc:")) {
            use crate::descriptions::Subject;
            let mut it = rest.split(':');
            let (kind, arg) = (it.next().unwrap_or(""), it.next().unwrap_or(""));
            let sign = jyotish::Rasi::ALL.into_iter().find(|r| r.abbr() == arg);
            let subject = match (kind, sign) {
                ("place", Some(r)) => Some(Subject::Place(r)),
                ("lord", Some(r)) => Some(Subject::Lordship(r)),
                ("planet", _) => Planet::ALL.into_iter().find(|p| p.abbr() == arg).map(Subject::Planet),
                ("lagna", _) => Some(Subject::Lagna),
                _ => None,
            };
            if let Some(s) = subject {
                app.descriptions.show(s, 1, crate::planet_info::Source::Natal, None);
                app.descriptions.place.page = usize::from(it.next() == Some("house"));
            }
        }
        // "nakdesc:Mo" or "nakdesc:As" opens the Nakshatra Description of a
        // planet or the lagna.
        if let Some(a) = t.split(',').find_map(|x| x.strip_prefix("nakdesc:")) {
            let body = if a == "As" {
                Some(jyotish::chart::Body::Lagna)
            } else {
                Planet::ALL.into_iter().find(|p| p.abbr() == a).map(jyotish::chart::Body::Planet)
            };
            if let Some(b) = body {
                app.nakshatra_desc.show(b, 1, crate::planet_info::Source::Natal);
            }
        }
        // "naks" or "naks:As" opens the Nakshatra Table (from the lagna or a planet).
        if let Some(rest) = t.split(',').find_map(|x| x.strip_prefix("naks")) {
            app.nakshatra_table.open = true;
            if let Some(a) = rest.strip_prefix(':') {
                if a == "As" {
                    app.nakshatra_table.from = jyotish::chart::Body::Lagna;
                } else if let Some(p) = Planet::ALL.into_iter().find(|p| p.abbr() == a) {
                    app.nakshatra_table.from = jyotish::chart::Body::Planet(p);
                }
            }
        }
        // `NEWASTRO_TOOLS_CHART=tp` or `varsha` shows the annual chart in
        // Ashtakavarga, Shadbala, Bhava Bala, Vimsopaka and Yogas.
        let source = match std::env::var("NEWASTRO_TOOLS_CHART").as_deref() {
            Ok("tp") => crate::planet_info::Source::Tp,
            Ok("varsha") => crate::planet_info::Source::Varsha,
            _ => crate::planet_info::Source::Natal,
        };
        for picker in [
            &mut app.av_tool.chart,
            &mut app.shadbala_tool.chart,
            &mut app.bhavabala_tool.chart,
            &mut app.vimsopaka_tool.chart,
            &mut app.yogas.chart,
        ] {
            picker.source = source;
        }
        // "yogas" or "yogas:9" opens Yogas (for a varga).
        if let Some(rest) = t.split(',').find_map(|x| x.strip_prefix("yogas")) {
            app.yogas.open = true;
            if let Some(n) = rest.strip_prefix(':').and_then(|n| n.parse().ok()) {
                app.yogas.varga = n;
            }
        }
        // "upagrahas", "upagrahas:9" or "upagrahas:9:tp" / ":varsha" opens Upagrahas.
        if let Some(rest) = t.split(',').find_map(|x| x.strip_prefix("upagrahas")) {
            app.upagrahas.open = true;
            let mut parts = rest.split(':').skip(1);
            if let Some(n) = parts.next().and_then(|n| n.parse().ok()) {
                app.upagrahas.varga = n;
            }
            app.upagrahas.chart.source = match parts.next() {
                Some("tp") => crate::planet_info::Source::Tp,
                Some("varsha") => crate::planet_info::Source::Varsha,
                _ => crate::planet_info::Source::Natal,
            };
        }
        // "varnadas" or "varnadas:9" opens Varnadas.
        if let Some(rest) = t.split(',').find_map(|x| x.strip_prefix("varnadas")) {
            app.varnadas.open = true;
            if let Some(n) = rest.strip_prefix(':').and_then(|n| n.parse().ok()) {
                app.varnadas.varga = n;
            }
        }
        // "notes" opens File ▸ Notes.
        if t.split(',').any(|x| x == "notes") {
            app.notes_open = true;
        }
        // "avasthas" opens Avasthas.
        if t.split(',').any(|x| x == "avasthas") {
            app.avasthas.open = true;
        }
        // "deities", "deities:60" or "deities:60:tp" / ":varsha" opens Chart Deities.
        if let Some(rest) = t.split(',').find_map(|x| x.strip_prefix("deities")) {
            app.deities.open = true;
            let mut parts = rest.split(':').skip(1);
            if let Some(n) = parts.next().and_then(|n| n.parse().ok()) {
                app.deities.varga = n;
            }
            app.deities.chart.source = match parts.next() {
                Some("tp") => crate::planet_info::Source::Tp,
                Some("varsha") => crate::planet_info::Source::Varsha,
                _ => crate::planet_info::Source::Natal,
            };
        }
        // "sahams" (natal) or "sahams:2026" (Varshaphala of that year).
        if let Some(rest) = t.split(',').find_map(|x| x.strip_prefix("sahams")) {
            app.sahams.open = true;
            if let Some(y) = rest.strip_prefix(':').and_then(|y| y.parse().ok()) {
                app.sahams.varsha = true;
                app.sahams.year = Some(y);
            }
        }
        // "sc:Ma" or "sc:Ma:9" opens Sign Change for a planet (and varga).
        if let Some(rest) = t.split(',').find_map(|x| x.strip_prefix("sc:")) {
            let mut it = rest.split(':');
            let subject = it.next().and_then(|a| match a {
                "NN" => Some(Subject::OtherNode),
                a => Planet::ALL.into_iter().find(|p| p.abbr() == a).map(Subject::Planet),
            });
            if let Some(subject) = subject {
                app.sign_change.show(subject, it.next().and_then(|n| n.parse().ok()).unwrap_or(1));
            }
        }
        // "pr:Ma" opens Planet Return for a planet.
        if let Some(a) = t.split(',').find_map(|x| x.strip_prefix("pr:")) {
            if a == "NN" {
                app.planet_return.show(Subject::OtherNode);
            } else if let Some(p) = Planet::ALL.into_iter().find(|p| p.abbr() == a) {
                app.planet_return.show(Subject::Planet(p));
            }
        }
        if t.contains("prompt") {
            app.pending_close = Some(CloseRequest::App);
        }
    }
    if let Ok(spec) = std::env::var("NEWASTRO_SHIFT") {
        // e.g. "Hour:2" or "Minute:-10"
        if let Some((u, n)) = spec.split_once(':') {
            let unit = TimeUnit::ALL.into_iter().find(|x| x.name() == u);
            if let (Some(unit), Ok(n)) = (unit, n.parse::<i64>()) {
                app.shift_time(unit, n);
            }
        }
        if let Ok(u) = std::env::var("NEWASTRO_SHORTCUT") {
            if let Some(unit) = TimeUnit::ALL.into_iter().find(|x| x.name() == u) {
                app.time_tool.shortcut = unit;
            }
        }
    }
    // NEWASTRO_TOOLS "edit" opens Edit chart on the first chart.
    if std::env::var("NEWASTRO_TOOLS").is_ok_and(|t| t.split(',').any(|x| x == "edit")) {
        app.new_chart_form(true);
    }
    // `NEWASTRO_CLIP_FILE=x.txt`: New (clipboard) with a file's text, as if pasted.
    if let Ok(path) = std::env::var("NEWASTRO_CLIP_FILE") {
        app.new_chart_from_text(&std::fs::read_to_string(path).unwrap_or_default());
    }
    if let Ok(q) = std::env::var("NEWASTRO_CITY") {
        app.new_chart_form(false);
        if let Some(f) = &mut app.form {
            f.type_city(&q);
        }
    }
    if std::env::var("NEWASTRO_TOOLS").is_ok_and(|t| t.contains("transits")) {
        app.transit_tool.open = true;
        app.transit_tool.sel.eclipse = true;
        app.transit_tool.sel.lunations = true;
        app.transit_tool.sel.retro_direct = true;
        app.transit_tool.sel.stationary = true;
        for p in [Planet::Mercury, Planet::Venus, Planet::Mars] {
            app.transit_tool.sel.transiting[p.idx()] = true;
        }
        // "transits:chiron": Chiron too, with its aspects.
        if std::env::var("NEWASTRO_TOOLS").is_ok_and(|t| t.contains("transits:chiron")) {
            app.transit_tool.sel.tick_chiron();
        }
        app.transit_tool.autorun = true;
    }
}

/// `NEWASTRO_LANG_THEN=pt-BR` switches the language after a few frames, to look
/// for texts that keep the old one.
pub(super) fn switch_language(app: &mut NewAstroApp, ctx: &egui::Context) {
    if ctx.cumulative_pass_nr() == 8 {
        if let Ok(code) = std::env::var("NEWASTRO_LANG_THEN") {
            app.prefs.language = code;
        }
    }
}

/// Save a PNG of the window to `$NEWASTRO_SCREENSHOT` after a few frames, then quit.
pub(super) fn screenshot(ctx: &egui::Context) {
    let Ok(path) = std::env::var("NEWASTRO_SCREENSHOT") else { return };
    // `NEWASTRO_ZOOM=2.2` makes the window narrower in points (e.g. phone-like).
    if let Some(z) = std::env::var("NEWASTRO_ZOOM").ok().and_then(|v| v.parse::<f32>().ok()) {
        if ctx.cumulative_pass_nr() == 0 {
            ctx.set_zoom_factor(z);
        }
    }
    ctx.request_repaint();
    let shot_pass = std::env::var("NEWASTRO_SHOT_PASS").ok().and_then(|v| v.parse().ok()).unwrap_or(10);
    if ctx.cumulative_pass_nr() == shot_pass {
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
    }
    let image = ctx.input(|i| {
        i.raw.events.iter().find_map(|e| match e {
            egui::Event::Screenshot { image, .. } => Some(image.clone()),
            _ => None,
        })
    });
    if let Some(img) = image {
        let [w, h] = img.size;
        let bytes: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
        if let Some(buf) = image::RgbaImage::from_raw(w as u32, h as u32, bytes) {
            let _ = buf.save(&path);
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

/// Development aid: `NEWASTRO_POINTER=click:300,120;hover:340,160;key:ArrowDown;alt:O`
/// moves the pointer (and clicks) or presses a key (with Alt) at frames
/// 3, 8, 13… to open menus.
pub(super) fn input(raw: &mut egui::RawInput) {
    // `NEWASTRO_ALT` holds Alt down (the menus' underlined letters).
    if std::env::var("NEWASTRO_ALT").is_ok() {
        raw.events.push(egui::Event::ModifiersChanged(egui::Modifiers::ALT));
    }
    let Ok(spec) = std::env::var("NEWASTRO_POINTER") else { return };
    static FRAME: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let pass = FRAME.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if pass < 3 || !(pass - 3).is_multiple_of(5) {
        return;
    }
    let Some(step) = spec.split(';').nth(((pass - 3) / 5) as usize) else { return };
    let (kind, at) = step.split_once(':').unwrap_or(("hover", step));
    if kind == "key" || kind == "alt" {
        let Some(key) = egui::Key::from_name(at) else { return };
        let modifiers = if kind == "alt" { egui::Modifiers::ALT } else { egui::Modifiers::NONE };
        for pressed in [true, false] {
            raw.events.push(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
        }
        return;
    }
    let Some((x, y)) = at.split_once(',') else { return };
    let pos = egui::pos2(x.parse().unwrap_or(0.0), y.parse().unwrap_or(0.0));
    raw.events.push(egui::Event::PointerMoved(pos));
    if kind == "click" || kind == "rclick" {
        let button = if kind == "rclick" { egui::PointerButton::Secondary } else { egui::PointerButton::Primary };
        for pressed in [true, false] {
            raw.events.push(egui::Event::PointerButton { pos, button, pressed, modifiers: egui::Modifiers::NONE });
        }
    }
}
