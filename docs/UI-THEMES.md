# DHC OS menu themes

A menu theme replaces the art of the DHC OS menus (PC and Android): panels, buttons, tabs, rows, bars, arrows and
cards, and optionally the text colours. Layout, spacing and hit areas stay the menus' own; a theme only changes
what is drawn inside them.

Menu themes are **not supported on the 3DS or Wii U yet**.

## Installing a theme

Themes live in `<data folder>/themes/<id>/`, shared by all instances:

```
themes/<id>/theme.toml
themes/<id>/ui_atlas.png             (regular DHC OS)
themes/<id>/ui_atlas_advanced.png    (Advanced DHC OS UI)
```

| Platform | Data folder |
|---|---|
| Windows | `%APPDATA%\c2rs` |
| Linux | `$XDG_DATA_HOME/c2rs`, or `~/.local/share/c2rs` |
| macOS | `~/Library/Application Support/c2rs` |
| Android | the app's `files/c2rs` (`Android/data/io.github.c2rs/files/c2rs`) |

`<id>` is 1 to 24 characters of `a-z`, `0-9` and `-`; `default` is reserved.

Choose it in **Options > DHC OS > DHC OS menu theme**, which cycles through `Default` and the installed themes.
It is stored as `ui_theme = <id>` in `c2rs.cfg`. The row is not offered in the settings opened during a hunt or in
Play Vanilla. A theme is read once per run: restart the game after editing one.

## Making a theme

`themes/template/` in the repository is a starter kit:

| File | Contents |
|---|---|
| `ui_atlas_template.png` | Guide for the regular sheet: each slot's box, 9-slice lines, name and size |
| `ui_atlas_advanced_template.png` | The same for the Advanced sheet |
| `theme.toml` | Rectangles and insets matching both guides |
| `atlas_manifest.csv` | Every slot of both sheets, with the screens that use it |

1. Copy `theme.toml` into `themes/<id>/`.
2. Load a guide into an image editor as a locked top layer and paint beneath it.
3. Export **without the guide layer** as `ui_atlas.png` or `ui_atlas_advanced.png`, RGBA, 1024x1024 or
   2048x2048.

The template is 2048x2048 at `pixels_per_unit = 2.0`. A 1024x1024 atlas uses a quarter of the memory: halve every
`rect` and `slice` and set `pixels_per_unit = 1.0`.

Regenerate the template after changing the slots:

```
cd pc-ver
cargo run -p c2-formats --features ui-theme --example ui_theme_template -- ../themes/template
```

## Regular and Advanced sheets

Both atlases are optional, so a theme can cover one menu style or both.

| Theme has | Regular DHC OS | Advanced DHC OS UI |
|---|---|---|
| `ui_atlas.png` only | themed | themed with the same art |
| `ui_atlas_advanced.png` only | built-in look | themed |
| both | regular sheet | advanced sheet, then the regular sheet for slots it leaves out |

The regular menus never load the Advanced sheet, so it costs nothing on a device that plays without the Advanced
UI. With `Default` selected no theme file is read at all. `panel_plain` and `stand` are drawn only by the Advanced
UI and are on its sheet only.

The `[palette]` and `[colors]` blocks apply to both.

## `theme.toml`

```
format = 1
pixels_per_unit = 2.0            # atlas pixels to one unit of the 800x600 canvas

[palette]
text_primary = "#e8dcc0"
scrim_alpha = 0.55

[sprites.panel]                  # regular sheet
rect = [8, 8, 192, 192]          # x, y, w, h
slice = [24, 24, 24, 24]         # left, top, right, bottom
tint = "#ffffff"                 # optional

[advanced]
pixels_per_unit = 2.0

[advanced.sprites.panel]         # Advanced sheet
rect = [8, 8, 192, 192]
slice = [24, 24, 24, 24]
```

- `slice` cuts the sprite into nine parts: corners keep their shape, edges stretch along one axis, the middle
  stretches. `left + right` must be less than `w`, and `top + bottom` less than `h`.
- `tint` multiplies the sprite: `#rrggbb`, `#rrggbbaa`, or a colour key such as `"hi"` so that grey art follows the
  player's colour theme. Leave it at `#ffffff` for painted art.
- A `background` sprite without insets is cropped to the window, not stretched.

## Text colours

Each `[palette]` key is optional. Without it, the player's colour theme (or the recipe's
[`[settings.dhc.theme]`](RECIPE-SETTINGS.md)) applies.

| Key | Colours |
|---|---|
| `text_primary` | body text, menu rows, item names |
| `text_muted` | captions and hints |
| `text_heading` | titles, dinosaur names, the model pedestal and holograms |
| `text_active` | text on a selected row, tab or button |
| `text_warning` | notices and cautions |
| `scrim_alpha` | opacity of the dim layer behind dialogs, 0 to 1 |

A colour also applies to accents drawn in the same ink, such as frames and bar fills of slots without a sprite.
`[colors]` sets single colours by the recipe's keys and wins over `[palette]`; both win over the recipe and the
player's colour theme while the theme is selected. Red, yellow, success and button colours change only through
`[colors]`.

The text on a selected row or tab is drawn in `text_active`: paint `row_focus`, `tab_active` and
`mission_row_focus` to contrast with it.

## Fallback and limits

Anything missing keeps the built-in look: a file, a sprite entry, or a sprite whose region is fully transparent.
Invalid entries are dropped one at a time and reported in the log. Theme files are treated as untrusted:

- only the three file names above are read, and symbolic links are not followed;
- `theme.toml` is limited to 64 KiB and each atlas to 32 MiB;
- an atlas must be a 1024 or 2048 square PNG.

The hunt's own screens (HUD, pause and exit prompts, mission results) and the original (non-DHC OS) menus are not
themed.
