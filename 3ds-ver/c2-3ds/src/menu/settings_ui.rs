//! The settings screen: three tabs (Game, Hunt, System), each a short
//! list of widgets laid out in the same two-column flow. The tab strip is
//! tapped, or turned with the D-Pad. A locked setting (the pack's instance
//! rules) is left out and the rest close up.

use c2_core::text::{tr, Key, Lang};
use c2_formats::rules::Lock;

use super::{Look, Menu, BACK, BAR_Y};
use crate::draw2d::{inside, Canvas};
use crate::gpu::Gpu;

/// The tabs, left to right.
pub(super) fn tabs() -> [&'static str; 3] {
    [
        c2_core::text::tr(c2_core::text::Key::SettingsTabGame),
        c2_core::text::tr(c2_core::text::Key::SettingsTabHunt),
        c2_core::text::tr(c2_core::text::Key::SettingsTabSystem),
    ]
}

/// The original's game options (`Options > Game`), 0..=255, kept in the
/// save: bars for aggressiveness, density and sensitivity.
fn game_opts() -> [&'static str; 3] {
    [
        c2_core::text::tr(c2_core::text::Key::SettingsGameAggressive),
        c2_core::text::tr(c2_core::text::Key::SettingsDensity),
        c2_core::text::tr(c2_core::text::Key::SettingsSensitivity),
    ]
}
const BAR_X: f32 = 120.0;
const BAR_W: f32 = 180.0;
const BAR_H: f32 = 18.0;

const TOP: f32 = 36.0;
const PITCH: f32 = 34.0;
const CELL_W: f32 = 140.0;
const CELL_H: f32 = 26.0;
const COL_X: [f32; 2] = [16.0, 164.0];

/// A setting that asks before turning on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SettingAsk {
    Shadows,
    /// Once: it reminds the player to copy the saves first.
    TrophyArchive,
}

/// The question's panel and its buttons.
const ASK_PANEL: [f32; 4] = [20.0, 56.0, 280.0, 140.0];
const ASK_YES: [f32; 4] = [40.0, 154.0, 108.0, 30.0];
const ASK_NO: [f32; 4] = [172.0, 154.0, 108.0, 30.0];

/// A tab's rectangle.
fn tab_rect(i: usize) -> [f32; 4] {
    [8.0 + 104.0 * i as f32, 4.0, 100.0, 24.0]
}

/// The language after `lang`, round [`Lang::ALL`].
fn next_lang(lang: Lang) -> Lang {
    let i = Lang::ALL.iter().position(|&l| l == lang).unwrap_or(0);
    Lang::ALL[(i + 1) % Lang::ALL.len()]
}

/// The most 8x8 characters in a line of a note.
const NOTE_CHARS: usize = 38;
/// And in a line of a question's panel.
const ASK_CHARS: usize = 34;

/// `text` broken between words into lines of at most `max` characters (a
/// longer word has a line of its own).
pub(super) fn wrap(text: &str, max: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(l) if l.chars().count() + 1 + word.chars().count() <= max => {
                l.push(' ');
                l.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    lines
}

#[derive(Clone, Copy, PartialEq)]
enum Tog {
    Blood,
    DeathAnim,
    MapStyle,
    Teleport,
    Hints,
    Dhc,
    AllHuntable,
    SecretRadar,
    Test,
    MultiAmmo,
    FreeObserver,
    Shadows,
    TrophyArchive,
}

impl Tog {
    /// The instance rule that fixes this setting, if any.
    fn lock(self) -> Option<Lock> {
        match self {
            Tog::MapStyle => Some(Lock::MobileRadar),
            Tog::Teleport => Some(Lock::Teleport),
            Tog::AllHuntable => Some(Lock::AllHuntable),
            Tog::MultiAmmo => Some(Lock::MultiAmmo),
            Tog::FreeObserver => Some(Lock::AdvancedObserver),
            Tog::SecretRadar => Some(Lock::SecretRadar),
            Tog::Blood => Some(Lock::Blood),
            Tog::DeathAnim => Some(Lock::DeathAnimation),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Tog::Blood => c2_core::text::tr(c2_core::text::Key::SettingsBlood),
            Tog::DeathAnim => c2_core::text::tr(c2_core::text::Key::SettingsToggleDeathAnim),
            Tog::MapStyle => c2_core::text::tr(c2_core::text::Key::SettingsToggleMobileMap),
            Tog::Teleport => c2_core::text::tr(c2_core::text::Key::SettingsToggleTeleport),
            Tog::Hints => c2_core::text::tr(c2_core::text::Key::SettingsToggleHints),
            Tog::Dhc => c2_core::text::tr(c2_core::text::Key::SettingsToggleDhcTerminal),
            Tog::AllHuntable => c2_core::text::tr(c2_core::text::Key::SettingsToggleAllDinos),
            Tog::SecretRadar => c2_core::text::tr(c2_core::text::Key::SettingsToggleSecretRadar),
            Tog::Test => c2_core::text::tr(c2_core::text::Key::SettingsToggleTestPoints),
            Tog::MultiAmmo => c2_core::text::tr(c2_core::text::Key::SettingsMultiAmmo),
            Tog::FreeObserver => c2_core::text::tr(c2_core::text::Key::SettingsToggleAdvObserver),
            Tog::Shadows => c2_core::text::tr(c2_core::text::Key::SettingsShadows),
            Tog::TrophyArchive => c2_core::text::tr(c2_core::text::Key::SettingsTrophyArchive),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Item {
    /// A game option bar (index in [`game_opts`]), a full row.
    Bar(usize),
    Crouch,
    Gyro,
    /// The DHC OS colour theme.
    Theme,
    Toggle(Tog),
    Clear,
    /// The language of the game's text (from the next start), a full row
    /// with a note under it.
    Language,
}

/// What each tab holds, in order.
fn tab_items(tab: usize) -> Vec<Item> {
    use Item::*;
    use Tog::*;
    match tab {
        0 => vec![
            Bar(0),
            Bar(1),
            Bar(2),
            Crouch,
            Gyro,
            Toggle(Blood),
            Toggle(DeathAnim),
        ],
        1 => vec![
            Toggle(MapStyle),
            Toggle(Teleport),
            Toggle(MultiAmmo),
            Toggle(FreeObserver),
            Toggle(Hints),
            Toggle(AllHuntable),
            Toggle(SecretRadar),
        ],
        _ => vec![
            Toggle(Dhc),
            Theme,
            Toggle(Shadows),
            Toggle(TrophyArchive),
            Toggle(Test),
            Clear,
            Language,
        ],
    }
}

/// The tab's widgets with their rectangles (a bar's is the bar itself).
fn layout(tab: usize) -> Vec<(Item, [f32; 4])> {
    let (mut y, mut col) = (TOP, 0);
    let mut out = Vec::new();
    for it in tab_items(tab) {
        if matches!(it, Item::Toggle(t) if t.lock().is_some_and(crate::instance_rules::locked)) {
            continue;
        }
        if let Item::Bar(_) = it {
            if col != 0 {
                (col, y) = (0, y + PITCH);
            }
            out.push((it, [BAR_X, y + 3.0, BAR_W, BAR_H]));
            y += PITCH;
        } else if matches!(it, Item::Toggle(Tog::SecretRadar) | Item::Language) {
            // Their text is too long for half a row.
            if col != 0 {
                (col, y) = (0, y + PITCH);
            }
            out.push((it, [COL_X[0], y, COL_X[1] + CELL_W - COL_X[0], CELL_H]));
            y += PITCH;
        } else {
            out.push((it, [COL_X[col], y, CELL_W, CELL_H]));
            col += 1;
            if col == 2 {
                (col, y) = (0, y + PITCH);
            }
        }
    }
    out
}

impl Menu {
    /// A tap at (x, y) on the settings screen.
    pub(super) fn settings_tap(&mut self, x: f32, y: f32) {
        if self.setting_ask.is_some() {
            if inside(ASK_YES, x, y) {
                self.answer_setting(true);
            } else if inside(ASK_NO, x, y) {
                self.answer_setting(false);
            }
            return;
        }
        if let Some(t) = (0..tabs().len()).find(|&t| inside(tab_rect(t), x, y)) {
            self.settings_tab = t;
            self.clear_armed = false;
            return;
        }
        let Some((item, r)) = layout(self.settings_tab)
            .into_iter()
            .find(|&(_, r)| inside(r, x, y))
        else {
            self.clear_armed = false;
            return;
        };
        if item != Item::Clear {
            self.clear_armed = false;
        }
        match item {
            Item::Bar(i) => {
                let v = ((x - r[0]) / r[2] * 255.0).round().clamp(0.0, 255.0) as i32;
                let o = &mut self.save.options;
                match i {
                    0 => o.agres = v,
                    1 => o.dens = v,
                    _ => o.sens = v,
                }
            }
            Item::Clear => {
                if self.clear_armed {
                    let n = c2_core::profile::clear_unlocked(&mut self.save);
                    self.message = Some(if crate::save::store(&self.save) {
                        format!("{n} trophies removed")
                    } else {
                        format!("{n} trophies removed, not saved yet")
                    });
                }
                self.clear_armed = !self.clear_armed;
            }
            Item::Crouch => self.settings.crouch_key = self.settings.crouch_key.next(),
            Item::Gyro => {
                self.settings.gyro_pct = crate::settings::next_gyro(self.settings.gyro_pct);
                self.focus =
                    Some(c2_core::text::tr(c2_core::text::Key::SettingsFocusStealthCrouch).into());
            }
            Item::Theme => {
                let s = &mut self.settings;
                s.dhc_theme = c2_core::dhc::theme::next(s.dhc_theme);
                crate::dhc_look::set_theme(s.dhc_theme);
            }
            Item::Toggle(t) => self.toggle_setting(t),
            Item::Language => self.settings.lang = next_lang(self.settings.lang),
        }
    }

    /// The question's answer: Yes turns the setting on, No leaves it off.
    pub(super) fn answer_setting(&mut self, yes: bool) {
        let s = &mut self.settings;
        let (on, off) = match self.setting_ask.take() {
            Some(SettingAsk::Shadows) => {
                s.shadows = yes;
                (Key::SettingsFocusShadowsOn, Key::SettingsFocusShadowsOff)
            }
            Some(SettingAsk::TrophyArchive) => {
                s.multi_trophy_room = yes;
                s.trophy_archive_told |= yes;
                (
                    Key::SettingsFocusTrophyArchiveOn,
                    Key::SettingsFocusTrophyArchiveOff,
                )
            }
            None => return,
        };
        self.focus = Some(tr(if yes { on } else { off }).into());
    }

    /// The question over the settings (bottom screen).
    fn draw_setting_ask(&self, ask: SettingAsk, c: &mut Canvas, gpu: &mut Gpu, look: &Look) {
        c.rect([0.0, 0.0, 320.0, 240.0], look.bg);
        c.rect(ASK_PANEL, look.panel);
        c.rect(ASK_YES, look.on);
        c.rect(ASK_NO, look.panel);
        c.flush(gpu);
        let mid = ASK_PANEL[0] + ASK_PANEL[2] / 2.0;
        let (title, body) = match ask {
            SettingAsk::Shadows => (
                Key::SettingsShadowsAskTitle,
                vec![
                    tr(Key::SettingsShadowsAskWarn1).to_string(),
                    tr(Key::SettingsShadowsAskWarn2).to_string(),
                ],
            ),
            SettingAsk::TrophyArchive => (
                Key::TrophyArchiveConsoleAskTitle,
                wrap(tr(Key::TrophyArchiveConsoleAskBody), ASK_CHARS),
            ),
        };
        c.text_c(gpu, mid, 66.0, 1.0, look.title, tr(title));
        let top = 84.0;
        for (i, line) in body.iter().take(4).enumerate() {
            let y = top + 13.0 * i as f32;
            c.text_c(gpu, mid, y, 1.0, look.value, line);
        }
        c.text_c(
            gpu,
            mid,
            140.0,
            1.0,
            look.label,
            tr(Key::SettingsShadowsAskContinue),
        );
        for (r, t) in [
            (ASK_YES, tr(Key::SettingsAskYes)),
            (ASK_NO, tr(Key::SettingsAskNo)),
        ] {
            c.text_c(gpu, r[0] + r[2] / 2.0, r[1] + 9.0, 1.0, look.value, t);
        }
    }

    fn toggle_setting(&mut self, t: Tog) {
        let s = &mut self.settings;
        let note = |on: bool, a: &str, b: &str| Some(if on { a } else { b }.to_string());
        match t {
            Tog::Blood => s.blood = !s.blood,
            Tog::DeathAnim => s.death_anim = !s.death_anim,
            Tog::MapStyle => s.map_mobile = !s.map_mobile,
            Tog::Teleport => {
                s.teleport = !s.teleport;
                self.focus =
                    Some(c2_core::text::tr(c2_core::text::Key::SettingsFocusTeleport).into());
            }
            Tog::Hints => s.hints = !s.hints,
            Tog::Dhc => {
                s.dhc_terminal = !s.dhc_terminal;
                self.focus = note(
                    s.dhc_terminal,
                    c2_core::text::tr(c2_core::text::Key::SettingsFocusDhcTerminal),
                    c2_core::text::tr(c2_core::text::Key::SettingsFocusDhcHexagon),
                );
            }
            Tog::MultiAmmo => {
                s.multi_ammo = !s.multi_ammo;
                self.focus = Some(c2_core::text::tr(c2_core::text::Key::SettingsFocusTranq).into());
            }
            Tog::FreeObserver => {
                s.free_observer = !s.free_observer;
                self.focus =
                    Some(c2_core::text::tr(c2_core::text::Key::SettingsFocusObserve).into());
            }
            // Turning shadows on asks first (`answer_setting`).
            Tog::Shadows if !s.shadows => self.setting_ask = Some(SettingAsk::Shadows),
            Tog::Shadows => {
                s.shadows = false;
                self.focus =
                    Some(c2_core::text::tr(c2_core::text::Key::SettingsFocusShadowsOff).into());
            }
            Tog::Test => {
                s.test_points = !s.test_points;
                self.focus = note(
                    s.test_points,
                    c2_core::text::tr(c2_core::text::Key::SettingsFocusTestPoints),
                    c2_core::text::tr(c2_core::text::Key::SettingsFocusPoints),
                );
            }
            Tog::SecretRadar => {
                s.secret_radar = !s.secret_radar;
                self.focus = note(
                    s.secret_radar,
                    c2_core::text::tr(c2_core::text::Key::SettingsFocusSecretRadar),
                    c2_core::text::tr(c2_core::text::Key::SettingsFocusRadarOriginal),
                );
            }
            Tog::AllHuntable => {
                s.all_huntable = !s.all_huntable;
                self.focus = note(
                    s.all_huntable,
                    c2_core::text::tr(c2_core::text::Key::SettingsFocusAllDinos),
                    c2_core::text::tr(c2_core::text::Key::SettingsFocusAllDinosMaps),
                );
            }
            Tog::TrophyArchive if !s.multi_trophy_room && !s.trophy_archive_told => {
                self.setting_ask = Some(SettingAsk::TrophyArchive);
            }
            Tog::TrophyArchive => {
                s.multi_trophy_room = !s.multi_trophy_room;
                self.focus = note(
                    s.multi_trophy_room,
                    c2_core::text::tr(c2_core::text::Key::SettingsFocusTrophyArchiveOn),
                    c2_core::text::tr(c2_core::text::Key::SettingsFocusTrophyArchiveOff),
                );
            }
        }
    }

    fn setting_on(&self, t: Tog) -> bool {
        let s = &self.settings;
        match t {
            Tog::Blood => s.blood,
            Tog::DeathAnim => s.death_anim,
            Tog::MapStyle => s.map_mobile,
            Tog::Teleport => s.teleport,
            Tog::Hints => s.hints,
            Tog::Dhc => s.dhc_terminal,
            Tog::AllHuntable => s.all_huntable,
            Tog::SecretRadar => s.secret_radar,
            Tog::Test => s.test_points,
            Tog::MultiAmmo => s.multi_ammo,
            Tog::FreeObserver => s.free_observer,
            Tog::Shadows => s.shadows,
            Tog::TrophyArchive => s.multi_trophy_room,
        }
    }

    /// The settings screen (bottom).
    pub(super) fn draw_settings(&self, c: &mut Canvas, gpu: &mut Gpu, look: &Look) {
        if let Some(ask) = self.setting_ask {
            self.draw_setting_ask(ask, c, gpu, look);
            return;
        }
        let tab = self.settings_tab;
        let items = layout(tab);
        let o = self.save.options;
        let values = [o.agres, o.dens, o.sens];
        c.rect(BACK, look.panel);
        for i in 0..tabs().len() {
            c.rect(tab_rect(i), if i == tab { look.on } else { look.panel });
        }
        for &(it, r) in &items {
            match it {
                Item::Bar(i) => {
                    c.rect(r, look.panel);
                    let f = values[i].clamp(0, 255) as f32 / 255.0;
                    c.rect([r[0], r[1], r[2] * f.max(0.02), r[3]], look.on);
                }
                Item::Toggle(t) => {
                    c.rect(
                        r,
                        if self.setting_on(t) {
                            look.on
                        } else {
                            look.panel
                        },
                    );
                }
                Item::Clear => c.rect(
                    r,
                    if self.clear_armed {
                        [140, 60, 30, 255]
                    } else {
                        look.panel
                    },
                ),
                _ => c.rect(r, look.panel),
            }
        }
        c.flush(gpu);
        for (i, name) in tabs().iter().enumerate() {
            let r = tab_rect(i);
            c.text_c(gpu, r[0] + r[2] / 2.0, r[1] + 8.0, 1.0, look.value, name);
        }
        let unlocked = self
            .save
            .bodies
            .iter()
            .filter(|b| b.ctype != 0 && !b.locked())
            .count();
        for &(it, r) in &items {
            let (cx, cy) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0 - 4.0);
            match it {
                Item::Bar(i) => {
                    c.text(gpu, 16.0, r[1] + 5.0, 1.0, look.label, game_opts()[i]);
                    let pct = format!("{}%", values[i].clamp(0, 255) * 100 / 255);
                    c.text_c(gpu, cx, r[1] + 5.0, 1.0, look.value, &pct);
                }
                Item::Crouch => {
                    let t = c2_core::text::trf(
                        c2_core::text::Key::SettingsCrouchValue,
                        &[&self.settings.crouch_key.name()],
                    );
                    c.text_c(gpu, cx, cy, 1.0, look.value, &t);
                }
                Item::Gyro => {
                    let t = c2_core::text::trf(
                        c2_core::text::Key::SettingsGyroValue,
                        &[&self.settings.gyro_pct],
                    );
                    c.text_c(gpu, cx, cy, 1.0, look.value, &t);
                }
                Item::Theme => {
                    let name = c2_core::dhc::theme::names()
                        [c2_core::dhc::theme::clamp(self.settings.dhc_theme)];
                    c.text_c(
                        gpu,
                        cx,
                        cy,
                        1.0,
                        look.value,
                        &c2_core::text::trf(c2_core::text::Key::SettingsColourValue, &[&name]),
                    );
                }
                Item::Toggle(t) => {
                    let on = if self.setting_on(t) {
                        c2_core::text::tr(c2_core::text::Key::SettingsValueOn)
                    } else {
                        c2_core::text::tr(c2_core::text::Key::SettingsValueOff)
                    };
                    c.text_c(gpu, cx, cy, 1.0, look.value, &format!("{}: {on}", t.name()));
                }
                Item::Clear => {
                    let t = if self.clear_armed {
                        c2_core::text::trf(c2_core::text::Key::SettingsClearAgain, &[&unlocked])
                    } else {
                        c2_core::text::tr(c2_core::text::Key::SettingsClearTrophies).into()
                    };
                    c.text_c(gpu, cx, cy, 1.0, look.value, &t);
                }
                Item::Language => {
                    let label = c2_core::text::tr(c2_core::text::Key::SettingsLanguage);
                    let t = format!("{label}: {}", self.settings.lang.name());
                    c.text_c(gpu, cx, cy, 1.0, look.value, &t);
                    let note = c2_core::text::tr(c2_core::text::Key::SettingsLanguageRestart);
                    for (i, line) in wrap(note, NOTE_CHARS).iter().enumerate() {
                        let y = r[1] + r[3] + 6.0 + 12.0 * i as f32;
                        c.text_c(gpu, cx, y, 1.0, look.label, line);
                    }
                }
            }
        }
        c.text_c(
            gpu,
            BACK[0] + BACK[2] / 2.0,
            BAR_Y + 8.0,
            1.0,
            look.value,
            c2_core::text::tr(c2_core::text::Key::CommonBack2),
        );
        c.text_c(
            gpu,
            190.0,
            BAR_Y + 8.0,
            1.0,
            look.label,
            c2_core::text::tr(c2_core::text::Key::SettingsDpadTabs),
        );
    }

    /// What the tab's settings do (top).
    pub(super) fn draw_settings_top(&self, c: &mut Canvas, gpu: &mut Gpu, look: &Look) {
        let lines: &[(&str, bool)] = match self.settings_tab {
            0 => &[
                (c2_core::text::tr(c2_core::text::Key::SettingsTabGame), true),
                (
                    c2_core::text::tr(c2_core::text::Key::SettingsHelpGameOpts),
                    true,
                ),
                (
                    c2_core::text::tr(c2_core::text::Key::SettingsHelpGameOptsMore),
                    false,
                ),
                ("", false),
                (
                    c2_core::text::tr(c2_core::text::Key::SettingsHelpCrouch),
                    true,
                ),
                (
                    c2_core::text::tr(c2_core::text::Key::SettingsHelpCrouchMore),
                    false,
                ),
                (
                    c2_core::text::tr(c2_core::text::Key::SettingsHelpGyro),
                    true,
                ),
                (
                    c2_core::text::tr(c2_core::text::Key::SettingsHelpGyroMore),
                    false,
                ),
                ("", false),
                (
                    c2_core::text::tr(c2_core::text::Key::SettingsHelpBlood),
                    true,
                ),
                (
                    c2_core::text::tr(c2_core::text::Key::SettingsHelpBloodMore),
                    false,
                ),
                (
                    c2_core::text::tr(c2_core::text::Key::SettingsHelpBloodMore2),
                    false,
                ),
            ],
            1 => &[
                (c2_core::text::tr(c2_core::text::Key::SettingsTabHunt), true),
                (
                    c2_core::text::tr(c2_core::text::Key::SettingsHelpMobileMap),
                    true,
                ),
                (
                    c2_core::text::tr(c2_core::text::Key::SettingsHelpTeleport),
                    true,
                ),
                (
                    c2_core::text::tr(c2_core::text::Key::SettingsHelpMultiAmmo),
                    true,
                ),
                (
                    c2_core::text::tr(c2_core::text::Key::SettingsHelpAdvObserver),
                    true,
                ),
                (
                    c2_core::text::tr(c2_core::text::Key::SettingsHelpHints),
                    true,
                ),
                (
                    c2_core::text::tr(c2_core::text::Key::SettingsHelpAllDinos),
                    true,
                ),
                ("", false),
                (
                    c2_core::text::tr(c2_core::text::Key::SettingsHelpRunSpeed),
                    false,
                ),
                (
                    c2_core::text::tr(c2_core::text::Key::SettingsHelpStealth),
                    false,
                ),
                (
                    c2_core::text::tr(c2_core::text::Key::SettingsHelpHuntPage),
                    false,
                ),
            ],
            _ => &[
                (
                    c2_core::text::tr(c2_core::text::Key::SettingsTabSystem),
                    true,
                ),
                (c2_core::text::tr(c2_core::text::Key::SettingsHelpDhc), true),
                (
                    c2_core::text::tr(c2_core::text::Key::SettingsHelpDhcMore),
                    false,
                ),
                (
                    c2_core::text::tr(c2_core::text::Key::SettingsHelpShadows),
                    true,
                ),
                (
                    c2_core::text::tr(c2_core::text::Key::SettingsHelpShadowsMore),
                    false,
                ),
                (
                    c2_core::text::tr(c2_core::text::Key::SettingsHelpTrophyArchive),
                    true,
                ),
                (
                    c2_core::text::tr(c2_core::text::Key::SettingsHelpTrophyArchiveMore),
                    false,
                ),
                (
                    c2_core::text::tr(c2_core::text::Key::SettingsHelpTestPoints),
                    true,
                ),
                (
                    c2_core::text::tr(c2_core::text::Key::SettingsHelpTestPointsMore),
                    false,
                ),
                (
                    c2_core::text::tr(c2_core::text::Key::SettingsHelpClearTrophies),
                    true,
                ),
                (
                    c2_core::text::tr(c2_core::text::Key::SettingsHelpClearTrophiesMore),
                    false,
                ),
            ],
        };
        for (i, &(l, head)) in lines.iter().enumerate() {
            let col = match (i, head) {
                (0, _) => look.title,
                (_, true) => look.label,
                _ => look.value,
            };
            c.text(gpu, 12.0, 14.0 + 14.0 * i as f32, 1.0, col, l);
        }
    }
}
