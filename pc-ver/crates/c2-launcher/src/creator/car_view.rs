//! Interactive 3D `.CAR` software viewport and inspector.
//!
//! Renders via `c2_formats::portrait::render_car_frame` into a cached
//! `egui::TextureHandle` (capped at `MAX_PIXELS = 900.0`).
//! On Desktop (`mode != Mode::Phone`), provides face-flag painting, Undo stack,
//! texture adjustments, animation/sound editors, and safe uniform rescaling.
//! On Android (`mode == Mode::Phone`), provides a streamlined read-only viewer
//! with an animation and sound list at step 2. Either mode can fill the screen.

mod anim_list;
mod fullscreen;
mod phone;
#[cfg(test)]
mod tests_support;

use std::path::PathBuf;

use c2_formats::car::{Car, ANIFX_SLOTS};
use c2_formats::car_edit::{self, TextureAdjust};
use c2_formats::model::face_flags::{DOUBLE_SIDE, MORTAL, OPACITY};
use c2_formats::portrait::{render_car_frame, Tint, View, NO_FACE};
use c2_formats::{gltf, wav};
use eframe::egui::{self, Color32, RichText};

use super::{limits_ui, model_picker, write_png_rgba8, Action, EditorStep, State};
use crate::number_field::NumberField;
use crate::pick::{Intent, Spec, Want};
use crate::{theme, Mode};

const MAX_PIXELS: f32 = 900.0;
const TINT_MORTAL: [f32; 3] = [140.0, 20.0, 20.0];
const TINT_OPACITY: [f32; 3] = [15.0, 115.0, 135.0];
const TINT_DOUBLE: [f32; 3] = [20.0, 125.0, 45.0];
const TINT_HOVER: [f32; 3] = [128.0, 112.0, 0.0];

/// Viewport interaction mode (desktop only; phone stays in `Orbit`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum PaintTool {
    #[default]
    Orbit,
    PaintMortal,
    PaintOpacity,
    PaintDoubleSide,
}

impl PaintTool {
    fn flag(self) -> Option<u16> {
        match self {
            PaintTool::Orbit => None,
            PaintTool::PaintMortal => Some(MORTAL),
            PaintTool::PaintOpacity => Some(OPACITY),
            PaintTool::PaintDoubleSide => Some(DOUBLE_SIDE),
        }
    }
}

#[derive(Clone, PartialEq)]
struct DrawnKey {
    size: [usize; 2],
    anim_idx: Option<usize>,
    frame_key: u32,
    revision: u64,
    camera: [u32; 4],
    hover: Option<u32>,
    overlay: u8,
}

struct Picture {
    key: DrawnKey,
    face: Vec<u32>,
    texture: egui::TextureHandle,
}

/// Persistent state for the 3D `.CAR` workshop.
pub(crate) struct Workshop {
    yaw: f32,
    pitch: f32,
    zoom: f32,
    pan: [f32; 2],
    pub anim_idx: Option<usize>,
    pub phase: f32,
    pub playing: bool,
    last_time: Option<f64>,
    pub tool: PaintTool,
    show_overlay: bool,
    revision: u64,
    hover: Option<u32>,
    undo: Vec<(usize, u16)>,
    picture: Option<Picture>,
    pub tex_adjust: TextureAdjust,
    tex_base: Option<(u32, u32, Vec<u8>)>,
    pub scale_factor: f32,
    pub replace_sound_target: Option<usize>,
    pub car_name_buf: String,
    /// The viewer covers the window.
    fullscreen: bool,
    /// The last message raised while full screen.
    notice: Option<String>,
}

impl Default for Workshop {
    fn default() -> Self {
        Self {
            yaw: 0.6,
            pitch: 0.2,
            zoom: 1.0,
            pan: [0.0; 2],
            anim_idx: None,
            phase: 0.0,
            playing: false,
            last_time: None,
            tool: PaintTool::Orbit,
            show_overlay: true,
            revision: 0,
            hover: None,
            undo: Vec::new(),
            picture: None,
            tex_adjust: TextureAdjust::default(),
            tex_base: None,
            scale_factor: 1.0,
            replace_sound_target: None,
            car_name_buf: String::new(),
            fullscreen: false,
            notice: None,
        }
    }
}

impl Workshop {
    pub(crate) fn reset_for_car(&mut self, car: &Car) {
        self.anim_idx = default_anim(car);
        self.phase = 0.0;
        self.playing = false;
        self.last_time = None;
        self.undo.clear();
        self.hover = None;
        self.picture = None;
        self.tex_adjust = TextureAdjust::default();
        self.tex_base = Some(car_edit::texture_to_rgba8(car));
        self.scale_factor = 1.0;
        self.car_name_buf = car.name();
        self.revision = self.revision.wrapping_add(1);
    }

    pub(crate) fn mark_dirty_tex(&mut self, car: &Car) {
        self.tex_base = Some(car_edit::texture_to_rgba8(car));
        self.tex_adjust = TextureAdjust::default();
        self.revision = self.revision.wrapping_add(1);
    }

    pub(crate) fn reset_camera(&mut self) {
        self.yaw = 0.6;
        self.pitch = 0.2;
        self.zoom = 1.0;
        self.pan = [0.0; 2];
    }

    /// True if face-flag painting tools are allowed for `mode`.
    pub(crate) fn allows_editing(mode: Mode) -> bool {
        mode != Mode::Phone
    }

    /// Apply active paint tool to `face_idx`, pushing onto the undo stack.
    pub(crate) fn apply_paint(&mut self, car: &mut Car, face_idx: usize, mode: Mode) -> bool {
        if !Self::allows_editing(mode) {
            return false;
        }
        let Some(flag) = self.tool.flag() else {
            return false;
        };
        let Some(face) = car.mesh.faces.get(face_idx) else {
            return false;
        };
        let prev = face.flags;
        if car_edit::toggle_face_flag(car, face_idx, flag) {
            self.undo.push((face_idx, prev));
            self.revision = self.revision.wrapping_add(1);
            return true;
        }
        false
    }

    /// Undo the last face-flag edit.
    pub(crate) fn undo_paint(&mut self, car: &mut Car) -> bool {
        let Some((face_idx, prev)) = self.undo.pop() else {
            return false;
        };
        if let Some(face) = car.mesh.faces.get_mut(face_idx) {
            face.flags = prev;
            self.revision = self.revision.wrapping_add(1);
            return true;
        }
        false
    }
}

/// The animation a newly loaded model shows: idle, else walk, else the first.
fn default_anim(car: &Car) -> Option<usize> {
    let find = |word: &str| {
        car.animations
            .iter()
            .position(|a| a.name().to_ascii_lowercase().contains(word))
    };
    (!car.animations.is_empty()).then(|| find("idle").or_else(|| find("walk")).unwrap_or(0))
}

/// Render size for `rect`, scaled down evenly so the longer side fits
/// `MAX_PIXELS` and the model keeps its proportions.
fn picture_size(ctx: &egui::Context, rect: egui::Rect) -> [usize; 2] {
    let size = rect.size() * ctx.pixels_per_point();
    let scale = (MAX_PIXELS / size.max_elem()).min(1.0);
    let px = |v: f32| (v * scale).clamp(32.0, MAX_PIXELS) as usize;
    [px(size.x), px(size.y)]
}

pub(super) fn ui(state: &mut State, ui: &mut egui::Ui, mode: Mode, actions: &mut Vec<Action>) {
    let editable = Workshop::allows_editing(mode);
    let step = state.editor_step;

    if state.car.is_none() {
        state.workshop.fullscreen = false;
        ui.vertical_centered(|ui| {
            model_picker::switcher_ui(state, ui, actions);
            ui.add_space(24.0);
            ui.label(
                RichText::new("No .CAR model loaded")
                    .size(18.0)
                    .color(theme::sand()),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui
                    .button(RichText::new("+ Import .CAR/.GLB/.3DF...").color(theme::gold()))
                    .clicked()
                {
                    actions.push(Action::Pick(
                        Intent::CreatorImportModel,
                        Spec::new(Want::File).filter("3D model", &["car", "3df", "glb"]),
                    ));
                }
                if ui.button("Open .CAR...").clicked() {
                    actions.push(Action::Pick(
                        Intent::CreatorOpenCar,
                        Spec::new(Want::File).filter("Carnivores model", &["car", "CAR"]),
                    ));
                }
            });
        });
        return;
    }

    if state.workshop.fullscreen {
        fullscreen::show(state, ui.ctx(), mode, actions);
        return;
    }

    if !editable {
        // Ensure phone stays read-only even if state changed.
        state.workshop.tool = PaintTool::Orbit;
        phone::show(state, ui, step, actions);
        return;
    }

    // Desktop inspector on the right.
    egui::Panel::right("creator-car-inspector")
        .resizable(true)
        .default_size(320.0)
        .min_size(250.0)
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .show(ui, |ui| {
                    inspector_ui(state, ui, mode, step, actions);
                });
        });

    // Viewport + toolbar + timeline in the remaining space.
    egui::CentralPanel::default().show(ui, |ui| {
        toolbar_ui(state, ui, mode, step, actions);
        ui.add_space(4.0);
        timeline_ui(state, ui);
        ui.add_space(4.0);
        viewport_ui(state, ui, mode, step == EditorStep::ModelLook);
    });
}

fn toolbar_ui(
    state: &mut State,
    ui: &mut egui::Ui,
    mode: Mode,
    step: EditorStep,
    actions: &mut Vec<Action>,
) {
    let editable = Workshop::allows_editing(mode);
    model_picker::switcher_ui(state, ui, actions);
    ui.horizontal_wrapped(|ui| {
        if ui.button("Reset Camera").clicked() {
            state.workshop.reset_camera();
        }
        if ui.button("Full screen").clicked() {
            state.workshop.fullscreen = true;
        }
        if state.project.is_some()
            && step == EditorStep::ModelLook
            && ui
                .button(RichText::new("+ Import .CAR/.GLB/.3DF...").color(theme::gold()))
                .clicked()
        {
            actions.push(Action::Pick(
                Intent::CreatorImportModel,
                Spec::new(Want::File).filter("3D model", &["car", "3df", "glb"]),
            ));
        }
        if editable && step == EditorStep::ModelLook {
            ui.separator();
            let tools = [
                (PaintTool::Orbit, "Orbit"),
                (PaintTool::PaintMortal, "Paint Mortal (Vital)"),
                (PaintTool::PaintOpacity, "Paint Opacity (Cutout)"),
                (PaintTool::PaintDoubleSide, "Paint Double-Side"),
            ];
            for (t, label) in tools {
                let sel = state.workshop.tool == t;
                let col = if sel { theme::gold() } else { theme::text() };
                if ui
                    .selectable_label(sel, RichText::new(label).color(col))
                    .clicked()
                {
                    state.workshop.tool = t;
                }
            }
            ui.checkbox(&mut state.workshop.show_overlay, "Overlay");
            let can_undo = !state.workshop.undo.is_empty();
            if ui
                .add_enabled(can_undo, egui::Button::new("Undo"))
                .clicked()
            {
                if let Some(car) = &mut state.car {
                    if state.workshop.undo_paint(car) {
                        state.car_dirty = true;
                    }
                }
            }
        } else if step == EditorStep::AnimsSounds {
            state.workshop.tool = PaintTool::Orbit;
        }
        if let Some(car) = &state.car {
            ui.separator();
            limits_ui::car_budget_ui(ui, car);
        }
    });
}

/// Move the playing animation on by the time since the last frame.
fn advance(state: &mut State, ctx: &egui::Context) {
    let Some(car) = &state.car else {
        return;
    };
    if state.workshop.playing {
        let now = ctx.input(|i| i.time);
        if let Some(prev) = state.workshop.last_time {
            let dt = (now - prev).clamp(0.0, 0.25) as f32;
            let kps = state
                .workshop
                .anim_idx
                .and_then(|i| car.animations.get(i))
                .map_or(10.0, |a| (a.kps.max(1)) as f32);
            let frames = state
                .workshop
                .anim_idx
                .and_then(|i| car.animations.get(i))
                .map_or(1.0, |a| (a.frames.max(1)) as f32);
            let dur = (frames / kps).max(0.1);
            state.workshop.phase = (state.workshop.phase + dt / dur).fract();
        }
        state.workshop.last_time = Some(now);
        ctx.request_repaint();
    } else {
        state.workshop.last_time = None;
    }
}

fn current_anim_label(state: &State, names: &[String]) -> String {
    match state.workshop.anim_idx {
        Some(i) => names
            .get(i)
            .cloned()
            .unwrap_or_else(|| format!("{i}: (unnamed)")),
        None => "Rest pose".to_string(),
    }
}

/// The entries of the animation drop-down.
fn anim_options_ui(state: &mut State, ui: &mut egui::Ui, names: &[String]) {
    ui.selectable_value(&mut state.workshop.anim_idx, None, "Rest pose");
    for (i, n) in names.iter().enumerate() {
        if ui
            .selectable_value(&mut state.workshop.anim_idx, Some(i), n)
            .clicked()
        {
            state.workshop.phase = 0.0;
        }
    }
}

fn timeline_ui(state: &mut State, ui: &mut egui::Ui) {
    advance(state, ui.ctx());
    let Some(car) = &state.car else {
        return;
    };
    let anim_count = car.animations.len();
    let names = state.anim_names();

    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_id_salt("creator-car-anim")
            .selected_text(current_anim_label(state, &names))
            .show_ui(ui, |ui| anim_options_ui(state, ui, &names));
        if anim_count > 0 {
            let label = if state.workshop.playing {
                "Pause"
            } else {
                "Play"
            };
            if ui.button(label).clicked() {
                state.workshop.toggle_play(anim_count);
            }
            ui.add(
                egui::Slider::new(&mut state.workshop.phase, 0.0..=1.0)
                    .show_value(true)
                    .text("t"),
            );
        }
    });
}

fn viewport_ui(state: &mut State, ui: &mut egui::Ui, mode: Mode, editable: bool) {
    let avail = ui.available_size();
    let desired = egui::vec2(avail.x.max(120.0), avail.y.max(160.0));
    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click_and_drag());

    // Orbit / Pan / Zoom interactions.
    if resp.dragged_by(egui::PointerButton::Primary)
        && (!editable || state.workshop.tool == PaintTool::Orbit)
    {
        let d = resp.drag_delta();
        state.workshop.yaw -= d.x * 0.01;
        state.workshop.pitch = (state.workshop.pitch + d.y * 0.01).clamp(-1.45, 1.45);
    }
    if resp.dragged_by(egui::PointerButton::Secondary)
        || resp.dragged_by(egui::PointerButton::Middle)
    {
        let d = resp.drag_delta();
        state.workshop.pan[0] += d.x;
        state.workshop.pan[1] += d.y;
    }
    if resp.hovered() {
        let scroll = ui.ctx().input(|i| i.smooth_scroll_delta.y);
        if scroll != 0.0 {
            state.workshop.zoom = (state.workshop.zoom * (1.0 + scroll * 0.002)).clamp(0.25, 6.0);
        }
    }
    let zoom_delta = ui.ctx().input(|i| i.zoom_delta());
    if (zoom_delta - 1.0).abs() > 0.001 && resp.hovered() {
        state.workshop.zoom = (state.workshop.zoom * zoom_delta).clamp(0.25, 6.0);
    }

    let size = picture_size(ui.ctx(), rect);

    // Hit-test face under pointer from cached face buffer.
    let face_at = |pos: egui::Pos2, pic: &Picture| -> Option<u32> {
        let nx = (pos.x - rect.left()) / rect.width().max(1.0);
        let ny = (pos.y - rect.top()) / rect.height().max(1.0);
        if !(0.0..1.0).contains(&nx) || !(0.0..1.0).contains(&ny) {
            return None;
        }
        let px = ((nx * pic.key.size[0] as f32) as usize).min(pic.key.size[0].saturating_sub(1));
        let py = ((ny * pic.key.size[1] as f32) as usize).min(pic.key.size[1].saturating_sub(1));
        let idx = pic.face.get(py * pic.key.size[0] + px).copied()?;
        (idx != NO_FACE).then_some(idx)
    };

    if editable && state.workshop.tool != PaintTool::Orbit {
        state.workshop.hover = resp.hover_pos().and_then(|pos| {
            state
                .workshop
                .picture
                .as_ref()
                .and_then(|p| face_at(pos, p))
        });
        if resp.clicked() {
            if let (Some(pos), Some(pic)) = (resp.interact_pointer_pos(), &state.workshop.picture) {
                if let Some(fidx) = face_at(pos, pic) {
                    if let Some(car) = &mut state.car {
                        if state.workshop.apply_paint(car, fidx as usize, mode) {
                            state.car_dirty = true;
                        }
                    }
                }
            }
        }
    } else {
        state.workshop.hover = None;
    }

    let overlay = u8::from(editable && state.workshop.show_overlay);
    let key = DrawnKey {
        size,
        anim_idx: state.workshop.anim_idx,
        frame_key: (state.workshop.phase * 1000.0).round() as u32,
        revision: state.workshop.revision,
        camera: [
            state.workshop.yaw.to_bits(),
            state.workshop.pitch.to_bits(),
            state.workshop.zoom.to_bits(),
            ((state.workshop.pan[0].round() as i16 as i32) << 16
                | (state.workshop.pan[1].round() as i16 as i32 & 0xffff)) as u32,
        ],
        hover: state.workshop.hover,
        overlay,
    };

    let needs_redraw = state.workshop.picture.as_ref().is_none_or(|p| p.key != key);

    if needs_redraw {
        if let Some(car) = &state.car {
            let anim = state.workshop.anim_idx.map(|i| (i, state.workshop.phase));
            let hover = state.workshop.hover;
            let show_overlay = overlay != 0;
            let active_tool = state.workshop.tool;
            let rendered = render_car_frame(
                car,
                anim,
                size,
                View {
                    yaw: state.workshop.yaw,
                    pitch: state.workshop.pitch,
                    zoom: state.workshop.zoom,
                    pan: state.workshop.pan,
                    steady: true,
                    cutout: true,
                    tint: None,
                },
                |fidx| {
                    if hover == Some(fidx) && active_tool != PaintTool::Orbit {
                        return Tint::Add(TINT_HOVER);
                    }
                    if show_overlay {
                        if let Some(f) = car.mesh.faces.get(fidx as usize) {
                            if (f.flags & MORTAL) != 0 {
                                return Tint::Add(TINT_MORTAL);
                            }
                            if (f.flags & OPACITY) != 0 {
                                return Tint::Add(TINT_OPACITY);
                            }
                            if (f.flags & DOUBLE_SIDE) != 0 {
                                return Tint::Add(TINT_DOUBLE);
                            }
                        }
                    }
                    Tint::None
                },
            );
            let img = egui::ColorImage::from_rgba_unmultiplied(size, &rendered.rgba);
            let texture =
                ui.ctx()
                    .load_texture("creator-car-viewport", img, egui::TextureOptions::LINEAR);
            state.workshop.picture = Some(Picture {
                key,
                face: rendered.face,
                texture,
            });
        }
    }

    // Background + rendered image.
    ui.painter().rect_filled(rect, 4.0, theme::well());
    if let Some(pic) = &state.workshop.picture {
        ui.painter().image(
            pic.texture.id(),
            rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    ui.painter().rect_stroke(
        rect,
        4.0,
        egui::Stroke::new(1.0, theme::panel_hi()),
        egui::StrokeKind::Inside,
    );
}

fn inspector_ui(
    state: &mut State,
    ui: &mut egui::Ui,
    mode: Mode,
    step: EditorStep,
    actions: &mut Vec<Action>,
) {
    let Some(car) = state.car.as_mut() else {
        return;
    };

    ui.horizontal(|ui| {
        ui.label("Name:");
        if ui
            .add(egui::TextEdit::singleline(&mut state.workshop.car_name_buf).desired_width(140.0))
            .changed()
        {
            car_edit::set_name(car, &state.workshop.car_name_buf);
            state.car_dirty = true;
        }
    });
    limits_ui::car_budget_ui(ui, car);
    ui.add_space(6.0);

    let show_model_look = step != EditorStep::AnimsSounds;
    let show_anims_sounds = step == EditorStep::AnimsSounds;

    // Texture section.
    if show_model_look {
        egui::CollapsingHeader::new("Texture")
        .default_open(true)
        .show(ui, |ui| {
            ui.label(
                RichText::new("RGB555 colorkey: pure black (0,0,0) is transparent on OPACITY faces; opaque black is protected.")
                    .color(theme::dim())
                    .small(),
            );
            ui.horizontal_wrapped(|ui| {
                if ui.button("Export PNG").clicked() {
                    let (w, h, rgba) = car_edit::texture_to_rgba8(car);
                    let out = export_sidecar_path(state.car_path.as_ref(), "texture.png");
                    match write_png_rgba8(&out, w, h, &rgba) {
                        Ok(()) => actions.push(Action::Note(
                            format!("Exported texture to {}", out.display()),
                            theme::text(),
                        )),
                        Err(e) => actions.push(Action::Note(
                            format!("Export PNG failed: {e}"),
                            theme::red(),
                        )),
                    }
                }
                if ui.button("Import PNG/TGA...").clicked() {
                    actions.push(Action::Pick(
                        Intent::CreatorImportTexture,
                        Spec::new(Want::File).filter("Texture", &["png", "tga", "PNG", "TGA"]),
                    ));
                }
            });
            let adj = &mut state.workshop.tex_adjust;
            ui.add(egui::Slider::new(&mut adj.brightness, -1.0..=1.0).text("Brightness"));
            ui.add(egui::Slider::new(&mut adj.contrast, 0.0..=3.0).text("Contrast"));
            ui.add(egui::Slider::new(&mut adj.hue_deg, -180.0..=180.0).text("Hue"));
            ui.add(egui::Slider::new(&mut adj.saturation, 0.0..=3.0).text("Saturation"));
            ui.add(egui::Slider::new(&mut adj.tint_strength, 0.0..=1.0).text("Tint"));
            let mut rgb = [
                (adj.tint[0] * 255.0).round() as u8,
                (adj.tint[1] * 255.0).round() as u8,
                (adj.tint[2] * 255.0).round() as u8,
            ];
            if ui.color_edit_button_srgb(&mut rgb).changed() {
                adj.tint = [
                    f32::from(rgb[0]) / 255.0,
                    f32::from(rgb[1]) / 255.0,
                    f32::from(rgb[2]) / 255.0,
                ];
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Preview").clicked() || ui.button("Apply").clicked() {
                    if let Some((w, h, base)) = &state.workshop.tex_base {
                        let adjusted = car_edit::adjust_rgba8(base, &state.workshop.tex_adjust);
                        car_edit::replace_texture_rgba8(car, &adjusted, *w, *h);
                        state.workshop.revision = state.workshop.revision.wrapping_add(1);
                        state.car_dirty = true;
                    }
                }
                if ui.button("Reset").clicked() {
                    state.workshop.tex_adjust = TextureAdjust::default();
                    if let Some((w, h, base)) = &state.workshop.tex_base {
                        car_edit::replace_texture_rgba8(car, base, *w, *h);
                        state.workshop.revision = state.workshop.revision.wrapping_add(1);
                    }
                }
            });
        });
    }

    // Animations section.
    if show_anims_sounds {
        egui::CollapsingHeader::new(format!("Animations ({})", car.animations.len()))
            .default_open(true)
            .show(ui, |ui| {
                let sound_labels: Vec<String> = car
                    .sounds
                    .iter()
                    .enumerate()
                    .map(|(i, s)| format!("{i}: {}", s.name()))
                    .collect();
                for i in 0..car.animations.len() {
                    let mut name = car.animations[i].name();
                    let mut kps = car.animations[i].kps;
                    let mut snd = car
                        .anim_sounds
                        .as_ref()
                        .and_then(|t| t.get(i).copied())
                        .unwrap_or(-1);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(format!("#{i}")).color(theme::dim()).small());
                        if ui
                            .add(egui::TextEdit::singleline(&mut name).desired_width(90.0))
                            .changed()
                        {
                            car_edit::set_anim_name(car, i, &name);
                            state.car_dirty = true;
                        }
                        if ui
                            .add(NumberField::new(&mut kps).range(1..=120).suffix(" kps"))
                            .changed()
                        {
                            car_edit::set_anim_kps(car, i, kps);
                            state.car_dirty = true;
                        }
                        if i < ANIFX_SLOTS {
                            egui::ComboBox::from_id_salt(("anifx", i))
                                .width(90.0)
                                .selected_text(if snd < 0 {
                                    "None".into()
                                } else {
                                    sound_labels
                                        .get(snd as usize)
                                        .cloned()
                                        .unwrap_or_else(|| snd.to_string())
                                })
                                .show_ui(ui, |ui| {
                                    if ui.selectable_value(&mut snd, -1, "None").clicked() {
                                        car_edit::set_anim_sound(car, i, -1);
                                        state.car_dirty = true;
                                    }
                                    for (si, sl) in sound_labels.iter().enumerate() {
                                        if ui.selectable_value(&mut snd, si as i32, sl).clicked() {
                                            car_edit::set_anim_sound(car, i, si as i32);
                                            state.car_dirty = true;
                                        }
                                    }
                                });
                        }
                    });
                }
            });

        // Sounds section.
        egui::CollapsingHeader::new(format!("Sounds ({})", car.sounds.len()))
            .default_open(true)
            .show(ui, |ui| {
                let mut remove_idx = None;
                for (i, sound) in car.sounds.iter().enumerate() {
                    let sname = sound.name();
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("#{i} {sname}"));
                        if super::row_button(ui, "Export").clicked() {
                            let out = export_sidecar_path(
                                state.car_path.as_ref(),
                                &format!("sound_{i}.wav"),
                            );
                            let bytes = wav::write_vanilla(&sound.pcm);
                            match std::fs::write(&out, bytes) {
                                Ok(()) => actions.push(Action::Note(
                                    format!("Exported WAV to {}", out.display()),
                                    theme::text(),
                                )),
                                Err(e) => actions.push(Action::Note(
                                    format!("WAV export failed: {e}"),
                                    theme::red(),
                                )),
                            }
                        }
                        if super::row_button(ui, "Replace").clicked() {
                            state.workshop.replace_sound_target = Some(i);
                            actions.push(Action::Pick(
                                Intent::CreatorImportSound,
                                Spec::new(Want::File).filter("WAV audio", &["wav", "WAV"]),
                            ));
                        }
                        if super::row_button(ui, "Remove").clicked() {
                            remove_idx = Some(i);
                        }
                    });
                }
                if let Some(idx) = remove_idx {
                    car_edit::remove_sound(car, idx);
                    state.car_dirty = true;
                }
                if ui.button("Add .WAV...").clicked() {
                    state.workshop.replace_sound_target = None;
                    actions.push(Action::Pick(
                        Intent::CreatorImportSound,
                        Spec::new(Want::File).filter("WAV audio", &["wav", "WAV"]),
                    ));
                }
            });
    }

    // Scale & I/O section.
    if show_model_look {
        egui::CollapsingHeader::new("Scale & I/O")
            .default_open(false)
            .show(ui, |ui| {
                let max_s = car_edit::max_safe_scale(car);
                let slider_hi = if max_s.is_finite() {
                    max_s.clamp(0.1, 10.0)
                } else {
                    10.0
                };
                ui.add(
                    egui::Slider::new(&mut state.workshop.scale_factor, 0.1..=slider_hi)
                        .text("Scale"),
                );
                let safe_label = if max_s.is_finite() {
                    format!("Max safe scale (i16 limit): {max_s:.3}x")
                } else {
                    "Max safe scale: unlimited (no anim keyframes)".to_string()
                };
                let col = if state.workshop.scale_factor <= max_s {
                    theme::dim()
                } else {
                    theme::red()
                };
                ui.label(RichText::new(safe_label).color(col).small());
                if ui.button("Apply Scale").clicked() {
                    match car_edit::rescale(car, state.workshop.scale_factor) {
                        Ok(()) => {
                            state.workshop.scale_factor = 1.0;
                            state.workshop.revision = state.workshop.revision.wrapping_add(1);
                            state.car_dirty = true;
                        }
                        Err(e) => {
                            actions.push(Action::Note(format!("Scale failed: {e}"), theme::red()))
                        }
                    }
                }
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Import .CAR/.3DF/.GLB...").clicked() {
                        actions.push(Action::Pick(
                            Intent::CreatorImportModel,
                            Spec::new(Want::File).filter("3D model", &["car", "3df", "glb"]),
                        ));
                    }
                    if ui.button("Save .CAR").clicked() {
                        actions.push(Action::SaveCar);
                    }
                    if ui.button("Export .GLB").clicked() {
                        let out = export_sidecar_path(state.car_path.as_ref(), "model.glb");
                        match gltf::car_to_glb(car, 1.0)
                            .map_err(|e| e.to_string())
                            .and_then(|bytes| {
                                std::fs::write(&out, bytes).map_err(|e| e.to_string())
                            }) {
                            Ok(()) => actions.push(Action::Note(
                                format!("Exported GLB to {}", out.display()),
                                theme::text(),
                            )),
                            Err(e) => actions.push(Action::Note(
                                format!("GLB export failed: {e}"),
                                theme::red(),
                            )),
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Unpack Folder...").clicked() {
                        actions.push(Action::Pick(
                            Intent::CreatorUnpackDir,
                            Spec::new(Want::Folder),
                        ));
                    }
                    if ui.button("Repack Folder...").clicked() {
                        actions.push(Action::Pick(
                            Intent::CreatorRepackDir,
                            Spec::new(Want::Folder),
                        ));
                    }
                });
                if mode != Mode::Phone {
                    ui.separator();
                    ui.label(
                        RichText::new("Animated .GLB Bake")
                            .color(theme::section())
                            .strong(),
                    );
                    ui.add(egui::Slider::new(&mut state.glb_bake_fps, 5..=60).text("FPS"));
                    ui.add(
                        egui::Slider::new(&mut state.glb_bake_scale, 0.1..=100.0)
                            .logarithmic(true)
                            .text("Scale"),
                    );
                    if ui.button("Import Animated .GLB...").clicked() {
                        actions.push(Action::Pick(
                            Intent::CreatorImportGlbAnimated,
                            Spec::new(Want::File).filter("glTF Binary", &["glb", "GLB"]),
                        ));
                    }
                }
            });
    }
}

fn export_sidecar_path(car_path: Option<&PathBuf>, file_name: &str) -> PathBuf {
    let base = car_path
        .and_then(|p| p.parent())
        .filter(|p| !p.as_os_str().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
    base.join(file_name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_model_shows_idle_then_walk_then_the_first_animation() {
        let pick = |names: &[&str]| default_anim(&tests_support::car(names));
        assert_eq!(pick(&["run", "x_Walk", "x_IDLE1"]), Some(2));
        assert_eq!(pick(&["run", "walk"]), Some(1));
        assert_eq!(pick(&["get", "shot"]), Some(0));
        assert_eq!(pick(&[]), None);
    }

    #[test]
    fn large_viewports_keep_their_proportions() {
        let ctx = egui::Context::default();
        let rect = |w, h| egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h));
        assert_eq!(picture_size(&ctx, rect(1800.0, 900.0)), [900, 450]);
        assert_eq!(picture_size(&ctx, rect(400.0, 300.0)), [400, 300]);
    }

    #[test]
    fn phone_step_two_lists_animations_and_sounds() {
        let mut car = tests_support::car(&["a_run"]);
        car.sounds.push(c2_formats::car::Sound {
            name_raw: [0; 32],
            pcm: vec![0; 44_100],
        });
        let mut state = State {
            car: Some(car),
            editor_step: EditorStep::AnimsSounds,
            ..Default::default()
        };
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(400.0, 800.0),
            )),
            ..Default::default()
        };
        let mut texts = Vec::new();
        for _ in 0..2 {
            let mut out = ctx.run_ui(input.clone(), |scope| {
                ui(&mut state, scope, Mode::Phone, &mut Vec::new());
            });
            out.textures_delta.clear();
            texts = tests_support::texts(&out);
        }
        for shown in ["Animations (1)", "Sounds (1)", "Export", "Full screen"] {
            assert!(texts.iter().any(|t| t == shown), "{shown}: {texts:?}");
        }
    }
}
