//! Drawing the terminal on the menus' 800x600 canvas, and where its
//! pointer targets are ([`Menu::terminal_hits`], from the same layout).

use c2_core::dhc::terminal::{MainItem, Screen as TScreen, Terminal};
use c2_core::dhc::Tab;

use super::super::skin::{hot, tab_slot, Button, Look};
use super::geom::Geom;
pub(super) use super::palette::*;
use super::*;
use c2_formats::ui_theme::Slot;

pub(super) const PX: f32 = 14.0;
pub(super) const SMALL: f32 = 12.0;

/// Hunt setup list's item `i` with `first` the first shown (none: scrolled
/// out of view).
fn list_rect(g: Geom, first: usize, i: usize) -> Option<Rect> {
    (i >= first && i < first + g.list_rows()).then(|| g.list_row(i - first))
}

pub(super) fn times() -> [&'static str; 3] {
    [
        c2_core::text::tr(c2_core::text::Key::DhcOsDawn),
        c2_core::text::tr(c2_core::text::Key::DhcOsDay),
        c2_core::text::tr(c2_core::text::Key::DhcOsNight),
    ]
}

impl Menu {
    /// The terminal's pointer targets on this screen.
    pub(in crate::menu) fn terminal_hits(&self) -> Vec<(Rect, Hit)> {
        let Some(v) = &self.term else {
            return Vec::new();
        };
        let t = &v.term;
        let g = self.geom();
        if t.unlock_ask().is_some() {
            let (_, rects) = self.unlock_rects();
            return rects
                .into_iter()
                .enumerate()
                .map(|(i, r)| (r, Hit::Row(i)))
                .collect();
        }
        if t.screen == TScreen::Briefing {
            return self.brief_hits();
        }
        if self.is_vanilla_missions() && t.screen == TScreen::Missions {
            return vanilla_missions::list_hits(v.missions_scroll.first, t.mission_rows().len());
        }
        let mut out = vec![(self.back_rect(), Hit::Back)];
        match t.screen {
            TScreen::Main => {
                out.extend((0..t.main_items().len()).map(|i| (g.main_row(i), Hit::Row(i))));
            }
            TScreen::Survival => {
                out.extend((0..t.survival.len()).map(|i| (g.main_row(i), Hit::Row(i))));
            }
            TScreen::Missions => {
                out.extend([
                    (self.mission_tab(false), Hit::MissionTab(false)),
                    (self.mission_tab(true), Hit::MissionTab(true)),
                ]);
                let first = v.missions_scroll.first;
                let end = t.mission_rows().len().min(first + self.mission_shown());
                out.extend((first..end).map(|i| (self.mission_row_rect(i - first), Hit::Row(i))));
            }
            TScreen::Setup => {
                out.extend(
                    Tab::ALL
                        .iter()
                        .enumerate()
                        .map(|(i, &tab)| (g.tab(i), Hit::Tab(tab))),
                );
                let first = v.first[t.tab.index()];
                let rows = t.listed(t.tab).into_iter().enumerate();
                out.extend(
                    rows.filter_map(|(row, i)| Some((list_rect(g, first, row)?, Hit::Row(i)))),
                );
                out.push((g.time(), Hit::Time));
                out.push((g.tranq(), Hit::Tranq));
                out.push((g.observer(), Hit::Observer));
                out.push((g.deploy(), Hit::Deploy));
            }
            TScreen::Specimens => out.extend(self.index_hits(v)),
            TScreen::Specimen => out.extend(self.file_hits(v)),
            _ => {}
        }
        out
    }

    /// A one-pixel frame with a panel inside.
    pub(in crate::menu) fn term_box(
        &self,
        out: &mut Vec<Sprite>,
        r: Rect,
        fill: [f32; 4],
        line: [f32; 4],
    ) {
        self.fill(out, r, fill);
        for s in [
            (r.0, r.1, r.2, 1.0),
            (r.0, r.1 + r.3 - 1.0, r.2, 1.0),
            (r.0, r.1, 1.0, r.3),
            (r.0 + r.2 - 1.0, r.1, 1.0, r.3),
        ] {
            self.fill(out, s, line);
        }
    }

    /// A borderless panel: the Advanced DHC OS UI's panels sit on the
    /// terminal's background with no outline, so the stages read as one.
    pub(in crate::menu) fn term_panel(&self, out: &mut Vec<Sprite>, r: Rect) {
        self.ui_fill(out, Slot::PanelPlain, r, PANEL());
    }

    /// Marks a focused row already filled: a frame and a `>` at its left,
    /// so the focus is not told by colour alone.
    pub(super) fn term_mark(&self, out: &mut Vec<Sprite>, r: Rect, y: f32, px: f32) {
        // A skinned row draws its own frame.
        if !self.ui_has(Slot::RowFocus) {
            let inner = (r.0 + 1.0, r.1 + 1.0, r.2 - 2.0, r.3 - 2.0);
            self.term_box(out, inner, [0.0; 4], INV());
        }
        self.text(out, r.0 + 4.0, y, px, INV(), ">");
    }

    /// Text clipped to `w` canvas units.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn term_text(
        &self,
        out: &mut Vec<Sprite>,
        x: f32,
        y: f32,
        px: f32,
        c: [f32; 4],
        t: &str,
        w: f32,
    ) {
        let mut s = t.to_string();
        if self.text_width(px, &s) > w {
            // Cut, with an ellipsis so a long name reads as cut.
            while self.text_width(px, &format!("{s}...")) > w && s.pop().is_some() {}
            s = format!("{}...", s.trim_end());
        }
        self.text(out, x, y, px, c, &s);
    }

    pub(in crate::menu) fn draw_terminal(&self, out: &mut Vec<Sprite>) {
        if self.prep_shown() {
            self.draw_prep(out);
            return;
        }
        let Some(v) = &self.term else { return };
        let t = &v.term;
        if self.is_vanilla_missions() {
            match t.screen {
                TScreen::Missions => {
                    self.draw_vanilla_missions_list(out, v);
                    return;
                }
                TScreen::Briefing => {
                    self.draw_vanilla_briefing(out, v);
                    if let Some(ask) = t.unlock_ask() {
                        self.draw_vanilla_unlock_dialog(out, t, ask);
                    }
                    return;
                }
                _ => {}
            }
        }
        self.term_frame(out);
        match t.screen {
            TScreen::Boot => self.draw_term_boot(out, t),
            TScreen::Main => self.draw_term_main(out, t),
            TScreen::Setup => self.draw_term_setup(out, v),
            // The field manual is the specimen database here (the Field
            // Guide); the text manual is for platforms without one.
            TScreen::Manual | TScreen::Specimens => self.draw_term_index(out, v),
            TScreen::Specimen => self.draw_term_file(out, v),
            TScreen::Deploy => self.draw_term_deploy(out, t),
            TScreen::Survival => self.draw_term_survival(out, t),
            TScreen::Missions => self.draw_term_missions(out, v),
            TScreen::Briefing => {
                self.draw_brief(out, v);
                if let Some(ask) = t.unlock_ask() {
                    self.draw_unlock_dialog(out, t, ask);
                }
                // Compact, its own buttons take the status bar's place.
                if self.ui.compact {
                    self.crt_frame.set(true);
                    return;
                }
            }
        }
        let pad = self.pad_used;
        let files = t.specimen_db && t.tab != Tab::Gear;
        let links = t.screen == TScreen::Specimen && !t.links().is_empty();
        // An animal's links are its skins found: picked, the model shows it.
        let skins = links && !t.file_skins().is_empty();
        let hints = match (t.screen, pad) {
            (TScreen::Boot, _) => c2_core::text::tr(c2_core::text::Key::DhcOsAnyKeySkip),
            (TScreen::Main, false) => {
                c2_core::text::tr(c2_core::text::Key::DhcOsEscLogOffUpDownEnter19)
            }
            (TScreen::Main, true) => {
                c2_core::text::tr(c2_core::text::Key::DhcOsBLogOffDPadMoveASelect)
            }
            (TScreen::Survival, false) => {
                c2_core::text::tr(c2_core::text::Key::DhcOsEscBackUpDownEnter13)
            }
            (TScreen::Survival, true) => {
                c2_core::text::tr(c2_core::text::Key::DhcOsBBackDPadMoveASelect)
            }
            (TScreen::Missions, false) => {
                c2_core::text::tr(c2_core::text::Key::DhcOsEscBackLREasyHardUpDownEnter)
            }
            (TScreen::Missions, true) => {
                c2_core::text::tr(c2_core::text::Key::DhcOsBBackLRTabDPadMoveAStart)
            }
            (TScreen::Briefing, false) => {
                c2_core::text::tr(c2_core::text::Key::MissionsBriefHintKeys)
            }
            (TScreen::Briefing, true) => {
                c2_core::text::tr(c2_core::text::Key::MissionsBriefHintPad)
            }
            (TScreen::Setup, false) if files => {
                c2_core::text::tr(c2_core::text::Key::DhcOsEscBackLR14TabsEnterPickVF)
            }
            (TScreen::Setup, false) => {
                c2_core::text::tr(c2_core::text::Key::DhcOsEscBackLR14TabsEnterPickTT)
            }
            (TScreen::Setup, true) if files => {
                c2_core::text::tr(c2_core::text::Key::DhcOsBBackLRTabsAPickXFileYObse)
            }
            (TScreen::Setup, true) => {
                c2_core::text::tr(c2_core::text::Key::DhcOsBBackLRTabsAPickXTimeYObse)
            }
            (TScreen::Manual, false) => {
                c2_core::text::tr(c2_core::text::Key::DhcOsEscBackUpDownOrWheelEnterOpen)
            }
            (TScreen::Manual, true) => {
                c2_core::text::tr(c2_core::text::Key::DhcOsBBackDPadMoveAOpenFile)
            }
            (TScreen::Specimens, false) if t.index_searching() => {
                c2_core::text::tr(c2_core::text::Key::DhcOsTypeToSearchBackspaceEraseEnter)
            }
            (TScreen::Specimens, false) => {
                c2_core::text::tr(c2_core::text::Key::DhcOsEscBackLR13ListsSearchKKind)
            }
            (TScreen::Specimens, true) if self.ui.bar.is_some() => {
                c2_core::text::tr(c2_core::text::Key::DhcOsBDownListDPadLeftRightMoveA)
            }
            (TScreen::Specimens, true) => {
                c2_core::text::tr(c2_core::text::Key::DhcOsBBackLRListsAOpenLtRtPageU)
            }
            (TScreen::Specimen, _) if t.retrieving() => "ANY KEY: SKIP",
            (TScreen::Specimen, false) if t.skin_picker().is_some() => {
                c2_core::text::tr(c2_core::text::Key::DhcOsEscCloseBoxArrowsMoveEnterShow)
            }
            (TScreen::Specimen, true) if t.skin_picker().is_some() => {
                c2_core::text::tr(c2_core::text::Key::DhcOsBCloseBoxDPadMoveAShowSkinX)
            }
            (TScreen::Specimen, false) if !t.file_slots().is_empty() => {
                c2_core::text::tr(c2_core::text::Key::DhcOsEscCloseLRNextFileVViewSkins)
            }
            (TScreen::Specimen, true) if !t.file_slots().is_empty() => {
                c2_core::text::tr(c2_core::text::Key::DhcOsBCloseDPadLRNextFileXViewS)
            }
            (TScreen::Specimen, false) if skins => {
                c2_core::text::tr(c2_core::text::Key::DhcOsEscCloseLRNextFileUpDownSkin)
            }
            (TScreen::Specimen, true) if skins => {
                c2_core::text::tr(c2_core::text::Key::DhcOsBCloseDPadLRNextFileUpDown)
            }
            (TScreen::Specimen, false) if links => {
                c2_core::text::tr(c2_core::text::Key::DhcOsEscCloseLRNextFileUpDownLink)
            }
            (TScreen::Specimen, true) if links => {
                c2_core::text::tr(c2_core::text::Key::DhcOsBCloseDPadLRNextFileUpDown2)
            }
            (TScreen::Specimen, false) => {
                c2_core::text::tr(c2_core::text::Key::DhcOsEscCloseFileLRNextFileUpDown)
            }
            (TScreen::Specimen, true) => {
                c2_core::text::tr(c2_core::text::Key::DhcOsBCloseFileDPadLRNextFileUp)
            }
            (TScreen::Deploy, false) => {
                c2_core::text::tr(c2_core::text::Key::DhcOsAnyKeySkipEscAbort)
            }
            (TScreen::Deploy, true) => c2_core::text::tr(c2_core::text::Key::DhcOsAnyKeySkipBAbort),
        };
        self.term_status(
            out,
            hints,
            &c2_core::text::trf(c2_core::text::Key::DhcOsPointsLeft, &[&t.remaining()]),
        );
        let kb = self.ui.keyboard.as_ref();
        if let Some(kb) = kb.filter(|_| t.screen == TScreen::Specimens) {
            self.draw_keyboard(out, kb, &t.index_filter().query);
        }
    }

    /// The background and the top bar: the corporation, the hunter.
    pub(in crate::menu) fn term_frame(&self, out: &mut Vec<Sprite>) {
        let g = self.geom();
        self.ui_backdrop(out);
        let win = self.window_rect();
        let top = (win.0, win.1, win.2, 34.0 - win.1);
        self.ui_sprite(out, Slot::TopBar, top, 1.0);
        // Over the Advanced UI's stages the compact Back button is at the
        // top left, and the stages' names take the rest of the line.
        if g.compact && self.prep_shown() {
            self.ui_rule(out, g.rule(34.0), LINE());
            return;
        }
        if !self.hub_tabs_cover_corp() {
            self.text(
                out,
                g.l,
                12.0,
                PX,
                HI(),
                c2_core::text::tr(c2_core::text::Key::DhcOsDinohuntCorpDhcOs),
            );
        }
        let who = self
            .me()
            .map(|p| {
                c2_core::text::trf(
                    c2_core::text::Key::DhcOsHunter,
                    &[&p.player_name().to_uppercase()],
                )
            })
            .unwrap_or_else(|| c2_core::text::tr(c2_core::text::Key::DhcOsNotLoggedIn).into());
        let w = self.text_width(SMALL, &who);
        // The Advanced UI's trail of stages may reach this far on a narrow
        // window: it keeps the room, the hunter's name gives way.
        let trail_end = self
            .term
            .as_ref()
            .filter(|_| self.prep_shown())
            .and_then(|v| {
                let (_, _, x, w) = *self.trail(&v.term, &v.prep, g).last()?;
                Some(x + w)
            })
            .or_else(|| self.hub_tabs_end());
        if trail_end.is_none_or(|e| e + 16.0 < g.right() - w) {
            self.text(out, g.right() - w, 14.0, SMALL, LO(), &who);
        } else if self.hub_tabs_end().is_some() {
            // The trophy hub has nothing else on the line below, at the right.
            self.text(out, g.right() - w, 46.0, SMALL, LO(), &who);
        }
        self.ui_rule(out, g.rule(34.0), LINE());
    }

    /// The status bar (key hints left, `right` at the right), then the
    /// CRT layer over everything. Compact: a taller bar with the Back
    /// button.
    /// A button's label: a finger is not told its key.
    pub(super) fn key_label<'a>(&self, label: &'a str) -> &'a str {
        if self.ui.finger {
            without_key(label)
        } else {
            label
        }
    }

    pub(in crate::menu) fn term_status(&self, out: &mut Vec<Sprite>, hints: &str, right: &str) {
        let hints = if self.ui.finger {
            touch_status(hints, self.back_shown())
        } else {
            hints
        };
        let g = self.geom();
        let back = g.compact && self.back_shown();
        // The Advanced UI's stages reach down to the normal bar.
        let bar = g.compact && !self.prep_shown();
        let y = if bar { g.status_y() } else { 568.0 };
        let win = self.window_rect();
        let foot = (win.0, y, win.2, win.1 + win.3 - y);
        self.ui_sprite(out, Slot::FooterBar, foot, 1.0);
        self.ui_rule(out, g.rule(y), LINE());
        let w = self.text_width(SMALL, right);
        let hc = if !g.compact && inside(self.cursor, g.back()) {
            HI()
        } else {
            LO()
        };
        let (x, ty) = if bar {
            (g.l + if back { 148.0 } else { 0.0 }, 561.0)
        } else {
            (g.l, 576.0)
        };
        let room = g.right() - x - w - 16.0;
        if !bar {
            self.term_text(out, x, ty, SMALL, hc, hints, room);
        } else if !self.ui.finger {
            // A finger needs no key hints; others keep those that fit.
            let fit = self.whole_hints(hints, room);
            self.text(out, x, ty, SMALL, hc, &fit);
        }
        self.text(out, g.right() - w, ty, SMALL, MD(), right);
        if back {
            self.term_choice(
                out,
                self.back_rect(),
                c2_core::text::tr(c2_core::text::Key::DhcOsBack),
                false,
                false,
            );
        }
        // The CRT layers go over everything, after the sprites (`crt.rs`).
        self.crt_frame.set(true);
    }

    /// The leading hints of `hints` (told apart by two spaces) that fit
    /// `room`.
    fn whole_hints(&self, hints: &str, room: f32) -> String {
        let mut fit = String::new();
        for hint in hints.split("  ").map(str::trim).filter(|h| !h.is_empty()) {
            let next = if fit.is_empty() {
                hint.to_string()
            } else {
                format!("{fit}  {hint}")
            };
            if self.text_width(SMALL, &next) > room {
                break;
            }
            fit = next;
        }
        fit
    }

    /// Whether the screen shown has somewhere to go back to.
    fn back_shown(&self) -> bool {
        match self.screen {
            Screen::Register => self.player.is_some() && self.ui.keyboard.is_none(),
            Screen::Loading => false,
            Screen::Terminal => self
                .term
                .as_ref()
                .is_some_and(|v| v.term.screen != TScreen::Boot),
            _ => true,
        }
    }

    pub(super) fn draw_term_boot(&self, out: &mut Vec<Sprite>, t: &Terminal) {
        let shown = t.boot_shown();
        let x = self.geom().l + 24.0;
        for (i, l) in t.boot_lines.iter().take(shown).enumerate() {
            let c = if i == 0 { HI() } else { MD() };
            self.text(out, x, 64.0 + i as f32 * 24.0, PX, c, &format!("> {l}"));
        }
        if (t.clock() * 2.0) as i32 % 2 == 0 {
            self.text(out, x, 64.0 + shown as f32 * 24.0, PX, HI(), "_");
        }
    }

    fn draw_term_main(&self, out: &mut Vec<Sprite>, t: &Terminal) {
        let g = self.geom();
        let main_x = g.main_x();
        if !g.compact {
            self.text(
                out,
                main_x,
                76.0,
                PX,
                LO(),
                c2_core::text::tr(c2_core::text::Key::DhcOsMainMenu),
            );
        }
        let items = t.main_items();
        for (i, item) in items.iter().enumerate() {
            let r = g.main_row(i);
            let label = format!("[{}] {}", i + 1, t.main_label(*item));
            let y = self.row_text_y(r, PX, 8.0);
            if i == t.main_row {
                self.ui_fill(out, Slot::RowFocus, r, MD());
                self.term_mark(out, r, y, PX);
                self.text(out, main_x, y, PX, INV(), &label);
            } else {
                self.text(out, main_x, y, PX, MD(), &label);
            }
        }
        // The hunter's file and the corporate rules in force.
        let panel = g.file_panel();
        self.ui_box(out, Slot::Panel, panel, PANEL(), LINE());
        let mut lines: Vec<(String, [f32; 4])> = Vec::new();
        if let Some(p) = self.me() {
            let rank = [
                c2_core::text::tr(c2_core::text::Key::DhcOsBeginner),
                c2_core::text::tr(c2_core::text::Key::DhcOsAdvanced),
                c2_core::text::tr(c2_core::text::Key::DhcOsExpert),
            ]
            .get(p.rank.clamp(0, 2) as usize)
            .copied()
            .unwrap_or("");
            lines.push((
                c2_core::text::trf(
                    c2_core::text::Key::DhcOsHunter2,
                    &[&p.player_name().to_uppercase()],
                ),
                HI(),
            ));
            lines.push((
                c2_core::text::trf(c2_core::text::Key::DhcOsAccountPts, &[&p.score]),
                MD(),
            ));
            lines.push((
                c2_core::text::trf(c2_core::text::Key::DhcOsRank, &[&rank]),
                MD(),
            ));
        }
        lines.push((String::new(), MD()));
        match &t.rules.dhc {
            Some(d) => {
                let islands = d.islands.iter().filter(|i| !i.is_open()).count();
                lines.push((
                    c2_core::text::tr(c2_core::text::Key::DhcOsRulesRecipe).into(),
                    AMBER(),
                ));
                lines.push((
                    c2_core::text::trf(c2_core::text::Key::DhcOsIslandsRestricted, &[&islands]),
                    MD(),
                ));
                lines.push((
                    c2_core::text::trf(c2_core::text::Key::DhcOsLicencePts, &[&d.licence_cost]),
                    MD(),
                ));
            }
            None => lines.push((
                c2_core::text::tr(c2_core::text::Key::DhcOsRulesStandard).into(),
                MD(),
            )),
        }
        let pitch = self.sized(22.0, 28.0);
        for (i, (l, c)) in lines.iter().enumerate() {
            let y = panel.1 + 14.0 + i as f32 * pitch;
            self.text(out, panel.0 + 12.0, y, PX, *c, l);
        }
        let about = match items[t.main_row.min(items.len() - 1)] {
            MainItem::Hunt => {
                c2_core::text::tr(c2_core::text::Key::DhcOsPlanAHuntAreaTargetsArmsAndGe)
            }
            MainItem::HardcoreHunt => {
                c2_core::text::tr(c2_core::text::Key::DhcOsTheSameSetupUnderTheHardcoreRu)
            }
            MainItem::Survival => {
                c2_core::text::tr(c2_core::text::Key::DhcOsSurviveTheWavesOfAnimals)
            }
            MainItem::Multiplayer => {
                c2_core::text::tr(c2_core::text::Key::DhcOsHostOrJoinAMultiplayerHunt)
            }
            MainItem::Missions => {
                c2_core::text::tr(c2_core::text::Key::DhcOsFixedChallengesWithASetLoadout)
            }
            MainItem::Manual if t.specimen_db => {
                c2_core::text::tr(c2_core::text::Key::DhcOsTheSpecimenDatabaseEveryAnimalS)
            }
            MainItem::Manual => {
                c2_core::text::tr(c2_core::text::Key::DhcOsHowPermitsBudgetsAndEarningsWor)
            }
            MainItem::Trophy => c2_core::text::tr(c2_core::text::Key::DhcOsVisitYourTrophyRoom),
            MainItem::Options => {
                c2_core::text::tr(c2_core::text::Key::DhcOsGameVideoAndControlSettings)
            }
            MainItem::Hunters => {
                c2_core::text::tr(c2_core::text::Key::DhcOsSignInAsAnotherHunterRegisterO)
            }
            MainItem::Classic => {
                c2_core::text::tr(c2_core::text::Key::DhcOsTheOriginalMenuUntilTheGameRes)
            }
            MainItem::Quit => c2_core::text::tr(c2_core::text::Key::DhcOsLeaveTheGame),
        };
        let below = panel.1 + panel.3 + 12.0;
        let (px, pitch) = (self.text_size(SMALL), self.sized(16.0, 24.0));
        for (i, l) in wrap(&self.hud, px, panel.2, &[about.to_string()])
            .iter()
            .enumerate()
        {
            self.text(out, panel.0, below + i as f32 * pitch, SMALL, LO(), l);
        }
    }

    /// The survival modes: one row each, as the main menu's.
    fn draw_term_survival(&self, out: &mut Vec<Sprite>, t: &Terminal) {
        let g = self.geom();
        if !g.compact {
            self.text(
                out,
                g.main_x(),
                76.0,
                PX,
                LO(),
                c2_core::text::tr(c2_core::text::Key::DhcOsSurvival),
            );
        }
        for (i, label) in t.survival.iter().enumerate() {
            let r = g.main_row(i);
            let text = format!("[{}] {label}", i + 1);
            let y = self.row_text_y(r, PX, 8.0);
            if i == t.survival_row() {
                self.ui_fill(out, Slot::RowFocus, r, MD());
                self.term_mark(out, r, y, PX);
                self.text(out, g.main_x(), y, PX, INV(), &text);
            } else {
                self.text(out, g.main_x(), y, PX, MD(), &text);
            }
        }
    }

    /// The terminal's deploy log at full progress, standing in for the
    /// loading picture while the hunt loads.
    pub(in crate::menu) fn draw_term_loading(&self, out: &mut Vec<Sprite>) {
        let Some(log) = &self.term_loading else {
            return;
        };
        self.term_frame(out);
        for (i, l) in log.iter().enumerate() {
            self.text(out, 60.0, 120.0 + i as f32 * 28.0, PX, MD(), l);
        }
        let bar = (200.0, 400.0, 400.0, 14.0);
        self.ui_box(out, Slot::BarTrack, bar, PANEL(), LINE());
        self.ui_fill(
            out,
            Slot::BarFill,
            (bar.0 + 2.0, bar.1 + 2.0, bar.2 - 4.0, bar.3 - 4.0),
            HI(),
        );
        self.term_status(out, c2_core::text::tr(c2_core::text::Key::DhcOsLoading), "");
    }

    fn draw_term_deploy(&self, out: &mut Vec<Sprite>, t: &Terminal) {
        let log = t.deploy_log();
        let p = t.deploy_progress();
        let shown = ((p * log.len() as f32).ceil() as usize).clamp(1, log.len());
        for (i, l) in log.iter().take(shown).enumerate() {
            self.text(out, 60.0, 120.0 + i as f32 * 28.0, PX, MD(), l);
        }
        let bar = (200.0, 400.0, 400.0, 14.0);
        self.ui_box(out, Slot::BarTrack, bar, PANEL(), LINE());
        self.ui_fill(
            out,
            Slot::BarFill,
            (bar.0 + 2.0, bar.1 + 2.0, (bar.2 - 4.0) * p, bar.3 - 4.0),
            HI(),
        );
    }

    fn draw_term_setup(&self, out: &mut Vec<Sprite>, v: &TermView) {
        let t = &v.term;
        let g = self.geom();
        let list_r = g.list();
        for (i, tab) in Tab::ALL.iter().enumerate() {
            let r = g.tab(i);
            let label = format!("{} {}", i + 1, tab.title());
            let on = *tab == t.tab;
            let hover = inside(self.cursor, r);
            self.ui_box(
                out,
                tab_slot(on, hover),
                r,
                if on { MD() } else { PANEL() },
                if hover { HI() } else { LINE() },
            );
            let x = r.0 + (r.2 - self.text_width(PX, &label)) / 2.0;
            let y = self.row_text_y(r, PX, 6.0);
            self.text(out, x, y, PX, if on { INV() } else { MD() }, &label);
        }
        if t.hardcore && !g.compact {
            self.text(
                out,
                g.l + 544.0,
                50.0,
                PX,
                AMBER(),
                c2_core::text::tr(c2_core::text::Key::DhcOsHardcoreHunt),
            );
        }
        // The list: [x] name ... price, or why it can't be picked.
        self.ui_box(out, Slot::Panel, list_r, PANEL(), LINE());
        let list = t.cat.list(t.tab);
        // What the area hides takes no row.
        let shown = t.listed(t.tab);
        let focus = t.focused(t.tab);
        for (row, &i) in shown.iter().enumerate() {
            let Some(r) = list_rect(g, v.first[t.tab.index()], row) else {
                continue;
            };
            let it = &list[i];
            let picked = t.picked(t.tab, i);
            let allowed = t.allowed(t.tab, i);
            let afford = t.affordable(t.tab, i);
            let mark = match (t.tab, picked) {
                (Tab::Area, true) => "(*)",
                (Tab::Area, false) => "( )",
                (_, true) => "[x]",
                (_, false) => "[ ]",
            };
            let (text_c, right) = if !allowed {
                (
                    FAINT(),
                    c2_core::text::tr(c2_core::text::Key::DhcOsRestricted).to_string(),
                )
            } else if !afford {
                (FAINT(), it.price.to_string())
            } else if picked {
                (HI(), it.price.to_string())
            } else {
                (MD(), it.price.to_string())
            };
            let (text_c, right_c) = if Some(i) == focus {
                self.ui_fill(out, Slot::RowFocus, r, LO());
                (INV(), INV())
            } else {
                (text_c, if allowed && !afford { RED() } else { text_c })
            };
            let rw = self.text_width(SMALL, &right);
            let y = self.row_text_y(r, SMALL, 4.0);
            if Some(i) == focus {
                self.term_mark(out, r, y, SMALL);
            }
            self.term_text(
                out,
                r.0 + 16.0,
                y,
                SMALL,
                text_c,
                &format!("{mark} {}", it.name),
                r.2 - rw - 34.0,
            );
            self.text(out, r.0 + r.2 - rw - 6.0, y, SMALL, right_c, &right);
        }
        if shown.is_empty() {
            self.text(
                out,
                list_r.0 + 12.0,
                list_r.1 + 12.0,
                SMALL,
                LO(),
                c2_core::text::tr(c2_core::text::Key::DhcOsNothingOnFile),
            );
        }
        if g.compact {
            self.draw_compact_side(out, v, focus);
        } else {
            self.draw_term_detail(out, v, focus);
            self.draw_term_budget(out, t);
        }
    }

    /// The focused item's picture and description, from the menu's files.
    fn draw_term_detail(&self, out: &mut Vec<Sprite>, v: &TermView, focus: Option<usize>) {
        let t = &v.term;
        let detail = self.geom().detail();
        self.ui_box(out, Slot::Panel, detail, PANEL(), LINE());
        let ti = t.tab.index();
        let Some((focus, &ci)) = focus.and_then(|f| Some((f, v.map[ti].get(f)?))) else {
            return;
        };
        let col = &self.columns[ti];
        let (x, w) = (detail.0 + 10.0, detail.2 - 20.0);
        let mut y = detail.1 + 10.0;
        let pic = col.pics.get(ci).copied().flatten();
        y += self.term_picture(out, pic, (x, y, w, 190.0)) + 10.0;
        let it = &t.cat.list(t.tab)[focus];
        let status = item_status(t, focus);
        self.term_text(out, x, y, PX, HI(), &it.name.to_uppercase(), w);
        let price = c2_core::text::trf(c2_core::text::Key::DhcOsPts, &[&it.price]);
        let pw = self.text_width(SMALL, &price);
        self.text(out, x + w - pw, y + 2.0, SMALL, MD(), &price);
        self.text(out, x, y + 20.0, SMALL, status.1, status.0);
        y += 42.0;
        let us = self.me().is_some_and(|s| s.options.sys != 0);
        let texts = if us { &col.texts_us } else { &col.texts };
        let lines = texts.get(ci).map_or(&[][..], |v| &v[..]);
        for l in wrap(&self.hud, SMALL, w, lines) {
            if y > detail.1 + detail.3 - 18.0 {
                break;
            }
            self.text(out, x, y, SMALL, LO(), &l);
            y += 15.0;
        }
    }

    fn draw_term_budget(&self, out: &mut Vec<Sprite>, t: &Terminal) {
        let g = self.geom();
        let (budget, meter) = (g.budget(), g.meter());
        let (time_r, tranq_r, observer_r, deploy_r) =
            (g.time(), g.tranq(), g.observer(), g.deploy());
        self.ui_box(out, Slot::Panel, budget, PANEL(), LINE());
        let (score, spent, left) = (t.score, t.spent(), t.remaining());
        let line = c2_core::text::trf(
            c2_core::text::Key::DhcOsAccountPermitsBalance,
            &[&score, &spent, &left],
        );
        let c = if left < 0 { RED() } else { MD() };
        self.term_text(out, g.l + 12.0, 486.0, PX, c, &line, g.w - 24.0);
        // The budget meter: the share of the account spent.
        self.ui_box(out, Slot::BarTrack, meter, [0.0, 0.0, 0.0, 0.4], LINE());
        let share = if score > 0 {
            (spent as f32 / score as f32).clamp(0.0, 1.0)
        } else if spent > 0 {
            1.0
        } else {
            0.0
        };
        let c = if left < 0 {
            RED()
        } else if share > 0.85 {
            AMBER()
        } else {
            MD()
        };
        let fill = if left < 0 || share > 0.85 {
            Slot::BarFillFull
        } else {
            Slot::BarFill
        };
        // Nothing spent: no sliver of the sprite's ends.
        if share > 0.0 {
            self.ui_fill(
                out,
                fill,
                (
                    meter.0 + 2.0,
                    meter.1 + 2.0,
                    (meter.2 - 4.0) * share,
                    meter.3 - 4.0,
                ),
                c,
            );
        }
        let k = t.earnings();
        let earn = if (k - 1.0).abs() < 1e-4 {
            c2_core::text::tr(c2_core::text::Key::DhcOsEarningsX100).to_string()
        } else {
            c2_core::text::trf(
                c2_core::text::Key::DhcOsEarningsX,
                &[&format_args!("{k:.2}")],
            )
        };
        let ec = if k < 1.0 { AMBER() } else { MD() };
        self.text(out, meter.0 + meter.2 + 12.0, meter.1, SMALL, ec, &earn);
        let time = c2_core::text::trf(c2_core::text::Key::DhcOsTimeT, &[&times()[t.time.min(2)]]);
        let tc = if inside(self.cursor, time_r) {
            HI()
        } else {
            MD()
        };
        self.text(out, time_r.0 + 4.0, time_r.1 + 3.0, SMALL, tc, &time);
        for (r, label, on) in [
            (
                tranq_r,
                c2_core::text::tr(c2_core::text::Key::DhcOsTranq),
                t.tranq,
            ),
            (
                observer_r,
                c2_core::text::tr(c2_core::text::Key::DhcOsObserver),
                t.observer,
            ),
        ] {
            let key = &label[..1];
            let text = c2_core::text::trf(
                c2_core::text::Key::DhcOsText,
                &[
                    &label,
                    &(if on {
                        c2_core::text::tr(c2_core::text::Key::DhcOsOn)
                    } else {
                        c2_core::text::tr(c2_core::text::Key::DhcOsOff)
                    }),
                    &(if key == "T" { "Q" } else { "O" }),
                ],
            );
            let c = if inside(self.cursor, r) {
                HI()
            } else if on {
                AMBER()
            } else {
                MD()
            };
            self.text(out, r.0 + 4.0, r.1 + 3.0, SMALL, c, &text);
        }
        if let Some(n) = t.notice {
            self.text(
                out,
                g.l + 12.0,
                546.0,
                SMALL,
                AMBER(),
                &format!("! {}", n.text()),
            );
        }
        let ready = t.deploy_problem().is_none();
        let hover = inside(self.cursor, deploy_r);
        let (fill, line, tc) = match (ready, hover) {
            (true, true) => (HI(), HI(), INV()),
            (true, false) => (MD(), HI(), INV()),
            (false, _) => (PANEL(), LINE(), FAINT()),
        };
        let look = if ready { hot(hover) } else { Look::Disabled };
        let slot = Button::Primary.slot(look);
        // On a skinned red button the label is written as the other red
        // buttons' are.
        let tc = if ready && self.ui_has(slot) {
            WHITE()
        } else {
            tc
        };
        self.ui_box(out, slot, deploy_r, fill, line);
        let label = self.key_label(c2_core::text::tr(c2_core::text::Key::DhcOsFDeploy));
        let x = deploy_r.0 + (deploy_r.2 - self.text_width(PX, label)) / 2.0;
        self.text(out, x, deploy_r.1 + 20.0, PX, tc, label);
    }
}

/// The status line for a finger: it is the Back button (`Geom::back`), so
/// it says where that goes, not which keys do.
pub(super) fn touch_status(hints: &str, back: bool) -> &'static str {
    if hints.starts_with("ANY KEY") {
        c2_core::text::tr(c2_core::text::Key::DhcOsTapSkip)
    } else if hints.starts_with("CLICK A KEY") {
        c2_core::text::tr(c2_core::text::Key::DhcOsTapAKey)
    } else if hints.is_empty() || !back {
        ""
    } else if hints.contains("] LOG OFF") {
        c2_core::text::tr(c2_core::text::Key::DhcOsLogOff)
    } else if hints.contains("] CLOSE") {
        c2_core::text::tr(c2_core::text::Key::DhcOsClose)
    } else {
        c2_core::text::tr(c2_core::text::Key::DhcOsBack2)
    }
}

/// `label` without the key in brackets before it ("[Y] DELETE").
pub(super) fn without_key(label: &str) -> &str {
    label
        .strip_prefix('[')
        .and_then(|l| l.split_once("] "))
        .map_or(label, |(_, word)| word)
}

/// What the detail panel says of the focused item of the setup's tab.
pub(super) fn item_status(t: &Terminal, focus: usize) -> (&'static str, [f32; 4]) {
    if !t.allowed(t.tab, focus) {
        (
            c2_core::text::tr(c2_core::text::Key::DhcOsRestrictedOnThisIsland),
            AMBER(),
        )
    } else if t.picked(t.tab, focus) {
        (c2_core::text::tr(c2_core::text::Key::DhcOsIssued), HI())
    } else if !t.affordable(t.tab, focus) {
        (
            c2_core::text::tr(c2_core::text::Key::DhcOsInsufficientFunds),
            RED(),
        )
    } else {
        (c2_core::text::tr(c2_core::text::Key::DhcOsAvailable), MD())
    }
}

#[cfg(test)]
mod touch_hint_tests {
    use super::{touch_status, without_key};

    #[test]
    fn a_finger_reads_no_key_names() {
        assert_eq!(touch_status("[ESC] BACK   UP/DOWN  ENTER", true), "< BACK");
        assert_eq!(touch_status("[ESC] LOG OFF   UP/DOWN", true), "< LOG OFF");
        assert_eq!(touch_status("[B] CLOSE FILE   D-PAD", true), "< CLOSE");
        assert_eq!(
            touch_status("ANY KEY: SKIP   [ESC] ABORT", true),
            "TAP: SKIP"
        );
        assert_eq!(touch_status("CLICK A KEY   ENTER", true), "TAP A KEY");
        assert_eq!(touch_status("TYPE A NAME   UP/DOWN", false), "");
        assert_eq!(without_key("[Y] DELETE"), "DELETE");
        assert_eq!(without_key("DELETE"), "DELETE");
    }
}
