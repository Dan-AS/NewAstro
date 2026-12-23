//! Small windows of the main window: keyboard shortcuts, the chart library
//! (Android's Saved charts, the desktop's Chart Browser) with its filter,
//! and on Android the storage prompt.

use super::*;
use crate::chart_index::{self, Aspect, Basis, Cmp, Condition, Filter, Index, Place, Subject};
use crate::descriptions::WESTERN;
use crate::i18n::tr;
use jyotish::western;
use jyotish::Rasi;

/// Android: offer once to keep charts in Documents/NewAstro.
#[cfg(target_os = "android")]
pub(super) fn storage_prompt(ctx: &egui::Context, open: &mut bool) {
    let mut done = false;
    egui::Modal::new(egui::Id::new("storage_prompt")).show(ctx, |ui| {
        ui.set_max_width((ctx.content_rect().width() - 48.0).min(420.0));
        ui.heading(tr("Where to keep charts"));
        ui.add_space(4.0);
        ui.label(tr(
            "NewAstro can keep saved charts in Documents/NewAstro, where file managers and your computer can \
             see them, they survive uninstalling the app, and .jhd or .xml files copied there can be opened.",
        ));
        ui.add_space(4.0);
        ui.label(tr("This needs \"All files access\": switch it on in the page that opens, then come back."));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button(tr("Allow…")).clicked() {
                crate::platform::ask_shared_storage();
                done = true;
            }
            if ui.button(tr("Not now")).clicked() {
                done = true;
            }
        });
        ui.small(tr("You can change this later in Open (Saved charts)."));
    });
    if done {
        crate::platform::storage_prompt_done();
        *open = false;
    }
}

/// The Saved charts window's state: the search, the folders opened, the
/// files found (scanned when the window opens, after a delete and on
/// Refresh, not every frame: a large library takes a while to walk), and
/// the chart filter with the index it searches.
#[derive(Default)]
pub(super) struct Library {
    pub query: String,
    expanded: std::collections::HashSet<PathBuf>,
    cache: Option<LibraryCache>,
    /// The chart filter, and whether its window is open.
    pub filter: Filter,
    pub filter_open: bool,
    /// The charts' positions, with the folder they are of.
    index: Option<(PathBuf, Index)>,
    /// Whether `index` was checked against the files since they were last
    /// listed (charts saved, changed or deleted since are then indexed).
    index_checked: bool,
    build: Option<chart_index::Build>,
    /// The names in the `.xml` files (from the index, whatever settings it
    /// was made with), by path from the folder they are of.
    names: Option<(PathBuf, std::collections::HashMap<PathBuf, String>)>,
    /// How many charts the filter (and search) let through, for the filter window.
    matched: Option<usize>,
    /// The filter window was just opened: put it beside the list (moving
    /// both) if the screen is wide enough.
    pub arrange: bool,
    /// Where the list and the filter window were last drawn.
    list_rect: Option<egui::Rect>,
    filter_w: Option<f32>,
}

impl Library {
    /// Keep the index of `dir` up to date (on a background thread) for
    /// `basis`: it gives the filter its positions and the list the names
    /// in the `.xml` files. The index found before stays in use meanwhile.
    fn tend_index(&mut self, ctx: &egui::Context, dir: &std::path::Path, basis: &Basis) {
        if let Some(index) = self.build.as_ref().and_then(|b| b.result()) {
            let b = self.build.take().expect("running");
            self.index_checked = b.dir == dir && b.key == index.key();
            let names = index.names().map(|(p, n)| (p.to_path_buf(), n.to_string())).collect();
            self.names = Some((b.dir.clone(), names));
            if let Some(c) = &mut self.cache {
                c.named = false;
            }
            self.index = Some((b.dir.clone(), index));
        }
        let key = chart_index::settings_key(basis);
        let current = self.index.as_ref().is_some_and(|(d, i)| d == dir && i.key() == key) && self.index_checked;
        let building = self.build.as_ref().is_some_and(|b| b.dir == dir && b.key == key);
        if !current && !building {
            let old = self.index.as_ref().filter(|(d, _)| d == dir).map(|(_, i)| i.clone());
            let repaint = ctx.clone();
            let store = crate::platform::data_dir();
            self.build = Some(chart_index::Build::start(dir, *basis, old, store, move || repaint.request_repaint()));
        }
        if self.build.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    /// The index of `dir` for `basis`, if there is one.
    fn index_of(&self, dir: &std::path::Path, basis: &Basis) -> Option<&Index> {
        let key = chart_index::settings_key(basis);
        self.index.as_ref().filter(|(d, i)| d == dir && i.key() == key).map(|(_, i)| i)
    }
}

/// What the Saved charts window asks for.
pub(super) enum LibraryAction {
    Open(PathBuf),
    /// Desktop: pick the folder to browse.
    #[cfg_attr(target_os = "android", allow(dead_code))]
    ChooseFolder,
}

/// The Saved charts window's title.
// i18n: translated where shown.
pub(super) const LIBRARY_TITLE: &str = if cfg!(target_os = "android") { "Saved charts" } else { "Chart Browser" };

struct LibraryCache {
    dir: PathBuf,
    tree: Folder,
    /// Every file with its path from `dir` without the extension and its
    /// name (if the file has one), squashed for searching.
    all: Vec<(PathBuf, String)>,
    /// The names in the `.xml` files, by path from `dir`; files are listed
    /// by their name, else their file name.
    names: std::collections::HashMap<PathBuf, String>,
    /// Whether `names` was taken from the latest index.
    named: bool,
}

/// A folder of the library: its subfolders by name and its files.
#[derive(Default)]
struct Folder {
    folders: std::collections::BTreeMap<String, Folder>,
    files: Vec<PathBuf>,
    /// Files in it and below.
    count: usize,
}

/// A row of the list: a folder (opened or not) or a file.
enum Row<'a> {
    Folder { rel: PathBuf, name: &'a str, depth: usize, count: usize, open: bool },
    File { path: &'a PathBuf, depth: usize, folder: Option<String> },
}

/// Case and spaces ignored ("tony blair" finds TonyBlair.jhd).
fn squash(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase).collect()
}

impl LibraryCache {
    fn scan(dir: &std::path::Path) -> LibraryCache {
        let mut files = chart_index::chart_files(dir);
        let rel = |f: &PathBuf| f.strip_prefix(dir).unwrap_or(f).to_path_buf();
        files.sort_by_key(|f| rel(f).to_string_lossy().to_lowercase());
        let mut tree = Folder::default();
        for f in &files {
            let mut node = &mut tree;
            node.count += 1;
            if let Some(parent) = rel(f).parent() {
                for part in parent.iter() {
                    node = node.folders.entry(part.to_string_lossy().into_owned()).or_default();
                    node.count += 1;
                }
            }
            node.files.push(f.clone());
        }
        let all = files.into_iter().map(|f| {
            let key = squash(&rel(&f).with_extension("").to_string_lossy());
            (f, key)
        });
        LibraryCache { dir: dir.to_path_buf(), tree, all: all.collect(), names: Default::default(), named: false }
    }

    /// What the file at `path` is listed as: the name in it, else its file name.
    fn name_of<'a>(&'a self, path: &'a std::path::Path) -> std::borrow::Cow<'a, str> {
        listed_name(&self.dir, &self.names, path)
    }

    /// Take the files' names, and list and search them by those.
    fn set_names(&mut self, names: std::collections::HashMap<PathBuf, String>) {
        self.names = names;
        self.named = true;
        let (dir, names) = (&self.dir, &self.names);
        let order = |f: &PathBuf| listed_name(dir, names, f).to_lowercase();
        sort_files(&mut self.tree, &order);
        for (f, key) in &mut self.all {
            let rel = f.strip_prefix(dir).unwrap_or(f);
            *key = squash(&rel.with_extension("").to_string_lossy());
            if let Some(n) = names.get(rel) {
                // A word never holds the separator, so it never matches across it.
                key.push('\0');
                key.push_str(&squash(n));
            }
        }
        self.all.sort_by_cached_key(|(f, _)| {
            let folder = f.parent().map(|p| p.to_string_lossy().to_lowercase()).unwrap_or_default();
            (folder, order(f))
        });
    }
}

fn listed_name<'a>(
    dir: &std::path::Path,
    names: &'a std::collections::HashMap<PathBuf, String>,
    path: &'a std::path::Path,
) -> std::borrow::Cow<'a, str> {
    match names.get(path.strip_prefix(dir).unwrap_or(path)) {
        Some(n) => n.as_str().into(),
        None => path.file_stem().map(|s| s.to_string_lossy()).unwrap_or_default(),
    }
}

/// Sort the files of `folder` and its subfolders by `key`.
fn sort_files(folder: &mut Folder, key: &impl Fn(&PathBuf) -> String) {
    folder.files.sort_by_cached_key(key);
    for sub in folder.folders.values_mut() {
        sort_files(sub, key);
    }
}

/// The rows of `folder` (at `rel` from the library, `depth` deep), the
/// folders first; an opened folder's rows follow it.
fn tree_rows<'a>(
    folder: &'a Folder,
    rel: &std::path::Path,
    depth: usize,
    expanded: &std::collections::HashSet<PathBuf>,
    out: &mut Vec<Row<'a>>,
) {
    for (name, sub) in &folder.folders {
        let rel = rel.join(name);
        let open = expanded.contains(&rel);
        out.push(Row::Folder { rel: rel.clone(), name, depth, count: sub.count, open });
        if open {
            tree_rows(sub, &rel, depth + 1, expanded, out);
        }
    }
    out.extend(folder.files.iter().map(|path| Row::File { path, depth, folder: None }));
}

/// The index being built: a spinner, the count and a bar.
fn index_progress(ui: &mut egui::Ui, build: Option<&chart_index::Build>) {
    let (done, total) = build.map_or((0, 0), |b| b.progress());
    ui.horizontal(|ui| {
        ui.spinner();
        if total == 0 {
            ui.label(tr("Listing the charts…"));
        } else {
            ui.label(trf!("Indexing the charts… {done} / {total}", done = done, total = total));
        }
    });
    if total > 0 {
        ui.add(egui::ProgressBar::new(done as f32 / total as f32));
    }
}

/// The saved charts in `dir` (Android's File ▸ Open, and File ▸ Chart
/// Browser) as a tree of folders (a folder's charts show once it is opened)
/// or, while searching or filtering, the matching charts with their
/// folders, with Open (and on Android Delete). Only the rows on screen are
/// drawn. On the desktop the folder is the user's choice (`None` until
/// there is one). Returns a chart to open, or a request for a new folder.
pub(super) fn chart_library_window(
    ctx: &egui::Context,
    open: &mut bool,
    lib: &mut Library,
    dir: Option<&std::path::Path>,
    basis: &Basis,
) -> Option<LibraryAction> {
    let Some(dir) = dir else {
        let mut action = None;
        crate::widgets::window(ctx, LIBRARY_TITLE).open(open).resizable(false).show(ctx, |ui| {
            ui.set_max_width(420.0);
            ui.label(tr("Browse a folder of charts (.jhd and .xml, subfolders included) and filter them by where \
                 the planets are."));
            ui.add_space(6.0);
            if ui.button(tr("Choose folder…")).clicked() {
                action = Some(LibraryAction::ChooseFolder);
            }
        });
        return action;
    };
    if lib.cache.as_ref().is_none_or(|c| c.dir != dir) {
        lib.cache = Some(LibraryCache::scan(dir));
        lib.index_checked = false;
    }
    lib.tend_index(ctx, dir, basis);
    if let (Some(c), Some((d, names))) = (&mut lib.cache, &lib.names) {
        if !c.named && d == dir {
            c.set_names(names.clone());
        }
    }
    let mut action = None;
    let mut deleted = false;
    let mut rescan = false;
    let mut toggle = None;
    let mut matched = None;
    let mut filter_toggled = false;
    let mut filter_cleared = false;
    // The filter just opened: the list and the filter side by side, centred
    // together, when they fit.
    let mut side_by_side = None;
    if lib.arrange && lib.filter_open {
        if let Some(r) = lib.list_rect {
            lib.arrange = false;
            let screen = ctx.content_rect();
            let total = r.width() + 24.0 + lib.filter_w.unwrap_or(580.0);
            if total + 16.0 < screen.width() {
                // Centres, as the windows are placed by theirs.
                let left = screen.center().x - total / 2.0;
                let fw = lib.filter_w.unwrap_or(580.0);
                let list = egui::pos2(left + r.width() / 2.0, r.center().y);
                side_by_side = Some((list, egui::pos2(left + r.width() + 24.0 + fw / 2.0, r.center().y)));
            }
        }
    }
    {
        let cache = lib.cache.as_ref().expect("scanned");
        let key = chart_index::settings_key(basis);
        let index = lib.index.as_ref().filter(|(d, i)| d == dir && i.key() == key).map(|(_, i)| i);
        let filter = &lib.filter;
        let filtering = !filter.is_empty();
        let query = &mut lib.query;
        let (filter_open, build, expanded) = (lib.filter_open, lib.build.as_ref(), &lib.expanded);
        let shown = placed(crate::widgets::window(ctx, LIBRARY_TITLE), side_by_side.map(|(l, _)| l))
            .open(open)
            .resizable(false)
            .show(ctx, |ui| {
                // One width from the start (searching, filtering or indexing), so
                // the filter window can be put beside it.
                ui.set_width((ctx.content_rect().width() - 64.0).min(520.0));
                #[cfg(target_os = "android")]
                {
                    use crate::platform::StorageAccess;
                    match crate::platform::shared_storage() {
                        StorageAccess::Allowed => {
                            ui.small(tr("In Documents/NewAstro"));
                        }
                        StorageAccess::Askable => {
                            ui.small(tr("Kept inside the app (removed if NewAstro is uninstalled)."));
                            if ui.button(tr("Keep charts in Documents/NewAstro…")).clicked() {
                                crate::platform::ask_shared_storage();
                            }
                        }
                        StorageAccess::Unavailable => {
                            ui.small(tr("Kept inside the app (removed if NewAstro is uninstalled)."));
                        }
                    }
                }
                #[cfg(not(target_os = "android"))]
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(tr("Change…")).on_hover_text(tr("Browse another folder")).clicked() {
                            action = Some(LibraryAction::ChooseFolder);
                        }
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            let text = egui::RichText::new(dir.display().to_string()).small();
                            ui.add(egui::Label::new(text).truncate());
                        });
                    });
                });
                ui.separator();
                if cache.all.is_empty() {
                    if cfg!(target_os = "android") {
                        ui.label(tr("No charts saved yet. Use Save to keep a chart here."));
                    } else {
                        ui.label(tr("No charts (.jhd or .xml) in this folder."));
                    }
                    return;
                }
                crate::widgets::row(ui, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(query)
                            .hint_text(trf!("Search {count} charts…", count = cache.all.len()))
                            .desired_width(ui.available_width() - if filtering { 185.0 } else { 150.0 }),
                    );
                    if !query.is_empty() && ui.button("✕").on_hover_text(tr("Clear the search")).clicked() {
                        query.clear();
                    }
                    let label = match filter.conditions.len() {
                        0 => tr("Filter").to_string(),
                        n => trf!("Filter ({n})", n = n),
                    };
                    let tip = tr("Find charts by a planet's house, sign, nakshatra or aspects");
                    if ui.selectable_label(filter_open || filtering, label).on_hover_text(tip).clicked() {
                        filter_toggled = true;
                    }
                    if filtering && ui.button("✕").on_hover_text(tr("Clear the filter")).clicked() {
                        filter_cleared = true;
                    }
                    if ui.button("⟳").on_hover_text(tr("Look for new or removed charts")).clicked() {
                        rescan = true;
                    }
                });
                if filtering && index.is_none() {
                    ui.add_space(4.0);
                    index_progress(ui, build);
                    return;
                }
                // Searching: the charts whose path (folders and file name) or
                // name holds every word ("family mum" finds Family/Mum, "tony
                // blair" TonyBlair.jhd or Blair Tony.xml named Tony Blair);
                // filtering: those the filter lets through; else the folder tree.
                let words: Vec<String> = query.split_whitespace().map(squash).collect();
                let rows: Vec<Row> = if words.is_empty() && !filtering {
                    let mut rows = Vec::new();
                    tree_rows(&cache.tree, std::path::Path::new(""), 0, expanded, &mut rows);
                    rows
                } else {
                    let passes = |path: &PathBuf| {
                        let rel = path.strip_prefix(&cache.dir).unwrap_or(path);
                        index.and_then(|i| i.positions(rel)).is_some_and(|p| filter.matches(p))
                    };
                    cache
                        .all
                        .iter()
                        .filter(|(_, key)| words.iter().all(|w| key.contains(w.as_str())))
                        .filter(|(path, _)| !filtering || passes(path))
                        .map(|(path, _)| {
                            let folder = path
                                .parent()
                                .and_then(|p| p.strip_prefix(&cache.dir).ok())
                                .filter(|p| !p.as_os_str().is_empty())
                                .map(|p| p.to_string_lossy().into_owned());
                            Row::File { path, depth: 0, folder }
                        })
                        .collect()
                };
                if filtering {
                    matched = Some(rows.len());
                    ui.horizontal(|ui| {
                        ui.weak(trf!(
                            "{count} of {total} charts match the filter",
                            count = rows.len(),
                            total = cache.all.len()
                        ));
                        if build.is_some() {
                            ui.spinner().on_hover_text(tr("Looking for new or changed charts"));
                        }
                    });
                }
                if rows.is_empty() {
                    ui.weak(if filtering { tr("No chart matches.") } else { tr("No saved chart matches.") });
                    return;
                }
                let listed = !words.is_empty() || filtering;
                let mut row_h =
                    ui.spacing().interact_size.y.max(ui.text_style_height(&egui::TextStyle::Button) + 8.0) + 4.0;
                // Search results take a second line for the folder.
                if listed {
                    row_h += ui.text_style_height(&egui::TextStyle::Small);
                }
                let width = (ctx.content_rect().width() - 64.0).min(520.0);
                let screen_h = ctx.content_rect().height();
                egui::ScrollArea::vertical()
                    .max_height(screen_h * 0.7)
                    .min_scrolled_height((rows.len() as f32 * row_h).min(screen_h * 0.6))
                    .auto_shrink([false, true])
                    .show_rows(ui, row_h, rows.len(), |ui, range| {
                        ui.set_width(width);
                        for row in &rows[range] {
                            ui.horizontal(|ui| {
                                ui.set_min_height(row_h - 4.0);
                                match row {
                                    Row::Folder { rel, name, depth, count, open } => {
                                        ui.add_space(*depth as f32 * 18.0);
                                        let arrow = if *open { "▼" } else { "▶" };
                                        let text = egui::RichText::new(format!("{arrow}  {name}")).strong();
                                        if ui.add(egui::Button::new(text).frame(false)).clicked() {
                                            toggle = Some(rel.clone());
                                        }
                                        ui.weak(format!("{count}"));
                                    }
                                    Row::File { path, depth, folder } => {
                                        ui.add_space(*depth as f32 * 18.0 + if *depth > 0 { 8.0 } else { 0.0 });
                                        let name = cache.name_of(path).into_owned();
                                        // The buttons first (on the right), so a long
                                        // name or folder is cut short ("…") instead of
                                        // pushing them off the window.
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            // Delete on Android only: on the desktop the
                                            // file manager does it, and a browsed folder
                                            // may be a collection to keep whole.
                                            if cfg!(target_os = "android") && ui.button(tr("Delete")).clicked() {
                                                let _ = std::fs::remove_file(path);
                                                deleted = true;
                                            }
                                            if ui.button(tr("Open")).clicked() {
                                                action = Some(LibraryAction::Open((*path).clone()));
                                            }
                                            if listed {
                                                // Search results: the folder small above the name.
                                                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                                                    ui.spacing_mut().item_spacing.y = 0.0;
                                                    let f = egui::RichText::new(folder.as_deref().unwrap_or(" "));
                                                    ui.add(egui::Label::new(f.small().weak()).truncate());
                                                    ui.add(egui::Label::new(name).truncate());
                                                });
                                            } else {
                                                ui.with_layout(
                                                    egui::Layout::left_to_right(egui::Align::Center),
                                                    |ui| {
                                                        ui.add(egui::Label::new(name).truncate());
                                                    },
                                                );
                                            }
                                        });
                                    }
                                }
                            });
                        }
                    });
            });
        if let Some(r) = shown {
            lib.list_rect = Some(r.response.rect);
        }
    }
    lib.matched = matched;
    if filter_cleared {
        lib.filter.conditions.clear();
    }
    if filter_toggled {
        lib.filter_open = !lib.filter_open;
        lib.arrange = lib.filter_open;
    }
    if lib.filter_open && *open {
        let unreadable = lib.index_of(dir, basis).map_or(0, |i| i.unreadable().len());
        filter_window(ctx, lib, basis, unreadable, side_by_side.map(|(_, f)| f));
    }
    if let Some(rel) = toggle {
        if !lib.expanded.remove(&rel) {
            lib.expanded.insert(rel);
        }
    }
    // Scanned again next time it opens, so charts saved meanwhile show.
    if deleted || rescan || !*open {
        lib.cache = None;
        lib.index_checked = false;
    }
    if !*open {
        lib.filter_open = false;
    }
    action
}

/// `window` with its centre moved to `centre`, if given. (Not movable in
/// that frame: egui 0.36 otherwise puts a window dragged by its title bar
/// back where it was, undoing `current_pos`.)
fn placed(window: egui::Window<'_>, centre: Option<egui::Pos2>) -> egui::Window<'_> {
    match centre {
        Some(c) => window.current_pos(c).movable(false),
        None => window,
    }
}

/// The bodies a condition can be about: the lagna, then the planets.
fn filter_bodies() -> impl Iterator<Item = Body> {
    std::iter::once(Body::Lagna).chain(Planet::ALL.into_iter().map(Body::Planet))
}

fn body_name(b: Body) -> &'static str {
    match b {
        Body::Lagna => "Lagna",
        Body::Planet(p) => tr(p.name()),
    }
}

/// What a condition's subject is called, short (in its combo box): "Moon",
/// "Lord of 1st", "AK", "planets".
fn subject_name(s: Subject, eight_karakas: bool) -> String {
    match s {
        Subject::Body(b) => body_name(b).to_string(),
        Subject::Chiron => tr("Chiron").to_string(),
        Subject::Lord(h) => trf!("Lord of {house}", house = crate::chart_view::house_ordinal(h as i32)),
        Subject::Karaka(k) => k.abbr(eight_karakas).to_string(),
        Subject::Count(_, 1) => tr("planet").to_string(),
        Subject::Count(..) => tr("planets").to_string(),
    }
}

fn cmp_name(c: Cmp) -> &'static str {
    match c {
        Cmp::AtLeast => tr("at least"),
        Cmp::Exactly => tr("exactly"),
        Cmp::AtMost => tr("at most"),
    }
}

fn place_kind(p: Place) -> &'static str {
    match p {
        Place::Sign(_) => tr("sign"),
        Place::Nakshatra(_) => "nakshatra",
        Place::Aspect(..) => tr("aspect"),
        Place::Western(..) => tr("western asp"),
        _ => tr("house"),
    }
}

fn place_name(p: Place) -> String {
    match p {
        Place::House(h) => chart_view::house_ordinal(h as i32).to_string(),
        Place::Kendras => "Kendras".to_string(),
        Place::Trikonas => "Trikonas".to_string(),
        Place::Dusthanas => "Dusthanas".to_string(),
        Place::Moksha => tr("Moksha houses").to_string(),
        Place::Sign(r) => tr(r.name()).to_string(),
        Place::Nakshatra(n) => jyotish::nakshatra::NAMES[n as usize].to_string(),
        Place::Aspect(a, _) => aspect_name(a).to_string(),
        Place::Western(a, ..) => tr(a.name()).to_lowercase(),
    }
}

/// An orb in half degrees, as shown: "5°", "2.5°".
fn orb_name(half_degrees: u8) -> String {
    format!("{}°", half_degrees as f64 / 2.0)
}

fn aspect_name(a: Aspect) -> &'static str {
    match a {
        Aspect::Conjunction => tr("conjunction"),
        Aspect::Opposition => tr("opposition"),
        Aspect::Drishti => "drishti",
        Aspect::RasiDrishti => tr("sign aspect"),
    }
}

fn aspect_tip(a: Aspect) -> &'static str {
    match a {
        Aspect::Conjunction => tr("In the same sign"),
        Aspect::Opposition => tr("In the 7th sign from each other"),
        Aspect::Drishti => tr("Graha drishti: every planet aspects the 7th sign from it, Mars also the 4th and 8th, \
             Jupiter, Rahu and Ketu the 5th and 9th, Saturn the 3rd and 10th (none from the lagna, \
             Uranus, Neptune, Pluto or Chiron)"),
        Aspect::RasiDrishti => {
            tr("Rasi drishti: movable signs aspect the fixed signs but the one next to them, fixed signs \
             the movable but the one next to them, dual signs each other")
        }
    }
}

/// The bodies, house lords and chara karakas, to pick a condition's subject
/// or the body it aspects; with "Number of planets" (after the bodies) if
/// `count_tip` is given.
fn point_list(ui: &mut egui::Ui, s: &mut Subject, eight: bool, count_tip: Option<&str>) {
    for b in filter_bodies() {
        ui.selectable_value(s, Subject::Body(b), body_name(b));
    }
    ui.selectable_value(s, Subject::Chiron, subject_name(Subject::Chiron, eight));
    if let Some(tip) = count_tip {
        ui.separator();
        let counting = matches!(s, Subject::Count(..));
        if ui.selectable_label(counting, tr("Number of planets")).on_hover_text(tip).clicked() && !counting {
            *s = Subject::Count(Cmp::AtLeast, 2);
        }
    }
    ui.separator();
    for h in 1..=12 {
        let l = Subject::Lord(h);
        ui.selectable_value(s, l, subject_name(l, eight));
    }
    ui.separator();
    for &k in jyotish::karaka::order(eight) {
        let name = format!("{} ({})", k.abbr(eight), k.name());
        ui.selectable_value(s, Subject::Karaka(k), name);
    }
}

// i18n: translated where shown.
const WESTERN_TIP: &str = "The Western chart: the same signs, houses by the cusps of its house system (Western page), \
     and as their lords the rulers of the signs on the cusps";

/// The Chart Filter window: conditions such as "Moon in the 7th house",
/// "Mars in Ardra nakshatra" or "at least 4 planets in Sagittarius", in the
/// rasi chart, the navamsa or another varga, all or any of which a chart
/// must meet.
fn filter_window(ctx: &egui::Context, lib: &mut Library, basis: &Basis, unreadable: usize, at: Option<egui::Pos2>) {
    let mut open = lib.filter_open;
    let shown =
        placed(crate::widgets::window(ctx, "Chart Filter"), at).open(&mut open).resizable(false).show(ctx, |ui| {
            ui.set_max_width((ctx.content_rect().width() - 48.0).min(600.0));
            let filter = &mut lib.filter;
            match filter.conditions.len() {
                0 => {
                    ui.label(
                        tr("Find the charts with a planet (or the lagna), a house lord, a chara karaka or a \
                         number of planets in a house, sign or nakshatra of the rasi chart (D1), the \
                         navamsa (D9) or another varga, or with an aspect to another (\"Jupiter drishti Moon\")."),
                    );
                }
                1 => {
                    ui.label(tr("Charts with:"));
                }
                _ => {
                    crate::widgets::row(ui, |ui| {
                        ui.label(tr("Charts with"));
                        let text = if filter.any { tr("any") } else { tr("all") };
                        egui::ComboBox::from_id_salt("filter_any").selected_text(text).show_ui(ui, |ui| {
                            ui.selectable_value(&mut filter.any, false, tr("all"));
                            ui.selectable_value(&mut filter.any, true, tr("any"));
                        });
                        ui.label(tr("of these:"));
                    });
                }
            }
            let mut remove = None;
            for (i, c) in filter.conditions.iter_mut().enumerate() {
                crate::widgets::wrapped_row(ui, |ui| {
                    if let Subject::Count(cmp, n) = &mut c.subject {
                        egui::ComboBox::from_id_salt(("filter_cmp", i))
                            .selected_text(cmp_name(*cmp))
                            .width(72.0)
                            .show_ui(ui, |ui| {
                                for x in [Cmp::AtLeast, Cmp::Exactly, Cmp::AtMost] {
                                    ui.selectable_value(cmp, x, cmp_name(x));
                                }
                            });
                        crate::widgets::wrap_for_combo(ui, &n.to_string(), Some(36.0), 0.0);
                        egui::ComboBox::from_id_salt(("filter_n", i)).selected_text(n.to_string()).width(36.0).show_ui(
                            ui,
                            |ui| {
                                for k in 0..=9 {
                                    ui.selectable_value(n, k, k.to_string());
                                }
                            },
                        );
                    }
                    let eight = filter.eight_karakas;
                    let subject = subject_name(c.subject, eight);
                    let tip = tr("\"Planets\" counts the nine grahas, Sun to Ketu (not Uranus, Neptune, Pluto or Chiron).");
                    let counting = matches!(c.subject, Subject::Count(..));
                    let width = if counting { 72.0 } else { 100.0 };
                    crate::widgets::wrap_for_combo(ui, &subject, Some(width), 0.0);
                    let body = egui::ComboBox::from_id_salt(("filter_body", i))
                        .selected_text(subject)
                        .width(width)
                        .height(ctx.content_rect().height() * 0.6)
                        .show_ui(ui, |ui| point_list(ui, &mut c.subject, eight, Some(tip)))
                        .response;
                    if counting {
                        body.on_hover_text(tip);
                    }
                    // "Moon in 7th", "Jupiter – drishti Moon", "Jupiter not drishti Moon".
                    let (yes, no) =
                        if matches!(c.place, Place::Aspect(..) | Place::Western(..)) { ("–", tr("not")) } else { (tr("in"), tr("not in")) };
                    let is_in = if c.not { no } else { yes };
                    crate::widgets::wrap_for_combo(ui, is_in, Some(40.0), 0.0);
                    egui::ComboBox::from_id_salt(("filter_not", i)).selected_text(is_in).width(40.0).show_ui(
                        ui,
                        |ui| {
                            ui.selectable_value(&mut c.not, false, yes);
                            ui.selectable_value(&mut c.not, true, no);
                        },
                    );
                    crate::widgets::wrap_for_combo(ui, &place_name(c.place), None, 0.0);
                    let value = egui::ComboBox::from_id_salt(("filter_value", i)).selected_text(place_name(c.place));
                    let value = value.height(ctx.content_rect().height() * 0.6).show_ui(ui, |ui| {
                        let places: Vec<Place> = match c.place {
                            Place::Sign(_) => (0..12).map(|r| Place::Sign(Rasi(r))).collect(),
                            Place::Nakshatra(_) => (0..27).map(Place::Nakshatra).collect(),
                            Place::Aspect(_, t) => Aspect::ALL.map(|a| Place::Aspect(a, t)).to_vec(),
                            Place::Western(_, t, orb) => {
                                western::Aspect::ALL.map(|a| Place::Western(a, t, orb)).to_vec()
                            }
                            _ => (1..=12).map(Place::House).chain(Place::GROUPS).collect(),
                        };
                        for p in places {
                            let r = ui.selectable_value(&mut c.place, p, place_name(p));
                            match p {
                                Place::Aspect(a, _) => {
                                    r.on_hover_text(aspect_tip(a));
                                }
                                Place::Western(a, ..) => {
                                    r.on_hover_text(format!("{}°", a.angle()));
                                }
                                _ => {}
                            }
                        }
                    });
                    let target = match &mut c.place {
                        Place::Aspect(a, target) => {
                            value.response.on_hover_text(aspect_tip(*a));
                            Some(target)
                        }
                        Place::Western(a, target, _) => {
                            value.response.on_hover_text(format!("{}°", a.angle()));
                            Some(target)
                        }
                        _ => None,
                    };
                    if let Some(target) = target {
                        let name = subject_name(*target, eight);
                        crate::widgets::wrap_for_combo(ui, &name, Some(100.0), 0.0);
                        egui::ComboBox::from_id_salt(("filter_target", i))
                            .selected_text(name)
                            .width(100.0)
                            .height(ctx.content_rect().height() * 0.6)
                            .show_ui(ui, |ui| point_list(ui, target, eight, None));
                    }
                    crate::widgets::wrap_for_combo(ui, place_kind(c.place), Some(84.0), 0.0);
                    let kind =
                        egui::ComboBox::from_id_salt(("filter_kind", i)).selected_text(place_kind(c.place)).width(84.0);
                    kind.show_ui(ui, |ui| {
                        // Another kind keeps the number where it can (7th house → Libra).
                        let n = match c.place {
                            Place::House(h) => h - 1,
                            Place::Sign(r) => r.0,
                            Place::Nakshatra(n) => n,
                            _ => 0,
                        };
                        // An aspect to the Moon (to Jupiter for the Moon's own).
                        let moon = Subject::Body(Body::Planet(Planet::Moon));
                        let target =
                            if c.subject == moon { Subject::Body(Body::Planet(Planet::Jupiter)) } else { moon };
                        // The aspected body kept between the two kinds of aspect.
                        let (aspect, western) = match c.place {
                            Place::Aspect(_, t) => (c.place, Place::Western(western::Aspect::Conjunction, t, 10)),
                            Place::Western(_, t, _) => (Place::Aspect(Aspect::Drishti, t), c.place),
                            _ => (
                                Place::Aspect(Aspect::Drishti, target),
                                Place::Western(western::Aspect::Conjunction, target, 10),
                            ),
                        };
                        let places =
                            [Place::House(n % 12 + 1), Place::Sign(Rasi(n % 12)), Place::Nakshatra(n), aspect, western];
                        for p in places {
                            let selected = place_kind(p) == place_kind(c.place);
                            if ui.selectable_label(selected, place_kind(p)).clicked() && !selected {
                                c.place = p;
                            }
                        }
                    });
                    if let Place::Western(_, _, orb) = &mut c.place {
                        // By the longitudes of the rasi chart: an orb instead
                        // of the chart, which only house lords depend on.
                        let text = orb_name(*orb);
                        crate::widgets::wrap_for_combo(ui, &text, Some(56.0), 0.0);
                        egui::ComboBox::from_id_salt(("filter_orb", i))
                            .selected_text(text)
                            .width(56.0)
                            .show_ui(ui, |ui| {
                                // 0.5°, then 1° to 10°.
                                for o in std::iter::once(1).chain((2..=20).step_by(2)) {
                                    ui.selectable_value(orb, o, orb_name(o));
                                }
                            })
                            .response
                            .on_hover_text(tr("Orb: how far from the exact aspect, either side"));
                    }
                    let lords = |s: Subject| matches!(s, Subject::Lord(_));
                    if let Place::Western(_, target, _) = c.place {
                        if lords(c.subject) || lords(target) {
                            let name = |w: bool| if w { tr("Western") } else { "D1" };
                            let western = c.varga == WESTERN;
                            crate::widgets::wrap_for_combo(ui, name(western), Some(56.0), 0.0);
                            egui::ComboBox::from_id_salt(("filter_lords", i))
                                .selected_text(name(western))
                                .width(56.0)
                                .show_ui(ui, |ui| {
                                    let tip = tr("The rasi chart, houses from the lagna");
                                    if ui.selectable_label(!western, name(false)).on_hover_text(tip).clicked() {
                                        (c.varga, c.moon) = (1, false);
                                    }
                                    if ui.selectable_label(western, name(true)).on_hover_text(tr(WESTERN_TIP)).clicked() {
                                        (c.varga, c.moon) = (WESTERN, false);
                                    }
                                });
                        }
                    } else {
                    let vargas = [
                        (1, false, "D1", tr("The rasi chart, houses from the lagna")),
                        (9, false, "D9", tr("The navamsa, houses from the navamsa lagna")),
                        (1, true, "D1-Mo", tr("The rasi chart, houses from the Moon")),
                        (9, true, "D9-Mo", tr("The navamsa, houses from the Moon's navamsa sign")),
                    ];
                    // The other standard vargas after these, then the variants
                    // (D2-Iyer, D3-JN, ...); houses from their lagna.
                    let standard = |n: u32| jyotish::varga::base_of(n) == n;
                    let others = jyotish::varga::VARGAS.into_iter().filter(|&n| standard(n) && n != 1 && n != 9);
                    let variants = jyotish::varga::VARGAS.into_iter().filter(|&n| !standard(n));
                    let varga = vargas
                        .iter()
                        .find(|v| (v.0, v.1) == (c.varga, c.moon))
                        .map(|v| v.2.to_string())
                        .or_else(|| (c.varga == WESTERN).then(|| tr("Western").to_string()))
                        .unwrap_or_else(|| jyotish::varga::short_name(c.varga));
                    crate::widgets::wrap_for_combo(ui, &varga, Some(56.0), 0.0);
                    egui::ComboBox::from_id_salt(("filter_varga", i)).selected_text(varga).width(56.0).show_ui(
                        ui,
                        |ui| {
                            for (n, moon, label, tip) in vargas {
                                let selected = (c.varga, c.moon) == (n, moon);
                                if ui.selectable_label(selected, label).on_hover_text(tip).clicked() {
                                    (c.varga, c.moon) = (n, moon);
                                }
                            }
                            ui.separator();
                            let mut item = |ui: &mut egui::Ui, n: u32| {
                                let tip = trf!("{chart}, houses from its lagna", chart = jyotish::varga::varga_title(n));
                                let selected = (c.varga, c.moon) == (n, false);
                                if ui.selectable_label(selected, jyotish::varga::short_name(n)).on_hover_text(tip).clicked()
                                {
                                    (c.varga, c.moon) = (n, false);
                                }
                            };
                            for n in others {
                                item(ui, n);
                            }
                            ui.separator();
                            for n in variants {
                                item(ui, n);
                            }
                            ui.separator();
                            let western = ui.selectable_label(c.varga == WESTERN, tr("Western"));
                            if western.on_hover_text(tr(WESTERN_TIP)).clicked() {
                                (c.varga, c.moon) = (WESTERN, false);
                            }
                        },
                    );
                    }
                    if ui.button("✕").on_hover_text(tr("Remove this condition")).clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                filter.conditions.remove(i);
            }
            crate::widgets::row(ui, |ui| {
                if ui.button(tr("+ Add condition")).clicked() {
                    let last = filter.conditions.last().copied();
                    let c = last.unwrap_or(Condition {
                        subject: Subject::Body(Body::Planet(Planet::Moon)),
                        place: Place::House(1),
                        not: false,
                        varga: 1,
                        moon: false,
                    });
                    filter.conditions.push(c);
                }
                if !filter.conditions.is_empty() && ui.button(tr("Clear")).clicked() {
                    filter.conditions.clear();
                }
            });
            ui.separator();
            if lib.matched.is_none() && !lib.filter.is_empty() {
                index_progress(ui, lib.build.as_ref());
            } else if let Some(n) = lib.matched {
                ui.strong(if n == 1 { tr("1 chart found").to_string() } else { trf!("{n} charts found", n = n) });
            }
            if unreadable > 0 {
                let tip = tr("Files that are not birth data, or whose date, time or place could not be read.");
                ui.weak(trf!("{unreadable} files could not be read and are left out.", unreadable = unreadable)).on_hover_text(tip);
            }
            let settings = &basis.settings;
            let conditions = &lib.filter.conditions;
            if conditions.iter().any(|c| c.varga == WESTERN) {
                let system = tr(basis.houses.name());
                ui.small(trf!("Western: {system} houses, as on the Western page; the lord of a house is the traditional ruler of the sign on its cusp.", system = system));
            }
            let about_chiron = |c: &Condition| {
                let target = match c.place {
                    Place::Aspect(_, t) | Place::Western(_, t, _) => Some(t),
                    _ => None,
                };
                c.subject == Subject::Chiron || target == Some(Subject::Chiron)
            };
            if conditions.iter().any(about_chiron) {
                ui.small(tr("Chiron's positions are known from 1800 to 2400 only: a chart outside those years never meets its conditions."));
            }
            let zodiac = if settings.tropical { tr("tropical signs") } else { tr("sidereal signs") };
            let karakas = if lib.filter.eight_karakas { 8 } else { 7 };
            ui.small(trf!("Houses are whole signs from the lagna (in a varga, its lagna), or with -Mo from the Moon's sign; lords of houses too. Moksha houses: 4th, 8th, 12th. Scorpio's lord is Mars, Aquarius' Saturn. Aspects by sign (western aspects by degrees, in D1): conjunction the same sign, opposition the 7th, drishti graha drishti (Mars 4th, 7th, 8th; Jupiter, Rahu, Ketu 5th, 7th, 9th; Saturn 3rd, 7th, 10th; others the 7th), sign aspect rasi drishti. Chara karakas: {karakas}, from the rasi chart. Positions by the current settings: {ayanamsa}, {zodiac}.", karakas = karakas, ayanamsa = tr(settings.ayanamsa.label()), zodiac = zodiac))
            .on_hover_text(tr("The charts are indexed again when these settings change."));
        });
    if let Some(r) = shown {
        lib.filter_w = Some(r.response.rect.width());
    }
    lib.filter_open = open;
}

/// Import settings on Android: the `.txt` files in `dir` and its
/// subfolders, newest first.
#[cfg_attr(not(any(target_os = "android", feature = "screenshot")), allow(dead_code))]
pub(super) fn settings_files(dir: &std::path::Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    chart_index::files_with(dir, &["txt"], 0, &mut files);
    let modified = |p: &PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    files.sort_by_key(|p| std::cmp::Reverse(modified(p)));
    files
}

/// The Import Settings window (Android): a `.txt` file to load, with its
/// folder (from `dir`) and date. Returns the one picked.
pub(super) fn settings_files_window(
    ctx: &egui::Context,
    open: &mut bool,
    files: &[PathBuf],
    dir: Option<&std::path::Path>,
) -> Option<PathBuf> {
    let mut picked = None;
    crate::widgets::window(ctx, "Import Settings").open(open).resizable(false).show(ctx, |ui| {
        let width = (ctx.content_rect().width() - 64.0).min(480.0);
        ui.set_width(width);
        if files.is_empty() {
            ui.label(tr("No .txt files in Documents/NewAstro. Export settings writes one there."));
            return;
        }
        ui.weak(tr("Settings files (.txt) in Documents/NewAstro, newest first:"));
        egui::ScrollArea::vertical().max_height(ctx.content_rect().height() * 0.6).show(ui, |ui| {
            for f in files {
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(tr("Import")).clicked() {
                            picked = Some(f.clone());
                        }
                        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            let rel = dir.and_then(|d| f.strip_prefix(d).ok()).unwrap_or(f);
                            ui.add(egui::Label::new(rel.to_string_lossy()).truncate());
                            let when = std::fs::metadata(f).and_then(|m| m.modified()).ok().map(|t| {
                                let secs = t.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
                                let jd = secs as f64 / 86400.0 + 2440587.5;
                                let d = jyotish::time::DateTime::from_jd_ut(jd, 0.0);
                                format!("{} {}", d.fmt_dmy_weekday(), d.fmt_hms())
                            });
                            if let Some(w) = when {
                                ui.add(egui::Label::new(
                                    egui::RichText::new(trf!("Saved {w} UT", w = w)).small().weak(),
                                ));
                            }
                        });
                    });
                });
                ui.separator();
            }
        });
    });
    picked
}

/// Every keyboard shortcut (and the mouse gestures), by group. "Ctrl"
/// stands for Cmd on macOS except in Ctrl+Tab.
// i18n: translated where shown.
pub(super) const SHORTCUTS: &[(&str, &[(&str, &str)])] = &[
    (
        "Charts and files",
        &[
            ("Ctrl+N", "New chart"),
            ("Ctrl+Shift+N", "New chart from the clipboard (Astro-Databank)"),
            ("Ctrl+Enter", "Create / update the chart (in the birth data form)"),
            ("Ctrl+D", "Edit birth data"),
            ("Ctrl+O", "Open"),
            ("Ctrl+L", "Reopen the latest recent chart not open"),
            ("Ctrl+M", "Chart Browser (find charts by planet positions)"),
            ("Ctrl+S", "Save"),
            ("Ctrl+B", "Notes (.xml charts)"),
            ("Ctrl+Shift+P", "Print (PDF report)"),
            ("Ctrl+W", "Close tab"),
            ("Ctrl+Tab / Ctrl+Page Down", "Next tab"),
            ("Ctrl+Shift+Tab / Ctrl+Page Up", "Previous tab"),
        ],
    ),
    ("Pages", &[("Page Down / Page Up", "Next / previous page"), ("Home / End", "First / last page")]),
    (
        "Time",
        &[
            ("Shift+T", "Time Change"),
            ("Ctrl+Z", "Undo the last time change"),
            ("Ctrl+Shift+Z", "Back to the time saved in the file"),
            ("Shift+→ / Shift+←", "Step the chart forward / back (unit set in Time Change)"),
            ("Shift+Y", "TP Year (Tithi Pravesha)"),
            ("Shift+V", "Varshaphala Year (Tajaka annual chart)"),
            ("F9", "Transit List"),
        ],
    ),
    (
        "Menus",
        &[
            ("Alt+F", "File"),
            ("Alt+V", "View"),
            ("Alt+T", "Time"),
            ("Alt+O", "Tools"),
            ("Alt+S", "Settings"),
            ("Alt+P", "Pages"),
            ("Alt+H", "Help"),
        ],
    ),
    (
        "Tools",
        &[
            ("Alt+1", "Shadbala"),
            ("Alt+2", "Yogas"),
            ("Alt+3", "Ashtakavarga"),
            ("Alt+4", "Vimsopaka Bala"),
            ("Alt+5", "Sahams (natal or Varshaphala)"),
            ("Alt+6", "Chart Deities"),
            ("Alt+7", "Avasthas (planetary states)"),
            ("Alt+8", "Upagrahas (any divisional chart)"),
            ("Alt+9", "Nakshatra Table (navatara and nadi nakshatras)"),
            ("Alt+0", "Birth Panchanga"),
            ("Alt+,", "Bhava Bala (strength of the houses)"),
            ("Alt+.", "Western Aspects (the Western page's aspect table, expanded)"),
        ],
    ),
    (
        "Display",
        &[
            ("Ctrl+Shift+Y", "South / North Indian charts"),
            ("Ctrl+Shift+U", "Light / dark mode"),
            ("Ctrl+Shift+J", "Tropical / sidereal signs"),
            ("Ctrl+Shift+H", "Uranus, Neptune and Pluto on all charts"),
            ("Ctrl+Shift+A", "Arudha padas on all charts"),
        ],
    ),
    (
        "General",
        &[
            ("Ctrl+, or Ctrl+.", "Settings"),
            ("F1", "This list"),
            (super::FULL_SCREEN_KEYS, "Full screen (desktop)"),
            ("Esc", "Close the topmost window"),
        ],
    ),
    (
        "Mouse",
        &[
            ("Click a chart title", "Divisional chart, style, overlays, TP"),
            (
                "Right-click a planet or sign",
                "Aspects, descriptions, Sign Change, Planet Return, rotation, copy as image",
            ),
            ("Double-click a chart", "Clear the aspect highlight"),
            ("Click a dasa title", "Dasa system, TP; double-click Narayana for D1"),
            ("Mouse wheel on a dasa list", "Scroll"),
            ("Click a Time Change unit", "Make it the Shift+← / Shift+→ unit"),
            ("Right-click the table", "Columns, TP"),
        ],
    ),
];

pub(super) fn shortcuts_window(ctx: &egui::Context, open: &mut bool) {
    let mac = cfg!(target_os = "macos");
    let keys_text = |keys: &str| {
        if mac && !keys.starts_with("Ctrl+Tab") && !keys.starts_with("Ctrl+Shift+Tab") {
            keys.replace("Ctrl+", "Cmd+").replace("Alt+", "Option+")
        } else {
            keys.to_string()
        }
    };
    let screen = ctx.content_rect();
    // Nearly the whole window, with a small border all round; the size is
    // the contents' (title bar and frame not included).
    let margin = 24.0;
    let title_h = 2.0 * ctx.global_style().spacing.interact_size.y + 16.0;
    let size = egui::vec2(screen.width() - 2.0 * margin - 16.0, screen.height() - 2.0 * margin - title_h);
    // Two columns of groups when there is room, else one.
    let two = size.x >= 900.0;
    let group_grid =
        |ui: &mut egui::Ui, col: usize, groups: &[(&'static str, &'static [(&'static str, &'static str)])]| {
            egui::Grid::new(("shortcuts_grid", col)).num_columns(2).spacing([18.0, 3.0]).show(ui, |ui| {
                for (i, (group, items)) in groups.iter().enumerate() {
                    if i > 0 {
                        ui.label("");
                        ui.end_row();
                    }
                    ui.label(egui::RichText::new(crate::i18n::tr(group)).strong().underline());
                    ui.end_row();
                    for (keys, what) in *items {
                        // The menus' letters are those of their translated names.
                        let menu = super::MENUS.iter().position(|m| m == what).filter(|_| *group == "Menus");
                        let keys = match menu {
                            Some(m) => format!("Alt+{}", super::menu_letters()[m]),
                            None => keys.to_string(),
                        };
                        ui.label(egui::RichText::new(keys_text(&keys)).strong());
                        ui.add(egui::Label::new(crate::i18n::tr(what)).wrap());
                        ui.end_row();
                    }
                }
            });
        };
    crate::widgets::window(ctx, "Keyboard Shortcuts")
        .open(open)
        .collapsible(false)
        .resizable(false)
        .fixed_pos(screen.center())
        .fixed_size(size)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                if two {
                    let (left, right) = SHORTCUTS.split_at(3);
                    ui.columns(2, |cols| {
                        group_grid(&mut cols[0], 0, left);
                        group_grid(&mut cols[1], 1, right);
                    });
                } else {
                    group_grid(ui, 0, SHORTCUTS);
                }
            });
        });
}

#[cfg(test)]
mod tests {
    #[test]
    fn chart_files_finds_subfolders() {
        let root = std::env::temp_dir().join(format!("newastro_library_{}", std::process::id()));
        let deep = root.join("Family").join("Older");
        std::fs::create_dir_all(&deep).unwrap();
        for f in [root.join("A.jhd"), root.join("Family").join("B.XML"), deep.join("C.jhd"), deep.join("notes.txt")] {
            std::fs::write(f, "").unwrap();
        }
        let files = crate::chart_index::chart_files(&root);
        let mut names: Vec<String> =
            files.iter().map(|f| f.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/")).collect();
        names.sort();
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(names, ["A.jhd", "Family/B.XML", "Family/Older/C.jhd"]);
    }
}
