//! Builds the translation table from `locales/*.toml` at the repository root.
//!
//! `en.toml` defines every key. Each other language file may leave a key out
//! or give it an empty value; both fall back to the English text here, at
//! build time, so the game does no lookups beyond two array indexes. A key
//! that no language file defines, or a translation whose `{n}` placeholders
//! differ from the English text, fails the build with the file and key named.

use std::collections::BTreeSet;
use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

/// Language codes, in the order of `text::Lang` (English first).
const LANGS: [&str; 9] = ["en", "es", "fr", "de", "pt_br", "id", "it", "tl", "nl"];

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let dir = manifest.join("../../../locales");
    for code in LANGS {
        println!(
            "cargo:rerun-if-changed={}",
            dir.join(format!("{code}.toml")).display()
        );
    }
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap_or_default());

    let mut tables = Vec::new();
    for code in LANGS {
        let path = dir.join(format!("{code}.toml"));
        let text = match fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => fail(&format!("cannot read {}: {e}", path.display())),
        };
        tables.push(flatten(&path, &text));
    }

    let en = &tables[0];
    // Every key of every other language must be an English key.
    for (code, table) in LANGS.iter().zip(&tables).skip(1) {
        for key in table.keys() {
            if !en.contains_key(key) {
                fail(&format!(
                    "{code}.toml: key `{key}` is not defined in en.toml"
                ));
            }
        }
    }

    let mut out = String::new();
    write_keys(&mut out, en);
    out.push_str("\npub(super) static TABLE: [[&str; KEY_COUNT]; LANG_COUNT] = [\n");
    for (code, table) in LANGS.iter().zip(&tables) {
        out.push_str("    [\n");
        for key in en.keys() {
            let value = match table.get(key) {
                Some(v) if !v.is_empty() => v,
                _ => &en[key],
            };
            if value != &en[key] {
                check_placeholders(code, key, &en[key], value);
            }
            let _ = writeln!(out, "        {value:?},");
        }
        out.push_str("    ],\n");
    }
    out.push_str("];\n");
    if let Err(e) = fs::write(out_dir.join("strings.rs"), out) {
        fail(&format!("cannot write the generated table: {e}"));
    }
}

/// Emits the `Key` enum (variant order = table order) and the key names.
fn write_keys(out: &mut String, en: &std::collections::BTreeMap<String, String>) {
    let mut variants = Vec::new();
    let mut names = Vec::new();
    let mut seen = BTreeSet::new();
    for key in en.keys() {
        let variant = camel(key);
        if !seen.insert(variant.clone()) {
            fail(&format!(
                "keys map to the same Rust name `{variant}`; rename one in en.toml"
            ));
        }
        variants.push(variant);
        names.push(key.as_str());
    }
    out.push_str("/// A translatable string; the value is its index in `TABLE`.\n");
    out.push_str(
        "#[repr(u16)]\n#[derive(Clone, Copy, Debug, PartialEq, Eq)]\n#[allow(missing_docs)]\n",
    );
    out.push_str("pub enum Key {\n");
    for v in &variants {
        let _ = writeln!(out, "    {v},");
    }
    out.push_str("}\n\n");
    let _ = writeln!(
        out,
        "/// Number of keys in `en.toml`.\npub const KEY_COUNT: usize = {};",
        variants.len()
    );
    let _ = writeln!(
        out,
        "/// Number of languages in `locales/`.\npub const LANG_COUNT: usize = {};",
        LANGS.len()
    );
    out.push_str("/// Dotted key names (`section.key`), in `Key` order.\n");
    out.push_str("pub(super) static KEY_NAMES: [&str; KEY_COUNT] = [\n");
    for n in &names {
        let _ = writeln!(out, "    {n:?},");
    }
    out.push_str("];\n");
    out.push_str("/// All `Key` variants, sorted to match `KEY_NAMES`.\n");
    out.push_str("pub(super) static ALL_KEYS: [Key; KEY_COUNT] = [\n");
    for v in &variants {
        let _ = writeln!(out, "    Key::{v},");
    }
    out.push_str("];\n");
}

/// `main_menu.hunt` becomes `MainMenuHunt`.
fn camel(key: &str) -> String {
    let mut s = String::new();
    for part in key.split(['.', '_']) {
        let mut chars = part.chars();
        if let Some(first) = chars.next() {
            s.extend(first.to_uppercase());
            s.push_str(chars.as_str());
        }
    }
    s
}

/// Reads one locale file as `section.key` -> text.
fn flatten(path: &Path, text: &str) -> std::collections::BTreeMap<String, String> {
    let table: toml::Table = match toml::from_str(text) {
        Ok(t) => t,
        Err(e) => fail(&format!("{}: {e}", path.display())),
    };
    let mut out = std::collections::BTreeMap::new();
    for (section, value) in &table {
        let Some(inner) = value.as_table() else {
            fail(&format!(
                "{}: `{section}` must be a [section] table",
                path.display()
            ));
        };
        for (key, value) in inner {
            let Some(s) = value.as_str() else {
                fail(&format!(
                    "{}: `{section}.{key}` must be a string",
                    path.display()
                ));
            };
            let full = format!("{section}.{key}");
            if !is_key(&full) {
                fail(&format!(
                    "{}: `{full}` must use lowercase letters, digits and `_`",
                    path.display()
                ));
            }
            if out.insert(full.clone(), s.to_string()).is_some() {
                fail(&format!("{}: `{full}` is defined twice", path.display()));
            }
        }
    }
    out
}

fn is_key(s: &str) -> bool {
    s.split('.').count() == 2
        && s.split('.').all(|p| {
            !p.is_empty()
                && p.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
                && p.as_bytes()[0].is_ascii_lowercase()
        })
}

/// The set of `{n}` placeholders in `text`, or `None` if a brace is not part
/// of one (so a stray `{` or `}` is an error in translations too).
fn placeholders(text: &str) -> Option<Vec<usize>> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find(['{', '}']) {
        if rest.as_bytes()[open] == b'}' {
            return None;
        }
        let after = &rest[open + 1..];
        let close = after.find('}')?;
        found.push(after[..close].parse::<usize>().ok()?);
        rest = &after[close + 1..];
    }
    if rest.contains('}') {
        return None;
    }
    found.sort_unstable();
    found.dedup();
    Some(found)
}

fn check_placeholders(code: &str, key: &str, english: &str, translated: &str) {
    let en = placeholders(english);
    let tr = placeholders(translated);
    if en.is_none() {
        fail(&format!(
            "en.toml: `{key}` has a brace that is not a {{n}} placeholder"
        ));
    }
    if tr != en {
        fail(&format!(
            "{code}.toml: `{key}` uses placeholders {tr:?}, English uses {en:?}"
        ));
    }
}

fn fail(msg: &str) -> ! {
    eprintln!("locales: {msg}");
    panic!("locales: {msg}");
}
