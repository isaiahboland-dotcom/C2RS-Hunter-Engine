//! Classic Carnivores, Standard DHC OS, and Advanced DHC OS rendering for
//! `Screen::TrophyHub`.
//!
//! - Classic (`!terminal_style()`): dark charcoal / olive-slate beveled panels.
//! - Standard DHC OS (`terminal_style() && !advanced_ui()`): active `recipe.toml`
//!   theme tokens, tinting, 1px terminal borders, inverted active states, and CRT pass.
//! - Advanced DHC OS (`advanced_ui()`): 3D carousel viewers with exact trophy
//!   skin models for both the Archive tab and Trophy Rooms tab.

use super::super::terminal::palette;
use super::label_text::hub_label;
use super::previews::PreviewState;
use super::*;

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
        let is_dhc = self.terminal_style();
        let advanced = self.advanced_ui();
        let theme = if is_dhc {
            HubTheme::dhc()
        } else {
            HubTheme::classic()
        };

        if is_dhc {
            self.term_frame(out);
            let title = if advanced {
                tr(Key::TrophyArchiveHubCarousel)
            } else {
                tr(Key::TrophyArchiveHubArchive)
            };
            self.text(out, 24.0, 42.0, 12.0, theme.dim, title);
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

        self.hub_button(
            out,
            &theme,
            hub_back_btn(is_dhc),
            tr(Key::CommonBack2),
            false,
            false,
        );

        // Top two tabs.
        let (room_count, arch_len, arch_cap) = self
            .trophy_hub
            .collection
            .as_ref()
            .map_or((0, 0, 200), |c| {
                (c.rooms.len(), c.archive.len(), c.archive.cap())
            });
        let rooms_tab_label = trf(Key::TrophyArchiveTabRooms, &[&room_count]);
        let arch_tab_label = trf(Key::TrophyArchiveTabArchive, &[&arch_len, &arch_cap]);
        self.hub_tab(
            out,
            &theme,
            TAB_ROOMS_RECT,
            &rooms_tab_label,
            self.trophy_hub.tab == HubTab::Rooms,
        );
        self.hub_tab(
            out,
            &theme,
            TAB_ARCHIVE_RECT,
            &arch_tab_label,
            self.trophy_hub.tab == HubTab::Archive,
        );

        // Main content area.
        if advanced && self.trophy_hub.room_edit.is_none() {
            match self.trophy_hub.tab {
                HubTab::Rooms => self.draw_advanced_rooms_carousel(out, &theme),
                HubTab::Archive => self.draw_advanced_archive_carousel(out, &theme),
            }
        } else {
            self.hub_panel(out, &theme, WELL_RECT, theme.well_bg, true);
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
        }
    }

    // -----------------------------------------------------------------------
    // Advanced DHC OS 3D Carousel Views
    // -----------------------------------------------------------------------

    fn draw_advanced_archive_carousel(&self, out: &mut Vec<Sprite>, theme: &HubTheme) {
        self.term_panel(out, ADV_CAROUSEL_PANEL);
        self.term_panel(out, ADV_INFO_PANEL);
        self.term_box(out, ADV_CAROUSEL_PANEL, [0.0; 4], theme.border_lo);
        self.term_box(out, ADV_INFO_PANEL, [0.0; 4], theme.border_lo);

        let Some(col) = self.trophy_hub.collection.as_ref() else {
            self.text(
                out,
                ADV_CAROUSEL_PANEL.0 + 24.0,
                ADV_CAROUSEL_PANEL.1 + 32.0,
                14.0,
                theme.err_txt,
                tr(Key::TrophyArchiveNoData),
            );
            return;
        };

        // Right panel header + capacity bar (always visible even when empty).
        let cap_hdr = archive_header_text(col.archive.len(), col.archive.cap());
        self.text(
            out,
            ADV_INFO_PANEL.0 + 14.0,
            ADV_INFO_PANEL.1 + 14.0,
            15.0,
            theme.heading,
            &cap_hdr,
        );
        self.draw_capacity_bar(
            out,
            theme,
            (ADV_INFO_PANEL.0 + 14.0, ADV_INFO_PANEL.1 + 40.0, 250.0, 8.0),
            col.archive.len(),
            col.archive.cap(),
        );

        if col.archive.is_empty() {
            self.text(
                out,
                ADV_CAROUSEL_PANEL.0 + 140.0,
                ADV_CAROUSEL_PANEL.1 + 206.0,
                14.0,
                theme.dim,
                tr(Key::TrophyArchiveEmptyCaps),
            );
            self.text(
                out,
                ADV_INFO_PANEL.0 + 14.0,
                ADV_INFO_PANEL.1 + 72.0,
                12.0,
                theme.dim,
                tr(Key::TrophyArchiveEmptyNote1),
            );
            self.text(
                out,
                ADV_INFO_PANEL.0 + 14.0,
                ADV_INFO_PANEL.1 + 90.0,
                12.0,
                theme.dim,
                tr(Key::TrophyArchiveEmptyNote2),
            );
            return;
        }

        let len = col.archive.len();
        let cur = self.trophy_hub.archive_cursor.min(len - 1);
        let item_hdr = trf(Key::TrophyArchiveSpecimen, &[&(cur + 1), &len]);
        self.text(
            out,
            ADV_CAROUSEL_PANEL.0 + 16.0,
            ADV_CAROUSEL_PANEL.1 + 14.0,
            13.0,
            theme.dim,
            &item_hdr,
        );

        // Draw neighbor + center frames in carousel.
        let clip_x0 = ADV_CAROUSEL_PANEL.0 + 1.0;
        let clip_x1 = ADV_CAROUSEL_PANEL.0 + ADV_CAROUSEL_PANEL.2 - 1.0;
        for delta in [-1isize, 1, 0] {
            let idx_i = cur as isize + delta;
            if idx_i < 0 || idx_i >= len as isize {
                continue;
            }
            let idx = idx_i as usize;
            let Some(trophy) = col.archive.trophies.get(idx) else {
                continue;
            };
            let offset = delta as f32 + self.trophy_hub.carousel_slide;
            let Some((box_r, lit)) = adv_carousel_item_rect(offset) else {
                continue;
            };
            self.draw_carousel_slot_frame(
                out,
                theme,
                TrophyPreviewKey::Archive(idx),
                trophy,
                box_r,
                (clip_x0, clip_x1),
                delta == 0,
                lit,
            );
        }

        // Chevrons.
        if cur > 0 {
            self.hub_button(out, theme, ADV_PREV_BTN, "<", false, false);
        }
        if cur + 1 < len {
            self.hub_button(out, theme, ADV_NEXT_BTN, ">", false, false);
        }

        // Centered specimen caption underneath the 3D viewer box.
        let active_trophy = &col.archive.trophies[cur];
        let (name, ..) = self.trophy_meta(active_trophy);
        let name_s = truncate_label(&name, 30);
        let nw = self.text_width(16.0, &name_s);
        self.text(
            out,
            ADV_CAROUSEL_PANEL.0 + (ADV_CAROUSEL_PANEL.2 - nw) / 2.0,
            ADV_CENTRE_BOX.1 + ADV_CENTRE_BOX.3 + 18.0,
            16.0,
            theme.heading,
            &name_s,
        );
        let score_s = trf(Key::TrophyArchiveScoreCaps, &[&active_trophy.score]);
        let sw = self.text_width(13.0, &score_s);
        self.text(
            out,
            ADV_CAROUSEL_PANEL.0 + (ADV_CAROUSEL_PANEL.2 - sw) / 2.0,
            ADV_CENTRE_BOX.1 + ADV_CENTRE_BOX.3 + 42.0,
            13.0,
            theme.score_txt,
            &score_s,
        );

        // Full stats table in right-hand panel.
        let mut sy = ADV_INFO_PANEL.1 + 60.0;
        for (k, v) in self.trophy_detail_rows(active_trophy) {
            self.text(
                out,
                ADV_INFO_PANEL.0 + 14.0,
                sy,
                12.0,
                theme.dim,
                hub_label(k),
            );
            let vc = if k == "Score" {
                theme.score_txt
            } else if k == "Species" {
                theme.heading
            } else {
                theme.body
            };
            self.text(
                out,
                ADV_INFO_PANEL.0 + 90.0,
                sy,
                12.0,
                vc,
                &truncate_label(&v, 22),
            );
            self.fill(
                out,
                (ADV_INFO_PANEL.0 + 14.0, sy + 20.0, 250.0, 1.0),
                theme.border_lo,
            );
            sy += 27.0;
        }

        // Action controls.
        self.hub_button(
            out,
            theme,
            ADV_ARCH_MOVE_BTN,
            tr(Key::TrophyArchiveMoveToTrophyRoom),
            false,
            false,
        );
        self.hub_button(
            out,
            theme,
            ADV_ARCH_SWAP_BTN,
            tr(Key::TrophyArchiveSwapWith),
            false,
            false,
        );
        self.hub_button(
            out,
            theme,
            ADV_ARCH_DELETE_BTN,
            tr(Key::TrophyArchiveDelete),
            false,
            true,
        );
    }

    fn draw_advanced_rooms_carousel(&self, out: &mut Vec<Sprite>, theme: &HubTheme) {
        self.term_panel(out, ADV_CAROUSEL_PANEL);
        self.term_panel(out, ADV_INFO_PANEL);
        self.term_box(out, ADV_CAROUSEL_PANEL, [0.0; 4], theme.border_lo);
        self.term_box(out, ADV_INFO_PANEL, [0.0; 4], theme.border_lo);

        let Some(col) = self.trophy_hub.collection.as_ref() else {
            self.text(
                out,
                ADV_CAROUSEL_PANEL.0 + 24.0,
                ADV_CAROUSEL_PANEL.1 + 32.0,
                14.0,
                theme.err_txt,
                tr(Key::TrophyArchiveNoData),
            );
            return;
        };
        if col.rooms.is_empty() {
            self.hub_button(
                out,
                theme,
                ADV_NEW_ROOM_BTN,
                tr(Key::TrophyArchiveNewRoom),
                false,
                false,
            );
            return;
        }

        let len = col.rooms.len();
        let cur = self.trophy_hub.rooms_cursor.min(len - 1);
        let active_room = &col.rooms[cur];
        let room_hdr = trf(Key::TrophyArchiveRoomPosition, &[&(cur + 1), &len]);
        self.text(
            out,
            ADV_CAROUSEL_PANEL.0 + 16.0,
            ADV_CAROUSEL_PANEL.1 + 14.0,
            13.0,
            theme.dim,
            &room_hdr,
        );
        self.hub_button(
            out,
            theme,
            ADV_NEW_ROOM_BTN,
            tr(Key::TrophyArchiveNewRoom),
            false,
            false,
        );

        // 3D carousel preview for the selected room (and peeking neighbor rooms).
        let clip_x0 = ADV_CAROUSEL_PANEL.0 + 1.0;
        let clip_x1 = ADV_CAROUSEL_PANEL.0 + ADV_CAROUSEL_PANEL.2 - 1.0;
        for delta in [-1isize, 1, 0] {
            let idx_i = cur as isize + delta;
            if idx_i < 0 || idx_i >= len as isize {
                continue;
            }
            let idx = idx_i as usize;
            let room = &col.rooms[idx];
            let offset = delta as f32 + self.trophy_hub.carousel_slide;
            let Some((box_r, lit)) = adv_carousel_item_rect(offset) else {
                continue;
            };
            if let Some((slot, trophy)) = self.room_featured_trophy(room, delta == 0) {
                self.draw_carousel_slot_frame(
                    out,
                    theme,
                    TrophyPreviewKey::Room(room.id, slot),
                    &trophy,
                    box_r,
                    (clip_x0, clip_x1),
                    delta == 0,
                    lit,
                );
            } else {
                let x0 = box_r.0.max(clip_x0);
                let x1 = (box_r.0 + box_r.2).min(clip_x1);
                if x1 > x0 {
                    let cr = (x0, box_r.1, x1 - x0, box_r.3);
                    self.term_box(
                        out,
                        cr,
                        theme.well_bg,
                        if delta == 0 {
                            theme.border_hi
                        } else {
                            theme.border_lo
                        },
                    );
                    if delta == 0 {
                        let msg = tr(Key::TrophyArchiveEmptyRoomCaps);
                        let mw = self.text_width(13.0, msg);
                        self.text(
                            out,
                            cr.0 + (cr.2 - mw) / 2.0,
                            cr.1 + cr.3 / 2.0 - 8.0,
                            13.0,
                            theme.dim,
                            msg,
                        );
                    }
                }
            }
        }

        // Chevrons.
        if cur > 0 {
            self.hub_button(out, theme, ADV_PREV_BTN, "<", false, false);
        }
        if cur + 1 < len {
            self.hub_button(out, theme, ADV_NEXT_BTN, ">", false, false);
        }

        // Caption below the 3D viewer box.
        let featured = self.room_featured_trophy(active_room, true);
        if let Some((slot, trophy)) = featured {
            let (name, ..) = self.trophy_meta(&trophy);
            let cap = truncate_label(&name, 28);
            let cw = self.text_width(15.0, &cap);
            self.text(
                out,
                ADV_CAROUSEL_PANEL.0 + (ADV_CAROUSEL_PANEL.2 - cw) / 2.0,
                ADV_CENTRE_BOX.1 + ADV_CENTRE_BOX.3 + 18.0,
                15.0,
                theme.heading,
                &cap,
            );
            let sub = trf(
                Key::TrophyArchivePedestalPoints,
                &[&format_args!("{:02}", slot + 1), &trophy.score],
            );
            let sw = self.text_width(12.0, &sub);
            self.text(
                out,
                ADV_CAROUSEL_PANEL.0 + (ADV_CAROUSEL_PANEL.2 - sw) / 2.0,
                ADV_CENTRE_BOX.1 + ADV_CENTRE_BOX.3 + 42.0,
                12.0,
                theme.score_txt,
                &sub,
            );
        } else {
            let cap = truncate_label(&active_room.name, 28);
            let cw = self.text_width(15.0, &cap);
            self.text(
                out,
                ADV_CAROUSEL_PANEL.0 + (ADV_CAROUSEL_PANEL.2 - cw) / 2.0,
                ADV_CENTRE_BOX.1 + ADV_CENTRE_BOX.3 + 22.0,
                15.0,
                theme.dim,
                &cap,
            );
        }

        // Right-hand panel: Room name, status, slot count + dino list + actions.
        self.text(
            out,
            ADV_INFO_PANEL.0 + 14.0,
            ADV_INFO_PANEL.1 + 14.0,
            15.0,
            theme.heading,
            &truncate_label(&active_room.name, 24),
        );
        let is_active = active_room.id == col.active_room_id;
        self.text(
            out,
            ADV_INFO_PANEL.0 + 14.0,
            ADV_INFO_PANEL.1 + 36.0,
            11.0,
            if is_active { theme.ok_txt } else { theme.dim },
            if is_active {
                tr(Key::TrophyArchiveActiveRoom)
            } else {
                tr(Key::TrophyArchiveSavedRoom)
            },
        );
        let occ = active_room.occupied_count();
        let slot_txt = room_slot_text(occ, ROOM_SLOTS);
        let sw = self.text_width(13.0, &slot_txt);
        self.text(
            out,
            ADV_INFO_PANEL.0 + ADV_INFO_PANEL.2 - 14.0 - sw,
            ADV_INFO_PANEL.1 + 35.0,
            13.0,
            theme.score_txt,
            &slot_txt,
        );
        self.draw_capacity_bar(
            out,
            theme,
            (ADV_INFO_PANEL.0 + 14.0, ADV_INFO_PANEL.1 + 56.0, 250.0, 8.0),
            occ,
            ROOM_SLOTS,
        );

        // List header.
        self.text(
            out,
            ADV_DINO_LIST_X,
            ADV_INFO_PANEL.1 + 82.0,
            11.0,
            theme.dim,
            tr(Key::TrophyArchiveColumnSpecies),
        );
        let pts_hdr = tr(Key::TrophyArchiveColumnScore);
        let pw = self.text_width(11.0, pts_hdr);
        self.text(
            out,
            ADV_DINO_LIST_X + ADV_DINO_LIST_W - pw,
            ADV_INFO_PANEL.1 + 82.0,
            11.0,
            theme.dim,
            pts_hdr,
        );
        self.fill(
            out,
            (
                ADV_DINO_LIST_X,
                ADV_INFO_PANEL.1 + 98.0,
                ADV_DINO_LIST_W,
                1.0,
            ),
            theme.border_hi,
        );

        let occupied = self.room_occupied_slots(active_room);
        let active_slot = featured.map(|(s, _)| s);
        if occupied.is_empty() {
            self.text(
                out,
                ADV_DINO_LIST_X,
                ADV_DINO_LIST_Y + 18.0,
                12.0,
                theme.dim,
                tr(Key::TrophyArchiveNonePlaced),
            );
        } else {
            let max_s = occupied.len().saturating_sub(ADV_DINO_VISIBLE_ROWS);
            let first = self.trophy_hub.room_dino_scroll.min(max_s);
            for (row, &(slot, trophy)) in occupied
                .iter()
                .skip(first)
                .take(ADV_DINO_VISIBLE_ROWS)
                .enumerate()
            {
                let rr = adv_dino_row_rect(row);
                let selected = active_slot == Some(slot);
                let hovered = self.trophy_hub.modal.is_none() && inside(self.cursor, rr);
                let bg = if selected || hovered {
                    theme.row_hover
                } else if row.is_multiple_of(2) {
                    theme.row_even
                } else {
                    theme.row_odd
                };
                self.term_box(
                    out,
                    rr,
                    bg,
                    if selected {
                        theme.accent
                    } else {
                        theme.border_lo
                    },
                );
                let (name, ..) = self.trophy_meta(&trophy);
                let name_col = if selected || hovered {
                    theme.inv_txt
                } else {
                    theme.heading
                };
                let score_col = if selected || hovered {
                    theme.inv_txt
                } else {
                    theme.score_txt
                };
                self.text(
                    out,
                    rr.0 + 8.0,
                    rr.1 + 9.0,
                    12.0,
                    name_col,
                    &truncate_label(&name, 19),
                );
                let st = trophy.score.to_string();
                let stw = self.text_width(12.0, &st);
                self.text(
                    out,
                    rr.0 + rr.2 - 8.0 - stw,
                    rr.1 + 9.0,
                    12.0,
                    score_col,
                    &st,
                );
            }
            if max_s > 0 {
                self.hub_button(out, theme, ADV_DINO_UP_BTN, "^", false, false);
                self.hub_button(out, theme, ADV_DINO_DOWN_BTN, "v", false, false);
            }
        }

        // Bottom controls.
        let can_delete = col.rooms.len() > 1;
        self.hub_button(
            out,
            theme,
            ADV_ROOM_VIEW_BTN,
            tr(Key::TrophyArchiveView),
            true,
            false,
        );
        self.hub_button(
            out,
            theme,
            ADV_ROOM_EDIT_BTN,
            tr(Key::TrophyArchiveEdit),
            false,
            false,
        );
        self.hub_button(
            out,
            theme,
            ADV_ROOM_RENAME_BTN,
            tr(Key::TrophyArchiveRename),
            false,
            false,
        );
        if can_delete {
            self.hub_button(
                out,
                theme,
                ADV_ROOM_DELETE_BTN,
                tr(Key::TrophyArchiveDelete),
                false,
                true,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_carousel_slot_frame(
        &self,
        out: &mut Vec<Sprite>,
        theme: &HubTheme,
        key: TrophyPreviewKey,
        trophy: &Trophy,
        box_r: Rect,
        clip_x: (f32, f32),
        is_center: bool,
        lit: f32,
    ) {
        let x0 = box_r.0.max(clip_x.0);
        let x1 = (box_r.0 + box_r.2).min(clip_x.1);
        if x1 <= x0 {
            return;
        }
        let cr = (x0, box_r.1, x1 - x0, box_r.3);
        let border = if is_center {
            theme.accent
        } else {
            theme.border_lo
        };
        self.term_box(out, cr, palette::alpha(theme.well_bg, 0.92), border);

        let state = self
            .trophy_model_path(trophy)
            .map(|p| self.trophy_hub.previews.state(key, &p))
            .unwrap_or(PreviewState::Failed);

        match state {
            // The actual 3D model is drawn in `Scene::draw` right after HUD sprites.
            PreviewState::Ready => {}
            PreviewState::Pending => {
                if is_center {
                    let msg = tr(Key::TrophyArchiveLoadingSpecimen);
                    let mw = self.text_width(12.0, msg);
                    self.text(
                        out,
                        cr.0 + (cr.2 - mw) / 2.0,
                        cr.1 + cr.3 / 2.0 - 6.0,
                        12.0,
                        theme.dim,
                        msg,
                    );
                }
            }
            PreviewState::Failed => {
                if let Some(id) = self.trophy_species_pic(trophy) {
                    let (s, ox, oy) = self.canvas();
                    let pad = 6.0;
                    let ir = (
                        (box_r.0 + pad).max(clip_x.0),
                        box_r.1 + pad,
                        ((box_r.0 + box_r.2 - pad).min(clip_x.1) - (box_r.0 + pad).max(clip_x.0))
                            .max(0.0),
                        (box_r.3 - 2.0 * pad).max(0.0),
                    );
                    if ir.2 > 2.0 && ir.3 > 2.0 {
                        out.push(Sprite {
                            size: Some([ir.2 * s, ir.3 * s]),
                            color: [lit, lit, lit, 1.0],
                            ..Sprite::new(id, ox + ir.0 * s, oy + ir.1 * s, 1.0)
                        });
                    }
                } else if is_center {
                    let msg = tr(Key::TrophyArchiveNo3dPreview);
                    let mw = self.text_width(12.0, msg);
                    self.text(
                        out,
                        cr.0 + (cr.2 - mw) / 2.0,
                        cr.1 + cr.3 / 2.0 - 6.0,
                        12.0,
                        theme.dim,
                        msg,
                    );
                }
            }
        }
    }

    fn draw_capacity_bar(
        &self,
        out: &mut Vec<Sprite>,
        theme: &HubTheme,
        bar_r: Rect,
        count: usize,
        cap: usize,
    ) {
        self.hub_panel(out, theme, bar_r, theme.bar_track, true);
        let frac = if cap > 0 {
            (count as f32 / cap as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        if frac > 0.0 {
            let fill_col = if count >= cap {
                theme.bar_full
            } else {
                theme.bar_fill
            };
            self.fill(
                out,
                (
                    bar_r.0 + 1.0,
                    bar_r.1 + 1.0,
                    (bar_r.2 - 2.0) * frac,
                    (bar_r.3 - 2.0).max(1.0),
                ),
                fill_col,
            );
        }
    }

    // -----------------------------------------------------------------------
    // Classic & Standard DHC OS Grid / List Views
    // -----------------------------------------------------------------------

    fn draw_rooms_grid(&self, out: &mut Vec<Sprite>, theme: &HubTheme) {
        let Some(col) = self.trophy_hub.collection.as_ref() else {
            self.text(
                out,
                46.0,
                130.0,
                14.0,
                theme.err_txt,
                tr(Key::TrophyArchiveNoData),
            );
            return;
        };
        self.text(
            out,
            46.0,
            118.0,
            15.0,
            theme.heading,
            tr(Key::TrophyArchiveYourRooms),
        );
        let rooms_key = if col.rooms.len() == 1 {
            Key::TrophyArchiveRoomsSummaryOne
        } else {
            Key::TrophyArchiveRoomsSummary
        };
        let sub = trf(rooms_key, &[&col.rooms.len(), &ROOM_SLOTS]);
        self.text(out, 46.0, 138.0, 12.0, theme.dim, &sub);

        let total_cards = col.rooms.len() + 1;
        let first = self.trophy_hub.rooms_scroll * CARD_COLS;
        for i in 0..(CARD_COLS * CARD_VISIBLE_ROWS) {
            let idx = first + i;
            if idx >= total_cards {
                break;
            }
            let r = room_card_rect(i);
            let hovered = self.trophy_hub.modal.is_none() && inside(self.cursor, r);
            if let Some(room) = col.rooms.get(idx) {
                let is_active = room.id == col.active_room_id;
                let bg = if hovered {
                    theme.card_hover
                } else {
                    theme.card_bg
                };
                self.hub_panel(out, theme, r, bg, false);
                if is_active {
                    self.fill(out, (r.0 + 2.0, r.1 + 2.0, r.2 - 4.0, 3.0), theme.accent);
                }
                let name = truncate_label(&room.name, 22);
                self.text(
                    out,
                    r.0 + 14.0,
                    r.1 + 18.0,
                    14.0,
                    if hovered {
                        theme.hover_txt
                    } else {
                        theme.heading
                    },
                    &name,
                );
                if is_active {
                    self.text(
                        out,
                        r.0 + 14.0,
                        r.1 + 38.0,
                        11.0,
                        theme.ok_txt,
                        tr(Key::TrophyArchiveActiveRoom),
                    );
                } else {
                    self.text(
                        out,
                        r.0 + 14.0,
                        r.1 + 38.0,
                        11.0,
                        theme.dim,
                        tr(Key::TrophyArchiveSavedRoom),
                    );
                }
                let occ = room.occupied_count();
                let count_txt = room_slot_text(occ, ROOM_SLOTS);
                self.text(
                    out,
                    r.0 + 14.0,
                    r.1 + 74.0,
                    20.0,
                    theme.score_txt,
                    &count_txt,
                );
                self.text(
                    out,
                    r.0 + 14.0,
                    r.1 + 98.0,
                    11.0,
                    theme.dim,
                    tr(Key::TrophyArchiveTrophiesPlaced),
                );

                self.draw_capacity_bar(
                    out,
                    theme,
                    (r.0 + 14.0, r.1 + 118.0, r.2 - 28.0, 8.0),
                    occ,
                    ROOM_SLOTS,
                );
                let hint = if hovered {
                    tr(Key::TrophyArchiveClickToOpen)
                } else {
                    tr(Key::TrophyArchiveViewEdit)
                };
                self.text(
                    out,
                    r.0 + 14.0,
                    r.1 + 132.0,
                    11.0,
                    if hovered { theme.body } else { theme.dim },
                    hint,
                );
            } else {
                // "+" Create New Room card.
                let bg = if hovered {
                    theme.card_hover
                } else {
                    theme.tab_idle
                };
                self.hub_panel(out, theme, r, bg, false);
                let plus = "+";
                let pw = self.text_width(36.0, plus);
                self.text(
                    out,
                    r.0 + (r.2 - pw) / 2.0,
                    r.1 + 40.0,
                    36.0,
                    if hovered { theme.hover_txt } else { theme.body },
                    plus,
                );
                let lbl = tr(Key::TrophyArchiveCreateRoom);
                let lw = self.text_width(13.0, lbl);
                self.text(
                    out,
                    r.0 + (r.2 - lw) / 2.0,
                    r.1 + 98.0,
                    13.0,
                    if hovered {
                        theme.hover_txt
                    } else {
                        theme.heading
                    },
                    lbl,
                );
            }
        }

        let total_rows = total_cards.div_ceil(CARD_COLS);
        let max_s = total_rows.saturating_sub(CARD_VISIBLE_ROWS);
        if max_s > 0 {
            self.hub_button(out, theme, ROOMS_UP_BTN, "^", false, false);
            self.hub_button(out, theme, ROOMS_DOWN_BTN, "v", false, false);
        }
    }

    fn draw_room_edit(&self, out: &mut Vec<Sprite>, theme: &HubTheme, edit: RoomEditState) {
        let Some(room) = self
            .trophy_hub
            .collection
            .as_ref()
            .and_then(|c| c.room(edit.room_id))
        else {
            self.text(
                out,
                46.0,
                140.0,
                14.0,
                theme.err_txt,
                tr(Key::TrophyArchiveRoomNotFound),
            );
            return;
        };

        self.hub_button(
            out,
            theme,
            EDIT_BACK_BTN,
            tr(Key::TrophyArchiveAllRooms),
            false,
            false,
        );
        self.hub_button(
            out,
            theme,
            EDIT_RENAME_BTN,
            tr(Key::TrophyArchiveRename),
            false,
            false,
        );
        self.hub_button(
            out,
            theme,
            EDIT_VIEW_BTN,
            tr(Key::TrophyArchiveView3d),
            false,
            false,
        );

        let title = format!(
            "{}  \u{2014}  {}",
            truncate_label(&room.name, 26),
            room_slot_text(room.occupied_count(), ROOM_SLOTS)
        );
        self.text(out, 180.0, 121.0, 15.0, theme.heading, &title);

        self.draw_list_column_header(out, theme, true);

        let occupied = self.room_occupied_slots(room);
        if occupied.is_empty() {
            self.text(
                out,
                LIST_X + 16.0,
                LIST_Y + 24.0,
                14.0,
                theme.dim,
                tr(Key::TrophyArchiveRoomEmptyNote),
            );
            return;
        }
        let max_s = occupied.len().saturating_sub(LIST_VISIBLE_ROWS);
        let first = edit.scroll.min(max_s);
        for (row, &(slot, trophy)) in occupied
            .iter()
            .skip(first)
            .take(LIST_VISIBLE_ROWS)
            .enumerate()
        {
            self.draw_trophy_row(out, theme, row, Some(slot), &trophy);
        }
        self.draw_list_scroll_bar(out, theme, occupied.len(), first, max_s);
    }

    fn draw_archive_list(&self, out: &mut Vec<Sprite>, theme: &HubTheme) {
        let Some(col) = self.trophy_hub.collection.as_ref() else {
            self.text(
                out,
                46.0,
                140.0,
                14.0,
                theme.err_txt,
                tr(Key::TrophyArchiveNoData),
            );
            return;
        };
        let header = archive_header_text(col.archive.len(), col.archive.cap());
        self.text(out, 38.0, 118.0, 17.0, theme.heading, &header);
        self.text(
            out,
            38.0,
            138.0,
            12.0,
            theme.dim,
            tr(Key::TrophyArchiveListHint),
        );

        self.draw_list_column_header(out, theme, false);

        if col.archive.is_empty() {
            self.text(
                out,
                LIST_X + 16.0,
                LIST_Y + 24.0,
                14.0,
                theme.dim,
                tr(Key::TrophyArchiveArchiveEmptyNote),
            );
            return;
        }
        let len = col.archive.len();
        let max_s = len.saturating_sub(LIST_VISIBLE_ROWS);
        let first = self.trophy_hub.archive_scroll.min(max_s);
        for (row, trophy) in col
            .archive
            .trophies
            .iter()
            .skip(first)
            .take(LIST_VISIBLE_ROWS)
            .enumerate()
        {
            self.draw_trophy_row(out, theme, row, None, trophy);
        }
        self.draw_list_scroll_bar(out, theme, len, first, max_s);
    }

    fn draw_list_column_header(&self, out: &mut Vec<Sprite>, theme: &HubTheme, with_slot: bool) {
        let hr = (LIST_X, LIST_Y - 24.0, LIST_W, 20.0);
        self.fill(out, hr, theme.panel_bg);
        self.fill(out, (hr.0, hr.1 + hr.3 - 1.0, hr.2, 1.0), theme.border_hi);
        let name_x = if with_slot {
            LIST_X + 114.0
        } else {
            LIST_X + 68.0
        };
        if with_slot {
            self.text(
                out,
                LIST_X + 10.0,
                hr.1 + 4.0,
                11.0,
                theme.dim,
                tr(Key::TrophyArchiveColumnSlot),
            );
        }
        self.text(
            out,
            name_x,
            hr.1 + 4.0,
            11.0,
            theme.dim,
            tr(Key::TrophyArchiveColumnSpecies),
        );
        self.text(
            out,
            LIST_X + 372.0,
            hr.1 + 4.0,
            11.0,
            theme.dim,
            tr(Key::TrophyArchiveColumnScore),
        );
        self.text(
            out,
            LIST_X + 480.0,
            hr.1 + 4.0,
            11.0,
            theme.dim,
            tr(Key::TrophyArchiveColumnSize),
        );
    }

    fn draw_trophy_row(
        &self,
        out: &mut Vec<Sprite>,
        theme: &HubTheme,
        row: usize,
        slot: Option<usize>,
        t: &Trophy,
    ) {
        let r = list_row_rect(row);
        let hovered = self.trophy_hub.modal.is_none() && inside(self.cursor, r);
        let bg = if hovered {
            theme.row_hover
        } else if row.is_multiple_of(2) {
            theme.row_even
        } else {
            theme.row_odd
        };
        self.hub_panel(out, theme, r, bg, false);
        if hovered && !theme.is_dhc {
            self.fill(out, (r.0 + 1.0, r.1 + 1.0, 3.0, r.3 - 2.0), theme.accent);
        }

        let us = self.trophy_uses_us_units();
        let (name, mass, length) = self.trophy_meta(t);
        let (weight, len) = format_weight_length(mass, length, t.scale, us);
        let size_weight = format!("{weight}  /  {len}");

        let slot_col = if hovered && theme.is_dhc {
            theme.inv_txt
        } else {
            theme.dim
        };
        let name_col = if hovered && theme.is_dhc {
            theme.inv_txt
        } else if hovered {
            theme.hover_txt
        } else {
            theme.heading
        };
        let score_col = if hovered && theme.is_dhc {
            theme.inv_txt
        } else {
            theme.score_txt
        };
        let size_col = if hovered && theme.is_dhc {
            theme.inv_txt
        } else {
            theme.body
        };

        let pic_x = if let Some(s) = slot {
            self.text(
                out,
                r.0 + 10.0,
                r.1 + 13.0,
                12.0,
                slot_col,
                &format!("#{:02}", s + 1),
            );
            r.0 + 54.0
        } else {
            r.0 + 8.0
        };

        // Small framed dino menu picture.
        let thumb = (pic_x, r.1 + 4.0, 48.0, r.3 - 8.0);
        self.hub_panel(out, theme, thumb, theme.bar_track, true);
        if let Some(id) = self.trophy_species_pic(t) {
            self.image(
                out,
                Some(id),
                (thumb.0 + 1.0, thumb.1 + 1.0, thumb.2 - 2.0, thumb.3 - 2.0),
            );
        } else {
            self.text(out, thumb.0 + 18.0, thumb.1 + 10.0, 11.0, theme.dim, "?");
        }

        let name_x = pic_x + 60.0;
        self.text(
            out,
            name_x,
            r.1 + 13.0,
            13.0,
            name_col,
            &truncate_label(&name, 26),
        );
        self.text(
            out,
            LIST_X + 372.0,
            r.1 + 13.0,
            13.0,
            score_col,
            &t.score.to_string(),
        );
        self.text(
            out,
            LIST_X + 480.0,
            r.1 + 13.0,
            12.0,
            size_col,
            &size_weight,
        );
    }

    fn draw_list_scroll_bar(
        &self,
        out: &mut Vec<Sprite>,
        theme: &HubTheme,
        total: usize,
        first: usize,
        max_s: usize,
    ) {
        if max_s == 0 {
            return;
        }
        self.hub_button(out, theme, LIST_UP_BTN, "^", false, false);
        self.hub_button(out, theme, LIST_DOWN_BTN, "v", false, false);
        let track_y = LIST_UP_BTN.1 + LIST_UP_BTN.3 + 4.0;
        let track_h = (LIST_DOWN_BTN.1 - 4.0 - track_y).max(20.0);
        let track_r = (LIST_UP_BTN.0 + 8.0, track_y, 10.0, track_h);
        self.hub_panel(out, theme, track_r, theme.bar_track, true);
        let frac = (LIST_VISIBLE_ROWS as f32 / total.max(1) as f32).clamp(0.12, 1.0);
        let thumb_h = track_h * frac;
        let thumb_y = track_y + (track_h - thumb_h) * (first as f32 / max_s as f32);
        self.fill(
            out,
            (
                track_r.0 + 2.0,
                thumb_y + 1.0,
                6.0,
                (thumb_h - 2.0).max(8.0),
            ),
            theme.accent,
        );
    }

    // -----------------------------------------------------------------------
    // Modals / Popups
    // -----------------------------------------------------------------------

    fn draw_trophy_hub_modal(&self, out: &mut Vec<Sprite>, theme: &HubTheme, modal: &HubModal) {
        self.fill(out, (0.0, 0.0, CW, CH), [0.0, 0.0, 0.0, 0.64]);
        match modal {
            HubModal::RoomChoice { room_id } => {
                let r = room_choice_rect();
                self.hub_panel(out, theme, r, theme.panel_bg, false);
                let (name, occ, can_delete) = self
                    .trophy_hub
                    .collection
                    .as_ref()
                    .map(|c| {
                        let rm = c.room(*room_id);
                        (
                            rm.map(|x| x.name.clone()).unwrap_or_default(),
                            rm.map_or(0, |x| x.occupied_count()),
                            c.rooms.len() > 1,
                        )
                    })
                    .unwrap_or_default();
                self.text(
                    out,
                    r.0 + 28.0,
                    r.1 + 22.0,
                    16.0,
                    theme.heading,
                    &truncate_label(&name, 26),
                );
                self.text(
                    out,
                    r.0 + 28.0,
                    r.1 + 46.0,
                    12.0,
                    theme.dim,
                    &trf(
                        Key::TrophyArchiveCountPlaced,
                        &[&room_slot_text(occ, ROOM_SLOTS)],
                    ),
                );
                for (br, label, danger) in room_choice_buttons(can_delete) {
                    self.hub_button(out, theme, br, hub_label(label), false, danger);
                }
            }
            HubModal::RenameRoom { draft, .. } => {
                let r = rename_modal_rect();
                self.hub_panel(out, theme, r, theme.panel_bg, false);
                self.text(
                    out,
                    r.0 + 32.0,
                    r.1 + 24.0,
                    16.0,
                    theme.heading,
                    tr(Key::TrophyArchiveRenameTitle),
                );
                let inp = rename_input_rect();
                self.hub_panel(out, theme, inp, theme.well_bg, true);
                let caret = if (self.frame_time() * 2.0) as i32 % 2 == 0 {
                    "_"
                } else {
                    ""
                };
                self.text(
                    out,
                    inp.0 + 10.0,
                    inp.1 + 9.0,
                    14.0,
                    theme.hover_txt,
                    &format!("{draft}{caret}"),
                );
                let (save_r, cancel_r) = rename_buttons();
                self.hub_button(out, theme, save_r, tr(Key::TrophyArchiveSave), true, false);
                self.hub_button(out, theme, cancel_r, tr(Key::CommonCancel2), false, false);
            }
            HubModal::ConfirmDeleteRoom { room_id, count } => {
                let r = confirm_modal_rect();
                self.hub_panel(out, theme, r, theme.panel_bg, false);
                let name = self
                    .trophy_hub
                    .collection
                    .as_ref()
                    .and_then(|c| c.room(*room_id))
                    .map(|rm| rm.name.clone())
                    .unwrap_or_default();
                self.text(
                    out,
                    r.0 + 26.0,
                    r.1 + 22.0,
                    16.0,
                    theme.err_txt,
                    tr(Key::TrophyArchiveDeleteRoomAsk),
                );
                self.text(
                    out,
                    r.0 + 26.0,
                    r.1 + 58.0,
                    13.0,
                    theme.heading,
                    &truncate_label(&name, 34),
                );
                let line = if *count > 0 {
                    trf(Key::TrophyArchiveDeleteRoomContents, &[&count])
                } else {
                    tr(Key::TrophyArchiveDeleteRoomEmpty).to_owned()
                };
                self.text(out, r.0 + 26.0, r.1 + 88.0, 12.0, theme.dim, &line);
                let (confirm_r, cancel_r) = confirm_buttons();
                let confirm_lbl = if *count > 0 {
                    tr(Key::TrophyArchiveMoveAndDelete)
                } else {
                    tr(Key::TrophyArchiveDeleteRoom)
                };
                self.hub_button(out, theme, confirm_r, confirm_lbl, false, true);
                self.hub_button(out, theme, cancel_r, tr(Key::CommonCancel2), false, false);
            }
            HubModal::ArchiveDetail { archive_index } => {
                let trophy = self
                    .trophy_hub
                    .collection
                    .as_ref()
                    .and_then(|c| c.archive.trophies.get(*archive_index))
                    .copied();
                if let Some(t) = trophy {
                    self.draw_trophy_detail_modal(
                        out,
                        theme,
                        tr(Key::TrophyArchiveArchivedCaps),
                        &t,
                        None,
                    );
                    for (br, label, danger) in archive_detail_buttons() {
                        self.hub_button(out, theme, br, hub_label(label), false, danger);
                    }
                }
            }
            HubModal::RoomTrophyActions { room_id, slot } => {
                let trophy = self
                    .trophy_hub
                    .collection
                    .as_ref()
                    .and_then(|c| c.room(*room_id))
                    .and_then(|rm| rm.trophies.get(*slot).copied().flatten());
                if let Some(t) = trophy {
                    let heading = trf(
                        Key::TrophyArchivePedestal,
                        &[&format_args!("{:02}", slot + 1)],
                    );
                    self.draw_trophy_detail_modal(out, theme, &heading, &t, Some(*room_id));
                    for (br, label, danger) in room_trophy_buttons() {
                        self.hub_button(out, theme, br, hub_label(label), false, danger);
                    }
                }
            }
            HubModal::PickRoom { source, scroll } => {
                self.draw_pick_room_modal(out, theme, *source, *scroll);
            }
            HubModal::PickSwapTarget {
                source,
                selected_room,
                scroll,
            } => {
                self.draw_pick_swap_modal(out, theme, *source, *selected_room, *scroll);
            }
            HubModal::ConfirmDeleteTrophy { target } => {
                let r = confirm_modal_rect();
                self.hub_panel(out, theme, r, theme.panel_bg, false);
                self.text(
                    out,
                    r.0 + 26.0,
                    r.1 + 22.0,
                    16.0,
                    theme.err_txt,
                    tr(Key::TrophyArchiveDeleteTrophyAsk),
                );
                let name = self
                    .trophy_hub
                    .collection
                    .as_ref()
                    .and_then(|c| match target {
                        DeleteTarget::Archive { index } => c.archive.trophies.get(*index).copied(),
                        DeleteTarget::Room { room_id, slot } => c
                            .room(*room_id)
                            .and_then(|rm| rm.trophies.get(*slot).copied().flatten()),
                    })
                    .map(|t| self.trophy_meta(&t).0)
                    .unwrap_or_else(|| tr(Key::TrophyArchiveTrophy).to_owned());
                self.text(
                    out,
                    r.0 + 26.0,
                    r.1 + 58.0,
                    13.0,
                    theme.heading,
                    &truncate_label(&name, 34),
                );
                self.text(
                    out,
                    r.0 + 26.0,
                    r.1 + 88.0,
                    12.0,
                    theme.dim,
                    tr(Key::NoticesThisCannotBeUndone),
                );
                let (confirm_r, cancel_r) = confirm_buttons();
                self.hub_button(
                    out,
                    theme,
                    confirm_r,
                    tr(Key::TrophyArchiveDelete),
                    false,
                    true,
                );
                self.hub_button(out, theme, cancel_r, tr(Key::CommonCancel2), false, false);
            }
        }
    }

    fn draw_trophy_detail_modal(
        &self,
        out: &mut Vec<Sprite>,
        theme: &HubTheme,
        heading: &str,
        t: &Trophy,
        room_id: Option<RoomId>,
    ) {
        let r = detail_modal_rect();
        self.hub_panel(out, theme, r, theme.panel_bg, false);
        self.fill(out, (r.0 + 2.0, r.1 + 2.0, r.2 - 4.0, 3.0), theme.accent);
        self.text(out, r.0 + 24.0, r.1 + 18.0, 14.0, theme.body, heading);
        if let Some(id) = room_id {
            if let Some(rm) = self.trophy_hub.collection.as_ref().and_then(|c| c.room(id)) {
                let rn = truncate_label(&rm.name, 26);
                let rw = self.text_width(12.0, &rn);
                self.text(out, r.0 + r.2 - 24.0 - rw, r.1 + 20.0, 12.0, theme.dim, &rn);
            }
        }

        // Larger framed menu picture.
        let pic_r = (r.0 + 24.0, r.1 + 50.0, 204.0, 152.0);
        self.hub_panel(out, theme, pic_r, theme.well_bg, true);
        if let Some(id) = self.trophy_species_pic(t) {
            self.image(
                out,
                Some(id),
                (pic_r.0 + 3.0, pic_r.1 + 3.0, pic_r.2 - 6.0, pic_r.3 - 6.0),
            );
        } else {
            let q = tr(Key::TrophyArchiveNoPreview);
            let qw = self.text_width(12.0, q);
            self.text(
                out,
                pic_r.0 + (pic_r.2 - qw) / 2.0,
                pic_r.1 + 68.0,
                12.0,
                theme.dim,
                q,
            );
        }

        // Full stats table on the right.
        let rows = self.trophy_detail_rows(t);
        let sx = r.0 + 250.0;
        let mut sy = r.1 + 52.0;
        for (k, v) in rows {
            self.text(out, sx, sy, 12.0, theme.dim, hub_label(k));
            let val_col = if k == "Score" {
                theme.score_txt
            } else if k == "Species" {
                theme.heading
            } else {
                theme.body
            };
            self.text(out, sx + 96.0, sy, 13.0, val_col, &truncate_label(&v, 24));
            self.fill(out, (sx, sy + 20.0, 300.0, 1.0), theme.border_lo);
            sy += 24.0;
        }
    }

    fn draw_pick_room_modal(
        &self,
        out: &mut Vec<Sprite>,
        theme: &HubTheme,
        source: MoveSource,
        scroll: usize,
    ) {
        let r = picker_modal_rect();
        self.hub_panel(out, theme, r, theme.panel_bg, false);
        self.text(
            out,
            r.0 + 26.0,
            r.1 + 20.0,
            16.0,
            theme.heading,
            tr(Key::TrophyArchiveSelectRoom),
        );
        self.text(
            out,
            r.0 + 26.0,
            r.1 + 44.0,
            12.0,
            theme.dim,
            tr(Key::TrophyArchiveSelectRoomHint),
        );
        let rooms: Vec<(String, usize)> = self
            .trophy_hub
            .collection
            .as_ref()
            .map(|c| {
                c.rooms
                    .iter()
                    .filter(|rm| match source {
                        MoveSource::Archive { .. } => true,
                        MoveSource::Room { room_id, .. } => rm.id != room_id,
                    })
                    .map(|rm| (rm.name.clone(), rm.occupied_count()))
                    .collect()
            })
            .unwrap_or_default();
        if rooms.is_empty() {
            self.text(
                out,
                164.0,
                194.0,
                13.0,
                theme.dim,
                tr(Key::TrophyArchiveNoOtherRooms),
            );
        } else {
            let max_s = rooms.len().saturating_sub(PICKER_VISIBLE_ROWS);
            let first = scroll.min(max_s);
            for (row, (name, occ)) in rooms
                .iter()
                .skip(first)
                .take(PICKER_VISIBLE_ROWS)
                .enumerate()
            {
                let rr = picker_row_rect(row);
                let hovered = inside(self.cursor, rr);
                self.hub_panel(
                    out,
                    theme,
                    rr,
                    if hovered {
                        theme.row_hover
                    } else {
                        theme.card_bg
                    },
                    false,
                );
                let label = format!("{} ({}/{})", truncate_label(name, 30), occ, ROOM_SLOTS);
                let text_col = if hovered && theme.is_dhc {
                    theme.inv_txt
                } else if *occ >= ROOM_SLOTS {
                    theme.dim
                } else if hovered {
                    theme.hover_txt
                } else {
                    theme.heading
                };
                self.text(out, rr.0 + 12.0, rr.1 + 10.0, 13.0, text_col, &label);
                if *occ >= ROOM_SLOTS {
                    self.text(
                        out,
                        rr.0 + rr.2 - 52.0,
                        rr.1 + 10.0,
                        11.0,
                        theme.err_txt,
                        tr(Key::TrophyArchiveFullCaps),
                    );
                }
            }
            if max_s > 0 {
                let (up_r, dn_r) = picker_scroll_buttons();
                self.hub_button(out, theme, up_r, "^", false, false);
                self.hub_button(out, theme, dn_r, "v", false, false);
            }
        }
        self.hub_button(
            out,
            theme,
            picker_create_rect(),
            tr(Key::TrophyArchiveCreateRoomPlus),
            false,
            false,
        );
        self.hub_button(
            out,
            theme,
            picker_cancel_rect(),
            tr(Key::CommonCancel2),
            false,
            false,
        );
    }

    fn draw_pick_swap_modal(
        &self,
        out: &mut Vec<Sprite>,
        theme: &HubTheme,
        source: TrophySource,
        selected_room: Option<RoomId>,
        scroll: usize,
    ) {
        let r = picker_modal_rect();
        self.hub_panel(out, theme, r, theme.panel_bg, false);
        self.text(
            out,
            r.0 + 26.0,
            r.1 + 18.0,
            16.0,
            theme.heading,
            tr(Key::TrophyArchiveSwapWith),
        );

        let tabs = self.swap_tab_options(source);
        for (i, tab_opt) in tabs.iter().take(5).enumerate() {
            let lbl = match tab_opt {
                Some(id) => self
                    .trophy_hub
                    .collection
                    .as_ref()
                    .and_then(|c| c.room(*id))
                    .map(|rm| truncate_label(&rm.name, 10))
                    .unwrap_or_else(|| trf(Key::TrophyArchiveRoomNumber, &[&id])),
                None => tr(Key::TrophyArchiveArchive).to_owned(),
            };
            self.hub_button(
                out,
                theme,
                swap_tab_rect(i),
                &lbl,
                *tab_opt == selected_room,
                false,
            );
        }

        let candidates = self.swap_candidates(source, selected_room);
        if candidates.is_empty() {
            self.text(
                out,
                164.0,
                194.0,
                13.0,
                theme.dim,
                tr(Key::TrophyArchiveNoSwapTargets),
            );
        } else {
            let max_s = candidates.len().saturating_sub(PICKER_VISIBLE_ROWS);
            let first = scroll.min(max_s);
            for (row, &cand) in candidates
                .iter()
                .skip(first)
                .take(PICKER_VISIBLE_ROWS)
                .enumerate()
            {
                let rr = picker_row_rect(row);
                let hovered = inside(self.cursor, rr);
                self.hub_panel(
                    out,
                    theme,
                    rr,
                    if hovered {
                        theme.row_hover
                    } else {
                        theme.card_bg
                    },
                    false,
                );
                let trophy = self
                    .trophy_hub
                    .collection
                    .as_ref()
                    .and_then(|c| match cand {
                        TrophySource::Archive { index } => c.archive.trophies.get(index).copied(),
                        TrophySource::Room { room_id, slot } => c
                            .room(room_id)
                            .and_then(|rm| rm.trophies.get(slot).copied().flatten()),
                    });
                if let Some(t) = trophy {
                    let prefix = match cand {
                        TrophySource::Room { slot, .. } => format!("#{:02}  ", slot + 1),
                        TrophySource::Archive { index } => format!("A{:02}  ", index + 1),
                    };
                    let (name, ..) = self.trophy_meta(&t);
                    let name_col = if hovered && theme.is_dhc {
                        theme.inv_txt
                    } else if hovered {
                        theme.hover_txt
                    } else {
                        theme.heading
                    };
                    let score_col = if hovered && theme.is_dhc {
                        theme.inv_txt
                    } else {
                        theme.score_txt
                    };
                    self.text(
                        out,
                        rr.0 + 12.0,
                        rr.1 + 10.0,
                        13.0,
                        name_col,
                        &format!("{prefix}{}", truncate_label(&name, 26)),
                    );
                    self.text(
                        out,
                        rr.0 + rr.2 - 74.0,
                        rr.1 + 10.0,
                        12.0,
                        score_col,
                        &t.score.to_string(),
                    );
                }
            }
            if max_s > 0 {
                let (up_r, dn_r) = picker_scroll_buttons();
                self.hub_button(out, theme, up_r, "^", false, false);
                self.hub_button(out, theme, dn_r, "v", false, false);
            }
        }
        self.hub_button(
            out,
            theme,
            picker_cancel_rect(),
            tr(Key::CommonCancel2),
            false,
            false,
        );
    }

    // -----------------------------------------------------------------------
    // Theme-aware primitives (beveled Classic / crisp 1px DHC OS)
    // -----------------------------------------------------------------------

    fn hub_panel(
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

    fn hub_tab(&self, out: &mut Vec<Sprite>, theme: &HubTheme, r: Rect, label: &str, active: bool) {
        let hovered = self.trophy_hub.modal.is_none() && inside(self.cursor, r);
        let bg = if active {
            theme.tab_active
        } else if hovered {
            theme.btn_hover
        } else {
            theme.tab_idle
        };
        self.hub_panel(out, theme, r, bg, !active);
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
        self.text(out, r.0 + (r.2 - tw) / 2.0, r.1 + 11.0, 13.0, col, label);
    }

    fn hub_button(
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
        self.hub_panel(out, theme, r, bg, false);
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
        let tw = self.text_width(px, label);
        let tx = r.0 + (r.2 - tw) / 2.0;
        let ty = r.1 + (r.3 - px) / 2.0 - 1.0;
        self.text(out, tx, ty, px, col, label);
    }
}
