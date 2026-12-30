//! "New chart" and "Settings" windows.

use eframe::egui::{self, Context, DragValue};
use jyotish::chart::{GulikaMaandi, Settings};
use jyotish::ephemeris::{Ayanamsa, NodeType, SunriseMode};
use jyotish::time::DateTime;
use jyotish::BirthData;
use places::{Place, ZoneStatus};

use crate::i18n::tr;
use crate::theme::ThemeChoice;

/// Editable birth data, with angles split into degrees/minutes/seconds and hemispheres.
pub struct BirthForm {
    pub open: bool,
    pub name: String,
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    pub tz: f64,
    pub dst: f64,
    pub lat_deg: u32,
    pub lat_min: u32,
    pub lat_sec: u32,
    pub north: bool,
    pub lon_deg: u32,
    pub lon_min: u32,
    pub lon_sec: u32,
    pub east: bool,
    pub city: String,
    pub country: String,
    /// Rodden rating code (see `jyotish::birth::RODDEN_RATINGS`).
    pub rodden: u8,
    pub gender: Option<jyotish::birth::Gender>,
    /// Show the Rodden rating: an `.xml` chart, or `.xml` the default format.
    pub show_rodden: bool,
    /// Index of the chart being edited, `None` for a new chart.
    pub editing: Option<usize>,
    /// The chart goes to the Western page's outer wheel, not a new tab.
    pub bi_wheel: bool,
    /// IANA zone of the chosen place; while set, time zone and DST follow the date.
    tz_id: Option<String>,
    /// Date/time, zone and longitude the current tz/dst were resolved for.
    zone_for: Option<(i32, u32, u32, u32, u32, u32, String, f64)>,
    zone_note: String,
    /// Timezone search: the latitude and longitude it was last done for. While
    /// set, the zone follows the coordinates.
    searched_at: Option<(f64, f64)>,
    /// The place it took the zone from: "Potsdam, … (3 km)".
    searched_place: String,
    matches: Vec<&'static Place>,
    show_matches: bool,
    /// Shown at the top when the form was filled from the clipboard.
    pub import_note: Vec<String>,
}

impl BirthForm {
    pub fn from_birth(b: &BirthData) -> Self {
        let (lat_deg, lat_min, lat_sec) = split_dms(b.latitude);
        let (lon_deg, lon_min, lon_sec) = split_dms(b.longitude);
        BirthForm {
            open: true,
            name: b.name.clone(),
            year: b.datetime.year,
            month: b.datetime.month,
            day: b.datetime.day,
            hour: b.datetime.hour,
            minute: b.datetime.minute,
            second: b.datetime.second as u32,
            tz: b.tz_hours,
            dst: b.dst_hours,
            lat_deg,
            lat_min,
            lat_sec,
            north: b.latitude >= 0.0,
            lon_deg,
            lon_min,
            lon_sec,
            east: b.longitude >= 0.0,
            city: b.city.clone(),
            country: b.country.clone(),
            rodden: b.rodden,
            gender: b.gender,
            show_rodden: false,
            editing: None,
            bi_wheel: false,
            tz_id: None,
            zone_for: None,
            zone_note: String::new(),
            searched_at: None,
            searched_place: String::new(),
            matches: Vec::new(),
            show_matches: false,
            import_note: Vec::new(),
        }
    }

    pub fn to_birth(&self, template: &BirthData) -> BirthData {
        let (latitude, longitude) = self.coordinates();
        BirthData {
            name: self.name.clone(),
            datetime: DateTime {
                year: self.year,
                month: self.month,
                day: self.day,
                hour: self.hour,
                minute: self.minute,
                second: self.second as f64,
            },
            tz_hours: self.tz,
            dst_hours: self.dst,
            latitude,
            longitude,
            city: self.city.clone(),
            country: self.country.clone(),
            rodden: self.rodden,
            gender: self.gender,
            ..template.clone()
        }
    }

    /// Latitude and longitude in degrees, north and east positive.
    fn coordinates(&self) -> (f64, f64) {
        let lat = self.lat_deg as f64 + self.lat_min as f64 / 60.0 + self.lat_sec as f64 / 3600.0;
        let lon = self.lon_deg as f64 + self.lon_min as f64 / 60.0 + self.lon_sec as f64 / 3600.0;
        (if self.north { lat } else { -lat }, if self.east { lon } else { -lon })
    }

    /// Timezone search: the zone of the known place nearest the coordinates,
    /// for a birth place known only by them. The city and country stay as
    /// they are.
    pub fn search_zone(&mut self) {
        const MAX_KM: f64 = 500.0;
        let (lat, lon) = self.coordinates();
        self.searched_at = Some((lat, lon));
        self.zone_for = None;
        match places::nearest_km(lat, lon, MAX_KM) {
            Some((km, p)) => {
                self.tz_id = Some(p.timezone.clone());
                self.searched_place = format!("{} ({km:.0} km)", p.label());
            }
            None => {
                self.tz_id = None;
                self.zone_note = trf!("No known place within {km} km: enter the time zone.", km = MAX_KM);
            }
        }
    }

    /// Fill date and time with the current moment in the form's time zone.
    pub fn set_now(&mut self) {
        let dt = DateTime::from_jd_ut(jyotish::time::now_jd_ut(), self.tz + self.dst);
        self.year = dt.year;
        self.month = dt.month;
        self.day = dt.day;
        self.hour = dt.hour;
        self.minute = dt.minute;
        self.second = dt.second as u32;
    }

    /// Fill the form from birth data read off the clipboard. The place lookup
    /// supplies the country and the historical time zone; the pasted
    /// coordinates, and the pasted zone where it disagrees, take precedence.
    pub fn fill_from(&mut self, c: &crate::import::ClipChart) {
        let mut notes = vec![tr("Filled from the clipboard: check the data, then Create chart.").to_string()];
        notes.extend(c.notes.iter().cloned());
        if let Some(n) = &c.name {
            self.name = n.clone();
        }
        if let Some(r) = c.rodden {
            self.rodden = r;
        }
        self.gender = c.gender;
        if let Some((y, m, d)) = c.date {
            (self.year, self.month, self.day) = (y, m, d);
            if let Some(j) = c.julian {
                use crate::import::date_text;
                notes.push(trf!(
                    "{julian} (Julian calendar) is {gregorian} (Gregorian).",
                    julian = date_text(j),
                    gregorian = date_text((y, m, d))
                ));
            }
        }
        match c.time {
            Some((h, m, s)) => (self.hour, self.minute, self.second) = (h, m, s),
            None => {
                (self.hour, self.minute, self.second) = (12, 0, 0);
                notes.push(tr("No birth time found: set to 12:00.").into());
            }
        }
        self.tz_id = None;
        self.zone_for = None;
        self.searched_at = None;
        self.zone_note.clear();
        if let Some(city) = &c.city {
            // The place nearest the pasted coordinates (or the first match).
            let candidates = places::search(city, "", 40);
            let near = |p: &&Place| match (c.latitude, c.longitude) {
                (Some(lat), Some(lon)) => (p.latitude - lat).abs() < 1.0 && (p.longitude - lon).abs() < 1.5,
                _ => true,
            };
            let dist = |p: &Place| match (c.latitude, c.longitude) {
                (Some(lat), Some(lon)) => (p.latitude - lat).powi(2) + (p.longitude - lon).powi(2),
                _ => 0.0,
            };
            // Without coordinates, the place whose state and country best
            // match the region ("CA, USA": California, United States); among
            // equals, the search's order (the larger places first).
            let region_score = |p: &Place| c.region.as_deref().map_or(0, |r| region_matches(r, p));
            // The name itself first, then a place named after its region
            // ("Novgorod": Velikiy Novgorod, in Novgorod Oblast, before the
            // larger Nizhniy Novgorod).
            let key = places::name_key(city);
            let name_score = |p: &Place| {
                if places::name_key(&p.name) == key {
                    2
                } else if places::normalize(&p.admin1).starts_with(&key) {
                    1
                } else {
                    0
                }
            };
            let best = if c.latitude.is_some() && c.longitude.is_some() {
                candidates.into_iter().filter(near).min_by(|a, b| dist(a).total_cmp(&dist(b)))
            } else {
                let score = |p: &Place| (region_score(p), name_score(p));
                let top = candidates.iter().map(|p| score(p)).max().unwrap_or((0, 0));
                candidates.into_iter().find(|p| score(p) == top)
            };
            match best {
                Some(p) => self.choose(p),
                None => {
                    // Unknown place name: keep the pasted text, and take the
                    // time zone from the nearest known place to the coordinates.
                    self.city = city.clone();
                    let near = match (c.latitude, c.longitude) {
                        (Some(lat), Some(lon)) => places::nearest(lat, lon, 150.0),
                        _ => None,
                    };
                    let region = c.region.clone().unwrap_or_default();
                    self.country = match near {
                        Some(p) if region.is_empty() => p.country.clone(),
                        Some(p) if !region.contains(&p.country) => format!("{region}, {}", p.country),
                        _ => region,
                    };
                    match near {
                        Some(p) => {
                            self.tz_id = Some(p.timezone.clone());
                            notes.push(trf!(
                                "\"{city}\" is not in the place list: time zone of {place} (nearest place).",
                                city = city,
                                place = p.name
                            ));
                        }
                        None => notes.push(trf!(
                            "\"{city}\" was not found in the place list: check the time zone.",
                            city = city
                        )),
                    }
                }
            }
        }
        // Coordinates without a place name (as under a chart in a book): the
        // nearest place gives its name, country and time zone.
        if let (None, Some(lat), Some(lon)) = (&c.city, c.latitude, c.longitude) {
            if let Some(p) = places::nearest(lat, lon, 50.0) {
                self.choose(p);
                notes.push(trf!(
                    "No place name: {place}, {country} is the nearest place.",
                    place = p.name,
                    country = p.country
                ));
            }
        }
        if let (Some(lat), Some(lon)) = (c.latitude, c.longitude) {
            (self.lat_deg, self.lat_min, self.lat_sec) = split_dms(lat);
            self.north = lat >= 0.0;
            (self.lon_deg, self.lon_min, self.lon_sec) = split_dms(lon);
            self.east = lon >= 0.0;
        } else if self.tz_id.is_none() {
            notes.push(tr("No coordinates found: enter latitude and longitude.").into());
        }
        self.refresh_zone();
        // Local mean time with only a place name: from the place's longitude.
        let lmt = || self.coordinates().1 / 15.0;
        let utc_offset = c.utc_offset.or_else(|| (c.local_mean_time && self.tz_id.is_some()).then(lmt));
        if let Some(offset) = utc_offset {
            let looked_up = self.tz_id.is_some() && ((self.tz + self.dst) - offset).abs() < 1e-6;
            if !looked_up {
                let dst = c.dst_hours.unwrap_or(if c.dst { 1.0 } else { 0.0 });
                (self.tz, self.dst) = (offset - dst, dst);
                self.tz_id = None;
                self.zone_note = if c.local_mean_time {
                    tr("Local mean time, from the longitude").into()
                } else {
                    tr("Time zone from the clipboard").into()
                };
            }
        } else if self.tz_id.is_none() {
            notes.push(tr("No time zone found: enter it.").into());
        }
        self.show_matches = false;
        self.import_note = notes;
    }

    /// Set the city text and search, as if typed (used by the screenshot tool).
    #[cfg(feature = "screenshot")]
    pub fn type_city(&mut self, q: &str) {
        self.city = q.into();
        self.update_matches();
    }

    fn update_matches(&mut self) {
        self.matches = places::search(&self.city, &self.country, 8);
        self.show_matches = !self.matches.is_empty();
    }

    fn choose(&mut self, p: &Place) {
        self.city = p.name.clone();
        self.country = p.country.clone();
        (self.lat_deg, self.lat_min, self.lat_sec) = split_dms(p.latitude);
        self.north = p.latitude >= 0.0;
        (self.lon_deg, self.lon_min, self.lon_sec) = split_dms(p.longitude);
        self.east = p.longitude >= 0.0;
        self.tz_id = Some(p.timezone.clone());
        self.zone_for = None;
        self.searched_at = None;
        self.show_matches = false;
    }

    /// Resolve time zone and DST for the current date/time when a place is
    /// chosen or the zone was searched by coordinates.
    fn refresh_zone(&mut self) {
        if self.searched_at.is_some_and(|at| at != self.coordinates()) {
            self.search_zone();
        }
        let Some(id) = self.tz_id.clone() else { return };
        // The longitude too: local mean time comes from it.
        let lon = self.coordinates().1;
        let key = (self.year, self.month, self.day, self.hour, self.minute, self.second, id.clone(), lon);
        if self.zone_for.as_ref() == Some(&key) {
            return;
        }
        match places::zone_at(&id, self.year, self.month, self.day, self.hour, self.minute, self.second) {
            Some(z) => {
                self.tz = z.standard_hours;
                self.dst = z.dst_hours;
                // Before standard time, the mean time of the birth place
                // itself rather than of the zone's own city.
                if z.local_mean_time {
                    self.tz = lon / 15.0;
                }
                let dst = if z.dst_hours != 0.0 { tr("daylight saving in effect") } else { tr("no daylight saving") };
                self.zone_note = match z.status {
                    _ if z.local_mean_time => {
                        let (h, m, s) = split_dms(self.tz);
                        let sign = if self.tz < 0.0 { '-' } else { '+' };
                        let offset = format!("{sign}{h}:{m:02}:{s:02}");
                        trf!(
                            "{id}: before standard time; local mean time from the longitude ({offset})",
                            id = id,
                            offset = offset
                        )
                    }
                    ZoneStatus::Normal => format!("{id}: {dst}"),
                    ZoneStatus::Ambiguous => {
                        trf!(
                            "{id}: this time occurred twice (clocks went back); using the first, {dst}",
                            id = id,
                            dst = dst
                        )
                    }
                    ZoneStatus::Skipped => {
                        trf!("{id}: this time did not exist (clocks went forward); check it", id = id)
                    }
                };
            }
            None => self.zone_note = trf!("{id}: no time zone data for this date", id = id),
        }
        if self.searched_at.is_some() {
            self.zone_note += "\n";
            self.zone_note += &trf!("Nearest known place: {place}", place = self.searched_place);
        }
        self.zone_for = Some(key);
    }
}

fn split_dms(v: f64) -> (u32, u32, u32) {
    let total = (v.abs() * 3600.0).round() as u32;
    (total / 3600, (total / 60) % 60, total % 60)
}

pub enum FormAction {
    None,
    Apply,
}

pub fn birth_form(ctx: &Context, form: &mut BirthForm) -> FormAction {
    // On a narrow screen labels go above the fields, which take the width.
    let n = crate::widgets::narrow(ctx);
    let field_w = if n { (ctx.content_rect().width() - 48.0).min(380.0) } else { 380.0 };
    let mut action = FormAction::None;
    let mut open = form.open;
    // i18n: translated where shown.
    let title = if form.editing.is_some() {
        "Edit chart"
    } else if form.bi_wheel {
        "Bi-wheel chart"
    } else {
        "New chart"
    };
    form.refresh_zone();
    // Ctrl+Enter applies the form. The key is not consumed, so a field being
    // edited still commits its value this frame before the chart is made.
    let ctrl_enter = ctx.input(|i| i.key_pressed(egui::Key::Enter) && i.modifiers.command);
    // Tab and Enter walk these fields, in the order they are added below.
    let mut fields = crate::widgets::FieldOrder::begin(ctx, "birth_form");
    crate::widgets::window(ctx, title).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
        let label_w = 230.0;
        for (i, note) in form.import_note.iter().enumerate() {
            let text = egui::RichText::new(note);
            ui.label(if i == 0 { text.strong() } else { text.color(egui::Color32::from_rgb(0xC0, 0x50, 0x20)) });
        }
        if !form.import_note.is_empty() {
            ui.separator();
        }
        use crate::widgets::form_row as row;
        crate::widgets::form(ui, "birth_form_top", n, label_w, |ui| {
            row(ui, n, tr("Name"), |ui| {
                fields.add(ui.add(egui::TextEdit::singleline(&mut form.name).desired_width(field_w)));
            });

            row(ui, n, tr("Gender"), |ui| {
                use jyotish::birth::Gender;
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut form.gender, None, "—").on_hover_text(tr("Not given"));
                    for g in Gender::ALL {
                        ui.selectable_value(&mut form.gender, Some(g), tr(g.label()));
                    }
                });
            })
            .on_hover_text(tr("Optional (— not given). .xml files have no \"not given\": it is saved as male"));

            row(ui, n, tr("Date (d / m / y)"), |ui| {
                ui.horizontal(|ui| {
                    fields.add(ui.add(DragValue::new(&mut form.day).range(1..=31)));
                    fields.add(ui.add(DragValue::new(&mut form.month).range(1..=12)));
                    fields.add(ui.add(DragValue::new(&mut form.year).range(-3000..=3000)));
                });
            });

            row(ui, n, tr("Time (h : m : s)"), |ui| {
                ui.horizontal(|ui| {
                    fields.add(ui.add(DragValue::new(&mut form.hour).range(0..=23)));
                    fields.add(ui.add(DragValue::new(&mut form.minute).range(0..=59)));
                    fields.add(ui.add(DragValue::new(&mut form.second).range(0..=59)));
                    if ui.button(tr("Now")).clicked() {
                        form.set_now();
                    }
                });
            });

            row(ui, n, tr("Country"), |ui| {
                let country = fields.add(
                    ui.add(
                        egui::TextEdit::singleline(&mut form.country)
                            .hint_text(tr("Optional filter"))
                            .desired_width(field_w),
                    ),
                );
                if country.changed() && !form.city.trim().is_empty() {
                    form.update_matches();
                }
            });

            row(ui, n, tr("City"), |ui| {
                let city = fields.add(ui.add(
                    egui::TextEdit::singleline(&mut form.city).hint_text(tr("Type to search…")).desired_width(field_w),
                ));
                if city.changed() {
                    form.update_matches();
                }
            });
        });

        if form.show_matches {
            let mut chosen = None;
            ui.horizontal(|ui| {
                if !n {
                    ui.add_space(label_w + 12.0);
                }
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(field_w - 12.0);
                    egui::ScrollArea::vertical().max_height(170.0).show(ui, |ui| {
                        ui.vertical(|ui| {
                            for (i, p) in form.matches.iter().enumerate() {
                                let coords = format!(
                                    "{:.2}{} {:.2}{}",
                                    p.latitude.abs(),
                                    if p.latitude >= 0.0 { 'N' } else { 'S' },
                                    p.longitude.abs(),
                                    if p.longitude >= 0.0 { 'E' } else { 'W' }
                                );
                                let label = egui::Label::new(p.label()).truncate().sense(egui::Sense::click());
                                let resp = ui
                                    .add(label)
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text(format!("{}\n{coords}\n{}", p.label(), p.timezone));
                                if resp.hovered() {
                                    ui.painter().rect_filled(
                                        resp.rect.expand(1.0),
                                        2.0,
                                        ui.visuals().selection.bg_fill.gamma_multiply(0.35),
                                    );
                                }
                                if resp.clicked() {
                                    chosen = Some(i);
                                }
                            }
                        });
                    });
                });
            });
            if let Some(i) = chosen {
                let p = form.matches[i];
                form.choose(p);
            }
        }

        crate::widgets::form(ui, "birth_form_bottom", n, label_w, |ui| {
            row(ui, n, tr("Time zone (hours east of UT)"), |ui| {
                ui.horizontal(|ui| {
                    let tz = fields
                        .add(ui.add(DragValue::new(&mut form.tz).range(-14.0..=14.0).speed(0.25).fixed_decimals(2)));
                    let dst = fields.add(ui.add(
                        DragValue::new(&mut form.dst).range(0.0..=2.0).speed(0.5).fixed_decimals(1).prefix(tr("DST ")),
                    ));
                    if tz.changed() || dst.changed() {
                        // Manual entry overrides the looked-up zone.
                        form.tz_id = None;
                        form.searched_at = None;
                        form.zone_note = tr("Entered manually").into();
                    }
                });
            });

            if !form.zone_note.is_empty() {
                let note = |ui: &mut egui::Ui| {
                    ui.add(egui::Label::new(egui::RichText::new(&form.zone_note).small()).wrap());
                };
                if n {
                    note(ui);
                    ui.add_space(6.0);
                } else {
                    ui.label("");
                    note(ui);
                    ui.end_row();
                }
            }

            row(ui, n, tr("Latitude"), |ui| {
                ui.horizontal(|ui| {
                    fields.add(ui.add(DragValue::new(&mut form.lat_deg).range(0..=89).suffix("°")));
                    fields.add(ui.add(DragValue::new(&mut form.lat_min).range(0..=59).suffix("'")));
                    fields.add(ui.add(DragValue::new(&mut form.lat_sec).range(0..=59).suffix("\"")));
                    ui.selectable_value(&mut form.north, true, "N");
                    ui.selectable_value(&mut form.north, false, "S");
                });
            });

            row(ui, n, tr("Longitude"), |ui| {
                ui.horizontal(|ui| {
                    fields.add(ui.add(DragValue::new(&mut form.lon_deg).range(0..=180).suffix("°")));
                    fields.add(ui.add(DragValue::new(&mut form.lon_min).range(0..=59).suffix("'")));
                    fields.add(ui.add(DragValue::new(&mut form.lon_sec).range(0..=59).suffix("\"")));
                    ui.selectable_value(&mut form.east, true, "E");
                    ui.selectable_value(&mut form.east, false, "W");
                });
            });

            if !n {
                ui.label("");
            }
            let search = ui.horizontal(|ui| ui.button(tr("Timezone search"))).inner.on_hover_text(tr(
                "Find the time zone, or the local mean time for old dates, from the latitude and longitude. \
                 It is the zone of the nearest known place: near a border, check it.",
            ));
            if search.clicked() {
                form.search_zone();
                // This frame, as Create chart may come before the next one.
                form.refresh_zone();
            }
            if n {
                ui.add_space(6.0);
            } else {
                ui.end_row();
            }

            if form.show_rodden {
                use jyotish::birth::{RODDEN_MEANINGS, RODDEN_RATINGS};
                row(ui, n, tr("Rodden rating"), |ui| {
                    let r = form.rodden.min(7) as usize;
                    egui::ComboBox::from_id_salt("rodden")
                        .selected_text(RODDEN_RATINGS[r])
                        .show_ui(ui, |ui| {
                            for (i, (name, meaning)) in RODDEN_RATINGS.iter().zip(RODDEN_MEANINGS).enumerate() {
                                ui.selectable_value(&mut form.rodden, i as u8, *name).on_hover_text(tr(meaning));
                            }
                        })
                        .response
                        .on_hover_text(tr(RODDEN_MEANINGS[r]));
                })
                .on_hover_text(tr("How reliable the birth time is (kept in .xml files)"));
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            let label = if form.editing.is_some() {
                tr("Update chart")
            } else if form.bi_wheel {
                tr("Show in bi-wheel")
            } else {
                tr("Create chart")
            };
            if ui.button(label).on_hover_text(crate::app::keys("Ctrl+Enter")).clicked() || ctrl_enter {
                action = FormAction::Apply;
            }
            if !n {
                ui.add_space(12.0);
                ui.small(tr("City data: GeoNames (CC BY 4.0) · time zones: IANA tz database"));
            }
        });
        if n {
            ui.small(tr("City data: GeoNames (CC BY 4.0) · time zones: IANA tz database"));
        }
    });
    fields.finish(ctx);
    form.open = open && !matches!(action, FormAction::Apply);
    action
}

const YEARS: [f64; 6] = [365.256364, 365.2422, 365.2421875, 365.2425, 365.25, 360.0];

pub fn year_label(days: f64) -> &'static str {
    match days {
        d if (d - 365.2422).abs() < 1e-6 => tr("Tropical (365.2422 d)"),
        d if (d - 365.2421875).abs() < 1e-9 => tr("Tropical (365.2421875 d)"),
        d if (d - 365.2425).abs() < 1e-6 => tr("Gregorian (365.2425 d)"),
        d if (d - 365.25).abs() < 1e-6 => tr("Julian (365.25 d)"),
        d if (d - 365.256364).abs() < 1e-6 => tr("Sidereal (365.2564 d)"),
        d if (d - 360.0).abs() < 1e-6 => tr("Savana (360 d)"),
        _ => tr("Custom"),
    }
}

/// Calculation settings as preference text, e.g.
/// `ayanamsa=Lahiri;node=Mean;…;arudha_nodes=1;arudha_exception=1`.
pub fn settings_to_pref(s: &Settings) -> String {
    let flag = |b: bool| if b { "1" } else { "0" };
    format!(
        "ayanamsa={:?};node={:?};sunrise={:?};gulika={:?};year={};rasi_year={};arudha_nodes={};arudha_exception={};tropical={};jh_parity={};dhruva_eq={};padanadhamsa={};padanadhamsa_al={};shadbala={};shadbala_yuddha={}",
        s.ayanamsa,
        s.node,
        s.sunrise,
        s.gulika_maandi,
        s.dasa_year_days,
        s.rasi_dasa_year_days,
        flag(s.arudha_nodes),
        flag(s.arudha_exception),
        flag(s.tropical),
        flag(s.jh_parity),
        flag(s.dhruva_equatorial),
        if s.padanadhamsa_method2 { 2 } else { 1 },
        if s.padanadhamsa_al_nodes { "nodes" } else { "mars_saturn" },
        if s.shadbala_method2 { 2 } else { 1 },
        flag(s.shadbala2_yuddha)
    )
}

/// Settings from [`settings_to_pref`]; anything missing or unknown keeps its
/// default.
pub fn settings_from_pref(text: &str) -> Settings {
    fn pick<T: std::fmt::Debug + Copy>(all: &[T], v: &str) -> Option<T> {
        all.iter().copied().find(|x| format!("{x:?}") == v)
    }
    let mut s = Settings::default();
    for part in text.split(';') {
        let Some((k, v)) = part.split_once('=') else { continue };
        match k {
            "ayanamsa" => s.ayanamsa = pick(&Ayanamsa::ALL, v).unwrap_or(s.ayanamsa),
            "node" => s.node = pick(&[NodeType::Mean, NodeType::True], v).unwrap_or(s.node),
            "sunrise" => {
                let all = [SunriseMode::UpperLimb, SunriseMode::DiscCenter, SunriseMode::HinduRising];
                s.sunrise = pick(&all, v).unwrap_or(s.sunrise);
            }
            "gulika" => s.gulika_maandi = pick(&[GulikaMaandi::Jh, GulikaMaandi::Book], v).unwrap_or(s.gulika_maandi),
            "year" => s.dasa_year_days = v.parse().ok().filter(|d| *d > 300.0).unwrap_or(s.dasa_year_days),
            "rasi_year" => {
                s.rasi_dasa_year_days = v.parse().ok().filter(|d| *d > 300.0).unwrap_or(s.rasi_dasa_year_days)
            }
            "arudha_nodes" => s.arudha_nodes = v != "0",
            "arudha_exception" => s.arudha_exception = v != "0",
            "tropical" => s.tropical = v == "1",
            "dhruva_eq" => s.dhruva_equatorial = v == "1",
            "jh_parity" => s.jh_parity = v != "0",
            "padanadhamsa" => s.padanadhamsa_method2 = v == "2",
            "shadbala" => s.shadbala_method2 = v == "2",
            "shadbala_yuddha" => s.shadbala2_yuddha = v == "1",
            "padanadhamsa_al" => s.padanadhamsa_al_nodes = v == "nodes",
            _ => {}
        }
    }
    s
}

/// Display preferences that do not affect calculations.
#[derive(Clone, PartialEq, Debug)]
pub struct Prefs {
    /// The interface's language ([`crate::i18n`]).
    pub language: String,
    pub theme: ThemeChoice,
    /// 8 chara karakas (with Rahu) instead of 7.
    pub karakas8: bool,
    /// Text size of menus, popups and tool windows, relative to the default
    /// (the charts and main window keep their own sizes).
    pub popup_text_scale: f32,
    /// Zoom of the whole interface (desktop; also Ctrl + / Ctrl − / Ctrl 0).
    pub zoom: f32,
    /// South or North Indian charts, everywhere in the app.
    pub chart_layout: crate::chart_view::Layout,
    /// Last "on all charts" choice for Uranus–Pluto (also hides them from the
    /// table) and for arudha padas; used for new charts.
    pub show_outer: bool,
    pub show_arudhas: bool,
    /// Hints when the cursor rests on something (View ▸ Hints).
    pub hints: bool,
    /// New charts are saved as `.xml` (which keeps notes) rather than `.jhd`.
    pub save_xml: bool,
    /// House system of the Western page.
    pub house_system: jyotish::western::HouseSystem,
    /// Chiron and the main asteroids on the Western page.
    pub western_extras: jyotish::western::Extras,
    /// The variant each of `varga::VARIANT_BASES` opens from the main chart
    /// lists (the standard varga unless the user chose another).
    pub varga_defaults: [u32; 5],
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            language: crate::i18n::ENGLISH.into(),
            theme: ThemeChoice::Light,
            karakas8: true,
            popup_text_scale: 1.0,
            zoom: 1.0,
            chart_layout: crate::chart_view::Layout::South,
            show_outer: true,
            show_arudhas: false,
            hints: true,
            save_xml: false,
            house_system: Default::default(),
            western_extras: Default::default(),
            varga_defaults: jyotish::varga::VARIANT_BASES,
        }
    }
}

/// Smallest and largest menu/window text scale, and the step of the − / + buttons.
pub const POPUP_SCALE_RANGE: (f32, f32) = (0.8, 2.0);
const POPUP_SCALE_STEP: f32 = 0.1;

/// Smallest and largest interface zoom (egui's keyboard zoom keeps to these too).
pub const ZOOM_RANGE: (f32, f32) = (0.2, 5.0);
const ZOOM_STEP: f32 = 0.1;

/// Returns true when calculation settings changed.
pub fn settings_window(ctx: &Context, open: &mut bool, s: &mut Settings, prefs: &mut Prefs) -> bool {
    let before = *s;
    crate::widgets::window(ctx, "Settings").open(open).collapsible(false).resizable(false).show(ctx, |ui| {
        let n = crate::widgets::narrow(ctx);
        use crate::widgets::form_row as row;
        crate::widgets::form(ui, "settings", n, 0.0, |ui| {
            row(ui, n, "Ayanamsa", |ui| {
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("ayanamsa").selected_text(s.ayanamsa.label()).show_ui(ui, |ui| {
                        for a in Ayanamsa::ALL {
                            ui.selectable_value(&mut s.ayanamsa, a, a.label());
                        }
                    });
                    ui.checkbox(&mut s.tropical, tr("Tropical signs")).on_hover_text(trf!("Signs, houses, divisional charts and what follows from them in the tropical zodiac; nakshatras, and the dasas, tables and transits that come from them, stay sidereal by the ayanamsa. {keys} toggles it", keys = crate::app::keys("Ctrl+Shift+J")));
                });
            });
            // Only Ernst Wilhelm's ayanamsas have it.
            if s.ayanamsa.has_dhruva_equatorial() {
                row(ui, n, "", |ui| {
                    ui.checkbox(&mut s.dhruva_equatorial, tr("Use Dhruva equatorial longitude")).on_hover_text(tr(
                        "Nakshatras, and the dasas and tables that come from them, from the Dhruva equatorial \
                         longitude, as in Ernst Wilhelm's Kala: right ascension, with the galactic centre's in \
                         the middle of Mula. Signs and degrees stay as they are",
                    ));
                });
            }

            row(ui, n, tr("JH parity"), |ui| {
                ui.checkbox(&mut s.jh_parity, tr("Match Jagannatha Hora")).on_hover_text(tr(
                    "Imitate the older Swiss Ephemeris that Jagannatha Hora is built on: its Delta T and \
                     astro models, its ayanamsa without the precession-model offset (and a 0.007\" Lahiri \
                     trim), and the lagna from the mean ayanamsa. Off: the current Swiss Ephemeris as it is \
                     (positions move by fractions of an arcsecond, dasa dates by seconds to minutes)",
                ));
            });

            row(ui, n, tr("Rahu / Ketu"), |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut s.node, NodeType::Mean, tr("Mean node"));
                    ui.selectable_value(&mut s.node, NodeType::True, tr("True node"));
                });
            });

            row(ui, n, tr("Sunrise"), |ui| {
                egui::ComboBox::from_id_salt("sunrise")
                    .selected_text(match s.sunrise {
                        SunriseMode::UpperLimb => tr("Upper limb"),
                        SunriseMode::DiscCenter => tr("Disc centre"),
                        SunriseMode::HinduRising => tr("Disc centre, no refraction"),
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut s.sunrise, SunriseMode::UpperLimb, tr("Upper limb"));
                        ui.selectable_value(&mut s.sunrise, SunriseMode::DiscCenter, tr("Disc centre"));
                        ui.selectable_value(&mut s.sunrise, SunriseMode::HinduRising, tr("Disc centre, no refraction"));
                    });
            });

            row(ui, n, "Gulika / Maandi", |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut s.gulika_maandi, GulikaMaandi::Jh, tr("Gulika at start"))
                        .on_hover_text(tr("Gulika at the start of Saturn's part, Maandi at its middle"));
                    ui.selectable_value(&mut s.gulika_maandi, GulikaMaandi::Book, tr("Maandi at start"))
                        .on_hover_text(tr("Gulika at the middle of Saturn's part, Maandi at its start"));
                });
            });

            row(ui, n, tr("Year for nakshatra dasas"), |ui| {
                egui::ComboBox::from_id_salt("year")
                    .selected_text(year_label(s.dasa_year_days))
                    .show_ui(ui, |ui| {
                        for d in YEARS {
                            ui.selectable_value(&mut s.dasa_year_days, d, year_label(d));
                        }
                    })
                    .response
                    .on_hover_text(tr("Vimshottari and others"));
            });

            row(ui, n, tr("Year for rasi dasas"), |ui| {
                egui::ComboBox::from_id_salt("rasi_year")
                    .selected_text(year_label(s.rasi_dasa_year_days))
                    .show_ui(ui, |ui| {
                        for d in YEARS {
                            ui.selectable_value(&mut s.rasi_dasa_year_days, d, year_label(d));
                        }
                    })
                    .response
                    .on_hover_text(tr("Narayana and others"));
            });

            row(ui, n, "Shadbala", |ui| {
                let label = |m2: bool| if m2 { tr("Method 2") } else { tr("Method 1") };
                egui::ComboBox::from_id_salt("shadbala_method")
                    .selected_text(label(s.shadbala_method2))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut s.shadbala_method2, false, label(false))
                            .on_hover_text(tr("As Jagannatha Hora, after B.V. Raman"));
                        ui.selectable_value(&mut s.shadbala_method2, true, label(true)).on_hover_text(tr(
                            "Dig bala from the real MC, the whole aspects of Mercury and Jupiter in drik bala, \
                             chesta bala by the path travelled between conjunction and opposition, and the \
                             Sun's and Moon's chesta counted",
                        ));
                    })
                    .response
                    .on_hover_text(tr("How the six-fold strength of the planets is computed"));
            });

            row(ui, n, tr("Padanadhamsa years"), |ui| {
                let label = |m2: bool| if m2 { tr("Method 2") } else { tr("Method 1") };
                egui::ComboBox::from_id_salt("padanadhamsa")
                    .selected_text(label(s.padanadhamsa_method2))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut s.padanadhamsa_method2, false, label(false))
                            .on_hover_text(tr("12 years with the sign's lord in the sign, 10 with it in the 7th"));
                        ui.selectable_value(&mut s.padanadhamsa_method2, true, label(true))
                            .on_hover_text(tr("The plain count, 1 year with the lord in the sign, 7 with it in \
                             the 7th"));
                    })
                    .response
                    .on_hover_text(tr(
                        "Jaimini ▸ Padanadhamsa: the years of a sign whose lord (in the navamsa) is in it or in \
                         the 7th from it",
                    ));
            });

            row(ui, n, tr("Padanadhamsa arudha lagna"), |ui| {
                let label = |nodes: bool| if nodes { tr("Stronger lord") } else { tr("Mars / Saturn") };
                egui::ComboBox::from_id_salt("padanadhamsa_al")
                    .selected_text(label(s.padanadhamsa_al_nodes))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut s.padanadhamsa_al_nodes, false, label(false))
                            .on_hover_text(tr("Scorpio's lord is Mars and Aquarius' Saturn"));
                        ui.selectable_value(&mut s.padanadhamsa_al_nodes, true, label(true)).on_hover_text(tr(
                            "The stronger of Mars and Ketu for Scorpio, of Saturn and Rahu for Aquarius",
                        ));
                    })
                    .response
                    .on_hover_text(tr(
                        "Jaimini ▸ Padanadhamsa starts from the navamsa sign of the arudha lagna's lord: the lord \
                         used to find the arudha lagna of a Scorpio or Aquarius lagna",
                    ));
            });

            row(ui, n, "Arudha padas", |ui| {
                ui.vertical(|ui| {
                    ui.checkbox(&mut s.arudha_nodes, tr("Use Rahu/Ketu when stronger")).on_hover_text(tr(
                        "Arudhas of Aquarius and Scorpio from the stronger of Saturn/Rahu and Mars/Ketu; \
                         off: always Saturn and Mars",
                    ));
                    ui.checkbox(&mut s.arudha_exception, tr("Use exceptions in Arudhas"))
                        .on_hover_text(tr("A pada falling in the 1st or 7th from its house moves to the 10th"));
                });
            });

            row(ui, n, "Chara karakas", |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut prefs.karakas8, false, "7 karakas");
                    ui.selectable_value(&mut prefs.karakas8, true, tr("8 karakas (with Rahu)"));
                });
            });

            row(ui, n, tr("Save new charts as"), |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut prefs.save_xml, false, ".jhd")
                        .on_hover_text(tr("Jagannatha Hora's format (no notes)"));
                    ui.selectable_value(&mut prefs.save_xml, true, ".xml").on_hover_text(tr(
                        "XML birth data, which keeps notes: File ▸ Notes works before the first save",
                    ));
                });
            });

            row(ui, n, tr("Language"), |ui| {
                egui::ComboBox::from_id_salt("language").selected_text(crate::i18n::current_name()).show_ui(ui, |ui| {
                    for (code, name) in crate::i18n::languages() {
                        ui.selectable_value(&mut prefs.language, code, name);
                    }
                });
            })
            .on_hover_text(tr("What a language does not translate stays in English"));

            row(ui, n, tr("Appearance"), |ui| {
                ui.horizontal(|ui| {
                    for t in ThemeChoice::ALL {
                        ui.selectable_value(&mut prefs.theme, t, tr(t.label()));
                    }
                });
            })
            .on_hover_text(trf!("{keys} toggles light/dark", keys = crate::app::keys("Ctrl+Shift+U")));

            row(ui, n, tr("Chart style"), |ui| {
                ui.horizontal(|ui| {
                    use crate::chart_view::Layout;
                    ui.selectable_value(&mut prefs.chart_layout, Layout::South, tr("South Indian"));
                    ui.selectable_value(&mut prefs.chart_layout, Layout::North, tr("North Indian"));
                });
            })
            .on_hover_text(trf!("{keys} toggles South/North", keys = crate::app::keys("Ctrl+Shift+Y")));

            row(ui, n, tr("Text size"), |ui| {
                ui.horizontal(|ui| {
                    let (lo, hi) = POPUP_SCALE_RANGE;
                    let v = &mut prefs.popup_text_scale;
                    if ui.add_enabled(*v > lo + 0.001, egui::Button::new(" − ")).clicked() {
                        *v = ((*v - POPUP_SCALE_STEP) * 10.0).round() / 10.0;
                    }
                    ui.label(format!("{:.0}%", *v * 100.0));
                    if ui.add_enabled(*v < hi - 0.001, egui::Button::new(" + ")).clicked() {
                        *v = ((*v + POPUP_SCALE_STEP) * 10.0).round() / 10.0;
                    }
                    if (*v - 1.0).abs() > 0.001 && ui.small_button(tr("Reset")).clicked() {
                        *v = 1.0;
                    }
                });
            })
            .on_hover_text(tr("Text size of menus and lists"));

            // Phones keep their own layout sizes.
            #[cfg(not(target_os = "android"))]
            row(ui, n, tr("Interface scale"), |ui| {
                ui.horizontal(|ui| {
                    let v = &mut prefs.zoom;
                    if ui.add_enabled(*v > 0.5 + 0.001, egui::Button::new(" − ")).clicked() {
                        *v = ((*v - ZOOM_STEP) * 10.0).round() / 10.0;
                    }
                    ui.label(format!("{:.0}%", *v * 100.0));
                    if ui.add_enabled(*v < 3.0 - 0.001, egui::Button::new(" + ")).clicked() {
                        *v = ((*v + ZOOM_STEP) * 10.0).round() / 10.0;
                    }
                    if (*v - 1.0).abs() > 0.001 && ui.small_button(tr("Reset")).clicked() {
                        *v = 1.0;
                    }
                });
            })
            .on_hover_text(tr("You can adjust with: Ctrl + and Ctrl − (Ctrl 0 resets)"));
        });
        ui.separator();
        if ui.button(tr("Restore default settings")).clicked() {
            *s = Settings::default();
        }
    });
    *s != before
}

/// US states by their postal abbreviations.
const US_STATES: [(&str, &str); 51] = [
    ("AL", "Alabama"),
    ("AK", "Alaska"),
    ("AZ", "Arizona"),
    ("AR", "Arkansas"),
    ("CA", "California"),
    ("CO", "Colorado"),
    ("CT", "Connecticut"),
    ("DE", "Delaware"),
    ("DC", "Washington, D.C."),
    ("FL", "Florida"),
    ("GA", "Georgia"),
    ("HI", "Hawaii"),
    ("ID", "Idaho"),
    ("IL", "Illinois"),
    ("IN", "Indiana"),
    ("IA", "Iowa"),
    ("KS", "Kansas"),
    ("KY", "Kentucky"),
    ("LA", "Louisiana"),
    ("ME", "Maine"),
    ("MD", "Maryland"),
    ("MA", "Massachusetts"),
    ("MI", "Michigan"),
    ("MN", "Minnesota"),
    ("MS", "Mississippi"),
    ("MO", "Missouri"),
    ("MT", "Montana"),
    ("NE", "Nebraska"),
    ("NV", "Nevada"),
    ("NH", "New Hampshire"),
    ("NJ", "New Jersey"),
    ("NM", "New Mexico"),
    ("NY", "New York"),
    ("NC", "North Carolina"),
    ("ND", "North Dakota"),
    ("OH", "Ohio"),
    ("OK", "Oklahoma"),
    ("OR", "Oregon"),
    ("PA", "Pennsylvania"),
    ("RI", "Rhode Island"),
    ("SC", "South Carolina"),
    ("SD", "South Dakota"),
    ("TN", "Tennessee"),
    ("TX", "Texas"),
    ("UT", "Utah"),
    ("VT", "Vermont"),
    ("VA", "Virginia"),
    ("WA", "Washington"),
    ("WV", "West Virginia"),
    ("WI", "Wisconsin"),
    ("WY", "Wyoming"),
];

/// How many of the comma-separated parts of `region` ("CA, USA", "Scotland",
/// "Ontario, Canada") name `p`'s state or country.
fn region_matches(region: &str, p: &Place) -> usize {
    let country = match p.country_code.as_str() {
        "US" => vec!["usa", "us", "u.s.a.", "u.s.", "united states", "america"],
        "GB" => vec!["uk", "u.k.", "united kingdom", "great britain", "britain", "england", "scotland", "wales"],
        _ => Vec::new(),
    };
    region
        .split(',')
        .map(|part| part.trim().to_lowercase())
        .filter(|part| !part.is_empty())
        .filter(|part| {
            let state = (p.country_code == "US")
                .then(|| US_STATES.iter().find(|(abbr, _)| abbr.eq_ignore_ascii_case(part)))
                .flatten()
                .is_some_and(|(_, name)| name.eq_ignore_ascii_case(&p.admin1));
            state
                || country.contains(&part.as_str())
                || part.eq_ignore_ascii_case(&p.country_code) && part.len() == 2 && p.country_code != "US"
                || p.country.to_lowercase() == *part
                || p.admin1.to_lowercase() == *part
        })
        .count()
}

#[cfg(test)]
mod tests {

    /// One-line clipboard data: the place found by name, the region picking
    /// the right one ("CA, USA"), and the zone from the place list.
    #[test]
    fn single_line_places() {
        let fill = |text: &str| {
            let mut form = BirthForm::from_birth(&BirthData::default());
            form.fill_from(&crate::import::parse(text));
            form
        };
        let f = fill("Jennifer Aniston, 11 Feb 1969, 22:22, PST +8.00 Sherman Oaks, CA, USA");
        assert_eq!((f.city.as_str(), f.country.as_str()), ("Sherman Oaks", "United States"));
        assert_eq!(f.tz_id.as_deref(), Some("America/Los_Angeles"));
        assert_eq!((f.tz, f.dst, f.hour, f.minute), (-8.0, 0.0, 22, 22));
        let f = fill("Steve Jobs, born at 7:15pm (+8:00 PST) on 24 February 1955, San Francisco, CA, USA");
        assert_eq!((f.city.as_str(), f.tz_id.as_deref()), ("San Francisco", Some("America/Los_Angeles")));
        assert_eq!((f.year, f.month, f.day, f.hour, f.minute), (1955, 2, 24, 19, 15));
        assert!(f.lat_deg == 37 && f.north && f.lon_deg == 122 && !f.east);
        // "CA" alone is not taken for Canada when a US state fits too.
        let f = fill("X, 1 Jan 1980, 12:00, Paris, TX, USA");
        assert_eq!((f.city.as_str(), f.country.as_str()), ("Paris", "United States"));
    }

    use super::*;

    /// Timezone search: zone, daylight saving and local mean time from the
    /// coordinates alone.
    #[test]
    fn timezone_from_coordinates() {
        let at = |latitude: f64, longitude: f64, year: i32, month: u32| {
            let datetime = DateTime { year, month, day: 1, hour: 12, minute: 0, second: 0.0 };
            let mut f = BirthForm::from_birth(&BirthData { latitude, longitude, datetime, ..Default::default() });
            f.search_zone();
            f.refresh_zone();
            f
        };
        // Boston: daylight saving in July, none in January.
        let mut f = at(42.35, -71.05, 1980, 7);
        assert_eq!((f.tz, f.dst, f.city.as_str()), (-5.0, 1.0, ""));
        f.month = 1;
        f.refresh_zone();
        assert_eq!((f.tz, f.dst), (-5.0, 0.0));
        // Before standard time: Boston's own mean time, not New York's.
        f.year = 1850;
        f.refresh_zone();
        assert!((f.tz - f.coordinates().1 / 15.0).abs() < 1e-9 && f.dst == 0.0, "{}", f.tz);
        assert!(f.zone_note.contains("-4:44:12"), "{}", f.zone_note);
        // Other coordinates typed afterwards: the zone follows them.
        (f.year, f.lat_deg, f.lon_deg, f.east) = (1980, 28, 77, true);
        f.refresh_zone();
        assert_eq!(f.tz, 5.5);
        // Choosing a city ends the search by coordinates.
        f.choose(places::search("London", "United Kingdom", 1)[0]);
        f.refresh_zone();
        assert_eq!((f.tz, f.searched_at), (0.0, None));
        // Mid-ocean: nothing is found and the zone stays as it was.
        let f = at(-40.0, -120.0, 1980, 7);
        assert!(f.tz_id.is_none() && f.tz == 0.0 && f.zone_note.contains("500"), "{}", f.zone_note);
    }

    /// A chosen city before standard time: its own mean time, not that of the
    /// zone's main city, and following the longitude if it is corrected.
    #[test]
    fn city_local_mean_time() {
        let datetime = DateTime { year: 1850, month: 1, day: 1, hour: 12, minute: 0, second: 0.0 };
        let mut f = BirthForm::from_birth(&BirthData { datetime, ..Default::default() });
        let boston = places::search("Boston", "United States", 1)[0];
        f.choose(boston);
        f.refresh_zone();
        assert_eq!((f.tz_id.as_deref(), f.dst), (Some("America/New_York"), 0.0));
        assert!((f.tz - boston.longitude / 15.0).abs() * 3600.0 < 0.1, "{}", f.tz);
        (f.lon_deg, f.lon_min, f.lon_sec) = (71, 0, 0);
        f.refresh_zone();
        assert!((f.tz + 71.0 / 15.0).abs() < 1e-9, "{}", f.tz);
        // Standard time as before.
        f.year = 1900;
        f.refresh_zone();
        assert_eq!(f.tz, -5.0);
    }

    /// Pasted Astro-Databank data for a place not in the list (a hospital in
    /// Queens) fills the pasted coordinates and a New York time zone, giving
    /// the same chart as JH's file for it (`tests/fixtures/dTrump.jhd`).
    #[test]
    fn clipboard_with_unknown_place_uses_its_coordinates() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
        let text = std::fs::read_to_string(dir.join("Clipboard_debug1.txt")).unwrap();
        // Start from another chart's data, as when a chart is already open.
        let blair = jyotish::fileio::load(&dir.join("TonyBlair.jhd")).unwrap();
        let mut form = BirthForm::from_birth(&blair);
        form.fill_from(&crate::import::parse(&text));
        let ours = form.to_birth(&blair);
        let jh = jyotish::fileio::load(&dir.join("dTrump.jhd")).unwrap();
        assert_eq!(ours.datetime, jh.datetime);
        assert_eq!(ours.utc_offset(), jh.utc_offset());
        assert!((ours.latitude - jh.latitude).abs() * 3600.0 < 0.5, "{} vs {}", ours.latitude, jh.latitude);
        assert!((ours.longitude - jh.longitude).abs() * 3600.0 < 0.5, "{} vs {}", ours.longitude, jh.longitude);
        assert_eq!(ours.city, "Jamaica Hospital Queens (Queens County)");
        assert_eq!(ours.name, "Donald Trump");
        assert!(ours.country.starts_with("New York"), "{}", ours.country);
    }

    /// Birth data as books print it under a chart (`bugs/clipboard
    /// books`): cast from the pasted text, each chart has the Sun, Moon and
    /// ascendant of the book's wheel (tropical). The Brasília wheel was cast
    /// for other coordinates than its caption gives, so its ascendant is left
    /// out.
    #[test]
    fn clipboard_from_books() {
        use jyotish::chart::Body;
        use jyotish::Planet::{Moon, Sun};
        let dms = |sign: u32, d: u32, m: u32| sign as f64 * 30.0 + d as f64 + m as f64 / 60.0;
        // Text, city, country, Sun, Moon, ascendant.
        type Case<'a> = (&'a str, &'a str, &'a str, f64, f64, Option<f64>);
        let cases: [Case; 5] = [
            (
                "September 7,1822,\n4:35 p.m. LMT,\nYpiranga, 23S30, 46W30",
                "Ypiranga",
                "Brazil",
                dms(5, 14, 34),
                dms(2, 7, 2),
                Some(dms(10, 28, 14)),
            ),
            ("April 21, 1960, 9:45 a.m. BZ2\n47W53,15S27", "Fercal", "Brazil", dms(1, 1, 24), dms(11, 9, 23), None),
            (
                "April 25,1500, 39W 05,16S26,\n10:30 a.m. LMT",
                "Porto Seguro",
                "Brazil",
                dms(1, 14, 19),
                dms(0, 11, 32),
                Some(dms(3, 12, 5)),
            ),
            (
                "September 20, 862 A.D., 11:52 a.m. LMT, Novgorod",
                "Velikiy Novgorod",
                "Russia",
                dms(6, 1, 16),
                dms(3, 5, 30),
                Some(dms(7, 27, 36)),
            ),
            (
                "November 7,1917,10:00 a.m. EEDT/LMT, 6:59 a.m. GMT; St. Petersburg\n",
                "Saint Petersburg",
                "Russia",
                dms(7, 14, 18),
                dms(4, 20, 38),
                Some(dms(7, 26, 4)),
            ),
        ];
        let tropical = Settings { tropical: true, ..Default::default() };
        for (text, city, country, sun, moon, asc) in cases {
            let mut form = BirthForm::from_birth(&BirthData::default());
            form.fill_from(&crate::import::parse(text));
            assert_eq!((form.city.as_str(), form.country.as_str()), (city, country), "{text}");
            let chart = jyotish::Chart::compute(&form.to_birth(&BirthData::default()), tropical).unwrap();
            let mut checks = vec![(Body::Planet(Sun), sun), (Body::Planet(Moon), moon)];
            checks.extend(asc.map(|a| (Body::Lagna, a)));
            let differ = crate::import::check_positions(&checks, |b| chart.lon(b));
            assert!(differ.is_empty(), "{city}: {differ:?}");
        }
    }

    /// Captions of an Indian book fill the form: the place, zone and gender.
    #[test]
    fn clipboard_from_indian_book() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/clipboard/bookCaptions.txt");
        let text = std::fs::read_to_string(path).unwrap();
        let forms: Vec<BirthForm> = text
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| {
                let mut f = BirthForm::from_birth(&BirthData::default());
                f.fill_from(&crate::import::parse(l));
                f
            })
            .collect();
        // Only a place name: its coordinates and zone are looked up.
        let delhi = &forms[1];
        assert_eq!((delhi.city.as_str(), delhi.country.as_str()), ("Delhi", "India"));
        assert_eq!((delhi.tz, delhi.dst, delhi.lat_deg, delhi.lon_deg), (5.5, 0.0, 28, 77));
        assert_eq!(delhi.gender, Some(jyotish::birth::Gender::Male));
        // Prof. B. Suryanarain Rao: LMT of 84 E.
        let rao = forms[6].to_birth(&BirthData::default());
        assert_eq!(rao.name, "Prof. B. Suryanarain Rao");
        assert_eq!((rao.datetime.year, rao.datetime.month, rao.datetime.day), (1856, 2, 12));
        assert_eq!((rao.datetime.hour, rao.datetime.minute), (12, 21));
        assert!((rao.utc_offset() - 84.0 / 15.0).abs() < 1e-9);
        assert_eq!((rao.latitude, rao.longitude, rao.country.as_str()), (18.0, 84.0, "India"));
        // GMT in Dorset.
        assert_eq!((forms[7].tz + forms[7].dst, forms[7].country.as_str()), (0.0, "United Kingdom"));
    }

    #[test]
    fn settings_pref_roundtrip() {
        let d = Settings::default();
        assert_eq!(settings_from_pref(&settings_to_pref(&d)), d);
        let s = Settings {
            ayanamsa: Ayanamsa::ALL[3],
            node: NodeType::True,
            sunrise: SunriseMode::UpperLimb,
            gulika_maandi: GulikaMaandi::Book,
            dasa_year_days: 360.0,
            rasi_dasa_year_days: 365.25,
            arudha_nodes: false,
            arudha_exception: false,
            tropical: true,
            jh_parity: false,
            dhruva_equatorial: true,
            padanadhamsa_method2: true,
            padanadhamsa_al_nodes: true,
            shadbala_method2: true,
            shadbala2_yuddha: true,
        };
        assert_eq!(settings_from_pref(&settings_to_pref(&s)), s);
        // Unknown or damaged entries keep the defaults.
        assert_eq!(settings_from_pref("ayanamsa=Nope;year=abc;x=1"), d);
    }

    #[test]
    fn choosing_a_city_fills_place_and_historical_zone() {
        let b = BirthData {
            datetime: DateTime { year: 1953, month: 5, day: 6, hour: 6, minute: 10, second: 0.0 },
            ..Default::default()
        };
        let mut form = BirthForm::from_birth(&b);
        form.city = "edinburgh".into();
        form.update_matches();
        let first = form.matches[0];
        form.choose(first);
        form.refresh_zone();
        assert_eq!((form.city.as_str(), form.country.as_str()), ("Edinburgh", "United Kingdom"));
        assert_eq!((form.lat_deg, form.lat_min, form.north), (55, 57, true));
        assert_eq!((form.lon_deg, form.lon_min, form.east), (3, 11, false));
        assert_eq!((form.tz, form.dst), (0.0, 1.0)); // BST in May 1953

        // Changing the date to winter re-resolves daylight saving.
        form.month = 1;
        form.refresh_zone();
        assert_eq!((form.tz, form.dst), (0.0, 0.0));

        // A manual edit stops the automatic zone.
        form.tz_id = None;
        form.month = 6;
        form.refresh_zone();
        assert_eq!(form.dst, 0.0);
    }
}
