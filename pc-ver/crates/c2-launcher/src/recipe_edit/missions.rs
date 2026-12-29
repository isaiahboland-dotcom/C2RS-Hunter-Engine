//! The recipe editor's Advanced page: the mission editor
//! (`[[settings.world.missions]]`, `c2_mods::mission`). A mission is a fixed
//! challenge: an area, a time of day, the animals on the map, the weapons
//! and equipment carried, the start points the hunter may begin at, the exit
//! points he may leave by ([`super::mission_points`]), and the kills asked of
//! him. Both are points drawn on the map ([`super::world`]).
//!
//! Missions are listed by the DHC OS terminal only, so the panel warns when
//! the terminal is off.

use crate::number_field::NumberField;
use std::collections::BTreeMap;
use std::path::PathBuf;

use c2_core::text::{tr, trf, Key};
use c2_formats::mission as fmt;
use c2_formats::rules::TIMES;
use c2_formats::world::valid_id;
use c2_mods::dhc::EQUIPMENT;
use c2_mods::map_group::{animals_on, BuiltGame, MapGroup};
use c2_mods::mission::{Kill, Mission};
use c2_mods::recipe::Recipe;
use c2_mods::validate::Names;
use c2_mods::world::{Marker, World};
use eframe::egui::{self, RichText};

use super::instance::{instance, Extras};
use super::mission_brief;
use super::mission_kind::{self, Lists};
use super::mission_map::Who;
use super::pick::names_menu;
use super::rules::with_missing;
use super::world_edit::same_area;
use crate::app::help;
use crate::theme;

/// What the terminal's state means for a recipe with missions.
pub(super) fn terminal_warning(missions: usize, terminal_on: bool) -> Option<&'static str> {
    (missions > 0 && !terminal_on).then_some(tr(Key::MissionEditorTerminalOffWarning))
}

/// The ids of `list`'s points on `area`.
pub(super) fn ids_on(list: &[Marker], area: &str) -> Vec<String> {
    list.iter()
        .filter(|m| same_area(&m.area, area))
        .map(|m| m.id.trim().to_string())
        .filter(|id| !id.is_empty())
        .collect()
}

/// `list`'s points on `area`.
pub(super) fn points_on(list: &[Marker], area: &str) -> Vec<Marker> {
    list.iter()
        .filter(|m| same_area(&m.area, area))
        .cloned()
        .collect()
}

/// An id no mission of `w` has yet.
fn free_id(w: &World) -> String {
    (1..)
        .map(|n| format!("mission-{n}"))
        .find(|id| {
            !w.missions
                .iter()
                .any(|m| m.id.trim().eq_ignore_ascii_case(id))
        })
        .unwrap_or_default()
}

/// A new mission on `area`, with every start and extraction point drawn
/// there as its entries and exits.
pub(super) fn new_mission(w: &World, area: &str) -> Mission {
    Mission {
        id: free_id(w),
        area: area.into(),
        entries: ids_on(&w.spawns, area),
        exits: ids_on(&w.extractions, area),
        kills: vec![Kill {
            name: String::new(),
            count: 1,
        }],
        ..Mission::default()
    }
}

/// Mission `i` again under a free id, placed after it.
pub(super) fn duplicate(w: &mut World, i: usize) {
    let Some(mut m) = w.missions.get(i).cloned() else {
        return;
    };
    m.id = free_id(w);
    if !m.name.is_empty() {
        m.name.push_str(" (copy)");
    }
    w.missions.insert(i + 1, m);
}

/// Takes mission `i` out, and out of the others' requirements.
pub(super) fn remove(w: &mut World, i: usize) {
    if i >= w.missions.len() {
        return;
    }
    let gone = w.missions.remove(i).id;
    if !w
        .missions
        .iter()
        .any(|m| m.id.trim().eq_ignore_ascii_case(gone.trim()))
    {
        for m in &mut w.missions {
            m.requires
                .retain(|r| !r.trim().eq_ignore_ascii_case(gone.trim()));
        }
    }
}

/// The validator's findings for mission `i`, without their key's prefix.
pub(super) fn faults(w: &World, names: &Names, i: usize) -> Vec<String> {
    all_faults(w, names).into_iter().nth(i).unwrap_or_default()
}

/// [`faults`] of every mission, from one run of the validator.
pub(super) fn all_faults(w: &World, names: &Names) -> Vec<Vec<String>> {
    let mut out = vec![Vec::new(); w.missions.len()];
    c2_mods::mission::check(w, Some(names), &mut |key, message| {
        let found = key
            .strip_prefix("settings.world.missions[")
            .and_then(|k| k.split_once(']'))
            .and_then(|(i, rest)| Some((out.get_mut(i.parse::<usize>().ok()?)?, rest)));
        if let Some((list, rest)) = found {
            let what = rest.trim_start_matches('.');
            list.push(if what.is_empty() {
                message
            } else {
                format!("{what}: {message}")
            });
        }
    });
    out
}

fn time_ui(ui: &mut egui::Ui, m: &mut Mission) {
    let now = TIMES
        .iter()
        .position(|t| t.eq_ignore_ascii_case(m.time.trim()))
        .unwrap_or(usize::from(fmt::DEFAULT_TIME));
    for (i, label) in [
        tr(Key::MissionEditorTimeDawn),
        tr(Key::MissionEditorTimeDay),
        tr(Key::MissionEditorTimeNight),
    ]
    .into_iter()
    .enumerate()
    {
        if ui.radio(now == i, label).clicked() {
            m.time = if i == usize::from(fmt::DEFAULT_TIME) {
                String::new()
            } else {
                TIMES[i].to_string()
            };
        }
    }
}

fn kills_ui(ui: &mut egui::Ui, k: usize, m: &mut Mission, animals: &[String]) {
    let any = tr(Key::MissionEditorAnyOfItsAnimals);
    ui.label(RichText::new(tr(Key::MissionEditorKillsBeforeLeaving)).color(theme::text()));
    // A requirement names one of the mission's own animals.
    let offered: Vec<String> = if m.animals.is_empty() {
        animals.to_vec()
    } else {
        m.animals.clone()
    };
    let mut gone = None;
    for (j, kill) in m.kills.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            let (lo, hi) = fmt::KILL_RANGE;
            ui.add(
                NumberField::new(&mut kill.count)
                    .range(lo..=hi)
                    .suffix(" ×"),
            );
            let shown = if kill.name.is_empty() {
                any
            } else {
                kill.name.as_str()
            };
            egui::ComboBox::from_id_salt(("mission-kill", k, j))
                .selected_text(shown.to_string())
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut kill.name, String::new(), any);
                    for (n, here) in with_missing(&offered, std::slice::from_ref(&kill.name)) {
                        let text = if here {
                            n.clone()
                        } else {
                            trf(Key::MissionEditorNotInThisMission, &[&n])
                        };
                        ui.selectable_value(&mut kill.name, n, text);
                    }
                });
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
        m.kills.remove(j);
    }
    if ui
        .small_button(tr(Key::MissionEditorAddKillRequirement))
        .clicked()
    {
        m.kills.push(Kill {
            name: String::new(),
            count: 1,
        });
    }
}

/// What the editor offers a mission's lists from.
pub(super) struct Offer<'a> {
    pub(super) names: &'a Names,
    /// Every mission's id.
    pub(super) ids: &'a [String],
    pub(super) spawns: &'a [Marker],
    pub(super) extractions: &'a [Marker],
    /// The recipe's Worlds: they decide which animals a map allows.
    pub(super) groups: &'a [MapGroup],
    /// The built game the Worlds are resolved against.
    pub(super) game: &'a BuiltGame,
}

impl Offer<'_> {
    /// The animals the Worlds leave on `area`.
    pub(super) fn animals_on(&self, area: &str) -> Vec<String> {
        animals_on(self.groups, &self.game.as_game(), area, &self.names.animals)
    }
}

/// The PC form's pop-up list picker, for the shared blocks.
fn names_pick(
    ui: &mut egui::Ui,
    salt: String,
    list: &mut Vec<String>,
    all: &[String],
    none: &str,
) -> bool {
    names_menu(ui, salt, list, all, none)
}

/// One mission, in creation order: its id and name, its type, its area and
/// time, its start, dinosaurs, roster and ambients, its weapons and
/// equipment, its tier and rules, and last its win and time limit.
fn mission_ui(
    ui: &mut egui::Ui,
    k: usize,
    m: &mut Mission,
    o: &Offer,
    map: &mut dyn FnMut(&mut egui::Ui, &mut Mission, &[String]),
) {
    // Only what the mission's area allows: an exclusive animal of another
    // World never appears here, so the mission must not ask for it.
    let animals_here = o.animals_on(&m.area);
    let equipment: Vec<String> = EQUIPMENT.iter().map(|e| e.to_string()).collect();
    egui::Grid::new(("mission-grid", k))
        .num_columns(2)
        .spacing([16.0, 4.0])
        .show(ui, |ui| {
            ui.label(tr(Key::MissionEditorFieldId));
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut m.id).desired_width(160.0));
                if !valid_id(m.id.trim()) {
                    ui.label(RichText::new(tr(Key::MissionEditorIdRule)).color(theme::red()));
                }
            });
            ui.end_row();
            ui.label(tr(Key::MissionEditorFieldName));
            ui.add(
                egui::TextEdit::singleline(&mut m.name)
                    .desired_width(260.0)
                    .hint_text(tr(Key::MissionEditorNameHint)),
            );
            ui.end_row();
        });
    mission_kind::type_ui(ui, m);
    egui::Grid::new(("mission-area-grid", k))
        .num_columns(2)
        .spacing([16.0, 4.0])
        .show(ui, |ui| {
            ui.label(tr(Key::MissionEditorFieldArea));
            egui::ComboBox::from_id_salt(("mission-area", k))
                .selected_text(m.area.clone())
                .show_ui(ui, |ui| {
                    let kept = std::slice::from_ref(&m.area).to_vec();
                    for (a, here) in with_missing(&o.names.areas, &kept) {
                        let text = if here {
                            a.clone()
                        } else {
                            trf(Key::MissionEditorNotInThisGame, &[&a])
                        };
                        ui.selectable_value(&mut m.area, a, text);
                    }
                });
            ui.end_row();
            ui.label(tr(Key::MissionEditorTimeOfDay));
            ui.horizontal(|ui| time_ui(ui, m));
            ui.end_row();
        });
    map(ui, m, &animals_here);
    let starts = ids_on(o.spawns, &m.area);
    let exits = points_on(o.extractions, &m.area);
    let lists = Lists {
        animals: &animals_here,
        weapons: &o.names.weapons,
        starts: &starts,
        exits: &exits,
    };
    mission_kind::start_ui(ui, k, m, &lists, &mut names_pick);
    mission_kind::dinos_ui(ui, k, m, &lists, &mut names_pick);
    mission_kind::roster_ui(ui, k, m, &lists, &mut names_pick);
    mission_kind::ambients_ui(ui, m);
    mission_brief::briefing_ui(ui, k, m, &lists, &mut names_pick);
    mission_kind::weapons_ui(ui, k, m, &lists, &mut names_pick);
    egui::Grid::new(("mission-rules-grid", k))
        .num_columns(2)
        .spacing([16.0, 4.0])
        .show(ui, |ui| {
            ui.label(tr(Key::MissionEditorEquipment));
            names_menu(
                ui,
                ("mission-equipment", k),
                &mut m.equipment,
                &equipment,
                tr(Key::MissionEditorNone),
            );
            ui.end_row();
            ui.label(tr(Key::MissionEditorTier));
            ui.horizontal(|ui| {
                ui.radio_value(&mut m.hard, false, tr(Key::MissionEditorTierEasy));
                ui.radio_value(&mut m.hard, true, tr(Key::MissionEditorTierHard))
                    .on_hover_text(tr(Key::MissionEditorTierHardTip));
            });
            ui.end_row();
            ui.label(tr(Key::MissionEditorLeavingEarly));
            super::mission_rules::escape_menu(ui, ("mission-escape", k), &mut m.escape, true);
            ui.end_row();
            ui.label(tr(Key::MissionEditorUnlockedBy))
                .on_hover_text(tr(Key::MissionEditorUnlockedByTip));
            let others: Vec<String> = o
                .ids
                .iter()
                .filter(|id| !id.trim().eq_ignore_ascii_case(m.id.trim()))
                .cloned()
                .collect();
            names_menu(
                ui,
                ("mission-requires", k),
                &mut m.requires,
                &others,
                tr(Key::MissionEditorUnlockedByNone),
            );
            ui.end_row();
        });
    mission_kind::win_ui(
        ui,
        k,
        m,
        &lists,
        &mut names_pick,
        &mut |ui: &mut egui::Ui, m: &mut Mission| kills_ui(ui, k, m, &animals_here),
    );
    egui::Grid::new(("mission-clock-grid", k))
        .num_columns(2)
        .spacing([16.0, 4.0])
        .show(ui, |ui| {
            ui.label(tr(Key::MissionEditorTimeLimit));
            ui.horizontal(|ui| {
                let mut on = m.time_limit.is_some();
                if ui.checkbox(&mut on, "").changed() {
                    m.time_limit = on.then_some(600);
                }
                match &mut m.time_limit {
                    Some(s) => {
                        let (lo, hi) = fmt::LIMIT_RANGE;
                        ui.add(NumberField::new(s).range(lo..=hi).suffix(" s"));
                        ui.label(
                            RichText::new(format!("{}:{:02}", *s / 60, *s % 60))
                                .color(theme::dim()),
                        );
                    }
                    None => {
                        ui.label(RichText::new(tr(Key::MissionEditorNone)).color(theme::dim()));
                    }
                }
            });
            ui.end_row();
        });
}

impl Extras {
    /// The Advanced page's mission editor; `terminal_on`: the instance plays
    /// with the DHC OS terminal.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn missions_ui(
        &mut self,
        ui: &mut egui::Ui,
        r: &mut Recipe,
        terminal_on: bool,
        game: &[PathBuf],
        folders: &BTreeMap<String, PathBuf>,
        handle: &mut crate::jobs::Handle,
        previews: &mut crate::setting_previews_ui::SettingPreviewUi,
        mode: crate::Mode,
    ) {
        let mut w = r.settings.world.clone().unwrap_or_default();
        self.mission_map.follow(w.missions.len());
        let before = w.clone();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(tr(Key::MissionEditorMissionsExperimental))
                    .color(theme::sand())
                    .strong(),
            );
            previews.info_bubble(
                ui,
                "settings.world.missions",
                crate::setting_previews_ui::PreviewValue::Showcase,
                false,
                mode,
            );
        });
        ui.label(RichText::new(tr(Key::MissionEditorExperimentalNote)).color(theme::gold()));
        help(ui, tr(Key::MissionEditorMissionHelp));
        super::mission_rules::mission_rules_ui(ui, &mut w.mission_rules);
        if let Some(text) = terminal_warning(w.missions.len(), terminal_on) {
            ui.label(RichText::new(text).color(theme::red()));
        }
        if !w.missions.is_empty() && !w.enabled {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(tr(Key::MissionEditorWorldZonesNote)).color(theme::red()));
                if ui.small_button(tr(Key::MissionEditorBuildThem)).clicked() {
                    w.enabled = true;
                }
            });
        }
        let Some(values) = self.read_values(ui, r, game, folders, handle) else {
            return;
        };
        let list = |l: &[c2_mods::balance::Item]| -> Vec<String> {
            l.iter().map(|i| i.name.clone()).collect()
        };
        let names = Names {
            areas: list(&values.areas),
            animals: list(&values.animals),
            weapons: list(&values.weapons),
            ..Names::default()
        };
        let ids: Vec<String> = w.missions.iter().map(|m| m.id.trim().to_string()).collect();
        let (spawns, extractions) = (w.spawns.clone(), w.extractions.clone());
        let groups = r
            .settings
            .dhc
            .as_ref()
            .map(|d| d.map_groups.clone())
            .unwrap_or_default();
        let inst = instance(r, game, folders).0;
        let built = self.built.clone();
        let offer = Offer {
            groups: &groups,
            game: &built,
            names: &names,
            ids: &ids,
            spawns: &spawns,
            extractions: &extractions,
        };
        if crate::touch::phone() {
            // The touch form: cards and stacked fields (`missions_touch`).
            let area = if names.areas.contains(&self.world.area) {
                self.world.area.clone()
            } else {
                names.areas.first().cloned().unwrap_or_default()
            };
            let mut map = |ui: &mut egui::Ui,
                           w: &mut World,
                           k: usize,
                           m: &mut Mission,
                           animals: &[String]| {
                let who = Who {
                    k,
                    animals,
                    inst: inst.as_ref(),
                };
                self.mission_section(ui, w, who, m, handle);
            };
            super::missions_touch::phone_ui(ui, &mut w, &names, &offer, &area, &mut map);
            if w != before {
                r.settings.world = (w != World::default()).then_some(w);
            }
            return;
        }
        let (mut gone, mut copy) = (None, None);
        for k in 0..w.missions.len() {
            let found = faults(&w, &names, k);
            let mut m = w.missions[k].clone();
            let label = if m.name.trim().is_empty() {
                m.id.clone()
            } else {
                m.name.clone()
            };
            let title = format!("{label}  ({})", m.area);
            let title = if found.is_empty() {
                RichText::new(title).color(theme::text())
            } else {
                RichText::new(format!("{title}  ({})", found.len())).color(theme::warn())
            };
            egui::CollapsingHeader::new(title)
                .id_salt(("mission", k))
                .show(ui, |ui| {
                    mission_ui(
                        ui,
                        k,
                        &mut m,
                        &offer,
                        &mut |ui: &mut egui::Ui, m: &mut Mission, animals: &[String]| {
                            egui::CollapsingHeader::new(
                                RichText::new(tr(Key::MissionEditorMapHeading))
                                    .color(theme::sand())
                                    .strong(),
                            )
                            .id_salt(("mission-map", k))
                            .default_open(true)
                            .show(ui, |ui| {
                                let who = Who {
                                    k,
                                    animals,
                                    inst: inst.as_ref(),
                                };
                                self.mission_section(ui, &mut w, who, m, handle);
                            });
                        },
                    );
                    for f in &found {
                        ui.label(RichText::new(f).color(theme::gold()));
                    }
                    ui.horizontal(|ui| {
                        if ui.small_button(tr(Key::MissionEditorDuplicate)).clicked() {
                            copy = Some(k);
                        }
                        if ui
                            .small_button(tr(Key::MissionEditorRemoveMission))
                            .clicked()
                        {
                            gone = Some(k);
                        }
                    });
                });
            w.missions[k] = m;
        }
        self.show_pictures(ui.ctx());
        if let Some(k) = copy {
            duplicate(&mut w, k);
        }
        if let Some(k) = gone {
            remove(&mut w, k);
        }
        if names.areas.is_empty() {
            help(ui, tr(Key::MissionEditorNoAreas));
        } else if ui.button(tr(Key::MissionEditorAddMission)).clicked() {
            // On the area the map editor shows, where its points were drawn.
            let area = if names.areas.contains(&self.world.area) {
                self.world.area.clone()
            } else {
                names.areas[0].clone()
            };
            let m = new_mission(&w, &area);
            w.missions.push(m);
            w.enabled = true;
        }
        if w != before {
            r.settings.world = (w != World::default()).then_some(w);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marker(id: &str, area: &str) -> Marker {
        Marker {
            id: id.into(),
            area: area.into(),
            at: Some([10.0, 10.0]),
        }
    }

    fn world() -> World {
        World {
            enabled: true,
            spawns: vec![marker("beach", "Ravan"), marker("gate", "Vengar")],
            extractions: vec![marker("pad", " ravan")],
            ..World::default()
        }
    }

    #[test]
    fn the_warning_shows_only_with_missions_and_the_terminal_off() {
        assert!(terminal_warning(0, false).is_none());
        assert!(terminal_warning(2, true).is_none());
        assert!(terminal_warning(1, false).is_some_and(|t| t.contains("hide")));
    }

    #[test]
    fn a_new_mission_takes_the_areas_points_and_a_free_id() {
        let mut w = world();
        let m = new_mission(&w, "Ravan");
        assert_eq!(m.id, "mission-1");
        assert_eq!(
            (m.entries.as_slice(), m.exits.as_slice()),
            (&["beach".to_string()][..], &["pad".to_string()][..])
        );
        assert_eq!(m.kills.len(), 1);
        w.missions.push(m);
        assert_eq!(new_mission(&w, "Vengar").id, "mission-2");
        // Complete as made: nothing for the validator but its empty lists.
        let names = Names {
            areas: vec!["Ravan".into()],
            ..Names::default()
        };
        let f = faults(&w, &names, 0);
        assert_eq!(all_faults(&w, &names), std::slice::from_ref(&f));
        assert!(
            f.iter()
                .all(|x| x.starts_with("animals") || x.starts_with("weapons")),
            "{f:?}"
        );
    }

    /// The panel's rows are laid out in a headless frame without a clash
    /// of ids or a panic, for a mission with every list filled.
    #[test]
    fn a_full_mission_is_laid_out() {
        let mut w = world();
        let mut m = new_mission(&w, "Ravan");
        m.animals = vec!["Rex".into(), "Moa".into()];
        m.kills.push(Kill {
            name: "Moa".into(),
            count: 2,
        });
        m.time_limit = Some(600);
        w.missions = vec![m.clone(), m];
        let names = Names {
            areas: vec!["Ravan".into()],
            animals: vec!["Rex".into()],
            weapons: vec!["Pistol".into()],
            ..Names::default()
        };
        let ids = vec!["mission-1".to_string()];
        let offer = Offer {
            names: &names,
            ids: &ids,
            spawns: &w.spawns.clone(),
            extractions: &w.extractions.clone(),
            groups: &[],
            game: &BuiltGame::default(),
        };
        let ctx = egui::Context::default();
        let before = w.missions.clone();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            for (k, m) in w.missions.iter_mut().enumerate() {
                mission_ui(ui, k, m, &offer, &mut |_, _, _| {});
            }
        });
        out.textures_delta.clear();
        assert_eq!(w.missions, before, "drawing changes nothing");
    }

    #[test]
    fn duplicating_and_removing_keep_ids_and_requirements_sound() {
        let mut w = world();
        w.missions.push(new_mission(&w, "Ravan"));
        w.missions[0].name = "First".into();
        duplicate(&mut w, 0);
        assert_eq!(w.missions[1].id, "mission-2");
        assert_eq!(w.missions[1].name, "First (copy)");
        w.missions[1].requires = vec!["Mission-1".into()];
        remove(&mut w, 0);
        assert_eq!(w.missions.len(), 1);
        assert!(w.missions[0].requires.is_empty());
        remove(&mut w, 5);
        assert_eq!(w.missions.len(), 1);
    }
}
