//! What a mission's briefing keeps to itself, shared by the PC form
//! ([`super::missions`]) and the phone form ([`super::missions_touch`]): it
//! shows every dinosaur the hunt may bring unless the mission hides some or
//! all of them. The ones the mission is won by killing cannot be hidden.

use c2_core::text::{tr, trf, Key};
use c2_mods::mission::Mission;
use eframe::egui::{self, RichText};

use super::mission_kind::{title, Lists, Pick};
use crate::app::phone_size;
use crate::theme;

fn has(list: &[String], name: &str) -> bool {
    list.iter()
        .any(|n| n.trim().eq_ignore_ascii_case(name.trim()))
}

/// The dinosaurs mission `m` names that its briefing always shows.
fn required(m: &Mission) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let kills = m.kills.iter().map(|k| &k.name);
    for name in m.animals.iter().chain(kills) {
        if !name.trim().is_empty() && m.must_know(name) && !has(&out, name) {
            out.push(name.clone());
        }
    }
    out
}

/// Which dinosaurs the briefing hides.
pub(super) fn briefing_ui(
    ui: &mut egui::Ui,
    k: usize,
    m: &mut Mission,
    lists: &Lists,
    pick: &mut Pick,
) {
    title(ui, tr(Key::MissionEditorHeadingBriefing));
    phone_size(ui, |ui| {
        ui.label(RichText::new(tr(Key::MissionEditorHideDinosTip)).color(theme::dim()));
        ui.checkbox(&mut m.hide_all_dinos, tr(Key::MissionEditorHideAllDinos));
        if !m.hide_all_dinos {
            ui.label(tr(Key::MissionEditorHideDinos));
            let offered: Vec<String> = lists
                .animals
                .iter()
                .filter(|n| !m.must_know(n))
                .cloned()
                .collect();
            // A required one named by hand stays in the recipe until the
            // list is next changed.
            let mut names = m.hidden_dinos.clone();
            names.retain(|n| !m.must_know(n));
            if pick(
                ui,
                format!("mission-hide-{k}"),
                &mut names,
                &offered,
                tr(Key::MissionEditorHideDinosNone),
            ) {
                m.hidden_dinos = names;
            }
        }
        let shown = required(m);
        if !shown.is_empty() {
            let text = trf(Key::MissionEditorHideDinosRequired, &[&shown.join(", ")]);
            ui.label(RichText::new(text).color(theme::dim()));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use c2_mods::mission::Kill;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn mission(kill: &str) -> Mission {
        Mission {
            animals: names(&["Rex", "Moa"]),
            kills: vec![Kill {
                name: kill.into(),
                count: 1,
            }],
            hidden_dinos: names(&["Moa", "Rex"]),
            ..Mission::default()
        }
    }

    /// Draws the block, its picker adding `add`; what the picker was offered.
    fn draw(m: &mut Mission, add: Option<&str>) -> Option<Vec<String>> {
        let animals = names(&["Rex", "Moa", "Raptor"]);
        let lists = Lists {
            animals: &animals,
            weapons: &[],
            starts: &[],
            exits: &[],
            restrictions: &[],
        };
        let mut seen = None;
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            briefing_ui(ui, 0, m, &lists, &mut |_, _, list, offered, _| {
                seen = Some(offered.to_vec());
                list.extend(add.map(String::from));
                add.is_some()
            });
        });
        out.textures_delta.clear();
        seen
    }

    #[test]
    fn a_dinosaur_to_kill_cannot_be_hidden() {
        let mut m = mission("rex");
        assert_eq!(required(&m), ["Rex"]);
        let before = m.clone();
        assert_eq!(draw(&mut m, None), Some(names(&["Moa", "Raptor"])));
        assert_eq!(m, before, "drawing changes nothing");
        // "Any of them" needs each one.
        assert_eq!(required(&mission("")), ["Rex", "Moa"]);
        draw(&mut m, Some("Raptor"));
        assert_eq!(m.hidden_dinos, ["Moa", "Raptor"]);
    }

    #[test]
    fn hiding_all_needs_no_list_and_keeps_it() {
        let mut m = mission("Rex");
        m.hide_all_dinos = true;
        let before = m.clone();
        assert_eq!(draw(&mut m, Some("Raptor")), None);
        assert_eq!(m, before);
    }
}
