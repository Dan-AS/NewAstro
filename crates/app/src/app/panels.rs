//! The panels of the main window: charts, dasa lists and the table, their
//! menus, and how a page lays them out.

use super::*;
use crate::i18n::tr;

impl NewAstroApp {
    pub(super) fn chart_panel(&mut self, ui: &mut egui::Ui, rect: Rect, slot: usize) {
        let mut copy = false;
        // "Next / Previous Ascendant": (varga, forward).
        let mut lagna_step: Option<(u32, bool, Option<Source>)> = None;
        // Development aid: `NEWASTRO_COPY=<slot>` copies that chart at startup.
        #[cfg(feature = "screenshot")]
        if ui.ctx().cumulative_pass_nr() == 4
            && std::env::var("NEWASTRO_COPY").ok().and_then(|v| v.parse::<usize>().ok()) == Some(slot)
        {
            copy = true;
        }
        let capturing = self.capturing;
        let karakas8 = self.prefs.karakas8;
        let layout = self.prefs.chart_layout;
        let sign_change = &mut self.sign_change;
        let planet_return = &mut self.planet_return;
        let planet_info = &mut self.planet_info;
        let lagna_info = &mut self.lagna_info;
        let upagrahas = &mut self.upagrahas;
        let varnadas = &mut self.varnadas;
        let descriptions = &mut self.descriptions;
        let nakshatra_desc = &mut self.nakshatra_desc;
        let yogas_tool = &mut self.yogas;
        let Some(tab) = self.tabs.get_mut(self.current) else { return };
        let opts = tab.slots[slot];
        let (tp_year, varsha_year) = (tab.doc.tp_year, tab.doc.varsha_year);
        // A TP or Varshaphala chart panel draws the tab's annual chart (natal
        // if it cannot be found); a Varshaphala chart also shows the muntha.
        let shown = tab.doc.refresh(opts.source());
        let (use_tp, use_varsha) = (shown == Source::Tp, shown == Source::Varsha);
        let muntha = use_varsha.then(|| tab.doc.muntha());
        let mut title = varga_label(opts.varga);
        if opts.shows_chalit() {
            let houses = jyotish::western::chalit(&tab.doc.of(shown).chart, opts.chalit_houses).system;
            title = format!("Bhava Chalit ({})", tr(houses.name()));
        }
        if shown != Source::Natal {
            title = format!("{title} · {}", tab.doc.source_note(shown));
        }
        let doc = tab.doc.of_mut(shown);
        if let Some(rot) = opts.rotate_to {
            title = format!("{title} - {}", rot.name(&doc.chart, opts.varga));
        }
        if opts.varga > 1 {
            let (a, b) = doc.window(opts.varga);
            let off = doc.chart.birth.utc_offset();
            title = format!(
                "{title}  ({}  {} )",
                DateTime::from_jd_ut(a, off).fmt_hms(),
                DateTime::from_jd_ut(b, off).fmt_hms()
            );
        }
        let resp = widgets::panel(ui, rect, &format!("chart{slot}"), &title, &[]);
        let center: Vec<String> = if opts.show_birth_data && layout == chart_view::Layout::South {
            let name = if use_tp {
                format!("{} – TP {tp_year}", doc.display_name())
            } else if use_varsha {
                format!("{} – Varsha {varsha_year}", doc.display_name())
            } else {
                doc.display_name()
            };
            chart_center(doc, name)
        } else {
            Vec::new()
        };
        let karakas = if karakas8 { &doc.karakas8 } else { &doc.karakas7 };
        let hits = chart_view::draw(ui, resp.body, &doc.chart, &opts, karakas, &center, layout, muntha);
        let body_resp = ui.interact(resp.body, ui.id().with(("chartbody", slot)), egui::Sense::click());
        let pointer = body_resp.hover_pos();
        let hovered = pointer.and_then(|pos| hits.iter().find(|(r, _)| r.expand(3.0).contains(pos)).map(|h| h.1));
        if body_resp.secondary_clicked() {
            tab.menu_target[slot] = hovered;
        }
        if body_resp.double_clicked() {
            tab.slots[slot].highlight = None;
        }
        let body_resp = if capturing {
            body_resp
        } else if hovered.is_some() {
            body_resp.on_hover_cursor(egui::CursorIcon::ContextMenu)
        } else if opts.highlight.is_some() {
            body_resp.on_hover_text(tr("Double-click to clear the aspect highlight"))
        } else {
            body_resp.on_hover_text(tr(varga::varga_signification(opts.varga)))
        };
        let target = tab.menu_target[slot];
        let n = opts.varga;
        let sign_of = |b: Body| doc.chart.varga_rasi(b, n);
        let slot_opts = &mut tab.slots[slot];
        use crate::descriptions::Subject as Described;
        egui::Popup::context_menu(&body_resp).show(|ui| {
            crate::theme::menu(ui, |ui| {
                ui.set_min_width(220.0);
                // i18n: translated where shown.
                const PLANET_TIP: &str = "Highlights the signs this planet aspects (graha drishti)";
                // i18n: translated where shown.
                const SIGN_TIP: &str = "Highlights the signs this sign aspects (rashi drishti)";
                // i18n: translated where shown.
                const RECEIVED_TIP: &str = "Highlights planet aspects received";
                // i18n: translated where shown.
                const ARGALA_TIP: &str = "Blue: argala signs (2nd, 4th, 11th; 5th secondary). \
                Red: virodhaargala signs (12th, 10th, 3rd, 9th)";
                match target {
                    Some(Target::Body(Body::Planet(p))) => {
                        let r = sign_of(Body::Planet(p));
                        ui.label(
                            egui::RichText::new(trf!("{planet} in {sign}", planet = tr(p.name()), sign = tr(r.name())))
                                .strong()
                                .color(theme::planet_color(p)),
                        );
                        ui.separator();
                        let item = ui.button(tr("Planet Info")).on_hover_text(trf!("{planet} in this chart ({chart}): sign, nakshatra, dignity, strengths and significations", planet = tr(p.name()), chart = varga::short_name(n)));
                        if item.clicked() {
                            planet_info.show(p, n, slot_opts.source());
                            ui.close();
                        }
                        let described = crate::descriptions::has_planet(p);
                        let tip = if described {
                            trf!("Results of {planet} in its house and sign", planet = tr(p.name()))
                        } else {
                            trf!("No descriptions for {planet}", planet = tr(p.name()))
                        };
                        if ui.add_enabled(described, egui::Button::new(tr("Descriptions"))).on_hover_text(tip).clicked() {
                            descriptions.show(Described::Planet(p), n, slot_opts.source(), slot_opts.rotate_to);
                            ui.close();
                        }
                        let tip = trf!("{planet}'s nakshatra in this chart ({chart}): attributes and meaning", planet = tr(p.name()), chart = varga::short_name(n));
                        if ui.button("Nakshatra").on_hover_text(tip).clicked() {
                            nakshatra_desc.show(Body::Planet(p), n, slot_opts.source());
                            ui.close();
                        }
                        let has_drishti = !p.drishti_houses().is_empty();
                        let tip =
                            if has_drishti { tr(PLANET_TIP) } else { tr("Uranus, Neptune and Pluto have no graha drishti") };
                        highlight_item(ui, slot_opts, Highlight::PlanetAspects(p), tr("Planet Aspects"), has_drishti, tip);
                        let label = trf!("Sign Aspects ({sign})", sign = tr(r.name()));
                        highlight_item(ui, slot_opts, Highlight::SignAspects(r), &label, true, tr(SIGN_TIP));
                        let h = Highlight::ReceivedAspects(r);
                        highlight_item(ui, slot_opts, h, tr("Received Aspects"), true, tr(RECEIVED_TIP));
                        highlight_item(ui, slot_opts, Highlight::Argala(r), "Argala", true, tr(ARGALA_TIP));
                        ui.separator();
                        let item = ui.button(tr("Sign Change")).on_hover_text(trf!("When {planet} entered {sign} and when it leaves", planet = tr(p.name()), sign = tr(r.name())));
                        if item.clicked() {
                            sign_change.show(Subject::Planet(p), n);
                            ui.close();
                        }
                        let item = ui.button(tr("Planet Return")).on_hover_text(trf!("{planet} returns", planet = tr(p.name())));
                        if item.clicked() {
                            planet_return.show(Subject::Planet(p));
                            ui.close();
                        }
                        let rot = crate::chart_view::Rotation::Planet(p);
                        let rotated = slot_opts.rotate_to == Some(rot);
                        let item = ui
                            .add(egui::Button::selectable(rotated, trf!("Rotate Chart to {planet}", planet = tr(p.name()))))
                            .on_hover_text(tr("Count houses from this planet"));
                        if item.clicked() {
                            slot_opts.rotate_to = if rotated { None } else { Some(rot) };
                            ui.close();
                        }
                    }
                    Some(Target::OtherNode(node)) => {
                        let s = jyotish::Settings { node, ..doc.chart.settings };
                        let lon = s.planet(doc.chart.jd_ut, Planet::Rahu).map(|pos| pos.longitude);
                        let header = match lon {
                            Ok(lon) => trf!("{node} in {sign}", node = crate::chart_view::node_title(node), sign = tr(varga::varga_rasi(lon, n).name())),
                            Err(_) => crate::chart_view::node_title(node).to_string(),
                        };
                        ui.label(egui::RichText::new(header).strong().color(theme::planet_color(Planet::Rahu)));
                        ui.separator();
                        let item = ui.button(tr("Sign Change")).on_hover_text(trf!("When the {node} entered its sign and when it leaves", node = crate::chart_view::node_lower(node)));
                        if item.clicked() {
                            sign_change.show(Subject::OtherNode, n);
                            ui.close();
                        }
                        let item = ui.button(tr("Planet Return")).on_hover_text(trf!("When the {node} last returned to its natal degree and when it next will", node = crate::chart_view::node_lower(node)));
                        if item.clicked() {
                            planet_return.show(Subject::OtherNode);
                            ui.close();
                        }
                    }
                    Some(Target::Body(Body::Lagna)) => {
                        let r = sign_of(Body::Lagna);
                        ui.label(egui::RichText::new(trf!("Lagna in {sign}", sign = tr(r.name()))).strong());
                        ui.separator();
                        // Moves the chart's time (like Time Change); on a TP or Varshaphala
                        // chart, the birth time that moves that chart's lagna.
                        let annual = Some(slot_opts.source()).filter(|s| *s != Source::Natal);
                        for (forward, label, tip) in [
                            (true, tr("Next Ascendant"), tr("Move the time to when the next sign rises")),
                            (false, tr("Previous Ascendant"), tr("Move the time back to when the previous sign rose")),
                        ] {
                            let whose = if annual.is_some() { tr("; the birth time changes to fit") } else { "" };
                            let tip = trf!("{tip} in this chart ({chart}){whose}; not saved until you save ({keys} undoes)", tip = tip, chart = varga::short_name(n), whose = whose, keys = super::keys("Ctrl+Z"));
                            if ui.button(label).on_hover_text(tip).clicked() {
                                lagna_step = Some((n, forward, annual));
                                ui.close();
                            }
                        }
                        ui.separator();
                        let item = ui.button(tr("Lagna Info")).on_hover_text(trf!("The lagna in this chart ({chart}): sign, nakshatra, its ruler's strengths and the special lagnas", chart = varga::short_name(n)));
                        if item.clicked() {
                            lagna_info.show(n, slot_opts.source());
                            ui.close();
                        }
                        let tip = trf!("The ascendant in {sign} keywords", sign = tr(r.name()));
                        if ui.button(tr("Descriptions")).on_hover_text(tip).clicked() {
                            descriptions.show(Described::Lagna, n, slot_opts.source(), slot_opts.rotate_to);
                            ui.close();
                        }
                        let tip = trf!("The ascendant's nakshatra in this chart ({chart}): attributes and meaning", chart = varga::short_name(n));
                        if ui.button("Nakshatra").on_hover_text(tip).clicked() {
                            nakshatra_desc.show(Body::Lagna, n, slot_opts.source());
                            ui.close();
                        }
                        let label = trf!("Sign Aspects ({sign})", sign = tr(r.name()));
                        highlight_item(ui, slot_opts, Highlight::SignAspects(r), &label, true, tr(SIGN_TIP));
                        let h = Highlight::ReceivedAspects(r);
                        highlight_item(ui, slot_opts, h, tr("Received Aspects"), true, tr(RECEIVED_TIP));
                        highlight_item(ui, slot_opts, Highlight::Argala(r), "Argala", true, tr(ARGALA_TIP));
                    }
                    Some(Target::House(r)) => {
                        let first = slot_opts.rotate_to.map_or(sign_of(Body::Lagna), |rot| rot.first(&doc.chart, n));
                        let house = chart_view::house_ordinal(first.count_to(r));
                        ui.label(egui::RichText::new(trf!("{house} house ({sign})", house = house, sign = tr(r.name()))).strong());
                        ui.separator();
                        let tip = tr("Keywords of this house, and of its sign");
                        if ui.button(tr("House Description")).on_hover_text(tip).clicked() {
                            descriptions.show(Described::Place(r), n, slot_opts.source(), slot_opts.rotate_to);
                            ui.close();
                        }
                        let tip = tr("Where this house's lord is and results");
                        if ui.button(tr("Lordship")).on_hover_text(tip).clicked() {
                            descriptions.show(Described::Lordship(r), n, slot_opts.source(), slot_opts.rotate_to);
                            ui.close();
                        }
                        ui.separator();
                        highlight_item(ui, slot_opts, Highlight::SignAspects(r), tr("Sign Aspects"), true, tr(SIGN_TIP));
                        let h = Highlight::ReceivedAspects(r);
                        highlight_item(ui, slot_opts, h, tr("Received Aspects"), true, tr(RECEIVED_TIP));
                        highlight_item(ui, slot_opts, Highlight::Argala(r), "Argala", true, tr(ARGALA_TIP));
                        ui.separator();
                        rotate_house_item(ui, slot_opts, r, sign_of(Body::Lagna));
                    }
                    Some(Target::Sign(r)) => {
                        ui.label(egui::RichText::new(format!("{} {}", r.glyph(), tr(r.name()))).strong());
                        ui.separator();
                        // Sign and House Description open the same window.
                        if ui
                            .button(tr("Sign Description"))
                            .on_hover_text(tr("Keywords of this sign, and of the house it is"))
                            .clicked()
                        {
                            descriptions.show(Described::Place(r), n, slot_opts.source(), slot_opts.rotate_to);
                            ui.close();
                        }
                        let tip = tr("Where this house's lord is and results");
                        if ui.button(tr("Lordship")).on_hover_text(tip).clicked() {
                            descriptions.show(Described::Lordship(r), n, slot_opts.source(), slot_opts.rotate_to);
                            ui.close();
                        }
                        ui.separator();
                        highlight_item(ui, slot_opts, Highlight::SignAspects(r), tr("Sign Aspects"), true, tr(SIGN_TIP));
                        let h = Highlight::ReceivedAspects(r);
                        highlight_item(ui, slot_opts, h, tr("Received Aspects"), true, tr(RECEIVED_TIP));
                        highlight_item(ui, slot_opts, Highlight::Argala(r), "Argala", true, tr(ARGALA_TIP));
                        // A North Indian chart has no house numbers: its sign numbers
                        // stand in for them here.
                        if layout == crate::chart_view::Layout::North {
                            ui.separator();
                            rotate_house_item(ui, slot_opts, r, sign_of(Body::Lagna));
                        }
                    }
                    Some(Target::Special(sp)) => {
                        let header = match jyotish::special::varga_longitude(&doc.chart, sp, n) {
                            Some(lon) => trf!("{planet} in {sign}", planet = sp.name(), sign = tr(jyotish::Rasi::of(lon).name())),
                            None => sp.name().to_string(),
                        };
                        ui.label(egui::RichText::new(header).strong().color(theme::pal().special));
                        ui.separator();
                        if jyotish::special::SpecialPoint::LAGNAS.contains(&sp) {
                            let tip = trf!("The lagna in this chart ({chart}): sign, nakshatra, its ruler's strengths and the special lagnas", chart = varga::short_name(n));
                            if ui.button("Lagnas").on_hover_text(tip).clicked() {
                                lagna_info.show(n, slot_opts.source());
                                ui.close();
                            }
                        } else {
                            let tip = trf!("The upagrahas in this chart ({chart}): position, nakshatra and house", chart = varga::short_name(n));
                            if ui.button("Upagrahas").on_hover_text(tip).clicked() {
                                upagrahas.show(n, slot_opts.source());
                                ui.close();
                            }
                        }
                    }
                    Some(Target::Varnada) => {
                        ui.label(egui::RichText::new("Varnadas").strong().color(theme::pal().special));
                        ui.separator();
                        let tip = trf!("The varnadas of the twelve houses in this chart ({chart}) and the hora lagna", chart = varga::short_name(n));
                        if ui.button("Varnadas").on_hover_text(tip).clicked() {
                            varnadas.show(n, slot_opts.source());
                            ui.close();
                        }
                    }
                    None => {
                        ui.weak(tr("Right-click a planet or sign glyph for options"));
                    }
                }
                ui.separator();
                let item = ui
                    .button(tr("Search Yogas"))
                    .on_hover_text(trf!("The yogas present in this chart ({chart})", chart = varga::short_name(n)));
                if item.clicked() {
                    yogas_tool.show(n, slot_opts.source());
                    ui.close();
                }
                if slot_opts.highlight.is_some() || slot_opts.rotate_to.is_some() {
                    ui.separator();
                }
                if slot_opts.highlight.is_some()
                    && ui.button(tr("Clear highlight")).on_hover_text(tr("Or double-click the chart")).clicked()
                {
                    slot_opts.highlight = None;
                    ui.close();
                }
                if slot_opts.rotate_to.is_some() && ui.button(tr("Reset rotation (houses from Lagna)")).clicked() {
                    slot_opts.rotate_to = None;
                    ui.close();
                }
                // Not on Android: screenshots do the job there.
                #[cfg(not(target_os = "android"))]
                {
                    ui.separator();
                    if ui.button(tr("Copy chart as image")).on_hover_text(tr("Copy this chart to clipboard")).clicked() {
                        copy = true;
                        ui.close();
                    }
                }
            })
        });

        if copy {
            self.copy_chart = Some((rect, 2));
        }
        if let Some((n, forward, annual)) = lagna_step {
            self.step_lagna(n, forward, annual);
        }
        let Some(tab) = self.tabs.get_mut(self.current) else { return };
        let slot_opts = &mut tab.slots[slot];
        let varga_defaults = &mut self.prefs.varga_defaults;
        egui::Popup::menu(&resp.title).show(|ui| {
            crate::theme::menu(ui, |ui| {
                ui.set_min_width(220.0);
                // The vargas and display options in submenus, so the menu stays short.
                ui.menu_button(trf!("Chart: {chart}", chart = varga_label(slot_opts.varga)), |ui| {
                    crate::theme::menu(ui, |ui| {
                        if let Some(n) = varga_menu(ui, slot_opts.varga, varga_defaults, |_| true, varga_label) {
                            slot_opts.varga = n;
                        }
                    })
                });
                // The shown varga's variants, one click away ("Change D2").
                let (current, base) = (slot_opts.varga, varga::base_of(slot_opts.varga));
                if let Some(n) = variant_group_menu(ui, base, current, varga_defaults, &|_| true, &varga_label) {
                    slot_opts.varga = n;
                }
                // The annual pages' small charts are the birth chart, always.
                if slot != TP_BIRTH_SLOT && slot != VARSHA_BIRTH_SLOT {
                    ui.separator();
                    if ui
                        .checkbox(&mut slot_opts.tp, format!("TP (Tithi Pravesha {tp_year})"))
                        .on_hover_text(tr("Show the annual TP chart"))
                        .changed()
                        && slot_opts.tp
                    {
                        slot_opts.varsha = false;
                    }
                    if ui
                        .checkbox(&mut slot_opts.varsha, format!("Varshaphala {varsha_year}"))
                        .on_hover_text(tr("Show the Solar Return chart"))
                        .changed()
                        && slot_opts.varsha
                    {
                        slot_opts.tp = false;
                    }
                }
                // Bhava chalit: the D-1 in houses whose middles are the cusps.
                let d1 = slot_opts.varga == 1;
                ui.add_enabled_ui(d1, |ui| {
                    ui.checkbox(&mut slot_opts.chalit, "Bhava Chalit")
                        .on_hover_text(tr(
                            "Planets in the houses of a house system whose cusps are the houses' middles; \
                             a planet moved out of its sign has the sign after its degree",
                        ))
                        .on_disabled_hover_text(tr("For the birth chart (D1) only"));
                });
                if d1 && slot_opts.chalit {
                    ui.menu_button(
                        trf!("Chalit houses: {system}", system = tr(slot_opts.chalit_houses.name())),
                        |ui| {
                            crate::theme::menu(ui, |ui| {
                                for h in jyotish::western::HouseSystem::ALL {
                                    if ui.selectable_label(slot_opts.chalit_houses == h, tr(h.name())).clicked() {
                                        slot_opts.chalit_houses = h;
                                        ui.close();
                                    }
                                }
                            })
                        },
                    );
                }
                ui.separator();
                let style = match slot_opts.style {
                    ChartStyle::Detailed => tr("Degrees"),
                    ChartStyle::Compact => tr("Symbols only"),
                };
                ui.menu_button(trf!("Style: {style}", style = style), |ui| {
                    crate::theme::menu(ui, |ui| {
                        ui.selectable_value(&mut slot_opts.style, ChartStyle::Detailed, tr("Degrees"));
                        ui.selectable_value(&mut slot_opts.style, ChartStyle::Compact, tr("Symbols only"));
                    })
                });
                ui.menu_button(tr("Points"), |ui| {
                    crate::theme::menu(ui, |ui| {
                        ui.checkbox(&mut slot_opts.show_outer, tr("Uranus, Neptune, Pluto"));
                        ui.checkbox(&mut slot_opts.show_arudhas, "Arudha Padas");
                        ui.checkbox(
                            &mut slot_opts.show_special_lagnas,
                            tr("Special lagnas (BL, HL, GL, ViL, VL, SL, PP)"),
                        );
                        ui.checkbox(&mut slot_opts.show_varnadas, "Varnadas (VL, V2 … V12, HL)")
                            .on_hover_text(tr("The varnada of each house, counted from it as for the varnada lagna"));
                        ui.checkbox(&mut slot_opts.show_upagrahas, "Upagrahas");
                        let other = chart_view::node_lower(tab.doc.chart.settings.node.other());
                        ui.checkbox(&mut slot_opts.show_other_node, trf!("Rahu ({other}) (NN)", other = other))
                            .on_hover_text(tr("Show the alternate node calculation as an extra point"));
                        ui.checkbox(&mut slot_opts.show_bhrigu_bindu, "Bhrigu Bindu (BB)")
                            .on_hover_text(tr("The midpoint from Rahu forward to the Moon"));
                    })
                });
                ui.menu_button(tr("Labels"), |ui| {
                    crate::theme::menu(ui, |ui| {
                        ui.add_enabled_ui(layout == chart_view::Layout::South, |ui| {
                            ui.checkbox(&mut slot_opts.show_birth_data, tr("Birth data in the center"))
                                .on_disabled_hover_text(tr("South Indian charts only"));
                        });
                        ui.checkbox(&mut slot_opts.show_karakas, tr("Chara karaka labels"));
                        ui.checkbox(&mut slot_opts.show_hora_lord, tr("Hora lord (HL)"));
                        ui.checkbox(&mut slot_opts.show_yogi, tr("Yogi, duplicate yogi, avayogi (Yg, 2Yg, Av)"));
                        ui.checkbox(&mut slot_opts.show_dagdha, "Dagdha Rashis")
                            .on_hover_text(tr("The signs get marked in red"));
                    })
                });
            })
        });
    }

    pub(super) fn dasa_panel(&mut self, ui: &mut egui::Ui, rect: Rect, idx: usize) {
        let Some(tab) = self.tabs.get_mut(self.current) else { return };
        let state = &mut tab.dasa[idx];
        let buttons = [HeaderButton::Minus, HeaderButton::Plus, HeaderButton::Up, HeaderButton::Down];
        let title = if state.tp {
            format!("{} (TP {})", state.title(), tab.doc.tp_year)
        } else if state.varsha {
            format!("{} (Varsha {})", state.title(), tab.doc.varsha_year)
        } else {
            match tab.doc.compress_years {
                Some(y) if state.choice != DasaChoice::Patyayini => {
                    trf!("{dasa} (in {years} y)", dasa = state.title(), years = dasa_view::fmt_years(y))
                }
                _ => state.title(),
            }
        };
        let resp = widgets::panel(ui, rect, &format!("dasa{idx}"), &title, &buttons);
        // A level change keeps the list at the date it shows.
        match resp.button {
            Some(HeaderButton::Minus) => {
                state.keep_place();
                state.level = state.level.saturating_sub(1).max(1);
            }
            Some(HeaderButton::Plus) => {
                state.keep_place();
                state.level = (state.level + 1).min(5);
            }
            Some(HeaderButton::Up) => state.offset -= 1,
            Some(HeaderButton::Down) => state.offset += 1,
            None => {}
        }
        // Dates in the birth place's local civil time (with DST), as JH shows them.
        let offset = tab.doc.chart.birth.utc_offset();
        let (tp_year, varsha_year) = (tab.doc.tp_year, tab.doc.varsha_year);
        let shown = tab.doc.refresh(Source::from_flags(state.tp, state.varsha));
        let annual = match shown {
            Source::Tp => dasa_view::Annual::Tp(&tab.doc.of(shown).chart),
            Source::Varsha => dasa_view::Annual::Varsha { chart: &tab.doc.of(shown).chart, year: varsha_year },
            Source::Natal => match tab.doc.compress_years {
                Some(years) if state.choice != DasaChoice::Patyayini => dasa_view::Annual::Compressed { years },
                _ => dasa_view::Annual::Natal,
            },
        };
        // Right-click the periods for the Copy submenu.
        let body = dasa_view::draw(ui, resp.body, state, &tab.doc.chart, annual, offset, jyotish::time::now_jd_ut());
        let mut copy_image = false;
        let mut go_to_date = false;
        let mut entry = None;
        let mut open_options = false;
        egui::Popup::context_menu(&body).show(|ui| {
            crate::theme::menu(ui, |ui| {
                ui.set_min_width(180.0);
                if let Some(p) = &state.clicked {
                    if dasa_view::entry_button(ui) {
                        entry = Some(dasa_view::entry_chart(p, &tab.doc.chart.birth));
                    }
                }
                if ui
                    .button(tr("Go to date…"))
                    .on_hover_text(tr("Move the list to the period running on a date"))
                    .clicked()
                {
                    go_to_date = true;
                    ui.close();
                }
                ui.separator();
                match dasa_view::copy_menu(ui, cfg!(not(target_os = "android"))) {
                    Some(None) => copy_image = true,
                    Some(Some(kind)) => {
                        let now = jyotish::time::now_jd_ut();
                        let name = tab.doc.display_name();
                        let text =
                            dasa_view::copy_text(kind, state, &tab.doc.chart, annual, offset, now, &name, &title);
                        ui.ctx().copy_text(text);
                    }
                    None => {}
                }
            })
        });
        let chart = &tab.doc.chart;
        let varga_defaults = &mut self.prefs.varga_defaults;
        egui::Popup::menu(&resp.title).show(|ui| {
            crate::theme::menu(ui, |ui| {
                ui.set_min_width(200.0);
                dasa_choice_menu(ui, state, chart, varga_defaults);
                ui.separator();
                let tp_label = format!("TP (Tithi Pravesha {tp_year})");
                if ui
                    .checkbox(&mut state.tp, tp_label)
                    .on_hover_text(tr("Compute on the annual TP chart and compress the dasa into that year"))
                    .changed()
                {
                    state.go_to_now();
                    state.varsha &= !state.tp;
                }
                if ui
                    .checkbox(&mut state.varsha, format!("Varshaphala {varsha_year}"))
                    .on_hover_text(tr("Compute on the Tajaka annual chart and compress the dasa into the Sun's year \
                     (Vimshottari: Mudda dasa; Narayana: from the muntha)"))
                    .changed()
                {
                    state.go_to_now();
                    state.tp &= !state.varsha;
                }
                ui.checkbox(&mut state.age, tr("Age"))
                    .on_hover_text(tr("The native's age at the start of each period"));
                if option_button(ui, state) {
                    open_options = true;
                }
                if ui
                    .button(tr("Go to date…"))
                    .on_hover_text(tr("Move the list to the period running on a date"))
                    .clicked()
                {
                    go_to_date = true;
                    ui.close();
                }
                if ui.button(tr("Go to current period")).clicked() {
                    state.go_to_now();
                }
            })
        });
        if copy_image {
            self.copy_chart = Some((rect, 2));
        }
        if go_to_date {
            self.go_to_date.show(idx);
        }
        if let Some(birth) = entry {
            self.add_event_charts(vec![birth]);
        }
        if open_options {
            self.dasa_options.show(idx);
        }
    }

    pub(super) fn table_panel(&mut self, ui: &mut egui::Ui, rect: Rect, which: usize) {
        let karakas8 = self.prefs.karakas8;
        let Some(tab) = self.tabs.get_mut(self.current) else { return };
        let (tp_year, varsha_year) = (tab.doc.tp_year, tab.doc.varsha_year);
        let shown = tab.doc.refresh(Source::from_flags(tab.table_tp[which], tab.table_varsha[which]));
        let (use_tp, use_varsha) = (shown == Source::Tp, shown == Source::Varsha);
        let doc = tab.doc.of(shown);
        // No title bar: the table uses the whole panel (it scales its text to fit).
        let karakas = if karakas8 { &doc.karakas8 } else { &doc.karakas7 };
        let data = TableData {
            chart: &doc.chart,
            karakas,
            av: &doc.av,
            shadbala: &doc.shadbala,
            show_outer: self.prefs.show_outer,
        };
        let (opts, default) = if which == PHONE_TABLE {
            (&mut self.phone.table_opts, TableOptions::compact())
        } else {
            (&mut self.table_opts, TableOptions::default())
        };
        crate::table::draw(ui, rect, &data, opts);
        let hint = if use_tp {
            trf!("TP {tp_year} chart. Right-click to copy or choose columns", tp_year = tp_year)
        } else if use_varsha {
            trf!("Varshaphala {varsha_year} chart. Right-click to copy or choose columns", varsha_year = varsha_year)
        } else {
            tr("Right-click to copy or choose columns").into()
        };
        // Right-click (long press on a touch screen) opens the menu.
        let body = ui.interact(rect, ui.id().with(("table_body", which)), egui::Sense::click()).on_hover_text(hint);
        let n = karakas.len();
        let (table_tp, table_varsha) = (&mut tab.table_tp[which], &mut tab.table_varsha[which]);
        let mut copy_image = false;
        egui::Popup::context_menu(&body).show(|ui| {
            crate::theme::menu(ui, |ui| {
                ui.menu_button(tr("Copy"), |ui| {
                    crate::theme::menu(ui, |ui| {
                        // Not on Android: screenshots do the job there.
                        if cfg!(not(target_os = "android"))
                            && ui.button(tr("Copy as image")).on_hover_text(tr("This table as a PNG")).clicked()
                        {
                            copy_image = true;
                            ui.close();
                        }
                        let basic = ui
                            .button(tr("Copy basic"))
                            .on_hover_text(tr("Degree to p#,lrd/sb/ssb (without Nama), as text"));
                        if basic.clicked() {
                            ui.ctx().copy_text(crate::table::as_text(&data, opts, &crate::table::BASIC_COLUMNS));
                            ui.close();
                        }
                        if ui.button(tr("Copy all")).on_hover_text(tr("Every column shown, as text")).clicked() {
                            let cols: Vec<crate::table::Column> = opts.visible().collect();
                            ui.ctx().copy_text(crate::table::as_text(&data, opts, &cols));
                            ui.close();
                        }
                    })
                });
                ui.separator();
                if ui
                    .checkbox(table_tp, format!("TP (Tithi Pravesha {tp_year})"))
                    .on_hover_text(tr("Show the annual chart of the TP year (Time ▸ TP Year)"))
                    .changed()
                {
                    *table_varsha &= !*table_tp;
                }
                if ui
                    .checkbox(table_varsha, format!("Varshaphala {varsha_year}"))
                    .on_hover_text(tr("Show the Tajaka annual chart of the year (Time ▸ Varshaphala Year)"))
                    .changed()
                {
                    *table_tp &= !*table_varsha;
                }
                ui.separator();
                crate::table::options_menu(ui, opts, n, default)
            })
        });
        if copy_image {
            self.copy_chart = Some((rect, 2));
        }
    }

    pub(super) fn layout(&mut self, ui: &mut egui::Ui) {
        let full = ui.available_rect_before_wrap().shrink(8.0);
        if self.tabs.is_empty() {
            ui.painter().text(
                full.center(),
                Align2::CENTER_CENTER,
                trf!(
                    "No chart open — File ▸ New chart ({new_keys}) or Open ({open_keys})",
                    new_keys = super::keys("Ctrl+N"),
                    open_keys = super::keys("Ctrl+O")
                ),
                theme::serif(26.0),
                theme::pal().text,
            );
            return;
        }
        let gap = 12.0;
        if let Some(first) = self.page.grid_slot() {
            let w = (full.width() - 2.0 * gap) / 3.0;
            let h = (full.height() - 2.0 * gap) / 3.0;
            for i in 0..9 {
                let (row, col) = ((i / 3) as f32, (i % 3) as f32);
                let min = full.min + Vec2::new(col * (w + gap), row * (h + gap));
                self.chart_panel(ui, Rect::from_min_size(min, Vec2::new(w, h)), first + i);
            }
            return;
        }
        if self.page == Page::Western {
            self.western_layout(ui, full);
            return;
        }
        let Some((charts, dasas, table)) = self.page.home_like() else { return };
        if full.height() > full.width() {
            self.portrait_layout(ui, full, charts, dasas, table);
            return;
        }
        let col_w = (full.width() - 2.0 * gap) / 3.0;
        let top_h = (full.height() - gap) * 0.665;
        let col = |i: usize| full.left() + i as f32 * (col_w + gap);
        let top = |i: usize| Rect::from_min_size(Pos2::new(col(i), full.top()), Vec2::new(col_w, top_h));
        let bottom_y = full.top() + top_h + gap;
        let bottom_h = full.bottom() - bottom_y;

        self.chart_panel(ui, top(0), charts[0]);
        self.chart_panel(ui, top(1), charts[1]);
        let right = top(2);
        let half = (right.height() - gap) / 2.0;
        self.dasa_panel(ui, Rect::from_min_size(right.min, Vec2::new(col_w, half)), dasas[0]);
        self.dasa_panel(
            ui,
            Rect::from_min_size(right.min + Vec2::new(0.0, half + gap), Vec2::new(col_w, half)),
            dasas[1],
        );
        let table_rect = Rect::from_min_size(Pos2::new(col(0), bottom_y), Vec2::new(col_w * 2.0 + gap, bottom_h));
        self.table_panel(ui, table_rect, table);
        self.chart_panel(ui, Rect::from_min_size(Pos2::new(col(2), bottom_y), Vec2::new(col_w, bottom_h)), charts[2]);
    }

    /// The home-like pages on a portrait screen (tablets): the two big charts
    /// stacked on the left, the dasas and the small chart beside them, the
    /// table across the bottom.
    fn portrait_layout(&mut self, ui: &mut egui::Ui, full: Rect, charts: [usize; 3], dasas: [usize; 2], table: usize) {
        let gap = 12.0;
        let left_w = (full.width() - gap) * 0.6;
        let right_w = full.width() - gap - left_w;
        // Charts about square (plus their title), leaving the table at least
        // a quarter of the height.
        let top_h = (2.0 * (left_w + widgets::HEADER_H) + gap).min((full.height() - gap) * 0.75);
        let chart_h = (top_h - gap) / 2.0;
        self.chart_panel(ui, Rect::from_min_size(full.min, Vec2::new(left_w, chart_h)), charts[0]);
        self.chart_panel(
            ui,
            Rect::from_min_size(full.min + Vec2::new(0.0, chart_h + gap), Vec2::new(left_w, chart_h)),
            charts[1],
        );
        let x = full.left() + left_w + gap;
        let small_h = (right_w + widgets::HEADER_H).min(top_h * 0.4);
        let dasa_h = (top_h - small_h - 2.0 * gap) / 2.0;
        for (k, &d) in dasas.iter().enumerate() {
            let y = full.top() + k as f32 * (dasa_h + gap);
            self.dasa_panel(ui, Rect::from_min_size(Pos2::new(x, y), Vec2::new(right_w, dasa_h)), d);
        }
        let small_y = full.top() + 2.0 * (dasa_h + gap);
        self.chart_panel(ui, Rect::from_min_size(Pos2::new(x, small_y), Vec2::new(right_w, small_h)), charts[2]);
        let table_y = full.top() + top_h + gap;
        self.table_panel(ui, Rect::from_min_max(Pos2::new(full.left(), table_y), full.max), table);
    }
}

/// The birth data written in the middle of a South Indian chart; `name`
/// heads it ("Tony Blair – TP 2026").
pub(super) fn chart_center(doc: &Doc, name: String) -> Vec<String> {
    let b = &doc.chart.birth;
    vec![
        name,
        b.datetime.fmt_dmy_weekday(),
        b.datetime.fmt_hms(),
        b.city.clone(),
        b.country.clone(),
        trf!("Timezone: {zone} DST: {dst}", zone = fmt_offset(b.tz_hours), dst = fmt_offset(b.dst_hours)),
        trf!("Latitude: {latitude}", latitude = b.fmt_latitude()),
        trf!("Longitude: {longitude}", longitude = b.fmt_longitude()),
        // "(T)": the signs shown are tropical.
        format!(
            "Ayan. -{}{}",
            jyotish::fmt_dms(doc.chart.ayanamsa),
            if doc.chart.settings.tropical { " (T)" } else { "" }
        ),
        // The name on a line of its own: some are long.
        doc.chart.settings.ayanamsa.label().to_string(),
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect()
}

/// The vargas of a chart or Narayana menu: the standard ones (a varga with
/// variants as its default), then a "Change D2" submenu for each varga with
/// variants. Clicking the chosen variant again makes it the default (ticked
/// green). `allowed` limits the list. Returns the varga picked.
pub(super) fn varga_menu(
    ui: &mut egui::Ui,
    current: u32,
    defaults: &mut [u32; 5],
    allowed: impl Fn(u32) -> bool,
    label: impl Fn(u32) -> String,
) -> Option<u32> {
    let mut picked = None;
    for n in varga::VARGAS.into_iter().filter(|&n| varga::base_of(n) == n) {
        let default = varga::VARIANT_BASES.iter().position(|&b| b == n).map_or(n, |k| defaults[k]);
        let n = if allowed(default) { default } else { n };
        if allowed(n) && ui.selectable_label(current == n, label(n)).clicked() {
            picked = Some(n);
            ui.close();
        }
    }
    ui.separator();
    for base in varga::VARIANT_BASES {
        if let Some(n) = variant_group_menu(ui, base, current, defaults, &allowed, &label) {
            picked = Some(n);
        }
    }
    picked
}

/// The "Change D2" submenu of a varga with variants (see [`varga_menu`]); none
/// for a varga without them. Returns the varga picked.
pub(super) fn variant_group_menu(
    ui: &mut egui::Ui,
    base: u32,
    current: u32,
    defaults: &mut [u32; 5],
    allowed: &impl Fn(u32) -> bool,
    label: &impl Fn(u32) -> String,
) -> Option<u32> {
    let mut picked = None;
    let k = varga::VARIANT_BASES.iter().position(|&b| b == base)?;
    {
        let members: Vec<u32> = varga::variants_of(base).into_iter().filter(|&n| allowed(n)).collect();
        if members.is_empty() {
            return None;
        }
        let text = egui::RichText::new(trf!("Change D{base}", base = base));
        let text = if members.contains(&current) { text.strong() } else { text };
        ui.menu_button(text, |ui| {
            crate::theme::menu(ui, |ui| {
                ui.set_min_width(240.0);
                for n in members {
                    let is_default = defaults[k] == n;
                    let mut job = egui::text::LayoutJob::default();
                    let style = ui.style();
                    let font = egui::TextStyle::Button.resolve(style);
                    job.append(&label(n), 0.0, egui::TextFormat::simple(font.clone(), style.visuals.text_color()));
                    if is_default {
                        let green = egui::Color32::from_rgb(0x2E, 0xA0, 0x43);
                        job.append(" ✓", 0.0, egui::TextFormat::simple(font, green));
                    }
                    let active = current == n;
                    let tip = if is_default {
                        trf!("The default: D{base} in the chart list opens it", base = base)
                    } else if active {
                        trf!("Click again to make it the default for D{base}", base = base)
                    } else {
                        tr("Show this chart (click again to make it the default)").to_string()
                    };
                    if ui.selectable_label(active, job).on_hover_text(tip).clicked() {
                        if active {
                            defaults[k] = n;
                        } else {
                            picked = Some(n);
                            ui.close();
                        }
                    }
                }
            })
        });
    }
    picked
}

/// "Rotate Chart to 7th" for sign `r`: houses counted from it. The number is
/// counted from the lagna (in `lagna`), so it stays the same once rotated.
pub(super) fn rotate_house_item(ui: &mut egui::Ui, opts: &mut ChartOptions, r: jyotish::Rasi, lagna: jyotish::Rasi) {
    use crate::chart_view::Rotation;
    let from_lagna = chart_view::house_ordinal(lagna.count_to(r));
    let rotated = opts.rotate_to == Some(Rotation::Sign(r));
    let item = ui
        .add(egui::Button::selectable(rotated, trf!("Rotate Chart to {from_lagna}", from_lagna = from_lagna)))
        .on_hover_text(trf!(
            "Count houses from the {from_lagna} house ({sign})",
            from_lagna = from_lagna,
            sign = tr(r.name())
        ));
    if item.clicked() {
        opts.rotate_to = if rotated { None } else { Some(Rotation::Sign(r)) };
        ui.close();
    }
}

/// A selectable menu item that toggles one aspect highlight on a chart.
pub(super) fn highlight_item(
    ui: &mut egui::Ui,
    opts: &mut ChartOptions,
    h: Highlight,
    label: &str,
    enabled: bool,
    tip: &str,
) {
    let active = opts.highlight == Some(h);
    let item = ui.add_enabled(enabled, egui::Button::selectable(active, label)).on_hover_text(tip);
    if item.clicked() {
        opts.highlight = if active { None } else { Some(h) };
        ui.close();
    }
}

/// The dasa systems to choose from (a dasa panel's menu; long-press on the
/// phone's dasa header).
pub(super) fn dasa_choice_menu(ui: &mut egui::Ui, state: &mut DasaPanel, chart: &Chart, varga_defaults: &mut [u32; 5]) {
    let current = state.choice;
    let mut picked = None;
    let mut pick = |ui: &mut egui::Ui, choice: DasaChoice, label: egui::WidgetText| -> egui::Response {
        let r = ui.selectable_label(current == choice, label);
        if r.clicked() {
            picked = Some(choice);
        }
        r
    };
    pick(ui, DasaChoice::Vimshottari, "Vimshottari".into());
    pick(ui, DasaChoice::Ashtottari, "Ashtottari".into());
    pick(ui, DasaChoice::TithiAshtottari, "Tithi Ashtottari".into());
    pick(ui, DasaChoice::Yogini, "Yogini".into());
    // Conditional dasas: always available; those whose condition this
    // chart meets are counted in the title and ticked.
    let conditional: Vec<DasaChoice> =
        Conditional::ALL.into_iter().map(DasaChoice::Conditional).chain([DasaChoice::MANDOOKA]).collect();
    let applies: Vec<bool> = conditional.iter().map(|c| c.applies(chart) == Some(true)).collect();
    let n = applies.iter().filter(|a| **a).count();
    let label = egui::RichText::new(trf!("Conditional {n}", n = n));
    let label = if conditional.contains(&current) { label.strong() } else { label };
    ui.menu_button(label, |ui| {
        crate::theme::menu(ui, |ui| {
            ui.set_min_width(200.0);
            for (c, applies) in conditional.into_iter().zip(applies) {
                let mut job = egui::text::LayoutJob::default();
                let style = ui.style();
                let font = egui::TextStyle::Button.resolve(style);
                job.append(&c.title(), 0.0, egui::TextFormat::simple(font.clone(), style.visuals.text_color()));
                if applies {
                    let green = egui::Color32::from_rgb(0x2E, 0xA0, 0x43);
                    job.append(" ✓", 0.0, egui::TextFormat::simple(font, green));
                }
                let tip = format!(
                    "{}: {}",
                    if applies { tr("Applies") } else { tr("Does not apply") },
                    c.condition().map_or("", tr)
                );
                pick(ui, c, job.into()).on_hover_text(tip);
            }
        })
    });
    let label = egui::RichText::new("Narayana");
    let label = if matches!(current, DasaChoice::Narayana(_)) { label.strong() } else { label };
    let mut narayana_pick = None;
    let narayana = ui.menu_button(label, |ui| {
        crate::theme::menu(ui, |ui| {
            ui.set_min_width(160.0);
            let title = |n: u32| if n == 1 { "D1 Rasi".to_string() } else { varga::varga_title(n) };
            let current = if let DasaChoice::Narayana(n) = current { n } else { 0 };
            let allowed = |n: u32| DasaChoice::narayana_vargas().any(|m| m == n);
            narayana_pick = varga_menu(ui, current, varga_defaults, allowed, title);
        })
    });
    pick(ui, DasaChoice::CharaKnRao, "Chara (K.N. Rao)".into());
    let label = egui::RichText::new("Jaimini");
    let label = if matches!(current, DasaChoice::Jaimini(_)) { label.strong() } else { label };
    ui.menu_button(label, |ui| {
        crate::theme::menu(ui, |ui| {
            ui.set_min_width(160.0);
            for k in jyotish::dasa::jaimini::Kind::ALL {
                pick(ui, DasaChoice::Jaimini(k), k.name().into()).on_hover_text(tr(k.rule()));
            }
        })
    });
    let label = egui::RichText::new(tr("Other"));
    let label = if DasaChoice::OTHER.contains(&current) { label.strong() } else { label };
    ui.menu_button(label, |ui| {
        crate::theme::menu(ui, |ui| {
            ui.set_min_width(180.0);
            for c in DasaChoice::OTHER {
                pick(ui, c, c.title().into());
            }
        })
    });
    if let Some(n) = narayana_pick {
        picked = Some(DasaChoice::Narayana(n));
    }
    // Double-click "Narayana" for the rasi chart's Narayana dasa.
    if narayana.response.double_clicked() {
        picked = Some(DasaChoice::Narayana(1));
        ui.close();
    }
    // Another dasa keeps the list at the date it shows.
    if let Some(choice) = picked {
        state.keep_place();
        state.choice = choice;
    }
}

/// The dasa menu's "Option…" entry (nakshatra dasas only); true when clicked.
pub(super) fn option_button(ui: &mut egui::Ui, state: &DasaPanel) -> bool {
    let tithi = state.choice == DasaChoice::TithiAshtottari;
    let hint = match (dasa_view::start_text(&state.start()), tithi) {
        (Some(t), true) => trf!("The chart the tithi is found in: now {t}", t = t),
        (None, true) => tr("The chart the tithi is found in: a divisional chart instead of the rasi chart").into(),
        (Some(t), false) => trf!("Where the dasa starts: now {t}", t = t),
        (None, false) => tr("Where the dasa starts: another body, divisional chart or star than the Moon's own").into(),
    };
    let clicked = ui
        .add_enabled(state.choice.has_options(), egui::Button::new(tr("Option…")))
        .on_hover_text(hint)
        .on_disabled_hover_text(tr(
            "For the nakshatra dasas (Vimshottari, Ashtottari, Yogini and the conditional dasas) and Tithi Ashtottari",
        ))
        .clicked();
    if clicked {
        ui.close();
    }
    clicked
}
