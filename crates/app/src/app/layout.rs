//! The main panels' choices (each chart's varga, style, points and labels;
//! each dasa panel's dasa and level; which tables show an annual chart),
//! remembered between sessions and given to new tabs.

use super::*;

/// A dasa panel's choices without its place in the list.
#[derive(Clone, Copy)]
pub(super) struct DasaLayout {
    choice: DasaChoice,
    level: usize,
    tp: bool,
    varsha: bool,
    age: bool,
    /// Not saved between sessions: a nakshatra start chosen for one chart.
    start: jyotish::dasa::NakStart,
}

impl DasaLayout {
    fn of(d: &DasaPanel) -> DasaLayout {
        DasaLayout { choice: d.choice, level: d.level, tp: d.tp, varsha: d.varsha, age: d.age, start: d.start }
    }

    fn panel(&self) -> DasaPanel {
        DasaPanel {
            level: self.level,
            tp: self.tp,
            varsha: self.varsha,
            age: self.age,
            start: self.start,
            ..DasaPanel::new(self.choice)
        }
    }
}

#[derive(Clone)]
pub(super) struct PanelLayout {
    slots: [ChartOptions; SLOTS],
    dasa: [DasaLayout; 7],
    table_tp: [bool; 4],
    table_varsha: [bool; 4],
}

impl Default for PanelLayout {
    fn default() -> Self {
        PanelLayout {
            slots: std::array::from_fn(default_slot),
            dasa: std::array::from_fn(|i| DasaLayout::of(&default_dasa(i))),
            table_tp: DEFAULT_TABLE_TP,
            table_varsha: DEFAULT_TABLE_VARSHA,
        }
    }
}

/// Chart slots, `|` between slots: "v=9,style=c,lagnas=1,…".
const PREF_SLOTS: &str = "chart_slots";
/// Dasa panels, `|` between panels: "dasa=Yogini,level=2,tp=0,…".
const PREF_DASAS: &str = "dasa_panels";
/// Tables showing the TP / Varshaphala chart: "0100,0001".
const PREF_TABLES: &str = "table_annual";

fn flag(b: bool) -> &'static str {
    if b {
        "1"
    } else {
        "0"
    }
}

fn flags(v: &[bool]) -> String {
    v.iter().map(|&b| flag(b)).collect()
}

/// "key=value" pairs of a slot or panel.
fn pairs(s: &str) -> impl Iterator<Item = (&str, &str)> {
    s.split(',').filter_map(|p| p.split_once('='))
}

impl PanelLayout {
    /// The choices of a tab's panels.
    pub(super) fn of(tab: &Tab) -> PanelLayout {
        PanelLayout {
            // No aspect highlight or rotation carried over.
            slots: tab.slots.map(|s| ChartOptions { highlight: None, rotate_to: None, ..s }),
            dasa: tab.dasa.each_ref().map(DasaLayout::of),
            table_tp: tab.table_tp,
            table_varsha: tab.table_varsha,
        }
    }

    /// Change every chart slot.
    pub(super) fn set_on_all(&mut self, mut f: impl FnMut(&mut ChartOptions)) {
        self.slots.iter_mut().for_each(&mut f);
    }

    pub(super) fn slots(&self) -> [ChartOptions; SLOTS] {
        self.slots
    }

    pub(super) fn dasa(&self) -> [DasaPanel; 7] {
        self.dasa.each_ref().map(DasaLayout::panel)
    }

    pub(super) fn tables(&self) -> ([bool; 4], [bool; 4]) {
        (self.table_tp, self.table_varsha)
    }

    /// Give a tab these choices (Import settings).
    pub(super) fn apply(&self, tab: &mut Tab) {
        tab.slots = self.slots();
        tab.dasa = self.dasa();
        (tab.table_tp, tab.table_varsha) = self.tables();
        tab.menu_target = [None; SLOTS];
    }

    pub(super) fn save(&self, storage: &mut dyn eframe::Storage) {
        let slots: Vec<String> = self
            .slots
            .iter()
            .map(|o| {
                let style = match o.style {
                    ChartStyle::Detailed => "d",
                    ChartStyle::Compact => "c",
                };
                format!(
                    "v={},style={style},outer={},arudhas={},lagnas={},upagrahas={},varnadas={},birth={},karakas={},hl={},\
                     yogi={},dagdha={},nn={},bb={},tp={},varsha={},chalit={},houses={}",
                    o.varga,
                    flag(o.show_outer),
                    flag(o.show_arudhas),
                    flag(o.show_special_lagnas),
                    flag(o.show_upagrahas),
                    flag(o.show_varnadas),
                    flag(o.show_birth_data),
                    flag(o.show_karakas),
                    flag(o.show_hora_lord),
                    flag(o.show_yogi),
                    flag(o.show_dagdha),
                    flag(o.show_other_node),
                    flag(o.show_bhrigu_bindu),
                    flag(o.tp),
                    flag(o.varsha),
                    flag(o.chalit),
                    o.chalit_houses.key(),
                )
            })
            .collect();
        storage.set_string(PREF_SLOTS, slots.join("|"));
        let dasas: Vec<String> = self
            .dasa
            .iter()
            .map(|d| {
                format!(
                    "dasa={},level={},tp={},varsha={},age={}",
                    d.choice.title(),
                    d.level,
                    flag(d.tp),
                    flag(d.varsha),
                    flag(d.age)
                )
            })
            .collect();
        storage.set_string(PREF_DASAS, dasas.join("|"));
        storage.set_string(PREF_TABLES, format!("{},{}", flags(&self.table_tp), flags(&self.table_varsha)));
    }

    /// From storage, or None if nothing was saved (older versions); anything
    /// missing or unknown keeps its default.
    pub(super) fn load(storage: &dyn eframe::Storage) -> Option<PanelLayout> {
        let (slots, dasas, tables) =
            (storage.get_string(PREF_SLOTS), storage.get_string(PREF_DASAS), storage.get_string(PREF_TABLES));
        if slots.is_none() && dasas.is_none() && tables.is_none() {
            return None;
        }
        let mut layout = PanelLayout::default();
        for (o, s) in layout.slots.iter_mut().zip(slots.as_deref().unwrap_or("").split('|')) {
            for (k, v) in pairs(s) {
                let on = v == "1";
                match k {
                    "v" => {
                        if let Some(n) = v.parse().ok().filter(|n| varga::VARGAS.contains(n)) {
                            o.varga = n;
                        }
                    }
                    "style" => match v {
                        "d" => o.style = ChartStyle::Detailed,
                        "c" => o.style = ChartStyle::Compact,
                        _ => {}
                    },
                    "outer" => o.show_outer = on,
                    "arudhas" => o.show_arudhas = on,
                    "lagnas" => o.show_special_lagnas = on,
                    "upagrahas" => o.show_upagrahas = on,
                    "varnadas" => o.show_varnadas = on,
                    "birth" => o.show_birth_data = on,
                    "karakas" => o.show_karakas = on,
                    "hl" => o.show_hora_lord = on,
                    "yogi" => o.show_yogi = on,
                    "dagdha" => o.show_dagdha = on,
                    "nn" => o.show_other_node = on,
                    "bb" => o.show_bhrigu_bindu = on,
                    "tp" => o.tp = on,
                    "varsha" => o.varsha = on,
                    "chalit" => o.chalit = on,
                    "houses" => {
                        if let Some(h) = jyotish::western::HouseSystem::from_key(v) {
                            o.chalit_houses = h;
                        }
                    }
                    _ => {}
                }
            }
            // One annual chart at most.
            if o.tp && o.varsha {
                o.varsha = false;
            }
        }
        for (d, s) in layout.dasa.iter_mut().zip(dasas.as_deref().unwrap_or("").split('|')) {
            for (k, v) in pairs(s) {
                match k {
                    "dasa" => {
                        if let Some(c) = DasaChoice::all().into_iter().find(|c| c.title() == v) {
                            d.choice = c;
                        }
                    }
                    "level" => {
                        if let Some(n) = v.parse().ok().filter(|n| (1..=5).contains(n)) {
                            d.level = n;
                        }
                    }
                    "tp" => d.tp = v == "1",
                    "varsha" => d.varsha = v == "1",
                    "age" => d.age = v == "1",
                    _ => {}
                }
            }
        }
        if let Some((tp, varsha)) = tables.as_deref().and_then(|t| t.split_once(',')) {
            for (dst, src) in [(&mut layout.table_tp, tp), (&mut layout.table_varsha, varsha)] {
                for (b, c) in dst.iter_mut().zip(src.chars()) {
                    *b = c == '1';
                }
            }
        }
        Some(layout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_round_trips() {
        let mut l = PanelLayout::default();
        l.slots[0].show_special_lagnas = true;
        l.slots[0].show_upagrahas = true;
        l.slots[1].varga = 60;
        l.slots[2].style = ChartStyle::Detailed;
        l.slots[TP_SLOTS].chalit = true;
        l.slots[TP_SLOTS].chalit_houses = jyotish::western::HouseSystem::Placidus;
        l.dasa[1].choice = DasaChoice::Yogini;
        l.dasa[0].choice = DasaChoice::Narayana(9);
        l.dasa[0].level = 3;
        l.dasa[2].age = false;
        l.table_tp[0] = true;
        let mut map = PrefMap::default();
        l.save(&mut map);
        let back = PanelLayout::load(&map).expect("saved");
        assert!(back.slots == l.slots);
        for (a, b) in back.dasa.iter().zip(&l.dasa) {
            assert!(a.choice == b.choice && a.level == b.level && a.tp == b.tp);
            assert!(a.varsha == b.varsha && a.age == b.age);
        }
        assert_eq!(back.tables(), l.tables());
        assert!(PanelLayout::load(&PrefMap::default()).is_none());
    }
}
