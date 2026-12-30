//! Phone layout of the workshop: the 3D view keeps its own area and the
//! touch-sized controls scroll beside it (landscape) or below it (portrait).

use eframe::egui::{self, RichText};

use super::{anim_list, limits_ui, model_picker, Action, EditorStep, State};
use crate::pick::{Intent, Spec, Want};
use crate::{theme, Mode};

/// Least height of the portrait view, in screen pixels.
const MIN_VIEW_PIXELS: f32 = 300.0;
/// Share of the height that the portrait view takes.
const VIEW_SHARE: f32 = 0.45;

/// Height in points of the view above the controls (portrait).
fn view_height(available: f32, pixels_per_point: f32) -> f32 {
    (available * VIEW_SHARE)
        .max(MIN_VIEW_PIXELS / pixels_per_point.max(0.1))
        .min(available)
}

/// Widths in points of the controls column and, at step 2, of the list column
/// (landscape). The view gets the rest.
fn column_widths(available: f32, with_list: bool) -> (f32, f32) {
    let column = |share: f32, most: f32| (available * share).clamp(200.0, most);
    if with_list {
        (column(0.31, 440.0), column(0.31, 440.0))
    } else {
        (column(0.38, 520.0), 0.0)
    }
}

pub(super) fn show(
    state: &mut State,
    ui: &mut egui::Ui,
    step: EditorStep,
    actions: &mut Vec<Action>,
) {
    let avail = ui.available_size();
    let with_list = step == EditorStep::AnimsSounds;
    if avail.x > avail.y {
        let (controls, list) = column_widths(avail.x, with_list);
        if with_list {
            side_column(ui, "creator-phone-anims", list, |ui| {
                anim_list::list_ui(state, ui, actions);
            });
        }
        side_column(ui, "creator-phone-controls", controls, |ui| {
            controls_ui(state, ui, step, actions);
        });
        egui::CentralPanel::default().show(ui, |ui| view_ui(state, ui));
    } else {
        egui::Panel::top("creator-phone-view")
            .resizable(false)
            .exact_size(view_height(avail.y, ui.ctx().pixels_per_point()))
            .show(ui, |ui| view_ui(state, ui));
        egui::CentralPanel::default().show(ui, |ui| {
            scrolled(ui, |ui| {
                controls_ui(state, ui, step, actions);
                if with_list {
                    ui.separator();
                    anim_list::list_ui(state, ui, actions);
                }
            });
        });
    }
}

fn side_column(ui: &mut egui::Ui, id: &'static str, width: f32, add: impl FnOnce(&mut egui::Ui)) {
    egui::Panel::right(id)
        .resizable(false)
        .exact_size(width)
        .show(ui, |ui| scrolled(ui, add));
}

fn scrolled(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, add);
}

/// The column's controls, most used first. Every row is sized to the column,
/// so nothing is pushed out of it.
fn controls_ui(state: &mut State, ui: &mut egui::Ui, step: EditorStep, actions: &mut Vec<Action>) {
    model_picker::switcher_ui(state, ui, actions);
    animation_ui(state, ui);
    if state.project.is_some() && step == EditorStep::ModelLook {
        let text = RichText::new("+ Import .CAR/.GLB/.3DF...").color(theme::gold());
        if ui.add(egui::Button::new(text).truncate()).clicked() {
            actions.push(Action::Pick(
                Intent::CreatorImportModel,
                Spec::new(Want::File).filter("3D model", &["car", "3df", "glb"]),
            ));
        }
    }
    budget_ui(state, ui);
}

/// The animation drop-down and Play on one row, the time slider below.
fn animation_ui(state: &mut State, ui: &mut egui::Ui) {
    super::advance(state, ui.ctx());
    let names = state.anim_names();
    let count = names.len();
    let touch = ui.spacing().interact_size;
    let gap = ui.spacing().item_spacing.x;

    ui.horizontal(|ui| {
        let play_width = touch.x.max(72.0);
        let width = (ui.available_width() - play_width - gap).max(0.0);
        let label = super::current_anim_label(state, &names);
        // The drop-down truncates to the room it is given, so give it no more.
        ui.allocate_ui(egui::vec2(width, touch.y), |ui| {
            egui::ComboBox::from_id_salt("creator-car-anim")
                .width(width)
                .truncate()
                .selected_text(label)
                .show_ui(ui, |ui| super::anim_options_ui(state, ui, &names));
        });
        let play = if state.workshop.playing {
            "Pause"
        } else {
            "Play"
        };
        let play = egui::Button::new(play).min_size(egui::vec2(play_width, touch.y));
        if ui.add_enabled(count > 0, play).clicked() {
            state.workshop.toggle_play(count);
        }
    });
    if count > 0 {
        ui.scope(|ui| {
            // The value box beside the rail is `interact_size` wide.
            ui.spacing_mut().slider_width = (ui.available_width() - touch.x - gap).max(0.0);
            ui.add(egui::Slider::new(&mut state.workshop.phase, 0.0..=1.0));
        });
    }
}

/// The model's counts against the engine limits, on two short lines.
fn budget_ui(state: &State, ui: &mut egui::Ui) {
    let Some(car) = &state.car else {
        return;
    };
    let mesh = |count: usize, most: usize, unit: &str| {
        RichText::new(format!("{count}/{most} {unit}")).color(limits_ui::car_mesh_color(count))
    };
    let slots = |count: usize, most: usize, unit: &str| {
        RichText::new(format!("{count}/{most} {unit}")).color(limits_ui::car_slot_color(count))
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(mesh(
            car.mesh.vertices.len(),
            limits_ui::VANILLA_MAX_VERTS,
            "vertices",
        ));
        ui.label(mesh(
            car.mesh.faces.len(),
            limits_ui::VANILLA_MAX_FACES,
            "faces",
        ));
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(slots(
            car.animations.len(),
            limits_ui::MAX_ANIMS,
            "animations",
        ));
        ui.label(slots(car.sounds.len(), limits_ui::MAX_SOUNDS, "sounds"));
    });
}

/// The 3D view, with the camera buttons in its top right corner.
fn view_ui(state: &mut State, ui: &mut egui::Ui) {
    let area = ui.available_rect_before_wrap();
    super::viewport_ui(state, ui, Mode::Phone, false);
    let inner = area.shrink(8.0);
    let corner = egui::UiBuilder::new()
        .max_rect(inner)
        .layout(egui::Layout::right_to_left(egui::Align::Min));
    ui.scope_builder(corner, |ui| {
        let size = egui::Vec2::splat(ui.spacing().interact_size.y);
        if ui
            .add(egui::Button::new("Full screen").min_size(size))
            .clicked()
        {
            state.workshop.fullscreen = true;
        }
        if ui
            .add(egui::Button::new("Reset Camera").min_size(size))
            .clicked()
        {
            state.workshop.reset_camera();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portrait_view_keeps_a_usable_height() {
        assert_eq!(view_height(1000.0, 1.0), 450.0);
        assert_eq!(view_height(500.0, 1.0), 300.0);
        assert_eq!(view_height(400.0, 1.5), 200.0);
        assert_eq!(view_height(250.0, 1.0), 250.0);
    }

    #[test]
    fn landscape_columns_leave_room_for_the_view() {
        for width in [700.0, 1000.0, 1400.0, 2000.0] {
            for with_list in [false, true] {
                let (controls, list) = column_widths(width, with_list);
                assert!(
                    width - controls - list >= width * 0.35,
                    "{width} {with_list}"
                );
            }
        }
    }

    #[test]
    fn a_short_landscape_screen_gives_the_view_its_full_height() {
        for step in [EditorStep::ModelLook, EditorStep::AnimsSounds] {
            let mut state = State {
                car: Some(super::super::tests_support::car(&["a_run"])),
                editor_step: step,
                ..Default::default()
            };
            let ctx = egui::Context::default();
            // Touch targets as large as at the smallest phone interface size.
            ctx.all_styles_mut(|s| s.spacing.interact_size = egui::vec2(80.0, 80.0));
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1400.0, 320.0),
                )),
                ..Default::default()
            };
            for _ in 0..2 {
                let mut out = ctx.run_ui(input.clone(), |ui| {
                    super::super::ui(&mut state, ui, Mode::Phone, &mut Vec::new());
                });
                out.textures_delta.clear();
            }
            let picture = state.workshop.picture.as_ref().expect("view drawn");
            let [width, height] = picture.key.size;
            assert!(height >= 280 && width >= 400, "{step:?}: {width}x{height}");
        }
    }

    #[test]
    fn a_long_animation_name_stays_inside_the_controls_column() {
        let name = "RebornAnkylosaurus_idle_long_1";
        let (screen, column) = (1422.0, column_widths(1422.0, true));
        for step in [EditorStep::ModelLook, EditorStep::AnimsSounds] {
            let with_list = step == EditorStep::AnimsSounds;
            let (controls, list) = if with_list {
                column
            } else {
                column_widths(screen, false)
            };
            let mut state = State {
                car: Some(super::super::tests_support::car(&[name])),
                editor_step: step,
                ..Default::default()
            };
            state.workshop.anim_idx = Some(0);
            let ctx = egui::Context::default();
            // The phone's style at a 60% interface size.
            ctx.all_styles_mut(|s| {
                s.spacing.interact_size = egui::vec2(80.0, 80.0);
                s.spacing.button_padding = egui::vec2(14.0, 10.0);
                s.spacing.item_spacing = egui::vec2(10.0, 10.0);
            });
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(screen, 420.0),
                )),
                ..Default::default()
            };
            let mut shapes = Vec::new();
            for _ in 0..3 {
                let mut out = ctx.run_ui(input.clone(), |ui| {
                    super::super::ui(&mut state, ui, Mode::Phone, &mut Vec::new());
                });
                out.textures_delta.clear();
                shapes = out.shapes;
            }
            let right = screen - list;
            let left = right - controls;
            let mut seen = 0;
            for clipped in &shapes {
                let egui::Shape::Text(text) = &clipped.shape else {
                    continue;
                };
                let shown = text.galley.job.text.as_str();
                if shown.ends_with(name) || shown == "Play" || shown.ends_with(" faces") {
                    let rect = text.visual_bounding_rect();
                    assert!(
                        rect.left() >= left && rect.right() <= right,
                        "{step:?} {shown}: {rect:?} outside {left}..{right}"
                    );
                    seen += 1;
                }
                assert_ne!(shown, "t", "{step:?}");
            }
            assert_eq!(seen, 3, "{step:?}");
        }
    }
}
