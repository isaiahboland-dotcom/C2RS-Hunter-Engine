//! Player-visible text in the active language.
//!
//! The strings live in `locales/*.toml` at the repository root. `build.rs`
//! turns them into a static table indexed by language and key, so a lookup is
//! two array indexes with no parsing and no allocation. Missing translations
//! already hold the English text.
//!
//! Translators write `{0}`, `{1}`, ... for values the game fills in. [`trf`]
//! substitutes them at run time, so the order can change between languages.
//! Format details (precision, debug output) are applied by the caller before
//! the value is passed in.

use alloc::string::String;
use core::fmt::{Display, Write as _};
use core::sync::atomic::{AtomicU32, Ordering};

#[allow(clippy::all, missing_docs)]
mod generated {
    include!(concat!(env!("OUT_DIR"), "/strings.rs"));
}

pub use generated::{Key, KEY_COUNT, LANG_COUNT};

/// A language the game ships. The order matches `locales/` in `build.rs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    /// English (the source text and the fallback for every other language).
    En = 0,
    /// Spanish.
    Es = 1,
    /// French.
    Fr = 2,
    /// German.
    De = 3,
    /// Brazilian Portuguese.
    PtBr = 4,
    /// Indonesian.
    Id = 5,
    /// Italian.
    It = 6,
    /// Tagalog.
    Tl = 7,
    /// Dutch.
    Nl = 8,
}

impl Lang {
    /// Every language, in table order.
    pub const ALL: [Lang; LANG_COUNT] = [
        Lang::En,
        Lang::Es,
        Lang::Fr,
        Lang::De,
        Lang::PtBr,
        Lang::Id,
        Lang::It,
        Lang::Tl,
        Lang::Nl,
    ];

    /// The locale file code, as in `locales/<code>.toml` and the settings file.
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Es => "es",
            Lang::Fr => "fr",
            Lang::De => "de",
            Lang::PtBr => "pt_br",
            Lang::Id => "id",
            Lang::It => "it",
            Lang::Tl => "tl",
            Lang::Nl => "nl",
        }
    }

    /// The language with this code, if the game ships it.
    pub fn from_code(code: &str) -> Option<Lang> {
        Lang::ALL.into_iter().find(|l| l.code() == code.trim())
    }

    /// The language's name in that language, for the language picker.
    pub fn name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Es => "Español",
            Lang::Fr => "Français",
            Lang::De => "Deutsch",
            Lang::PtBr => "Português (Brasil)",
            Lang::Id => "Bahasa Indonesia",
            Lang::It => "Italiano",
            Lang::Tl => "Tagalog",
            Lang::Nl => "Nederlands",
        }
    }
}

/// The active language, as its table index.
static CURRENT: AtomicU32 = AtomicU32::new(0);

/// Makes `lang` the language every later [`tr`] and [`trf`] call uses.
pub fn set_lang(lang: Lang) {
    CURRENT.store(lang as u32, Ordering::Relaxed);
}

/// The active language.
pub fn lang() -> Lang {
    Lang::ALL
        .get(CURRENT.load(Ordering::Relaxed) as usize)
        .copied()
        .unwrap_or(Lang::En)
}

/// The text of `key` in the active language.
pub fn tr(key: Key) -> &'static str {
    let row = generated::TABLE
        .get(lang() as usize)
        .unwrap_or(&generated::TABLE[0]);
    row.get(key as usize).copied().unwrap_or("")
}

/// The text of `key` in the active language, with `{0}`, `{1}`, ... replaced by
/// `args` in order. A placeholder with no matching argument is left out.
pub fn trf(key: Key, args: &[&dyn Display]) -> String {
    render(tr(key), args)
}

/// [`trf`] in `lang` whatever the active one is, for tests that measure texts.
#[cfg(test)]
pub(crate) fn trf_in(lang: Lang, key: Key, args: &[&dyn Display]) -> String {
    render(generated::TABLE[lang as usize][key as usize], args)
}

/// Replaces each `{n}` in `template` with `args[n]`.
fn render(template: &str, args: &[&dyn Display]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            break;
        };
        if let Some(arg) = after[..close]
            .parse::<usize>()
            .ok()
            .and_then(|i| args.get(i))
        {
            let _ = write!(out, "{arg}");
        }
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out
}

/// The name of `key` (`section.key`), for logs and tests.
pub fn key_name(key: Key) -> &'static str {
    generated::KEY_NAMES
        .get(key as usize)
        .copied()
        .unwrap_or("")
}

impl Key {
    /// Looks up a [`Key`] by its dotted name (`section.key`), if it exists.
    pub fn from_name(name: &str) -> Option<Key> {
        generated::KEY_NAMES
            .binary_search(&name)
            .ok()
            .and_then(|i| generated::ALL_KEYS.get(i).copied())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_a_table_row() {
        assert_eq!(generated::TABLE.len(), LANG_COUNT);
        assert_eq!(Lang::ALL.len(), LANG_COUNT);
    }

    #[test]
    fn codes_round_trip() {
        for lang in Lang::ALL {
            assert_eq!(Lang::from_code(lang.code()), Some(lang));
        }
        assert_eq!(Lang::from_code("xx"), None);
    }

    #[test]
    fn key_from_name_round_trips_every_key() {
        for &key in &generated::ALL_KEYS {
            let name = key_name(key);
            assert_eq!(Key::from_name(name), Some(key), "key `{name}`");
        }
        assert_eq!(Key::from_name("setting_previews.does_not_exist"), None);
        assert_eq!(Key::from_name(""), None);
    }

    #[test]
    fn placeholders_are_positional() {
        let (a, b) = ("x", 3);
        assert_eq!(render("{1} then {0}", &[&a, &b]), "3 then x");
        assert_eq!(render("a {0} b {9} c", &[&a]), "a x b  c");
        assert_eq!(render("no placeholders", &[]), "no placeholders");
    }
}
