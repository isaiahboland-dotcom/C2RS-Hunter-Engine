//! Classic Carnivores, Standard DHC OS, and Advanced DHC OS rendering for
//! `Screen::TrophyHub`.
//!
//! - Classic (`!terminal_style()`): dark charcoal / olive-slate beveled panels.
//! - Standard DHC OS (`terminal_style() && !advanced_ui()`): active `recipe.toml`
//!   theme tokens, tinting, 1px terminal borders, inverted active states, and CRT pass.
//! - Advanced DHC OS (`advanced_ui()`): 3D carousel viewers with exact trophy
//!   skin models for both the Archive tab and Trophy Rooms tab.

mod advanced;
mod advanced_room;
mod lists;
mod modals;

use super::super::skin::{hot, tab_slot, Button};
use super::super::terminal::palette;
use super::label_text::hub_label;
use super::previews::PreviewState;
use super::*;
use c2_formats::ui_theme::Slot;

// Classic Carnivores charcoal / olive-slate palette.
const CLASSIC_SCRIM: [f32; 4] = [0.03, 0.04, 0.03, 0.88];
const CLASSIC_PANEL_BG: [f32; 4] = [0.09, 0.11, 0.09, 0.96];
const CLASSIC_WELL_BG: [f32; 4] = [0.05, 0.07, 0.05, 0.95];
const CLASSIC_CARD_BG: [f32; 4] = [0.11, 0.14, 0.11, 0.96];
const CLASSIC_CARD_HOVER: [f32; 4] = [0.16, 0.22, 0.15, 0.98];
const CLASSIC_ROW_EVEN: [f32; 4] = [0.07, 0.09, 0.07, 0.92];
const CLASSIC_ROW_ODD: [f32; 4] = [0.09, 0.11, 0.09, 0.92];
const CLASSIC_ROW_HOVER: [f32; 4] = [0.16, 0.23, 0.15, 0.98];
const CLASSIC_BTN_BG: [f32; 4] = [0.12, 0.15, 0.12, 0.96];
const CLASSIC_BTN_HOVER: [f32; 4] = [0.19, 0.26, 0.18, 0.98];
const CLASSIC_BTN_ACTIVE: [f32; 4] = [0.21, 0.30, 0.19, 0.98];
const CLASSIC_BTN_DANGER: [f32; 4] = [0.24, 0.11, 0.10, 0.96];
const CLASSIC_BTN_DANGER_HOVER: [f32; 4] = [0.34, 0.15, 0.13, 0.98];
const CLASSIC_TAB_IDLE: [f32; 4] = [0.07, 0.09, 0.07, 0.94];
const CLASSIC_TAB_ACTIVE: [f32; 4] = [0.12, 0.16, 0.12, 0.98];
const CLASSIC_BEVEL_HI: [f32; 4] = [0.34, 0.42, 0.30, 0.92];
const CLASSIC_BEVEL_LO: [f32; 4] = [0.02, 0.03, 0.02, 0.96];
const CLASSIC_ACCENT: [f32; 4] = [0.56, 0.72, 0.44, 0.95];
const CLASSIC_DANGER_TXT: [f32; 4] = [0.95, 0.62, 0.56, 1.0];
const CLASSIC_ERR_TXT: [f32; 4] = [0.96, 0.56, 0.48, 1.0];
const CLASSIC_BAR_TRACK: [f32; 4] = [0.03, 0.04, 0.03, 0.95];
const CLASSIC_BAR_FILL: [f32; 4] = [0.46, 0.66, 0.36, 0.95];
const CLASSIC_BAR_FULL: [f32; 4] = [0.85, 0.62, 0.28, 0.95];

/// Active visual theme tokens for `Screen::TrophyHub`.
pub(super) struct HubTheme {
    pub is_dhc: bool,
    pub panel_bg: [f32; 4],
    pub well_bg: [f32; 4],
    pub card_bg: [f32; 4],
    pub card_hover: [f32; 4],
    pub row_even: [f32; 4],
    pub row_odd: [f32; 4],
    pub row_hover: [f32; 4],
    pub btn_bg: [f32; 4],
    pub btn_hover: [f32; 4],
    pub btn_active: [f32; 4],
    pub btn_danger: [f32; 4],
    pub btn_danger_hover: [f32; 4],
    pub tab_idle: [f32; 4],
    pub tab_active: [f32; 4],
    pub border_hi: [f32; 4],
    pub border_lo: [f32; 4],
    pub accent: [f32; 4],
    pub heading: [f32; 4],
    pub body: [f32; 4],
    pub dim: [f32; 4],
    pub hover_txt: [f32; 4],
    pub inv_txt: [f32; 4],
    pub score_txt: [f32; 4],
    pub ok_txt: [f32; 4],
    pub danger_txt: [f32; 4],
    pub err_txt: [f32; 4],
    pub bar_track: [f32; 4],
    pub bar_fill: [f32; 4],
    pub bar_full: [f32; 4],
}

impl HubTheme {
    pub(super) fn classic() -> Self {
        Self {
            is_dhc: false,
            panel_bg: CLASSIC_PANEL_BG,
            well_bg: CLASSIC_WELL_BG,
            card_bg: CLASSIC_CARD_BG,
            card_hover: CLASSIC_CARD_HOVER,
            row_even: CLASSIC_ROW_EVEN,
            row_odd: CLASSIC_ROW_ODD,
            row_hover: CLASSIC_ROW_HOVER,
            btn_bg: CLASSIC_BTN_BG,
            btn_hover: CLASSIC_BTN_HOVER,
            btn_active: CLASSIC_BTN_ACTIVE,
            btn_danger: CLASSIC_BTN_DANGER,
            btn_danger_hover: CLASSIC_BTN_DANGER_HOVER,
            tab_idle: CLASSIC_TAB_IDLE,
            tab_active: CLASSIC_TAB_ACTIVE,
            border_hi: CLASSIC_BEVEL_HI,
            border_lo: CLASSIC_BEVEL_LO,
            accent: CLASSIC_ACCENT,
            heading: SAND,
            body: TEXT,
            dim: DIM,
            hover_txt: HOVER,
            inv_txt: HOVER,
            score_txt: PICKED,
            ok_txt: TEXT,
            danger_txt: CLASSIC_DANGER_TXT,
            err_txt: CLASSIC_ERR_TXT,
            bar_track: CLASSIC_BAR_TRACK,
            bar_fill: CLASSIC_BAR_FILL,
            bar_full: CLASSIC_BAR_FULL,
        }
    }

    /// Reads 100% of its colors from `terminal::palette`, automatically
    /// respecting `recipe.toml` `[settings.dhc.theme]` overrides and
    /// `PcSettings::dhc_theme` hue rotation.
    pub(super) fn dhc() -> Self {
        let bg = palette::BG();
        let panel = palette::PANEL();
        let line = palette::LINE();
        let hi = palette::HI();
        let md = palette::MD();
        let lo = palette::LO();
        let faint = palette::FAINT();
        let inv = palette::INV();
        let amber = palette::AMBER();
        let red = palette::RED();
        let white = palette::WHITE();
        let ok = palette::OK();
        let btn = palette::BUTTON();
        let btn_hi = palette::BUTTON_HI();
        Self {
            is_dhc: true,
            panel_bg: panel,
            well_bg: palette::alpha(bg, 0.94),
            card_bg: palette::alpha(panel, 0.92),
            card_hover: palette::alpha(faint, 0.55),
            row_even: palette::alpha(bg, 0.90),
            row_odd: palette::alpha(panel, 0.52),
            row_hover: md,
            btn_bg: palette::alpha(panel, 0.94),
            btn_hover: md,
            btn_active: hi,
            btn_danger: btn,
            btn_danger_hover: btn_hi,
            tab_idle: palette::alpha(bg, 0.92),
            tab_active: md,
            border_hi: md,
            border_lo: line,
            accent: hi,
            heading: hi,
            body: md,
            dim: lo,
            hover_txt: hi,
            inv_txt: inv,
            score_txt: amber,
            ok_txt: ok,
            danger_txt: white,
            err_txt: red,
            bar_track: palette::alpha(bg, 0.96),
            bar_fill: md,
            bar_full: amber,
        }
    }
}

impl Menu {
    pub(in crate::menu) fn draw_trophy_hub(&self, out: &mut Vec<Sprite>) {
        if self.vanilla_hub_active() {
            self.draw_vanilla_trophy_hub(out);
            return;
        }
        let is_dhc = self.terminal_style();
        let advanced = self.advanced_ui();
        let theme = if is_dhc {
            HubTheme::dhc()
        } else {
            HubTheme::classic()
        };

        if is_dhc {
            self.term_frame(out);
            if !advanced {
                let title = tr(Key::TrophyArchiveHubArchive);
                self.text(out, 24.0, 42.0, 12.0, theme.dim, title);
            }
        } else {
            // Subtle game backdrop behind a dark charcoal-olive scrim.
            self.board(out, &self.main, &[]);
            self.fill(out, (0.0, 0.0, CW, CH), CLASSIC_SCRIM);
            self.hub_panel(
                out,
                &theme,
                (24.0, 14.0, 752.0, 42.0),
                theme.panel_bg,
                false,
            );
            let hunter = self
                .me()
                .map(|p| p.player_name())
                .unwrap_or_else(|| tr(Key::MultiplayerHunter).to_owned());
            self.text(
                out,
                40.0,
                27.0,
                17.0,
                theme.heading,
                tr(Key::TrophyArchiveHub),
            );
            let hunter_w = self.text_width(13.0, &hunter);
            self.text(out, 676.0 - hunter_w, 29.0, 13.0, theme.dim, &hunter);
        }

        // The Advanced hub leaves through the status bar.
        if !advanced {
            self.hub_button(
                out,
                &theme,
                hub_back_btn(is_dhc),
                tr(Key::CommonBack2),
                false,
                false,
            );
        }

        // Top two tabs.
        let (arch_len, arch_cap) = self
            .trophy_hub
            .collection
            .as_ref()
            .map_or((0, 200), |c| (c.archive.len(), c.archive.cap()));
        let labels = self.hub_tab_labels();
        let tabs = [HubTab::Rooms, HubTab::Archive];
        for ((r, label), tab) in self.hub_tab_rects().into_iter().zip(&labels).zip(tabs) {
            self.hub_tab(out, &theme, r, label, self.trophy_hub.tab == tab);
        }

        let waiting = self.trophy_hub.waiting();
        if waiting > 0 {
            let label = trf(Key::TrophyArchiveWaitingCount, &[&waiting]);
            self.hub_button(out, &theme, self.hub_waiting_rect(), &label, true, false);
        }

        // Main content area.
        if let Some(why) = &self.trophy_hub.closed {
            self.draw_closed(out, &theme, why);
        } else if advanced {
            match self.trophy_hub.tab {
                HubTab::Rooms => self.draw_advanced_rooms_carousel(out, &theme),
                HubTab::Archive => self.draw_advanced_archive_carousel(out, &theme),
            }
        } else {
            self.hub_skin(out, &theme, Slot::Panel, WELL_RECT, theme.well_bg, true);
            match self.trophy_hub.tab {
                HubTab::Rooms => {
                    if let Some(edit) = self.trophy_hub.room_edit {
                        self.draw_room_edit(out, &theme, edit);
                    } else {
                        self.draw_rooms_grid(out, &theme);
                    }
                }
                HubTab::Archive => self.draw_archive_list(out, &theme),
            }
        }

        // Bottom status bar.
        let status_msg = match &self.trophy_hub.notice {
            Some((text, _)) => text.as_str(),
            None if advanced && self.trophy_hub.room_edit.is_none() => {
                tr(Key::TrophyArchiveHintCarousel)
            }
            None => tr(Key::TrophyArchiveHintRooms),
        };
        if is_dhc {
            let right = trf(Key::TrophyArchiveStatusArchive, &[&arch_len, &arch_cap]);
            self.term_status(out, &truncate_label(status_msg, 72), &right);
        } else {
            self.hub_panel(out, &theme, STATUS_RECT, theme.panel_bg, true);
            let col = match &self.trophy_hub.notice {
                Some((_, true)) => theme.err_txt,
                Some((_, false)) => theme.body,
                None => theme.dim,
            };
            self.text(out, 38.0, 560.0, 12.0, col, &truncate_label(status_msg, 96));
        }

        // Active modal overlay (if any).
        if let Some(modal) = &self.trophy_hub.modal {
            self.draw_trophy_hub_modal(out, &theme, modal);
            // An answer refused is said over the box's shade.
            if let Some((why, true)) = &self.trophy_hub.notice {
                let strip = self.hub_status_strip();
                self.hub_skin(out, &theme, Slot::Modal, strip, theme.panel_bg, true);
                self.text(
                    out,
                    strip.0 + 14.0,
                    560.0,
                    12.0,
                    theme.err_txt,
                    &truncate_label(why, 96),
                );
            }
        }
    }

    /// In place of the lists: the collection can't be read, and why.
    fn draw_closed(&self, out: &mut Vec<Sprite>, theme: &HubTheme, why: &str) {
        self.hub_skin(out, theme, Slot::Panel, WELL_RECT, theme.well_bg, true);
        let (x, mut y) = (WELL_RECT.0 + 22.0, WELL_RECT.1 + 32.0);
        let width = WELL_RECT.2 - 44.0;
        let mut line = String::new();
        for word in why.split_whitespace() {
            let longer = format!("{line} {word}");
            if !line.is_empty() && self.text_width(14.0, &longer) > width {
                self.text(out, x, y, 14.0, theme.err_txt, &line);
                y += 22.0;
                line = word.to_owned();
            } else {
                line = longer.trim_start().to_owned();
            }
        }
        self.text(out, x, y, 14.0, theme.err_txt, &line);
        let rules = tr(Key::TrophyArchiveClosedRules);
        self.text(out, x, y + 34.0, 14.0, theme.body, rules);
    }

    // -----------------------------------------------------------------------
    // Advanced DHC OS 3D Carousel Views
    // -----------------------------------------------------------------------

    pub(super) fn hub_panel(
        &self,
        out: &mut Vec<Sprite>,
        theme: &HubTheme,
        r: Rect,
        bg: [f32; 4],
        sunken: bool,
    ) {
        if theme.is_dhc {
            let line = if sunken {
                theme.border_lo
            } else {
                theme.border_hi
            };
            self.term_box(out, r, bg, line);
            return;
        }
        self.fill(out, r, bg);
        let (tl, br) = if sunken {
            (theme.border_lo, theme.border_hi)
        } else {
            (theme.border_hi, theme.border_lo)
        };
        self.fill(out, (r.0, r.1, r.2, 1.0), tl);
        self.fill(out, (r.0, r.1, 1.0, r.3), tl);
        self.fill(out, (r.0, r.1 + r.3 - 1.0, r.2, 1.0), br);
        self.fill(out, (r.0 + r.2 - 1.0, r.1, 1.0, r.3), br);
    }

    /// [`Menu::hub_panel`], or the theme's `slot` in the terminal's look.
    pub(super) fn hub_skin(
        &self,
        out: &mut Vec<Sprite>,
        theme: &HubTheme,
        slot: Slot,
        r: Rect,
        bg: [f32; 4],
        sunken: bool,
    ) {
        if !(theme.is_dhc && self.ui_sprite(out, slot, r, 1.0)) {
            self.hub_panel(out, theme, r, bg, sunken);
        }
    }

    pub(super) fn hub_tab(
        &self,
        out: &mut Vec<Sprite>,
        theme: &HubTheme,
        r: Rect,
        label: &str,
        active: bool,
    ) {
        let hovered = self.trophy_hub.modal.is_none() && inside(self.cursor, r);
        let bg = if active {
            theme.tab_active
        } else if hovered {
            theme.btn_hover
        } else {
            theme.tab_idle
        };
        self.hub_skin(out, theme, tab_slot(active, hovered), r, bg, !active);
        if active && !theme.is_dhc {
            self.fill(out, (r.0 + 1.0, r.1 + 1.0, r.2 - 2.0, 2.0), theme.accent);
        }
        let col = if theme.is_dhc && (active || hovered) {
            theme.inv_txt
        } else if active || hovered {
            theme.hover_txt
        } else {
            theme.heading
        };
        let tw = self.text_width(13.0, label);
        // The header's tabs are shorter than the others' 36 units.
        let y = if r.3 < 36.0 {
            r.1 + (r.3 - self.text_size(13.0)) / 2.0 - 1.0
        } else {
            r.1 + 11.0
        };
        self.text(out, r.0 + (r.2 - tw) / 2.0, y, 13.0, col, label);
    }

    pub(super) fn hub_button(
        &self,
        out: &mut Vec<Sprite>,
        theme: &HubTheme,
        r: Rect,
        label: &str,
        active: bool,
        danger: bool,
    ) {
        let hovered = inside(self.cursor, r);
        let bg = if danger {
            if hovered {
                theme.btn_danger_hover
            } else {
                theme.btn_danger
            }
        } else if active {
            theme.btn_active
        } else if hovered {
            theme.btn_hover
        } else {
            theme.btn_bg
        };
        // A scroll button is its arrow alone when the theme draws one.
        if theme.is_dhc && matches!(label, "^" | "v") && self.ui_arrow(out, label, r) {
            return;
        }
        let kind = match (danger, active) {
            (true, _) => Button::Primary,
            (false, true) => Button::Secondary,
            (false, false) => Button::Neutral,
        };
        self.hub_skin(out, theme, kind.slot(hot(hovered)), r, bg, false);
        let col = if danger {
            if hovered {
                theme.hover_txt
            } else {
                theme.danger_txt
            }
        } else if theme.is_dhc && (active || hovered) {
            theme.inv_txt
        } else if active || hovered {
            theme.hover_txt
        } else {
            theme.heading
        };
        let px = if r.3 <= 26.0 { 11.0 } else { 13.0 };
        // A longer language's words are drawn smaller, not over the edge.
        let px = px * ((r.2 - 12.0) / self.text_width(px, label).max(1.0)).min(1.0);
        let tw = self.text_width(px, label);
        let tx = r.0 + (r.2 - tw) / 2.0;
        let ty = r.1 + (r.3 - px) / 2.0 - 1.0;
        self.text(out, tx, ty, px, col, label);
    }
}
