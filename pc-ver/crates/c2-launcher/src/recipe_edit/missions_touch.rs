//! The mission editor in phone form (`touch::phone()`): the recipe's missions
//! as a scrolling list of cards, and one mission's fields stacked below a Back
//! button. Every control is as tall as a touch button, lists are picked from
//! tick rows in place of pop-up menus (no hover, no small targets), numbers
//! change by drag or tap, and the validator's findings are text under the
//! fields. The data is the PC editor's ([`super::missions`]); start and exit
//! points are placed on the mission's map or picked from the recipe's.

use crate::number_field::NumberField;
use c2_core::text::{tr, trf, Key};
use c2_formats::mission as fmt;
use c2_formats::rules::TIMES;
use c2_formats::world::valid_id;
use c2_mods::dhc::EQUIPMENT;
use c2_mods::mission::{Kill, Mission};
use c2_mods::validate::Names;
use c2_mods::world::World;
use eframe::egui::{self, RichText};

use super::mission_brief;
use super::mission_kind::{self, Lists};
use super::missions::{
    all_faults, duplicate, faults, ids_on, new_mission, points_on, remove, Offer,
};
use super::pick::{set, summary};
use super::rules::with_missing;
use crate::app::phone_size;
use crate::theme;
use crate::touch::TOUCH;

/// Where the player is in the panel; kept in egui's memory, per panel.
#[derive(Clone, Default)]
struct View {
    /// The mission being edited; none: the list.
    open: Option<usize>,
    /// The list's search text.
    find: String,
    /// A Remove tapped once, waiting for its second tap.
    confirm: Option<usize>,
}

/// A mission's name for lists: its name, or its id when unnamed.
pub(super) fn label(m: &Mission) -> String {
    let name = m.name.trim();
    if name.is_empty() { m.id.trim() } else { name }.to_string()
}

/// The time of day's index in `TIMES` (dawn, day, night).
pub(super) fn time_index(m: &Mission) -> usize {
    TIMES
        .iter()
        .position(|t| t.eq_ignore_ascii_case(m.time.trim()))
        .unwrap_or(usize::from(fmt::DEFAULT_TIME))
}

/// The tier, easy or hard, as two tap-sized choices (the PC form's radios).
fn tier_row(ui: &mut egui::Ui, m: &mut Mission) {
    ui.label(RichText::new(tr(Key::MissionEditorTier)).color(theme::text()));
    ui.horizontal(|ui| {
        for (hard, name) in [
            (false, tr(Key::MissionEditorTierEasy)),
            (true, tr(Key::MissionEditorTierHard)),
        ] {
            let b = ui.add(
                egui::Button::selectable(m.hard == hard, name).min_size(egui::vec2(90.0, TOUCH)),
            );
            if b.clicked() {
                m.hard = hard;
            }
        }
    });
}

/// Leaving early: the recipe's default, a failed try, or a normal exit, as
/// the PC form's menu offers them.
fn escape_row(ui: &mut egui::Ui, m: &mut Mission) {
    ui.label(RichText::new(tr(Key::MissionEditorLeavingEarly)).color(theme::text()));
    ui.horizontal_wrapped(|ui| {
        let choices: [(Option<&str>, &str); 3] = [
            (None, tr(Key::MissionEditorLeavingRecipeDefault)),
            (Some("fail"), tr(Key::MissionEditorLeavingFail)),
            (Some("normal"), tr(Key::MissionEditorLeavingNormal)),
        ];
        for (value, name) in choices {
            let on = m.escape.as_deref() == value;
            let b = ui.add(egui::Button::selectable(on, name).min_size(egui::vec2(120.0, TOUCH)));
            if b.clicked() {
                m.escape = value.map(str::to_string);
            }
        }
    });
}

/// Sets the time of day to `TIMES[i]`; the default is stored as empty.
pub(super) fn set_time(m: &mut Mission, i: usize) {
    m.time = if i == usize::from(fmt::DEFAULT_TIME) || i >= TIMES.len() {
        String::new()
    } else {
        TIMES[i].to_string()
    };
}

/// The card's lines under the title: where and when, then each list.
pub(super) fn card_lines(m: &Mission) -> Vec<String> {
    let time = [
        tr(Key::MissionEditorTimeDawn),
        tr(Key::MissionEditorTimeDay),
        tr(Key::MissionEditorTimeNight),
    ][time_index(m)];
    let limit = m
        .time_limit
        .map(|s| {
            format!(
                " · {}",
                trf(
                    Key::MissionEditorLimitSuffix,
                    &[&format!("{}:{:02}", s / 60, s % 60)]
                )
            )
        })
        .unwrap_or_default();
    vec![
        format!("{} · {time}{limit}", m.area),
        trf(
            Key::MissionEditorAnimalsSummary,
            &[&summary(
                &m.animals,
                tr(Key::MissionEditorEveryAnimalOfArea),
            )],
        ),
        trf(
            Key::MissionEditorWeaponsSummary,
            &[&summary(&m.weapons, tr(Key::MissionEditorNone))],
        ),
        trf(
            Key::MissionEditorEquipmentSummary,
            &[&summary(&m.equipment, tr(Key::MissionEditorNone))],
        ),
    ]
}

/// Whether `m` matches the search `query` (case ignored; empty matches all):
/// its id, name, area, animals, weapons or equipment contain it.
pub(super) fn matches(m: &Mission, query: &str) -> bool {
    let q = query.trim().to_ascii_lowercase();
    q.is_empty()
        || [&m.id, &m.name, &m.area]
            .into_iter()
            .chain(m.animals.iter().chain(&m.weapons).chain(&m.equipment))
            .any(|s| s.to_ascii_lowercase().contains(&q))
}

/// The indices of the missions that match `query`, in list order.
pub(super) fn shown(missions: &[Mission], query: &str) -> Vec<usize> {
    (0..missions.len())
        .filter(|&i| matches(&missions[i], query))
        .collect()
}

/// The animals a kill may name: the mission's own, or the area's when the
/// mission lists none.
pub(super) fn kill_choices(m: &Mission, area_animals: &[String]) -> Vec<String> {
    if m.animals.is_empty() {
        area_animals.to_vec()
    } else {
        m.animals.clone()
    }
}

/// A kill requirement's text: "3 × Rex", or "3 × any of its animals".
pub(super) fn kill_text(k: &Kill) -> String {
    let who = if k.name.is_empty() {
        tr(Key::MissionEditorAnyOfItsAnimals)
    } else {
        k.name.as_str()
    };
    format!("{} × {who}", k.count)
}

/// The time limit on (a default of ten minutes) or off.
pub(super) fn set_limit(m: &mut Mission, on: bool) {
    m.time_limit = on.then_some(m.time_limit.unwrap_or(600));
}

/// After mission `gone` was removed, where the open mission index is.
pub(super) fn open_after_remove(open: Option<usize>, gone: usize) -> Option<usize> {
    match open {
        Some(o) if o == gone => None,
        Some(o) if o > gone => Some(o - 1),
        other => other,
    }
}

fn button(ui: &mut egui::Ui, text: &str) -> bool {
    ui.add(egui::Button::new(text).min_size(egui::vec2(110.0, TOUCH)))
        .clicked()
}

/// A tick list over `all` (names kept from another game stay, marked): a
/// full-width row to tap for each. The summary is the header; whether the
/// list changed.
fn picks(
    ui: &mut egui::Ui,
    salt: impl std::hash::Hash + std::fmt::Debug,
    title: &str,
    list: &mut Vec<String>,
    all: &[String],
    none: &str,
) -> bool {
    let mut changed = false;
    if !title.is_empty() {
        ui.label(RichText::new(title).color(theme::text()));
    }
    egui::CollapsingHeader::new(summary(list, none))
        .id_salt(salt)
        .show(ui, |ui| {
            if all.is_empty() && list.is_empty() {
                ui.label(RichText::new(tr(Key::MissionEditorNothingToPick)).color(theme::dim()));
            }
            for (n, here) in with_missing(all, list) {
                let on = list.iter().any(|x| x.eq_ignore_ascii_case(&n));
                let text = if here {
                    n.clone()
                } else {
                    trf(Key::MissionEditorNotInThisGame, &[&n])
                };
                let row = ui.add(
                    egui::Button::selectable(on, text)
                        .min_size(egui::vec2(ui.available_width(), TOUCH)),
                );
                if row.clicked() {
                    set(list, &n, !on);
                    changed = true;
                }
            }
        });
    changed
}

/// The phone's tick-row picker, for the shared blocks.
fn phone_pick(
    ui: &mut egui::Ui,
    salt: String,
    list: &mut Vec<String>,
    all: &[String],
    none: &str,
) -> bool {
    picks(ui, salt, "", list, all, none)
}

/// One mission on the phone, in the PC form's creation order (see
/// [`super::missions::mission_ui`]): the id and name, the type, the area and
/// time, the start, dinosaurs, roster, ambients, weapons and equipment, the
/// unlocking missions, and last the win and time limit.
fn editor(
    ui: &mut egui::Ui,
    k: usize,
    m: &mut Mission,
    o: &Offer,
    map: &mut dyn FnMut(&mut egui::Ui, &mut Mission, &[String]),
) {
    let animals_here = o.animals_on(&m.area);
    let equipment: Vec<String> = EQUIPMENT.iter().map(|e| e.to_string()).collect();
    ui.label(RichText::new(tr(Key::MissionEditorFieldId)).color(theme::text()));
    phone_size(ui, |ui| {
        ui.add(egui::TextEdit::singleline(&mut m.id).desired_width(260.0))
    });
    if !valid_id(m.id.trim()) {
        ui.label(RichText::new(tr(Key::MissionEditorIdRule)).color(theme::red()));
    }
    ui.label(RichText::new(tr(Key::MissionEditorFieldName)).color(theme::text()));
    phone_size(ui, |ui| {
        ui.add(
            egui::TextEdit::singleline(&mut m.name)
                .desired_width(260.0)
                .hint_text(tr(Key::MissionEditorNameHint)),
        )
    });
    mission_kind::type_ui(ui, m);
    ui.label(RichText::new(tr(Key::MissionEditorFieldArea)).color(theme::text()));
    let kept = std::slice::from_ref(&m.area).to_vec();
    for (a, here) in with_missing(&o.names.areas, &kept) {
        let text = if here {
            a.clone()
        } else {
            trf(Key::MissionEditorNotInThisGame, &[&a])
        };
        let on = m.area.eq_ignore_ascii_case(&a);
        let row = ui.add(
            egui::Button::selectable(on, text).min_size(egui::vec2(ui.available_width(), TOUCH)),
        );
        if row.clicked() && !on {
            m.area = a;
        }
    }
    ui.label(RichText::new(tr(Key::MissionEditorTimeOfDay)).color(theme::text()));
    ui.horizontal(|ui| {
        let now = time_index(m);
        for (i, name) in [
            tr(Key::MissionEditorTimeDawn),
            tr(Key::MissionEditorTimeDay),
            tr(Key::MissionEditorTimeNight),
        ]
        .into_iter()
        .enumerate()
        {
            let b =
                ui.add(egui::Button::selectable(now == i, name).min_size(egui::vec2(90.0, TOUCH)));
            if b.clicked() {
                set_time(m, i);
            }
        }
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
    mission_kind::start_ui(ui, k, m, &lists, &mut phone_pick);
    mission_kind::dinos_ui(ui, k, m, &lists, &mut phone_pick);
    mission_kind::roster_ui(ui, k, m, &lists, &mut phone_pick);
    mission_kind::ambients_ui(ui, m);
    mission_brief::briefing_ui(ui, k, m, &lists, &mut phone_pick);
    mission_kind::weapons_ui(ui, k, m, &lists, &mut phone_pick);
    picks(
        ui,
        ("m-equip", k),
        tr(Key::MissionEditorEquipment),
        &mut m.equipment,
        &equipment,
        tr(Key::MissionEditorNone),
    );
    tier_row(ui, m);
    escape_row(ui, m);
    let others: Vec<String> = o
        .ids
        .iter()
        .filter(|id| !id.trim().eq_ignore_ascii_case(m.id.trim()))
        .cloned()
        .collect();
    picks(
        ui,
        ("m-requires", k),
        tr(Key::MissionEditorUnlockedByLong),
        &mut m.requires,
        &others,
        tr(Key::MissionEditorUnlockedByNone),
    );
    mission_kind::win_ui(
        ui,
        k,
        m,
        &lists,
        &mut phone_pick,
        &mut |ui: &mut egui::Ui, m: &mut Mission| {
            let choices = kill_choices(m, &animals_here);
            kills(ui, k, m, &choices);
        },
    );
    ui.label(RichText::new(tr(Key::MissionEditorTimeLimit)).color(theme::text()));
    ui.horizontal(|ui| {
        let mut on = m.time_limit.is_some();
        if phone_size(ui, |ui| ui.checkbox(&mut on, tr(Key::MissionEditorLimit))).changed() {
            set_limit(m, on);
        }
        if let Some(s) = &mut m.time_limit {
            let (lo, hi) = fmt::LIMIT_RANGE;
            phone_size(ui, |ui| {
                ui.add(NumberField::new(s).range(lo..=hi).suffix(" s"))
            });
            ui.label(RichText::new(format!("{}:{:02}", *s / 60, *s % 60)).color(theme::dim()));
        }
    });
}

/// The kill requirements: a count by drag or tap, the animal picked from the
/// mission's, and a Remove, a row each.
fn kills(ui: &mut egui::Ui, k: usize, m: &mut Mission, offered: &[String]) {
    ui.label(RichText::new(tr(Key::MissionEditorKillsBeforeLeaving)).color(theme::text()));
    let mut gone = None;
    for (j, kill) in m.kills.iter_mut().enumerate() {
        ui.group(|ui| {
            ui.horizontal(|ui| {
                let (lo, hi) = fmt::KILL_RANGE;
                phone_size(ui, |ui| {
                    ui.add(
                        NumberField::new(&mut kill.count)
                            .range(lo..=hi)
                            .suffix(" ×"),
                    )
                });
                if button(ui, tr(Key::MissionEditorRemove)) {
                    gone = Some(j);
                }
            });
            egui::CollapsingHeader::new(kill_text(kill))
                .id_salt(("m-kill", k, j))
                .show(ui, |ui| {
                    let options = with_missing(offered, std::slice::from_ref(&kill.name));
                    let mut choose = |ui: &mut egui::Ui, name: String, text: String| {
                        let on = kill.name == name;
                        let row = ui.add(
                            egui::Button::selectable(on, text)
                                .min_size(egui::vec2(ui.available_width(), TOUCH)),
                        );
                        if row.clicked() {
                            kill.name = name;
                        }
                    };
                    choose(
                        ui,
                        String::new(),
                        tr(Key::MissionEditorAnyOfItsAnimals).into(),
                    );
                    for (n, here) in options {
                        let text = if here {
                            n.clone()
                        } else {
                            trf(Key::MissionEditorNotInThisMission, &[&n])
                        };
                        choose(ui, n, text);
                    }
                });
        });
    }
    if let Some(j) = gone {
        m.kills.remove(j);
    }
    if button(ui, tr(Key::MissionEditorAddKill)) {
        m.kills.push(Kill {
            name: String::new(),
            count: 1,
        });
    }
}

/// The panel's body on the phone, below its heading: the list or one
/// mission. `area` is the area a new mission starts on.
/// A mission's map section (see [`super::mission_map::Extras::mission_section`]):
/// the mission's index, its map and the world it edits.
pub(super) type MapSection<'a> =
    dyn FnMut(&mut egui::Ui, &mut World, usize, &mut Mission, &[String]) + 'a;

/// Where [`phone_ui`] notes the pass it last drew an open mission in, and
/// where Back asks it to close it.
fn back_ids() -> (egui::Id, egui::Id) {
    (
        egui::Id::unique("missions-open-pass"),
        egui::Id::unique("missions-close"),
    )
}

/// Goes back to the mission list, if a mission was on show in the last
/// frame; whether one was.
pub(crate) fn close_open_mission(ctx: &egui::Context) -> bool {
    let (open, close) = back_ids();
    let now = ctx.cumulative_pass_nr();
    let shown = ctx.data_mut(|d| {
        let pass: Option<u64> = d.get_temp(open);
        d.remove::<u64>(open);
        pass.is_some_and(|p| p + 1 >= now)
    });
    if shown {
        ctx.data_mut(|d| d.insert_temp(close, true));
    }
    shown
}

/// The phone's mission editor. `map` draws a mission's map section.
pub(super) fn phone_ui(
    ui: &mut egui::Ui,
    w: &mut World,
    names: &Names,
    o: &Offer,
    area: &str,
    map: &mut MapSection<'_>,
) {
    let id = ui.make_persistent_id("missions-touch");
    let mut view: View = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let (open, close) = back_ids();
    if ui.data_mut(|d| d.remove_temp::<bool>(close)).is_some()
        || view.open.is_some_and(|i| i >= w.missions.len())
    {
        view.open = None;
    }
    match view.open {
        Some(k) => open_mission(ui, &mut view, w, names, o, k, map),
        None => list(ui, &mut view, w, names, area),
    }
    let pass = ui.ctx().cumulative_pass_nr();
    ui.data_mut(|d| {
        if view.open.is_some() {
            d.insert_temp(open, pass);
        } else {
            d.remove::<u64>(open);
        }
    });
    ui.data_mut(|d| d.insert_temp(id, view));
}

fn open_mission(
    ui: &mut egui::Ui,
    view: &mut View,
    w: &mut World,
    names: &Names,
    o: &Offer,
    k: usize,
    map: &mut MapSection<'_>,
) {
    if button(ui, "◀ Missions") {
        view.open = None;
        return;
    }
    let mut m = w.missions[k].clone();
    ui.label(RichText::new(label(&m)).color(theme::sand()).strong());
    editor(ui, k, &mut m, o, &mut |ui, m, animals| {
        map(ui, &mut *w, k, m, animals)
    });
    w.missions[k] = m;
    // Findings after the edit, so a fixed field clears at once.
    for f in faults(w, names, k) {
        ui.label(RichText::new(f).color(theme::gold()));
    }
}

fn list(ui: &mut egui::Ui, view: &mut View, w: &mut World, names: &Names, area: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.label(tr(Key::MissionEditorFind));
        phone_size(ui, |ui| {
            ui.add(egui::TextEdit::singleline(&mut view.find).desired_width(220.0))
        });
    });
    let rows = shown(&w.missions, &view.find);
    if w.missions.is_empty() {
        ui.label(RichText::new(tr(Key::MissionEditorNoMissionsYet)).color(theme::dim()));
    } else if rows.is_empty() {
        ui.label(RichText::new(tr(Key::MissionEditorNoMissionMatches)).color(theme::dim()));
    }
    let (mut copy, mut gone) = (None, None);
    // Checked once for all the cards, not per card.
    let found_in = if rows.is_empty() {
        Vec::new()
    } else {
        all_faults(w, names)
    };
    for k in rows {
        let found = found_in.get(k).map_or(0, Vec::len);
        ui.group(|ui| {
            ui.set_width(ui.available_width());
            let title = label(&w.missions[k]);
            ui.label(RichText::new(title).color(theme::text()).strong());
            for line in card_lines(&w.missions[k]) {
                ui.label(RichText::new(line).color(theme::dim()));
            }
            if found > 0 {
                ui.label(
                    RichText::new(trf(Key::MissionEditorToFix, &[&found])).color(theme::warn()),
                );
            }
            ui.horizontal_wrapped(|ui| {
                if button(ui, tr(Key::MissionEditorEdit)) {
                    view.open = Some(k);
                }
                if button(ui, tr(Key::MissionEditorDuplicate)) {
                    copy = Some(k);
                }
                let sure = view.confirm == Some(k);
                if button(
                    ui,
                    if sure {
                        tr(Key::MissionEditorReallyRemove)
                    } else {
                        tr(Key::MissionEditorRemove)
                    },
                ) {
                    if sure {
                        gone = Some(k);
                    } else {
                        view.confirm = Some(k);
                    }
                }
            });
        });
    }
    if let Some(k) = copy {
        duplicate(w, k);
    }
    if let Some(k) = gone {
        remove(w, k);
        view.confirm = None;
        view.open = open_after_remove(view.open, k);
    }
    if names.areas.is_empty() {
        ui.label(RichText::new(tr(Key::MissionEditorNoAreas)).color(theme::dim()));
    } else if button(ui, tr(Key::MissionEditorAddMission)) {
        let m = new_mission(w, area);
        w.missions.push(m);
        w.enabled = true;
        view.open = Some(w.missions.len() - 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use c2_mods::map_group::BuiltGame;
    use c2_mods::mission::kind::{Kind, Roster};
    use c2_mods::world::Marker;

    /// The phone editor is laid out in a headless frame, for a defend with a
    /// roster, and drawing changes nothing.
    #[test]
    fn the_phone_editor_is_laid_out_and_drawing_changes_nothing() {
        let mut m = mission("night", "Night run");
        m.area = "Ravan".into();
        m.entries = vec!["beach".into()];
        m.roster = Some(Roster {
            whitelist: vec!["Rex".into()],
            blacklist: Vec::new(),
        });
        mission_kind::set_kind(&mut m, Kind::Defend);
        let names = Names {
            areas: vec!["Ravan".into()],
            animals: vec!["Rex".into(), "Moa".into()],
            weapons: vec!["Pistol".into()],
            ..Names::default()
        };
        let ids = vec!["night".to_string()];
        let spawns = vec![Marker {
            id: "beach".into(),
            area: "Ravan".into(),
            at: Some([10.0, 10.0]),
        }];
        let offer = Offer {
            names: &names,
            ids: &ids,
            spawns: &spawns,
            extractions: &[],
            groups: &[],
            game: &BuiltGame::default(),
        };
        let before = m.clone();
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            editor(ui, 0, &mut m, &offer, &mut |_, _, _| {});
        });
        out.textures_delta.clear();
        assert_eq!(m, before, "drawing changes nothing");
    }

    #[test]
    fn back_closes_the_open_mission() {
        let mut w = World {
            missions: vec![mission("night", "Night run")],
            ..World::default()
        };
        let names = Names::default();
        let offer = Offer {
            names: &names,
            ids: &[],
            spawns: &[],
            extractions: &[],
            groups: &[],
            game: &BuiltGame::default(),
        };
        let ctx = egui::Context::default();
        let mut open = false;
        let mut frame = |set: bool| {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                let id = ui.make_persistent_id("missions-touch");
                if set {
                    let view = View {
                        open: Some(0),
                        ..View::default()
                    };
                    ui.data_mut(|d| d.insert_temp(id, view));
                }
                phone_ui(ui, &mut w, &names, &offer, "", &mut |_, _, _, _, _| {});
                open = ui
                    .data(|d| d.get_temp::<View>(id))
                    .is_some_and(|v| v.open.is_some());
            });
            out.textures_delta.clear();
            open
        };
        assert!(!frame(false));
        assert!(!close_open_mission(&ctx), "the list: nothing to close");
        assert!(frame(true));
        assert!(close_open_mission(&ctx));
        assert!(!frame(false));
        assert!(!close_open_mission(&ctx));
    }

    fn mission(id: &str, name: &str) -> Mission {
        Mission {
            id: id.into(),
            name: name.into(),
            area: "Ravan".into(),
            ..Mission::default()
        }
    }

    #[test]
    fn a_card_names_the_mission_and_lists_its_picks() {
        let mut m = mission("m1", "");
        assert_eq!(label(&m), "m1");
        m.name = " Hunt ".into();
        assert_eq!(label(&m), "Hunt");
        m.animals = vec!["Rex".into()];
        m.time = "night".into();
        m.time_limit = Some(125);
        let lines = card_lines(&m);
        assert_eq!(lines[0], "Ravan · Night · 2:05 limit");
        assert_eq!(lines[1], "Animals: Rex");
        assert_eq!(lines[2], "Weapons: none");
    }

    #[test]
    fn the_search_matches_names_areas_and_picks_in_any_case() {
        let mut a = mission("m1", "Rex hunt");
        a.weapons = vec!["Crossbow".into()];
        let b = mission("m2", "Quiet");
        let all = vec![a, b];
        assert_eq!(shown(&all, ""), [0, 1]);
        assert_eq!(shown(&all, "  CROSS"), [0]);
        assert_eq!(shown(&all, "ravan"), [0, 1]);
        assert!(shown(&all, "moa").is_empty());
    }

    #[test]
    fn the_time_of_day_round_trips_and_the_default_is_stored_empty() {
        let mut m = mission("m", "");
        assert_eq!(time_index(&m), usize::from(fmt::DEFAULT_TIME));
        set_time(&mut m, 2);
        assert_eq!((m.time.as_str(), time_index(&m)), (TIMES[2], 2));
        set_time(&mut m, usize::from(fmt::DEFAULT_TIME));
        assert!(m.time.is_empty());
        set_time(&mut m, 9);
        assert!(m.time.is_empty());
    }

    #[test]
    fn the_limit_keeps_its_value_and_a_kill_may_name_any_animal() {
        let mut m = mission("m", "");
        set_limit(&mut m, true);
        assert_eq!(m.time_limit, Some(600));
        m.time_limit = Some(90);
        set_limit(&mut m, true);
        assert_eq!(m.time_limit, Some(90));
        set_limit(&mut m, false);
        assert_eq!(m.time_limit, None);
        let area = vec!["Rex".to_string(), "Moa".to_string()];
        assert_eq!(kill_choices(&m, &area), area);
        m.animals = vec!["Moa".into()];
        assert_eq!(kill_choices(&m, &area), ["Moa"]);
        assert_eq!(
            kill_text(&Kill {
                name: String::new(),
                count: 3
            }),
            "3 × Any of its animals"
        );
        assert_eq!(
            kill_text(&Kill {
                name: "Rex".into(),
                count: 1
            }),
            "1 × Rex"
        );
    }

    #[test]
    fn the_open_mission_follows_a_removal() {
        assert_eq!(open_after_remove(Some(2), 2), None);
        assert_eq!(open_after_remove(Some(3), 1), Some(2));
        assert_eq!(open_after_remove(Some(0), 1), Some(0));
        assert_eq!(open_after_remove(None, 0), None);
    }

    /// The list and the editor are laid out in a headless frame without a
    /// clash of ids or a panic, and drawing changes nothing.
    #[test]
    fn the_phone_panel_is_laid_out_and_drawing_changes_nothing() {
        let mut w = World {
            enabled: true,
            ..World::default()
        };
        let mut m = mission("mission-1", "First");
        m.animals = vec!["Rex".into()];
        m.kills = vec![Kill {
            name: "Rex".into(),
            count: 2,
        }];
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
            spawns: &[],
            extractions: &[],
            groups: &[],
            game: &c2_mods::map_group::BuiltGame::default(),
        };
        let ctx = egui::Context::default();
        let before = w.missions.clone();
        let mut view = View::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            list(ui, &mut view, &mut w, &names, "Ravan");
            open_mission(
                ui,
                &mut view,
                &mut w,
                &names,
                &offer,
                0,
                &mut |_, _, _, _, _| {},
            );
        });
        out.textures_delta.clear();
        assert_eq!(w.missions, before);
    }
}
