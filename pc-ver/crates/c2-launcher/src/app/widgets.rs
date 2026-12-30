//! The window's egui style and the widgets its pages share.

use eframe::egui::{self, RichText};

use super::screen;
use crate::theme;

/// The egui style for the chosen look: colours, square or rounded frames,
/// and monospace text under the DHC look. Called at start-up and when the
/// look changes (the colour functions are read every frame).
pub(crate) fn style(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    let corner = egui::CornerRadius::same(theme::corner());
    v.window_corner_radius = corner;
    v.menu_corner_radius = corner;
    v.panel_fill = theme::bg();
    // Disabled controls stay readable on a phone screen: dimmer, not faded out.
    v.disabled_alpha = 0.7;
    v.window_fill = theme::panel();
    v.extreme_bg_color = theme::well();
    v.faint_bg_color = theme::panel();
    v.override_text_color = Some(theme::text());
    v.hyperlink_color = theme::gold();
    v.selection.bg_fill = theme::green();
    v.selection.stroke.color = theme::gold();
    v.widgets.noninteractive.bg_fill = theme::panel();
    v.widgets.noninteractive.weak_bg_fill = theme::panel();
    v.widgets.noninteractive.bg_stroke.color = theme::panel_hi();
    v.widgets.inactive.bg_fill = theme::button();
    v.widgets.inactive.weak_bg_fill = theme::button();
    v.widgets.hovered.bg_fill = theme::panel_hi();
    v.widgets.hovered.weak_bg_fill = theme::panel_hi();
    v.widgets.hovered.fg_stroke.color = theme::hover();
    v.widgets.active.bg_fill = theme::green();
    v.widgets.active.weak_bg_fill = theme::green();
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = corner;
    }
    ctx.set_visuals(v);
    let family = match theme::look() {
        theme::Look::Dhc => egui::FontFamily::Monospace,
        theme::Look::Legacy | theme::Look::Clean => egui::FontFamily::Proportional,
    };
    let clean = theme::look() == theme::Look::Clean;
    ctx.all_styles_mut(|s| {
        for font in s.text_styles.values_mut() {
            font.family = family.clone();
        }
        // Clean: roomier rows and buttons, easier to hit on a touch screen.
        if clean {
            s.spacing.item_spacing = egui::vec2(8.0, 6.0);
            s.spacing.button_padding = egui::vec2(10.0, 4.0);
            s.spacing.interact_size.y = 24.0;
        }
    });
    screen::scroll_style(ctx);
    screen::touch_style(ctx);
}

pub(super) fn heading(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(20.0).color(theme::sand()).strong());
}

/// A row picking the user's own picture (a PNG of `size`): the file, a
/// warning if it is another size, Browse and Clear. Whether it changed.
pub(super) fn art_picker(
    ui: &mut egui::Ui,
    label: &str,
    size: (u32, u32),
    not_picked: &str,
    slot: &mut Option<std::path::PathBuf>,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(format!("{label} ({}x{} PNG):", size.0, size.1));
        match slot.as_ref() {
            Some(p) => {
                ui.label(RichText::new(p.display().to_string()).color(theme::path()));
                match crate::cia::png_size(p) {
                    Some(s) if s == size => {}
                    Some((w, h)) => {
                        ui.label(RichText::new(format!("is {w}x{h}")).color(theme::red()));
                    }
                    None => {
                        ui.label(RichText::new("not a PNG").color(theme::red()));
                    }
                }
            }
            None => help(ui, not_picked),
        }
        if ui.button("Browse...").clicked() {
            if let Some(p) = crate::pick::FileDialog::new()
                .add_filter(label, &["png"])
                .pick_file()
            {
                *slot = Some(p);
                changed = true;
            }
        }
        if slot.is_some() && ui.small_button("Clear").clicked() {
            *slot = None;
            changed = true;
        }
    });
    changed
}

pub(crate) fn help(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).color(theme::dim()));
}

/// A control's hint: a hover on the PC, and small text beside the control on
/// the phone, which has no hover.
pub(crate) fn hover_or_note(ui: &mut egui::Ui, control: egui::Response, text: &str) {
    if crate::touch::phone() {
        ui.small(RichText::new(text).color(theme::dim()));
    } else {
        control.on_hover_text(text);
    }
}

/// Runs `add` with at least the phone's touch height for its buttons, fields
/// and checkboxes (`interact_size`); on the PC, as it is.
pub(crate) fn phone_size<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    if crate::touch::phone() {
        ui.scope(|ui| {
            let height = &mut ui.spacing_mut().interact_size.y;
            // Android's style may already ask for more (a small interface size).
            *height = height.max(crate::touch::TOUCH);
            add(ui)
        })
        .inner
    } else {
        add(ui)
    }
}

/// A framed box like the game menus' panels.
pub(crate) fn panel<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(theme::panel())
        .stroke(egui::Stroke::new(1.0, theme::panel_hi()))
        .inner_margin(10.0)
        .corner_radius(theme::corner())
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub(super) fn big_button(ui: &mut egui::Ui, text: &str, enabled: bool) -> bool {
    ui.add_enabled(
        enabled,
        egui::Button::new(RichText::new(text).size(18.0).color(theme::gold()).strong())
            .min_size(egui::vec2(180.0, 40.0))
            .fill(theme::green()),
    )
    .clicked()
}

/// A build's BUILD button, with what keeps it greyed out listed under it
/// (owner's report 2026-11-05: greyed out with no reason given).
pub(super) fn build_button(ui: &mut egui::Ui, blockers: &[String], busy: bool) -> bool {
    let go = big_button(ui, "BUILD", blockers.is_empty() && !busy);
    if busy {
        help(ui, "Wait for the current operation to finish.");
    }
    for b in blockers {
        ui.label(RichText::new(format!("Not ready: {b}")).color(theme::red()));
    }
    go
}
