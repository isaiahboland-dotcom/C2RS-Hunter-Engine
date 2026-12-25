# Localization

C2RS shows its player-visible text in nine languages: English (`en`), Spanish (`es`), French (`fr`), German (`de`),
Brazilian Portuguese (`pt_br`), Indonesian (`id`), Italian (`it`), Tagalog (`tl`) and Dutch (`nl`). English is the source. Any text that a language does not
translate, or a key it does not have, shows the English text.

## Files

| Path | Contents |
|---|---|
| `locales/en.toml` | The English text, the source of every key. Sections group the text by screen (`main_menu`, `in_hunt`, `survival`, `missions`, `multiplayer`, `settings`, `trophy_room`, `trophy_archive`, `notices`, `common`, `dhc_os`, `other`). |
| `locales/{es,fr,de,pt_br,id,it,tl,nl}.toml` | One translation per language. Each copies the keys of `en.toml`. |
| `pc-ver/crates/c2-core/build.rs` | Reads the files above at build time and writes the lookup table. |
| `pc-ver/crates/c2-core/src/text.rs` | The runtime API: `Lang`, `set_lang`, `lang`, `tr`, `trf`. |

The build generates a `Key` enum with one variant per key, and a table of every language's text. A key is named
`section.name`; its variant is each part of the name with its first letter capitalised, so `main_menu.hunt` is
`Key::MainMenuHunt`, and `settings.density` is `Key::SettingsDensity`. A key whose name starts with a digit gets an
`n_` prefix.

The build fails, rather than shipping a wrong string, when:

- a translation has a key that `en.toml` does not;
- a translation uses a different set of `{n}` placeholders from the English text, or has a brace that is not a placeholder;
- a key name is not `section.name` in lower case.

## Using text in code

- Plain text: `c2_core::text::tr(Key::MainMenuHunt)` returns `&'static str`.
- Text with values: `c2_core::text::trf(Key::SurvivalScore, &[&points, &name])` returns a `String`. The values fill
  `{0}`, `{1}` and so on in order, so a translation may move them around. A format specifier (`{:.1}`) is applied by
  the caller, for example `&format_args!("{:.1}", metres)`.
- Do not build player-visible text with `format!` from English fragments. Add a key with its placeholders instead.

## Adding or changing text

1. Add the key to `locales/en.toml` in the section that owns the screen, with a `# Shown on:` comment when the text
   is for one platform (`PC`, `Android`, `3DS`, `Wii U`), and a `# Arguments:` comment for each `{n}`.
2. Add the same key to each translation file, or leave it out: a missing key shows the English text.
3. Use the key in code through `tr` or `trf`.
4. Run `cargo test -p c2-core text` in `pc-ver`. The build checks the placeholders.

Translators edit only the text between the quotes, keep every `{n}`, and keep `\n` line breaks. A `\u0001` at the
start of a label is a colour marker and stays. Text marked `width limit` sits in a fixed-width slot on a small screen.

## Choosing a language

Each platform stores the chosen code (`en`, `es`, `fr`, `de`, `pt_br`, `id`, `it`, `tl` or `nl`) in its settings. The Language row in
Settings cycles through the nine languages and shows each one in its own name. A missing or unknown code means English.
The language is applied once, at startup, before any text is built. A change takes effect the next time the game
starts, because the menu lists and HUD labels are built once.

## Fonts

Each platform draws a different glyph set, so accented text needs the font work below.

| Platform | Glyphs | Notes |
|---|---|---|
| PC | ASCII and Latin-1 (codes 32 to 255) | The HUD atlas is 16 x 14 cells. The typographic dashes, quotes and ellipsis fold to ASCII. |
| 3DS | ASCII and Latin-1 | The cooker writes a 128 x 128 `C2RS/FONT.TX`. A pack cooked before this change has the old ASCII-only 128 x 64 atlas: it still draws, but accented letters are blank. Re-cook the pack. |
| Wii U | ASCII and Latin-1 in the bitmap font | The system font (`Font::Ttf`) is not changed; its Latin-1 coverage is unverified on hardware. |
| Android | Same as PC | Uses the PC text code. |

The œ ligature is not in the Latin-1 range. French text writes it as `oe`.

## What stays English

- Text baked into the game's art (`MENU/*.TGA`), dinosaur and weapon names, `MENU/TXT` and mod data (for example the
  NFO labels in generated data).
- Option and binding identifiers. They are translated only where they are drawn (`menu/option_text.rs`).
- The Wii U C layer (`main.c` and related files), which needs devkitPPC to build and is not yet translated.
- The launcher, the documentation and developer output.
- `c2-vr`, which is not a release target.
- `c2-formats` data labels that the callers draw, which are translated at the drawing site.
