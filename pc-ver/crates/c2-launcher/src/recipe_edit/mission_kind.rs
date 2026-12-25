//! The mission kind editor, shared by the PC form ([`super::missions`]) and
//! the phone form ([`super::missions_touch`]): the kind, its settings, the
//! cells the mission pins (the start, dinosaurs, the extraction zone, a
//! boss, the guarded area and the spawn), the wildlife roster and ambients,
//! and the weapon limits.
//!
//! Both forms draw these blocks in one order, so a mission reads from its
//! start to its win: the type, the start, the dinosaurs, the roster and
//! ambients, the weapons, and last the win. Each block draws its own
//! controls and writes the mission only when a control changes. Lists are
//! picked through the form's own control ([`Pick`]).

use c2_core::text::{tr, trf, Key};
use c2_formats::map::MAP_SIZE;
use c2_formats::mission as fmt;
use c2_mods::mission::kind::{
    Boss, Defend, Dino, Horde, Kind, Pool, Roster, Shape, Trophy, WeaponLimit, Zone,
};
use c2_mods::mission::Mission;
use eframe::egui::{self, RichText};

use super::rules::with_missing;
use crate::app::phone_size;
use crate::theme;

/// Picks names into a list: the form's control. Takes the salt that keeps
/// its widgets apart, the list, the names offered and the text of an empty
/// list, and returns whether the list changed.
pub(super) type Pick<'a> =
    dyn FnMut(&mut egui::Ui, String, &mut Vec<String>, &[String], &str) -> bool + 'a;

/// What the forms offer a mission: the animals its area leaves, the ids of
/// its entry and exit points, and the game's weapons.
pub(super) struct Lists<'a> {
    pub animals: &'a [String],
    pub weapons: &'a [String],
    pub entries: &'a [String],
    pub exits: &'a [String],
}

/// The middle of the map, the default of a new cell.
pub(super) const CENTRE: [i32; 2] = [MAP_SIZE as i32 / 2, MAP_SIZE as i32 / 2];
/// A horde's or defend's wave interval when none is set, seconds.
const WAVE_DEFAULT_S: u32 = 30;
/// A new kill count of a kill-count horde.
const KILLS_DEFAULT: u32 = 10;
/// A new guarded area's radius, cells.
pub(super) const GUARD_DEFAULT: u32 = 30;
/// A new spawn spot's radius, cells.
pub(super) const SPAWN_DEFAULT: u32 = 10;
/// A new extraction zone's radius, cells (the format's default).
pub(super) const ZONE_DEFAULT: u32 = 6;
/// A new weapon limit's rounds.
const AMMO_DEFAULT: u32 = 10;
/// The warning beside a defend's guarded area, as the 2026-12-24 decision words it.
pub(super) const DEFEND_WARNING: &str =
    "Mode specifically designed for maps with actual buildings, \
     otherwise you'll be defending trees\u{2014}make sure to draw the area on the map view of the \
     area you are guarding!";

// ---- data ------------------------------------------------------------------

/// The kind the mission is.
pub(super) fn kind_of(m: &Mission) -> Kind {
    Kind::parse(&m.kind).unwrap_or(Kind::Trophy)
}

/// Makes `kind` the mission's kind. Its table is kept, or started empty;
/// the other kinds' tables are dropped, since the check ignores them.
pub(super) fn set_kind(m: &mut Mission, kind: Kind) {
    m.kind = match kind {
        Kind::Trophy => String::new(),
        Kind::Horde => "horde".into(),
        Kind::Extract => "extract".into(),
        Kind::Defend => "defend".into(),
    };
    m.trophy = (kind == Kind::Trophy).then(|| m.trophy.take()).flatten();
    m.horde = (kind == Kind::Horde).then(|| m.horde.take().unwrap_or_default());
    m.extract = (kind == Kind::Extract).then(|| m.extract.take().unwrap_or_default());
    m.defend = (kind == Kind::Defend).then(|| m.defend.take().unwrap_or_default());
}

/// Which animals the roster allows on the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RosterMode {
    /// Every animal the mission lists.
    Full,
    /// Only the listed animals (a whitelist).
    Only,
    /// Every animal but the listed ones (a blacklist).
    Except,
}

/// The mode the roster's data shows. A whitelist with no names reads as
/// "all but these", with none listed, which is the full roster.
pub(super) fn roster_mode(m: &Mission) -> RosterMode {
    match &m.roster {
        None => RosterMode::Full,
        Some(r) if !r.whitelist.is_empty() => RosterMode::Only,
        Some(_) => RosterMode::Except,
    }
}

/// Sets the roster's mode. Switching to "only these" starts from the first
/// animal the mission lists, so the mode still reads as set.
pub(super) fn set_roster_mode(m: &mut Mission, mode: RosterMode, animals: &[String]) {
    let (white, black) = m
        .roster
        .take()
        .map(|r| (r.whitelist, r.blacklist))
        .unwrap_or_default();
    m.roster = match mode {
        RosterMode::Full => None,
        RosterMode::Only => Some(Roster {
            whitelist: if white.is_empty() {
                animals.first().cloned().into_iter().collect()
            } else {
                white
            },
            blacklist: Vec::new(),
        }),
        RosterMode::Except => Some(Roster {
            whitelist: Vec::new(),
            blacklist: black,
        }),
    };
}

/// The names the roster's current mode lists.
fn roster_names(m: &mut Mission, mode: RosterMode) -> Option<&mut Vec<String>> {
    let r = m.roster.as_mut()?;
    match mode {
        RosterMode::Only => Some(&mut r.whitelist),
        RosterMode::Except => Some(&mut r.blacklist),
        RosterMode::Full => None,
    }
}

/// The weapon limit for `name`, if the mission has one.
fn limit_index(m: &Mission, name: &str) -> Option<usize> {
    m.weapon_limits
        .iter()
        .position(|l| l.name.trim().eq_ignore_ascii_case(name.trim()))
}

/// Drops the weapon limits of weapons the mission no longer carries.
pub(super) fn prune_limits(m: &mut Mission) {
    let carried = m.weapons.clone();
    m.weapon_limits.retain(|l| {
        carried
            .iter()
            .any(|w| w.trim().eq_ignore_ascii_case(l.name.trim()))
    });
}

/// The health of a boss, as the editor offers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Health {
    Normal,
    OneShot,
    Invincible,
    Percent,
}

pub(super) fn health_of(b: &Boss) -> Health {
    match b.health.as_deref().map(|h| h.trim().to_ascii_lowercase()) {
        Some(h) if h == "one-shot" => Health::OneShot,
        Some(h) if h == "invincible" => Health::Invincible,
        _ if b.health_pct.is_some() => Health::Percent,
        _ => Health::Normal,
    }
}

/// Sets a boss's health: a percent keeps its value, or starts at 100.
pub(super) fn set_health(b: &mut Boss, h: Health) {
    let pct = b.health_pct.unwrap_or(100);
    (b.health, b.health_pct) = match h {
        Health::Normal => (None, None),
        Health::OneShot => (Some("one-shot".into()), None),
        Health::Invincible => (Some("invincible".into()), None),
        Health::Percent => (None, Some(pct)),
    };
}

/// The kills' finish of a horde, as its radio shows it: `None` is the clock.
fn horde_finish_is(h: &Horde, word: &str) -> bool {
    h.finish
        .as_deref()
        .is_some_and(|f| f.trim().eq_ignore_ascii_case(word))
}

// ---- widgets ---------------------------------------------------------------

fn title(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).color(theme::text()));
}

/// A cell's x and z, typed or dragged. True when either changed.
fn cell_widgets(ui: &mut egui::Ui, c: &mut [i32; 2]) -> bool {
    let max = MAP_SIZE as i32 - 1;
    let x = ui.add(egui::DragValue::new(&mut c[0]).range(0..=max).prefix("x "));
    let z = ui.add(egui::DragValue::new(&mut c[1]).range(0..=max).prefix("z "));
    x.changed() || z.changed()
}

/// A new extraction zone at `at`, with the default radius and no hold.
pub(super) fn new_zone(at: [i32; 2]) -> Zone {
    Zone {
        at: Some(at),
        radius: Some(ZONE_DEFAULT),
        hold: None,
    }
}

/// A new boss of the area's first animal, with no cell yet.
pub(super) fn new_boss(animals: &[String]) -> Boss {
    Boss {
        species: animals.first().cloned().unwrap_or_default(),
        ..Boss::default()
    }
}

/// A new circle at `at` of `radius` cells.
pub(super) fn new_circle(at: [i32; 2], radius: u32) -> Shape {
    Shape {
        shape: "circle".into(),
        at: Some(at),
        radius: Some(radius),
        points: Vec::new(),
    }
}

/// An optional cell: drawn from the centre when unset, and set on a change.
pub(super) fn cell_edit(ui: &mut egui::Ui, at: &mut Option<[i32; 2]>) {
    let mut c = at.unwrap_or(CENTRE);
    if cell_widgets(ui, &mut c) {
        *at = Some(c);
    }
}

/// A combo box over `all` for one name; true when it changed.
pub(super) fn species_combo(
    ui: &mut egui::Ui,
    salt: impl std::hash::Hash + std::fmt::Debug,
    value: &mut String,
    all: &[String],
    none: &str,
) -> bool {
    let before = value.clone();
    let shown = if value.is_empty() {
        none.to_string()
    } else {
        value.clone()
    };
    let offered = with_missing(all, std::slice::from_ref(&before));
    egui::ComboBox::from_id_salt(salt)
        .selected_text(shown)
        .show_ui(ui, |ui| {
            for (n, here) in offered {
                let text = if here {
                    n.clone()
                } else {
                    trf(Key::MissionEditorNotInThisGame, &[&n])
                };
                ui.selectable_value(value, n, text);
            }
        });
    *value != before
}

/// A whole number of `lo..=hi` with a unit after it; true when it changed.
fn number(ui: &mut egui::Ui, value: &mut u32, (lo, hi): (u32, u32), unit: &str) -> bool {
    ui.add(egui::DragValue::new(value).range(lo..=hi).suffix(unit))
        .changed()
}

// ---- blocks ----------------------------------------------------------------

/// The mission's kind: the four radio buttons.
pub(super) fn type_ui(ui: &mut egui::Ui, m: &mut Mission) {
    title(ui, tr(Key::MissionEditorHeadingType));
    phone_size(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            let now = kind_of(m);
            for (kind, text) in [
                (Kind::Trophy, tr(Key::MissionEditorKindTrophy)),
                (Kind::Horde, tr(Key::MissionEditorKindHorde)),
                (Kind::Extract, tr(Key::MissionEditorKindExtract)),
                (Kind::Defend, tr(Key::MissionEditorKindDefend)),
            ] {
                if ui.radio(now == kind, text).clicked() && now != kind {
                    set_kind(m, kind);
                }
            }
        });
    });
}

/// The start: an entry point, or a cell typed in (which closes the picker).
pub(super) fn start_ui(
    ui: &mut egui::Ui,
    k: usize,
    m: &mut Mission,
    lists: &Lists,
    pick: &mut Pick,
) {
    title(ui, tr(Key::MissionEditorHeadingStart));
    phone_size(ui, |ui| {
        ui.horizontal(|ui| {
            let by_cell = m.start_at.is_some();
            if ui
                .radio(!by_cell, tr(Key::MissionEditorStartEntryPoint))
                .clicked()
            {
                m.start_at = None;
            }
            if ui.radio(by_cell, tr(Key::MissionEditorStartCell)).clicked() && !by_cell {
                m.start_at = Some(CENTRE);
            }
        });
        if m.start_at.is_some() {
            ui.horizontal(|ui| cell_edit(ui, &mut m.start_at));
        } else {
            pick(
                ui,
                format!("mission-entries-{k}"),
                &mut m.entries,
                lists.entries,
                tr(Key::MissionEditorHintNoneStart),
            );
        }
    });
}

/// The animals the mission lists, and each dinosaur pinned to a cell.
pub(super) fn dinos_ui(
    ui: &mut egui::Ui,
    k: usize,
    m: &mut Mission,
    lists: &Lists,
    pick: &mut Pick,
) {
    title(ui, tr(Key::MissionEditorHeadingDinosaurs));
    phone_size(ui, |ui| {
        pick(
            ui,
            format!("mission-animals-{k}"),
            &mut m.animals,
            lists.animals,
            tr(Key::MissionEditorNone),
        );
        let mut gone = None;
        for (j, d) in m.dinos.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                species_combo(
                    ui,
                    ("mission-dino", k, j),
                    &mut d.species,
                    lists.animals,
                    tr(Key::MissionEditorChooseAnimal),
                );
                cell_edit(ui, &mut d.at);
                if ui
                    .small_button("✕")
                    .on_hover_text(tr(Key::MissionEditorRemove))
                    .clicked()
                {
                    gone = Some(j);
                }
            });
        }
        if let Some(j) = gone {
            m.dinos.remove(j);
        }
        if ui.button(tr(Key::MissionEditorAddPinnedDinosaur)).clicked() {
            m.dinos.push(Dino {
                at: Some(CENTRE),
                species: lists.animals.first().cloned().unwrap_or_default(),
            });
        }
    });
}

/// The roster: every animal the mission lists, only the listed ones, or all
/// but the listed ones. Pinned dinosaurs are not removed by it.
pub(super) fn roster_ui(
    ui: &mut egui::Ui,
    k: usize,
    m: &mut Mission,
    lists: &Lists,
    pick: &mut Pick,
) {
    title(ui, tr(Key::MissionEditorHeadingRoster));
    phone_size(ui, |ui| {
        let now = roster_mode(m);
        ui.horizontal_wrapped(|ui| {
            for (mode, text) in [
                (RosterMode::Full, tr(Key::MissionEditorRosterEvery)),
                (RosterMode::Only, tr(Key::MissionEditorRosterOnly)),
                (RosterMode::Except, tr(Key::MissionEditorRosterAllBut)),
            ] {
                if ui.radio(now == mode, text).clicked() && now != mode {
                    set_roster_mode(m, mode, lists.animals);
                }
            }
        });
        let mode = roster_mode(m);
        if mode != RosterMode::Full {
            let mut names = m
                .roster
                .as_ref()
                .map(|r| match mode {
                    RosterMode::Only => r.whitelist.clone(),
                    _ => r.blacklist.clone(),
                })
                .unwrap_or_default();
            let before = names.clone();
            pick(
                ui,
                format!("mission-roster-{k}"),
                &mut names,
                lists.animals,
                tr(Key::MissionEditorNone),
            );
            if names != before {
                if let Some(list) = roster_names(m, mode) {
                    *list = names;
                }
            }
        }
    });
}

/// Ambient animals: on, off, or left to the roster.
pub(super) fn ambients_ui(ui: &mut egui::Ui, m: &mut Mission) {
    title(ui, tr(Key::MissionEditorHeadingAmbients));
    phone_size(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.radio_value(
                &mut m.ambients,
                None,
                tr(Key::MissionEditorAmbientsByRoster),
            );
            ui.radio_value(&mut m.ambients, Some(true), tr(Key::MissionEditorOn));
            ui.radio_value(&mut m.ambients, Some(false), tr(Key::MissionEditorOff));
        });
    });
}

/// The weapons the hunter carries, each with its rounds and tranquilizer
/// setting. A limit is set per weapon, below the list of weapons.
pub(super) fn weapons_ui(
    ui: &mut egui::Ui,
    k: usize,
    m: &mut Mission,
    lists: &Lists,
    pick: &mut Pick,
) {
    title(ui, tr(Key::MissionEditorHeadingWeapons));
    phone_size(ui, |ui| {
        let mut names = m.weapons.clone();
        if pick(
            ui,
            format!("mission-weapons-{k}"),
            &mut names,
            lists.weapons,
            tr(Key::MissionEditorNone),
        ) {
            m.weapons = names;
            prune_limits(m);
        }
        for name in m.weapons.clone() {
            limit_row(ui, m, &name);
        }
        if m.weapons.is_empty() {
            ui.label(RichText::new(tr(Key::MissionEditorWeaponsHint)).color(theme::dim()));
        }
    });
}

/// One weapon's limit row: rounds (a checkbox and a count) and tranquilizers.
fn limit_row(ui: &mut egui::Ui, m: &mut Mission, name: &str) {
    let idx = limit_index(m, name);
    let mut lim = idx
        .map(|i| m.weapon_limits[i].clone())
        .unwrap_or_else(|| WeaponLimit {
            name: name.to_string(),
            ammo: None,
            tranq: None,
        });
    let before = lim.clone();
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(name).color(theme::text()));
        let mut limited = lim.ammo.is_some();
        if ui
            .checkbox(&mut limited, tr(Key::MissionEditorRounds))
            .changed()
        {
            lim.ammo = limited.then_some(AMMO_DEFAULT);
        }
        if let Some(a) = lim.ammo.as_mut() {
            number(ui, a, fmt::AMMO_RANGE, "");
        }
        ui.label(tr(Key::MissionEditorHeadingTranquilizers));
        ui.radio_value(&mut lim.tranq, None, tr(Key::MissionEditorTranqDefault));
        ui.radio_value(
            &mut lim.tranq,
            Some(true),
            tr(Key::MissionEditorTranqAllowed),
        );
        ui.radio_value(&mut lim.tranq, Some(false), tr(Key::MissionEditorNone));
    });
    if lim == before {
        return;
    }
    match (idx, lim.ammo.is_none() && lim.tranq.is_none()) {
        (Some(i), true) => {
            m.weapon_limits.remove(i);
        }
        (Some(i), false) => m.weapon_limits[i] = lim,
        (None, false) => m.weapon_limits.push(lim),
        (None, true) => {}
    }
}

/// The win of the mission's kind, drawn last. A trophy's finish comes first,
/// then its kills (drawn by the form through `kills`), its trophies toggle,
/// and its exits and zone. Each kind's settings follow.
pub(super) fn win_ui(
    ui: &mut egui::Ui,
    k: usize,
    m: &mut Mission,
    lists: &Lists,
    pick: &mut Pick,
    kills: &mut dyn FnMut(&mut egui::Ui, &mut Mission),
) {
    match kind_of(m) {
        Kind::Trophy => trophy_win(ui, k, m, lists, pick, kills),
        Kind::Horde => horde_win(ui, k, m, lists, pick),
        Kind::Extract => extract_win(ui, k, m, lists, pick),
        Kind::Defend => defend_win(ui, k, m, lists),
    }
}

fn trophy_win(
    ui: &mut egui::Ui,
    k: usize,
    m: &mut Mission,
    lists: &Lists,
    pick: &mut Pick,
    kills: &mut dyn FnMut(&mut egui::Ui, &mut Mission),
) {
    title(ui, tr(Key::MissionEditorHeadingWonBy));
    phone_size(ui, |ui| {
        let mut finish = m.trophy.as_ref().and_then(|t| t.finish.clone());
        let before = finish.clone();
        ui.horizontal_wrapped(|ui| {
            ui.radio_value(&mut finish, None, tr(Key::MissionEditorTrophyFinishDefault));
            ui.radio_value(
                &mut finish,
                Some("on_kill".into()),
                tr(Key::MissionEditorTrophyFinishOnKill),
            );
            ui.radio_value(
                &mut finish,
                Some("kill_and_extract".into()),
                tr(Key::MissionEditorTrophyFinishExit),
            );
        });
        if finish != before {
            m.trophy.get_or_insert_with(Trophy::default).finish = finish;
        }
    });
    kills(ui, m);
    phone_size(ui, |ui| {
        ui.checkbox(&mut m.trophies, tr(Key::MissionEditorTrophiesCount));
    });
    if trophy_leaves(m) {
        zone_ui(ui, &mut m.zone);
        exits_ui(ui, k, m, lists, pick);
    }
}

/// Whether a trophy can be ended by leaving: its finish is not its kills
/// alone. Only then does its form show the zone and the exits.
pub(super) fn trophy_leaves(m: &Mission) -> bool {
    m.trophy
        .as_ref()
        .and_then(|t| t.finish.as_deref())
        .is_none_or(|f| f != "on_kill")
}

fn horde_win(ui: &mut egui::Ui, k: usize, m: &mut Mission, lists: &Lists, pick: &mut Pick) {
    let h = m.horde.get_or_insert_with(Horde::default);
    title(ui, tr(Key::MissionEditorHeadingWonBy));
    phone_size(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.radio_value(&mut h.finish, None, tr(Key::MissionEditorHordeFinishClock));
            ui.radio_value(
                &mut h.finish,
                Some("kills".into()),
                tr(Key::MissionEditorHordeFinishKills),
            );
            ui.radio_value(
                &mut h.finish,
                Some("extract".into()),
                tr(Key::MissionEditorHordeFinishExtract),
            );
        });
        if horde_finish_is(h, "kills") {
            let mut n = h.kill_count.unwrap_or(KILLS_DEFAULT);
            if number(ui, &mut n, fmt::KILL_RANGE, " kills") {
                h.kill_count = Some(n);
            }
        }
    });
    waves_ui(ui, &mut h.wave_every, &mut h.resupply);
    pool_ui(ui, ("horde", k), &mut h.pool, lists.animals);
    boss_ui(ui, ("horde", k), &mut h.boss, lists.animals);
    if horde_finish_is(h, "extract") {
        zone_ui(ui, &mut m.zone);
        exits_ui(ui, k, m, lists, pick);
    }
}

fn extract_win(ui: &mut egui::Ui, k: usize, m: &mut Mission, lists: &Lists, pick: &mut Pick) {
    title(ui, tr(Key::MissionEditorHeadingWonByExit));
    let mut boss = m.extract.as_ref().and_then(|e| e.boss.clone());
    let before = boss.clone();
    boss_ui(ui, ("extract", k), &mut boss, lists.animals);
    if boss != before {
        m.extract.get_or_insert_with(Default::default).boss = boss;
    }
    zone_ui(ui, &mut m.zone);
    exits_ui(ui, k, m, lists, pick);
}

fn defend_win(ui: &mut egui::Ui, k: usize, m: &mut Mission, lists: &Lists) {
    let d = m.defend.get_or_insert_with(Defend::default);
    title(ui, tr(Key::MissionEditorHeadingDefend));
    waves_ui(ui, &mut d.wave_every, &mut d.resupply);
    pool_ui(ui, ("defend", k), &mut d.pool, lists.animals);
    phone_size(ui, |ui| {
        shape_ui(
            ui,
            tr(Key::MissionEditorGuardedArea),
            &mut d.guard,
            GUARD_DEFAULT,
            fmt::DEFEND_RADIUS_RANGE,
        );
        ui.label(RichText::new(DEFEND_WARNING).color(theme::gold()));
        shape_ui(
            ui,
            tr(Key::MissionEditorWavesFromSpot),
            &mut d.spawn,
            SPAWN_DEFAULT,
            fmt::DEFEND_RADIUS_RANGE,
        );
    });
}

/// The exit points (named in the map editor) and the zone that counts as
/// leaving; a zone wins over the exits when both are set.
fn exits_ui(ui: &mut egui::Ui, k: usize, m: &mut Mission, lists: &Lists, pick: &mut Pick) {
    phone_size(ui, |ui| {
        pick(
            ui,
            format!("mission-exits-{k}"),
            &mut m.exits,
            lists.exits,
            tr(Key::MissionEditorHintNoneExtract),
        );
    });
}

/// Waves: the interval, and the refills (0 is none). Refills top each gun
/// up to its mission limit, or to its full load.
fn waves_ui(ui: &mut egui::Ui, wave_every: &mut Option<u32>, resupply: &mut Option<u32>) {
    phone_size(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            let mut every = wave_every.unwrap_or(WAVE_DEFAULT_S);
            if number(ui, &mut every, fmt::WAVE_RANGE, " s between waves") {
                *wave_every = Some(every);
            }
            let mut refill = resupply.unwrap_or(0);
            if number(
                ui,
                &mut refill,
                (0, fmt::RESUPPLY_MAX),
                " s between refills",
            ) {
                *resupply = (refill > 0).then_some(refill);
            }
        });
    });
}

/// The pool: the species each wave from a number on brings in.
fn pool_ui(ui: &mut egui::Ui, salt: (&str, usize), pool: &mut Vec<Pool>, animals: &[String]) {
    phone_size(ui, |ui| {
        title(ui, tr(Key::MissionEditorHeadingWaveAnimals));
        let mut gone = None;
        for (j, p) in pool.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.label(tr(Key::MissionEditorFromWave));
                ui.add(
                    egui::DragValue::new(&mut p.from_wave)
                        .range(fmt::POOL_WAVE_RANGE.0..=fmt::POOL_WAVE_RANGE.1),
                );
                species_combo(
                    ui,
                    (salt.0, salt.1, "pool", j),
                    &mut p.species,
                    animals,
                    tr(Key::MissionEditorChooseAnimal),
                );
                if ui
                    .small_button("✕")
                    .on_hover_text(tr(Key::MissionEditorRemove))
                    .clicked()
                {
                    gone = Some(j);
                }
            });
        }
        if let Some(j) = gone {
            pool.remove(j);
        }
        if ui.button(tr(Key::MissionEditorAddWaveGroup)).clicked() {
            pool.push(Pool {
                from_wave: fmt::POOL_WAVE_RANGE.0,
                species: animals.first().cloned().unwrap_or_default(),
            });
        }
    });
}

/// A boss: its species, and optionally its cell, speed and health.
fn boss_ui(ui: &mut egui::Ui, salt: (&str, usize), boss: &mut Option<Boss>, animals: &[String]) {
    phone_size(ui, |ui| {
        let mut on = boss.is_some();
        if ui
            .checkbox(&mut on, tr(Key::MissionEditorBossCheckbox))
            .changed()
        {
            *boss = on.then(|| new_boss(animals));
        }
        let Some(b) = boss.as_mut() else { return };
        ui.horizontal_wrapped(|ui| {
            species_combo(
                ui,
                (salt.0, salt.1, "boss"),
                &mut b.species,
                animals,
                tr(Key::MissionEditorChooseAnimal),
            );
            let mut placed = b.at.is_some();
            if ui
                .checkbox(&mut placed, tr(Key::MissionEditorAtACell))
                .changed()
            {
                b.at = placed.then_some(CENTRE);
            }
            if b.at.is_some() {
                cell_edit(ui, &mut b.at);
            }
        });
        ui.horizontal_wrapped(|ui| {
            let mut speed = b.speed.unwrap_or(u32::from(fmt::BOSS_SPEED_DEFAULT));
            let (lo, hi) = (
                u32::from(fmt::BOSS_SPEED_RANGE.0),
                u32::from(fmt::BOSS_SPEED_RANGE.1),
            );
            if number(ui, &mut speed, (lo, hi), " % speed") {
                b.speed = Some(speed);
            }
            let now = health_of(b);
            for (h, text) in [
                (Health::Normal, tr(Key::MissionEditorHealthNormal)),
                (Health::OneShot, tr(Key::MissionEditorHealthOneShot)),
                (Health::Invincible, tr(Key::MissionEditorHealthInvincible)),
                (Health::Percent, tr(Key::MissionEditorHealthPercent)),
            ] {
                if ui.radio(now == h, text).clicked() && now != h {
                    set_health(b, h);
                }
            }
            if health_of(b) == Health::Percent {
                let mut pct = b.health_pct.unwrap_or(100);
                let (lo, hi) = (
                    u32::from(fmt::BOSS_HEALTH_RANGE.0),
                    u32::from(fmt::BOSS_HEALTH_RANGE.1),
                );
                if number(ui, &mut pct, (lo, hi), " %") {
                    b.health_pct = Some(pct);
                }
            }
        });
    });
}

/// The extraction zone: a cell, a radius and the hold inside it.
fn zone_ui(ui: &mut egui::Ui, zone: &mut Option<Zone>) {
    phone_size(ui, |ui| {
        let mut on = zone.is_some();
        if ui
            .checkbox(&mut on, tr(Key::MissionEditorExtractionZoneCheckbox))
            .changed()
        {
            *zone = on.then(|| new_zone(CENTRE));
        }
        let Some(z) = zone.as_mut() else { return };
        ui.horizontal_wrapped(|ui| {
            cell_edit(ui, &mut z.at);
            let mut r = z.radius.unwrap_or(ZONE_DEFAULT);
            if number(ui, &mut r, fmt::ZONE_RADIUS_RANGE, " cells from the centre") {
                z.radius = Some(r);
            }
            let mut hold = z.hold.unwrap_or(0);
            if number(ui, &mut hold, (0, fmt::HOLD_MAX), " s to hold") {
                z.hold = Some(hold);
            }
        });
    });
}

/// A guarded area or a spawn spot as a circle. A polygon is kept as it is.
fn shape_ui(
    ui: &mut egui::Ui,
    text: &str,
    shape: &mut Option<Shape>,
    default_radius: u32,
    range: (u32, u32),
) {
    let mut on = shape.is_some();
    if ui.checkbox(&mut on, text).changed() {
        *shape = on.then(|| new_circle(CENTRE, default_radius));
    }
    let Some(s) = shape.as_mut() else { return };
    if !s.shape.trim().eq_ignore_ascii_case("circle") {
        ui.label(RichText::new(tr(Key::MissionEditorPolygonNote)).color(theme::dim()));
        return;
    }
    ui.horizontal_wrapped(|ui| {
        cell_edit(ui, &mut s.at);
        let mut r = s.radius.unwrap_or(default_radius);
        if number(ui, &mut r, range, " cells from the centre") {
            s.radius = Some(r);
        }
    });
}

#[cfg(test)]
#[path = "mission_kind_tests.rs"]
mod tests;
