//! The texts this crate composes itself (dates, the transit list), in the
//! language of the program using it: English, unless that gives a translator.
//! Single names are returned in English, for the program to translate where
//! it shows them (their tables are under an `i18n` comment).

use std::fmt::Display;
use std::sync::OnceLock;

/// From an English text to the language in use.
pub type Translator = fn(&'static str) -> &'static str;

static TRANSLATOR: OnceLock<Translator> = OnceLock::new();

/// Translate with `translator` from now on; only the first one counts.
pub fn set_translator(translator: Translator) {
    let _ = TRANSLATOR.set(translator);
}

pub(crate) fn tr(english: &'static str) -> &'static str {
    TRANSLATOR.get().map_or(english, |t| t(english))
}

/// [`tr`] with each `{name}` in the text replaced by its value.
pub(crate) fn tr_args(english: &'static str, args: &[(&str, &dyn Display)]) -> String {
    let args: Vec<(&str, String)> = args.iter().map(|(name, value)| (*name, value.to_string())).collect();
    fill(tr(english), &args)
}

/// [`tr_args`] written like `format!`, every part named.
macro_rules! trf {
    ($english:literal $(, $name:ident = $value:expr)+ $(,)?) => {
        $crate::lang::tr_args($english, &[$((stringify!($name), &$value as &dyn std::fmt::Display)),+])
    };
}

/// `text` with each `{name}` replaced by its value. In one pass, so that a
/// value holding braces is left alone.
pub fn fill(text: &str, args: &[(&str, String)]) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let arg = args.iter().find(|(name, _)| rest[1..].strip_prefix(name).is_some_and(|r| r.starts_with('}')));
        match arg {
            Some((name, value)) => {
                out.push_str(value);
                rest = &rest[name.len() + 2..];
            }
            None => {
                out.push('{');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}
