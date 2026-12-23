//! The interface in other languages.
//!
//! The code holds the English text, wrapped in [`tr`] (or [`tr_args`] with
//! `{named}` parts) where it is displayed. A language is a folder with a
//! gettext file, `lang/<code>/ui.po`, from English to its translation;
//! whatever it lacks stays in English, so a translation may be partial.
//! The yogas' names, definitions and results are in a file of their own,
//! `yogas.po`. Beside it may lie translated copies of the long texts (`signs.md`,
//! `natal_aspects.md`, …; see [`Document`]).
//!
//! The languages in the repository's `lang/` are built in. The same folders
//! in the app's data folder add languages or replace single texts of the
//! built-in ones, so a translation can be tried without compiling. They are
//! read when the language is chosen.
//!
//! Names used as data (window ids, settings, lookups) stay in English; only
//! what is drawn is translated.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, RwLock};

/// The code of the language the program is written in.
pub const ENGLISH: &str = "en";

/// A language built into the program.
struct Language {
    code: &'static str,
    /// Its `ui.po`.
    po: &'static str,
    /// Its `yogas.po`, or "".
    yogas: &'static str,
    /// Its translated documents: file name and text.
    documents: &'static [(&'static str, &'static str)],
}

const BUILT_IN: [Language; 1] = [Language {
    code: "pt-BR",
    po: include_str!("../../../lang/pt-BR/ui.po"),
    yogas: include_str!("../../../lang/pt-BR/yogas.po"),
    documents: &[
        ("signs.md", include_str!("../../../lang/pt-BR/signs.md")),
        ("houses.md", include_str!("../../../lang/pt-BR/houses.md")),
        ("lords_in_houses.md", include_str!("../../../lang/pt-BR/lords_in_houses.md")),
        ("planets_in_signs.md", include_str!("../../../lang/pt-BR/planets_in_signs.md")),
        ("planets_in_houses.md", include_str!("../../../lang/pt-BR/planets_in_houses.md")),
        ("nakshatras.md", include_str!("../../../lang/pt-BR/nakshatras.md")),
        ("house_transits.md", include_str!("../../../lang/pt-BR/house_transits.md")),
        ("natal_aspects.md", include_str!("../../../lang/pt-BR/natal_aspects.md")),
        ("transit_aspects.md", include_str!("../../../lang/pt-BR/transit_aspects.md")),
    ],
}];

/// Header line of a `ui.po` with the language's own name.
const NAME_HEADER: &str = "X-Language-Name:";

/// A language's texts by their English original.
struct Catalog {
    code: String,
    texts: HashMap<String, String>,
}

/// The language in use; None for English.
static CURRENT: RwLock<Option<&'static Catalog>> = RwLock::new(None);

/// `english` in the language in use, or as it is when not translated.
pub fn tr(english: &'static str) -> &'static str {
    let current = *CURRENT.read().unwrap();
    current.and_then(|c| c.texts.get(english)).map_or(english, String::as_str)
}

/// [`tr`] with each `{name}` in the text replaced by its value.
pub fn tr_args(english: &'static str, args: &[(&str, &dyn std::fmt::Display)]) -> String {
    debug_assert!(placeholders(english).iter().all(|p| args.iter().any(|(name, _)| name == p)), "{english:?}");
    let args: Vec<(&str, String)> = args.iter().map(|(name, value)| (*name, value.to_string())).collect();
    jyotish::lang::fill(tr(english), &args)
}

/// [`tr_args`] written like `format!`: `trf!("Page {page} of {total}", page = 1, total = n)`.
/// Every part is named, as a translation may put them in another order.
#[macro_export]
macro_rules! trf {
    ($english:literal $(, $name:ident = $value:expr)+ $(,)?) => {
        $crate::i18n::tr_args($english, &[$((stringify!($name), &$value as &dyn std::fmt::Display)),+])
    };
}

/// One of the long texts (a Markdown file), parsed in the language in use.
///
/// `parse` gets the English file, then the language's translations of it
/// (the built-in one, the user's), and lays each over those before: an entry
/// is known by its English heading, and one not translated stays English.
pub struct Document<T: 'static> {
    file: &'static str,
    english: &'static str,
    parse: fn(&[&str]) -> T,
    /// What was parsed, by the language's catalog (0 for English). They live
    /// as long as the program, as the catalogs do.
    parsed: Mutex<Vec<(usize, &'static T)>>,
}

impl<T> Document<T> {
    pub const fn new(file: &'static str, english: &'static str, parse: fn(&[&str]) -> T) -> Self {
        Document { file, english, parse, parsed: Mutex::new(Vec::new()) }
    }

    pub fn get(&self) -> &'static T {
        let current = *CURRENT.read().unwrap();
        let key = current.map_or(0, |c| c as *const Catalog as usize);
        let mut parsed = self.parsed.lock().unwrap();
        if let Some((_, t)) = parsed.iter().find(|(k, _)| *k == key) {
            return t;
        }
        let translations = current.map_or(Vec::new(), |c| translations(&c.code, self.file, user_dir().as_deref()));
        let texts: Vec<&str> = std::iter::once(self.english).chain(translations.iter().map(String::as_str)).collect();
        let t: &'static T = Box::leak(Box::new((self.parse)(&texts)));
        parsed.push((key, t));
        t
    }
}

/// The translations of a document: the built-in one, then the user's.
fn translations(code: &str, file: &str, user: Option<&Path>) -> Vec<String> {
    if !valid_code(code) {
        return Vec::new();
    }
    let documents = BUILT_IN.iter().find(|l| l.code == code).map_or(&[][..], |l| l.documents);
    let built_in = documents.iter().find(|(name, _)| *name == file).map(|(_, text)| text.to_string());
    let own = user.and_then(|d| std::fs::read_to_string(d.join(code).join(file)).ok());
    built_in.into_iter().chain(own).collect()
}

/// The displayed heading that an entry of a translated document may give
/// under its English one: `**Title:** Sol em conjunção com Lua`.
pub fn title_line(line: &str) -> Option<&str> {
    line.strip_prefix("**Title:**").map(str::trim).filter(|t| !t.is_empty())
}

/// Use the language `code` from now on; English when there is none such.
pub fn select(code: &str) {
    let now = CURRENT.read().unwrap().map_or(ENGLISH, |c| &c.code);
    if now == code {
        return;
    }
    // The texts that the calculations compose themselves.
    jyotish::lang::set_translator(tr);
    let texts = load(code, user_dir().as_deref());
    // A catalog lives as long as the program, so that `tr` can lend its
    // texts; one is made only when the user switches languages.
    let catalog: Option<&'static Catalog> =
        (code != ENGLISH).then(|| &*Box::leak(Box::new(Catalog { code: code.to_string(), texts })));
    *CURRENT.write().unwrap() = catalog;
}

/// The languages to choose from: code and own name, English first.
pub fn languages() -> Vec<(String, String)> {
    let mut codes: Vec<String> = BUILT_IN.iter().map(|l| l.code.to_string()).collect();
    let user = user_dir();
    for entry in user.iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten() {
        let code = entry.file_name().to_string_lossy().into_owned();
        if valid_code(&code) && code != ENGLISH && !codes.contains(&code) && entry.path().join("ui.po").is_file() {
            codes.push(code);
        }
    }
    let mut out: Vec<_> = codes.into_iter().map(|c| (name_of(&c, user.as_deref()), c)).collect();
    out.sort();
    let english = (ENGLISH.to_string(), "English".to_string());
    std::iter::once(english).chain(out.into_iter().map(|(name, code)| (code, name))).collect()
}

/// The own name of the language in use.
pub fn current_name() -> String {
    let current = *CURRENT.read().unwrap();
    current.map_or("English".into(), |c| header_name(&c.texts).unwrap_or_else(|| c.code.clone()))
}

/// The own name of a language, by the head of its `ui.po`: the user's, else
/// the built-in one.
fn name_of(code: &str, user: Option<&Path>) -> String {
    let own = user.and_then(|d| std::fs::read_to_string(d.join(code).join("ui.po")).ok());
    let built_in = BUILT_IN.iter().find(|l| l.code == code).map(|l| l.po);
    let head = |po: &str| {
        let po = po.replace("\r\n", "\n");
        let end = po.match_indices("\n\n").map(|(i, _)| i).find(|&i| po[..i].contains("msgstr"));
        header_name(&parse_po(&po[..end.unwrap_or(po.len())]).into_iter().collect())
    };
    own.as_deref().and_then(head).or_else(|| built_in.and_then(head)).unwrap_or_else(|| code.to_string())
}

/// The language's name in a catalog's header (the translation of "").
fn header_name(texts: &HashMap<String, String>) -> Option<String> {
    let header = texts.get("")?;
    let name = header.lines().find_map(|l| l.strip_prefix(NAME_HEADER))?.trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// The user's own `lang` folder.
fn user_dir() -> Option<PathBuf> {
    crate::platform::data_dir().map(|d| d.join("lang"))
}

/// Codes name folders and may come from a settings file: letters, digits,
/// `-` and `_` only.
pub fn valid_code(code: &str) -> bool {
    !code.is_empty() && code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// The texts of a language: the built-in ones, then the user's over them.
fn load(code: &str, user: Option<&Path>) -> HashMap<String, String> {
    let mut texts = HashMap::new();
    if !valid_code(code) {
        return texts;
    }
    if let Some(language) = BUILT_IN.iter().find(|l| l.code == code) {
        texts.extend(parse_po(language.yogas));
        texts.extend(parse_po(language.po));
    }
    for file in ["yogas.po", "ui.po"] {
        if let Some(po) = user.and_then(|d| std::fs::read_to_string(d.join(code).join(file)).ok()) {
            texts.extend(parse_po(&po));
        }
    }
    // A text that lost or misspelt a `{part}` would hide what goes there.
    texts.retain(|english, t| english.is_empty() || placeholders(english) == placeholders(t));
    texts
}

/// The `{named}` parts of a text, sorted.
fn placeholders(text: &str) -> Vec<&str> {
    let mut out: Vec<&str> = text
        .split('{')
        .skip(1)
        .filter_map(|p| p.split_once('}').map(|(name, _)| name))
        .filter(|name| !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        .collect();
    out.sort_unstable();
    out
}

/// The entries of a gettext `.po` file that are translated: not the empty
/// ones, nor those marked fuzzy (to be checked by the translator). Plural
/// forms and contexts are not used by the program and are left out.
fn parse_po(po: &str) -> Vec<(String, String)> {
    #[derive(Clone, Copy, PartialEq)]
    enum Part {
        None,
        Id,
        Text,
    }
    #[derive(Default)]
    struct Entry {
        id: String,
        text: String,
        fuzzy: bool,
        other: bool,
    }
    let mut out = Vec::new();
    let mut entry = Entry::default();
    let mut part = Part::None;
    let mut finish = |e: &mut Entry| {
        let e = std::mem::take(e);
        if !e.text.is_empty() && !e.other && (!e.fuzzy || e.id.is_empty()) {
            out.push((e.id, e.text));
        }
    };
    for line in po.trim_start_matches('\u{feff}').lines().map(str::trim) {
        // Comments and msgctxt or msgid open a new entry after a msgstr.
        let opens = line.starts_with('#') || line.starts_with("msgctxt") || line.starts_with("msgid ");
        if opens && part == Part::Text {
            finish(&mut entry);
            part = Part::None;
        }
        if let Some(flags) = line.strip_prefix("#,") {
            entry.fuzzy |= flags.split(',').any(|f| f.trim() == "fuzzy");
        } else if line.starts_with('#') || line.is_empty() {
        } else if let Some(s) = line.strip_prefix("msgid ") {
            entry.id = unquote(s);
            part = Part::Id;
        } else if let Some(s) = line.strip_prefix("msgstr ") {
            entry.text = unquote(s);
            part = Part::Text;
        } else if line.starts_with('"') {
            match part {
                Part::Id => entry.id.push_str(&unquote(line)),
                Part::Text => entry.text.push_str(&unquote(line)),
                Part::None => {}
            }
        } else {
            // msgctxt, msgid_plural, msgstr[n].
            entry.other = true;
            part = if line.starts_with("msgstr[") { Part::Text } else { Part::None };
        }
    }
    finish(&mut entry);
    out
}

/// The contents of a quoted `.po` string.
fn unquote(s: &str) -> String {
    let s = s.trim();
    let s = s.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(s);
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(other) => out.push(other),
                None => out.push('\\'),
            },
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The program's source, with string literals continued over lines joined.
    fn source() -> String {
        fn add(dir: &Path, out: &mut String) {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    add(&path, out);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    let mut parts = text.split("\\\n");
                    out.push_str(parts.next().unwrap());
                    parts.for_each(|p| out.push_str(p.trim_start()));
                }
            }
        }
        let mut out = String::new();
        let app = Path::new(env!("CARGO_MANIFEST_DIR"));
        add(&app.join("src"), &mut out);
        add(&app.join("../jyotish/src"), &mut out);
        out
    }

    /// Every built-in text translates one still in the program, keeps its
    /// `{parts}`, and appears once; every language says its name.
    #[test]
    fn built_in_languages() {
        let source = source();
        // Most texts are whole literals: found faster than by searching.
        let literals: std::collections::HashSet<&str> = source.split('"').collect();
        for (Language { code, .. }, po) in BUILT_IN.iter().flat_map(|l| [(l, l.po), (l, l.yogas)]) {
            assert!(valid_code(code));
            let entries = parse_po(po);
            let mut seen = std::collections::HashSet::new();
            for (english, text) in &entries {
                assert!(seen.insert(english), "{code}: {english:?} twice");
                if english.is_empty() {
                    continue;
                }
                assert_eq!(placeholders(english), placeholders(text), "{code}: {english:?}");
                let literal = format!("\"{}\"", english.replace('"', "\\\"").replace('\n', "\\n"));
                let known = literals.contains(english.as_str()) || source.contains(&literal);
                assert!(known, "{code}: {english:?} is not in the program");
            }
            let named = header_name(&entries.into_iter().collect()).is_some();
            assert!(named || po != BUILT_IN.iter().find(|l| l.code == *code).unwrap().po, "{code} has no name");
        }
    }

    /// Every folder of the repository's `lang/` is built in, with its documents.
    #[test]
    fn every_folder_is_built_in() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../lang");
        for entry in std::fs::read_dir(dir).unwrap().flatten().filter(|e| e.path().is_dir()) {
            let code = entry.file_name().into_string().unwrap();
            let language = BUILT_IN.iter().find(|l| l.code == code);
            let language = language.unwrap_or_else(|| panic!("{code} is not in BUILT_IN"));
            let files = std::fs::read_dir(entry.path()).unwrap().flatten();
            let mut files: Vec<String> = files.map(|f| f.file_name().into_string().unwrap()).collect();
            files.retain(|f| f.ends_with(".md"));
            files.sort();
            let mut built_in: Vec<&str> = language.documents.iter().map(|(name, _)| *name).collect();
            built_in.sort();
            assert_eq!(files, built_in, "{code}");
            // Every entry has the heading of an English one.
            for (name, text) in language.documents {
                let dirs = ["descriptions", "../../assets/readings"];
                let english = dirs.iter().find_map(|d| {
                    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(d).join(name)).ok()
                });
                let english = english.unwrap_or_else(|| panic!("{code}: there is no English {name}"));
                let headings = |t: &str| -> Vec<String> {
                    t.lines().filter(|l| l.starts_with("##")).map(|l| l.trim().to_string()).collect()
                };
                let known = headings(&english);
                for h in headings(text) {
                    assert!(known.contains(&h), "{code}/{name}: {h}");
                }
            }
        }
    }

    #[test]
    fn reads_po_files() {
        let po = r#"
msgid ""
msgstr ""
"Language: xx\n"
"X-Language-Name: Test\n"

#: somewhere.rs
msgid "Save"
msgstr "Salvar"

msgid "Not done"
msgstr ""
#, fuzzy, other
msgid "Unsure"
msgstr "Talvez"

msgid "Two "
"lines"
msgstr "Duas \"linhas\"\n"
"aqui"

msgctxt "verb"
msgid "Open"
msgstr "Abrir"

msgid "{n} chart"
msgid_plural "{n} charts"
msgstr[0] "{n} mapa"
msgstr[1] "{n} mapas"

#~ msgid "Old"
#~ msgstr "Velho"
msgid "Last"
msgstr "Fim"
"#;
        let texts = parse_po(po);
        let got: Vec<(&str, &str)> = texts.iter().skip(1).map(|(a, b)| (a.as_str(), b.as_str())).collect();
        assert_eq!(got, [("Save", "Salvar"), ("Two lines", "Duas \"linhas\"\naqui"), ("Last", "Fim")]);
        assert_eq!(header_name(&texts.into_iter().collect()).as_deref(), Some("Test"));
    }

    #[test]
    fn fills_named_parts() {
        assert_eq!(
            jyotish::lang::fill("{a} em {b}, {c}", &[("b", "{a}".into()), ("a", "Sol".into())]),
            "Sol em {a}, {c}"
        );
    }

    /// The user's file adds to and replaces the built-in texts, but not with
    /// one whose `{parts}` differ.
    #[test]
    fn user_texts_over_built_in() {
        let dir = std::env::temp_dir().join(format!("newastro-lang-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("pt-BR")).unwrap();
        let po = "msgid \"File\"\nmsgstr \"Ficheiro\"\n\nmsgid \"In {place}\"\nmsgstr \"Em {lugar}\"\n";
        std::fs::write(dir.join("pt-BR/ui.po"), po).unwrap();
        let built_in = load("pt-BR", None);
        let texts = load("pt-BR", Some(&dir));
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(texts["File"], "Ficheiro");
        assert_eq!(texts["Settings"], built_in["Settings"]);
        assert!(!texts.contains_key("In {place}"));
        assert!(load("../pt-BR", Some(&dir)).is_empty());
    }
}
