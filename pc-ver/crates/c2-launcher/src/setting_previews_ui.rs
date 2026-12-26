//! Interactive setting preview UI widgets for the launcher.
//!
//! Separated cleanly from [`crate::setting_previews`] (metadata registry and
//! background decoder) so the PC hover peek card, PC interactive modal, and
//! Android touch bottom sheet all reuse [`ClipPlayer`] and [`PreviewValue`]
//! directly.
//!
//! No media is decoded at startup. The `"i"` info bubble triggers lazy
//! background decoding only when a hover peek completes (`HOVER_PEEK_DELAY`),
//! when the user clicks to open the pinned PC modal, or when tapped on
//! `Mode::Phone` to open the interactive preview sheet.

use std::f32::consts::{FRAC_PI_2, TAU};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, RichText, Sense, Stroke};

use crate::setting_previews::{
    default_asset_root, localized, PreloadHandle, PreviewMode, PreviewPreloader, PreviewVariant,
    SettingPreviewEntry, SettingPreviewRegistry, VariantMedia,
};
use crate::theme;

/// How long the pointer must stay over an `"i"` info bubble before the
/// lightweight hover peek card appears.
///
/// Tunable delay: bump up to `3000ms` if you want a slower, more deliberate
/// hover activation.
pub const HOVER_PEEK_DELAY: Duration = Duration::from_millis(800);

/// Diameter of the circular `"i"` info-bubble button in logical pixels on PC.
const BUBBLE_SIZE: f32 = 18.0;

/// Touch hit target size for the `"i"` info bubble on `Mode::Phone`.
const PHONE_BUBBLE_HIT_SIZE: f32 = 44.0;

/// Diameter of the visible circular `"i"` badge centered inside the phone hit area.
const PHONE_BUBBLE_BADGE_SIZE: f32 = 26.0;

/// Radius of the radial progress ring drawn around the `"i"` bubble during hover.
const RING_RADIUS: f32 = 11.5;

/// Grace padding around the bubble and peek card before dismissing the peek.
const PEEK_GRACE_MARGIN: f32 = 8.0;

/// Size of the preview media frame inside the lightweight hover peek card.
const PEEK_MEDIA_SIZE: egui::Vec2 = egui::vec2(280.0, 158.0);

/// Width of the full interactive preview modal.
const MODAL_WIDTH: f32 = 460.0;

/// Size of the preview media stage inside the full interactive preview modal.
const MODAL_MEDIA_SIZE: egui::Vec2 = egui::vec2(420.0, 236.0);

/// Poll interval while a background preload worker is still decoding frames.
const PRELOAD_POLL_INTERVAL: Duration = Duration::from_millis(32);

/// Value shown/edited inside a setting preview.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewValue {
    /// Two-state switch preview (`false` = OFF/Disabled, `true` = ON/Enabled).
    Toggle(bool),
    /// Multi-option preview mapped by `rt_tier` (`0` = Low, `1` = Standard, `2` = High).
    Multi(i32),
    /// Read-only showcase preview with no toggle or selector.
    Showcase,
}

/// A saved preview edit waiting for its owning setting row to apply it.
struct PendingCommit {
    setting_key: String,
    value: PreviewValue,
}

struct HoverState {
    setting_key: String,
    start: Instant,
    anchor_rect: egui::Rect,
    current: PreviewValue,
}

struct PeekState {
    setting_key: String,
    anchor_rect: egui::Rect,
    current: PreviewValue,
    card_rect: Option<egui::Rect>,
    preload: PreloadHandle,
    player: ClipPlayer,
}

struct ModalState {
    setting_key: String,
    initial: PreviewValue,
    pending: PreviewValue,
    can_commit: bool,
    phone: bool,
    preload: PreloadHandle,
    player: ClipPlayer,
}

/// Resolves the [`PreviewVariant`] matching `value` for `entry`.
pub fn resolve_variant(
    entry: &SettingPreviewEntry,
    value: PreviewValue,
) -> Option<&PreviewVariant> {
    match (entry.mode, value) {
        (PreviewMode::Toggle, PreviewValue::Toggle(on)) => {
            entry.variants.get(usize::from(on)).or_else(|| entry.variants.first())
        }
        (PreviewMode::Multi, PreviewValue::Multi(tier)) => entry
            .variants
            .iter()
            .find(|v| v.rt_tier == Some(tier))
            .or_else(|| entry.variants.first()),
        (PreviewMode::Showcase, _) => entry.variants.first(),
        _ => entry.variants.first(),
    }
}

/// Reusable animated clip / still image player backed by a single reused
/// [`egui::TextureHandle`].
///
/// Designed for the PC hover peek card, PC interactive modal, and future
/// Phase 4 Android bottom sheets.
pub struct ClipPlayer {
    active_variant_id: String,
    frame_index: usize,
    plays_done: u32,
    last_advance: Instant,
    texture: Option<egui::TextureHandle>,
    uploaded_variant_id: Option<String>,
    uploaded_frame_index: Option<usize>,
}

impl Default for ClipPlayer {
    fn default() -> Self {
        Self::new()
    }
}

impl ClipPlayer {
    /// Creates an idle player with no texture allocated yet.
    pub fn new() -> Self {
        Self {
            active_variant_id: String::new(),
            frame_index: 0,
            plays_done: 0,
            last_advance: Instant::now(),
            texture: None,
            uploaded_variant_id: None,
            uploaded_frame_index: None,
        }
    }

    /// Switches playback to `variant_id`, resetting animation state while
    /// reusing the existing GPU texture handle.
    pub fn switch_variant(&mut self, variant_id: &str) {
        self.active_variant_id.clear();
        self.active_variant_id.push_str(variant_id);
        self.frame_index = 0;
        self.plays_done = 0;
        self.last_advance = Instant::now();
        self.uploaded_frame_index = None;
    }

    /// Releases the cached GPU texture handle and upload metadata immediately.
    pub fn release(&mut self) {
        self.texture = None;
        self.uploaded_variant_id = None;
        self.uploaded_frame_index = None;
    }

    /// Polls `handle`, advances animation frames when ready, uploads the active
    /// frame into the reused texture, and paints it inside a rounded dark frame
    /// with crisp corner badges.
    pub fn paint_media(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        handle: &mut PreloadHandle,
        variant: &PreviewVariant,
        requirement_badge: Option<&str>,
        size: egui::Vec2,
    ) {
        handle.poll();
        if !handle.is_finished() {
            ctx.request_repaint_after(PRELOAD_POLL_INTERVAL);
        }

        if self.active_variant_id != variant.id {
            self.switch_variant(&variant.id);
        }

        let (rect, _resp) = ui.allocate_exact_size(size, Sense::hover());
        let corner = egui::CornerRadius::same(theme::corner().max(6));
        {
            let painter = ui.painter();
            painter.rect_filled(rect, corner, Color32::from_rgb(12, 14, 18));
            painter.rect_stroke(
                rect,
                corner,
                Stroke::new(1.0, theme::panel_hi()),
                egui::StrokeKind::Inside,
            );
        }

        match handle.variant(&variant.id) {
            Some(VariantMedia::Ready(clip)) if !clip.frames.is_empty() => {
                let frame_count = clip.frames.len();
                if self.frame_index >= frame_count {
                    self.frame_index = frame_count - 1;
                }

                // Advance frame timer for multi-frame clips.
                if frame_count > 1 {
                    let done_playing = clip.num_plays != 0 && self.plays_done >= clip.num_plays;
                    if !done_playing {
                        let current_delay = clip
                            .frames
                            .get(self.frame_index)
                            .map_or(Duration::from_millis(100), |f| f.delay)
                            .max(Duration::from_millis(16));
                        let elapsed = self.last_advance.elapsed();
                        if elapsed >= current_delay {
                            let next = self.frame_index + 1;
                            if next >= frame_count {
                                if clip.num_plays == 0 {
                                    self.frame_index = 0;
                                } else {
                                    self.plays_done = self.plays_done.saturating_add(1);
                                    if self.plays_done < clip.num_plays {
                                        self.frame_index = 0;
                                    } else {
                                        self.frame_index = frame_count - 1;
                                    }
                                }
                            } else {
                                self.frame_index = next;
                            }
                            self.last_advance = Instant::now();
                            let next_delay = clip
                                .frames
                                .get(self.frame_index)
                                .map_or(Duration::from_millis(100), |f| f.delay)
                                .max(Duration::from_millis(16));
                            ctx.request_repaint_after(next_delay);
                        } else {
                            let remaining = current_delay.saturating_sub(elapsed);
                            ctx.request_repaint_after(remaining);
                        }
                    }
                }

                let needs_upload = self.uploaded_variant_id.as_deref() != Some(variant.id.as_str())
                    || self.uploaded_frame_index != Some(self.frame_index);

                if needs_upload {
                    if let Some(frame) = clip.frames.get(self.frame_index) {
                        let img = egui::ColorImage::from_rgba_unmultiplied(
                            [frame.width as usize, frame.height as usize],
                            &frame.rgba,
                        );
                        match &mut self.texture {
                            Some(tex) => tex.set(img, egui::TextureOptions::LINEAR),
                            None => {
                                self.texture = Some(ctx.load_texture(
                                    "setting_preview_frame",
                                    img,
                                    egui::TextureOptions::LINEAR,
                                ));
                            }
                        }
                        self.uploaded_variant_id = Some(variant.id.clone());
                        self.uploaded_frame_index = Some(self.frame_index);
                    }
                }

                if let Some(tex) = &self.texture {
                    let tex_size = tex.resolution_vec2();
                    let fit = fit_rect_preserve_aspect(rect.shrink(2.0), tex_size);
                    egui::Image::from_texture(tex)
                        .corner_radius(corner)
                        .paint_at(ui, fit);
                }
            }
            Some(VariantMedia::Ready(_)) | Some(VariantMedia::Unavailable) => {
                // Clean text-only fallback card when media is absent or unavailable.
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    localized("setting_previews.media_unavailable", "Preview unavailable"),
                    egui::FontId::proportional(13.0),
                    theme::dim(),
                );
            }
            None => {
                // Still decoding on background worker thread.
                let spinner_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(24.0, 24.0));
                ui.put(spinner_rect, egui::Spinner::new().size(20.0));
            }
        }

        // Top-left variant corner badge (high-contrast dark translucent pill).
        paint_corner_pill(
            ui.painter(),
            rect.left_top() + egui::vec2(8.0, 8.0),
            egui::Align2::LEFT_TOP,
            variant.badge_text(),
            Color32::from_rgba_unmultiplied(10, 12, 16, 215),
            Color32::from_rgb(248, 250, 252),
            Stroke::new(1.0, Color32::from_white_alpha(48)),
        );

        // Top-right optional requirement badge pill (accent pill).
        if let Some(req) = requirement_badge {
            if !req.is_empty() {
                paint_corner_pill(
                    ui.painter(),
                    rect.right_top() + egui::vec2(-8.0, 8.0),
                    egui::Align2::RIGHT_TOP,
                    req,
                    Color32::from_rgba_unmultiplied(72, 50, 16, 225),
                    theme::gold(),
                    Stroke::new(1.0, theme::gold()),
                );
            }
        }
    }
}

/// Manages hover peek cards, the pinned interactive preview modal, and pending
/// commits back to owning setting rows.
pub struct SettingPreviewUi {
    registry: SettingPreviewRegistry,
    asset_root: PathBuf,
    hover: Option<HoverState>,
    peek: Option<PeekState>,
    modal: Option<ModalState>,
    pending_commit: Option<PendingCommit>,
}

impl Default for SettingPreviewUi {
    fn default() -> Self {
        Self::empty()
    }
}

impl SettingPreviewUi {
    /// Loads the manifest from [`default_asset_root`] without decoding any media.
    pub fn load_default() -> Self {
        let root = default_asset_root();
        let registry = SettingPreviewRegistry::load_from_root(&root)
            .unwrap_or_else(|_| SettingPreviewRegistry::empty());
        Self {
            registry,
            asset_root: root,
            hover: None,
            peek: None,
            modal: None,
            pending_commit: None,
        }
    }

    /// Creates a preview UI with an empty registry (no media, no bubbles).
    pub fn empty() -> Self {
        Self {
            registry: SettingPreviewRegistry::empty(),
            asset_root: PathBuf::new(),
            hover: None,
            peek: None,
            modal: None,
            pending_commit: None,
        }
    }

    /// Creates a preview UI from an explicit registry and asset root.
    pub fn with_registry(registry: SettingPreviewRegistry, asset_root: PathBuf) -> Self {
        Self {
            registry,
            asset_root,
            hover: None,
            peek: None,
            modal: None,
            pending_commit: None,
        }
    }

    /// Consumes a saved modal change for `setting_key`, if one is pending.
    ///
    /// Returns `Some(value)` once, then `None` until the user saves another
    /// change for that setting.
    pub fn take_commit(&mut self, setting_key: &str) -> Option<PreviewValue> {
        let matches = self
            .pending_commit
            .as_ref()
            .is_some_and(|c| c.setting_key == setting_key);
        if matches {
            self.pending_commit.take().map(|c| c.value)
        } else {
            None
        }
    }

    /// Immediately dismisses any active hover, peek card, or modal/bottom
    /// sheet, releasing cached GPU textures and cancelling background preload
    /// worker threads.
    pub fn dismiss_all(&mut self) {
        if let Some(peek) = self.peek.as_mut() {
            peek.player.release();
        }
        if let Some(modal) = self.modal.as_mut() {
            modal.player.release();
        }
        self.hover = None;
        self.peek = None;
        self.modal = None;
    }

    /// Whether any hover progression, peek card, or modal/bottom sheet is open.
    pub fn is_open(&self) -> bool {
        self.modal.is_some() || self.peek.is_some() || self.hover.is_some()
    }

    /// Whether a modal dialog or phone preview sheet is currently open.
    pub fn has_modal(&self) -> bool {
        self.modal.is_some()
    }

    /// Opens the interactive preview modal for `setting_key` without going
    /// through a click (also useful in tests).
    pub fn open_modal(
        &mut self,
        setting_key: &str,
        current: PreviewValue,
        can_commit: bool,
    ) -> bool {
        self.open_modal_inner(setting_key, current, can_commit, false)
    }

    /// Opens the touch-friendly interactive preview bottom sheet for
    /// `setting_key` (`Mode::Phone` and unit tests).
    pub fn open_phone_sheet(
        &mut self,
        setting_key: &str,
        current: PreviewValue,
        can_commit: bool,
    ) -> bool {
        self.open_modal_inner(setting_key, current, can_commit, true)
    }

    fn open_modal_inner(
        &mut self,
        setting_key: &str,
        current: PreviewValue,
        can_commit: bool,
        phone: bool,
    ) -> bool {
        let Some(entry) = self.registry.get(setting_key) else {
            return false;
        };
        let entry_clone = entry.clone();
        self.dismiss_all();
        let preload = PreviewPreloader::start(&entry_clone, self.asset_root.clone());
        let mut player = ClipPlayer::new();
        if let Some(variant) = resolve_variant(&entry_clone, current) {
            player.switch_variant(&variant.id);
        }
        self.modal = Some(ModalState {
            setting_key: setting_key.to_owned(),
            initial: current,
            pending: current,
            can_commit,
            phone,
            preload,
            player,
        });
        true
    }

    /// Renders a circular `"i"` info-bubble button for `setting_key`.
    ///
    /// On `Mode::Full` it uses the compact hover-peek + click modal flow.
    /// On `Mode::Phone` it renders a tap-only 44pt touch target that opens
    /// the interactive preview bottom sheet immediately.
    pub fn info_bubble(
        &mut self,
        ui: &mut egui::Ui,
        setting_key: &str,
        current: PreviewValue,
        can_commit: bool,
        mode: crate::Mode,
    ) {
        if !matches!(mode, crate::Mode::Full | crate::Mode::Phone) {
            return;
        }
        let Some(entry) = self.registry.get(setting_key) else {
            return;
        };

        if mode == crate::Mode::Phone {
            let (rect, response) = ui.allocate_exact_size(
                egui::vec2(PHONE_BUBBLE_HIT_SIZE, PHONE_BUBBLE_HIT_SIZE),
                Sense::click(),
            );
            let pressed = response.is_pointer_button_down_on();
            let center = rect.center();
            let radius = PHONE_BUBBLE_BADGE_SIZE * 0.5;
            let fill = if pressed {
                theme::green()
            } else {
                theme::panel_hi()
            };
            let stroke_color = if pressed {
                theme::yellow()
            } else {
                theme::gold()
            };
            let glyph_color = if pressed {
                theme::bg()
            } else {
                theme::gold()
            };
            let painter = ui.painter();
            painter.circle_filled(center, radius, fill);
            painter.circle_stroke(center, radius, Stroke::new(1.5, stroke_color));
            painter.text(
                center + egui::vec2(0.0, 0.2),
                egui::Align2::CENTER_CENTER,
                "i",
                egui::FontId::proportional(15.0),
                glyph_color,
            );
            if response.clicked() {
                self.open_phone_sheet(setting_key, current, can_commit);
                ui.ctx().request_repaint();
            }
            return;
        }

        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(BUBBLE_SIZE, BUBBLE_SIZE), Sense::click());
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);

        let is_hovered = response.hovered();
        let center = rect.center();
        let radius = BUBBLE_SIZE * 0.5 - 1.0;

        let fill = if is_hovered {
            theme::panel_hi()
        } else {
            theme::button()
        };
        let stroke_color = if is_hovered {
            theme::gold()
        } else {
            theme::dim()
        };
        let glyph_color = if is_hovered {
            theme::gold()
        } else {
            theme::text()
        };

        let painter = ui.painter();
        painter.circle_filled(center, radius, fill);
        painter.circle_stroke(center, radius, Stroke::new(1.0, stroke_color));
        painter.text(
            center + egui::vec2(0.0, 0.2),
            egui::Align2::CENTER_CENTER,
            "i",
            egui::FontId::proportional(11.5),
            glyph_color,
        );

        // Click immediately promotes to the pinned interactive preview modal.
        if response.clicked() {
            let entry_clone = entry.clone();
            self.dismiss_all();
            let preload = PreviewPreloader::start(&entry_clone, self.asset_root.clone());
            let mut player = ClipPlayer::new();
            if let Some(variant) = resolve_variant(&entry_clone, current) {
                player.switch_variant(&variant.id);
            }
            self.modal = Some(ModalState {
                setting_key: setting_key.to_owned(),
                initial: current,
                pending: current,
                can_commit,
                phone: false,
                preload,
                player,
            });
            ui.ctx().request_repaint();
            return;
        }

        // Intentional hover progression while no modal is open.
        if self.modal.is_some() {
            return;
        }

        if is_hovered {
            if let Some(peek) = self.peek.as_mut() {
                if peek.setting_key == setting_key {
                    peek.anchor_rect = rect;
                    peek.current = current;
                    return;
                }
            }

            let entry_clone = entry.clone();
            let now = Instant::now();
            let same_hover = self
                .hover
                .as_ref()
                .is_some_and(|h| h.setting_key == setting_key);
            if same_hover {
                if let Some(hover) = self.hover.as_mut() {
                    hover.anchor_rect = rect;
                    hover.current = current;
                    let elapsed = now.saturating_duration_since(hover.start);
                    let delay = HOVER_PEEK_DELAY.as_secs_f32().max(0.001);
                    let progress = (elapsed.as_secs_f32() / delay).clamp(0.0, 1.0);
                    if elapsed >= HOVER_PEEK_DELAY {
                        self.hover = None;
                        let preload =
                            PreviewPreloader::start(&entry_clone, self.asset_root.clone());
                        let mut player = ClipPlayer::new();
                        if let Some(variant) = resolve_variant(&entry_clone, current) {
                            player.switch_variant(&variant.id);
                        }
                        self.peek = Some(PeekState {
                            setting_key: setting_key.to_owned(),
                            anchor_rect: rect,
                            current,
                            card_rect: None,
                            preload,
                            player,
                        });
                    } else {
                        paint_progress_arc(ui.painter(), center, RING_RADIUS, progress);
                    }
                    ui.ctx().request_repaint();
                }
            } else {
                self.peek = None;
                self.hover = Some(HoverState {
                    setting_key: setting_key.to_owned(),
                    start: now,
                    anchor_rect: rect,
                    current,
                });
                ui.ctx().request_repaint();
            }
        } else if self
            .hover
            .as_ref()
            .is_some_and(|h| h.setting_key == setting_key)
        {
            self.hover = None;
        }
    }

    /// Renders the lightweight hover peek card and/or the pinned interactive
    /// preview modal or phone bottom sheet. Call near the end of
    /// `Launcher::ui` alongside `self.dialogs(&ctx)`.
    pub fn show_overlays(&mut self, ctx: &egui::Context) {
        self.dismiss_stale_hover_or_peek(ctx);

        if let Some(modal) = &self.modal {
            if modal.phone {
                self.show_phone_sheet(ctx);
            } else {
                self.show_modal(ctx);
            }
        } else if self.peek.is_some() {
            self.show_peek(ctx);
        }
    }

    fn dismiss_stale_hover_or_peek(&mut self, ctx: &egui::Context) {
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        if let Some(hover) = &self.hover {
            let keep = pointer.is_some_and(|p| hover.anchor_rect.expand(PEEK_GRACE_MARGIN).contains(p));
            if !keep {
                self.hover = None;
            }
        }
        if let Some(peek) = &self.peek {
            let in_anchor =
                pointer.is_some_and(|p| peek.anchor_rect.expand(PEEK_GRACE_MARGIN).contains(p));
            let in_card = pointer.is_some_and(|p| {
                peek.card_rect
                    .is_some_and(|r| r.expand(PEEK_GRACE_MARGIN).contains(p))
            });
            if !in_anchor && !in_card {
                self.peek = None;
            }
        }
    }

    fn show_peek(&mut self, ctx: &egui::Context) {
        let Some(peek) = self.peek.as_mut() else {
            return;
        };
        let Some(entry) = self.registry.get(&peek.setting_key) else {
            self.peek = None;
            return;
        };
        let Some(variant) = resolve_variant(entry, peek.current) else {
            self.peek = None;
            return;
        };

        let screen = ctx.content_rect();
        let est_size = egui::vec2(PEEK_MEDIA_SIZE.x + 20.0, PEEK_MEDIA_SIZE.y + 82.0);
        let pos = clamp_peek_pos(peek.anchor_rect, est_size, screen);

        let area_resp = egui::Area::new(egui::Id::unique("setting_preview_peek"))
            .order(egui::Order::Tooltip)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(theme::panel())
                    .stroke(Stroke::new(1.0, theme::panel_hi()))
                    .corner_radius(egui::CornerRadius::same(theme::corner().max(6)))
                    .inner_margin(10.0)
                    .shadow(egui::Shadow {
                        offset: [0, 6],
                        blur: 16,
                        spread: 0,
                        color: Color32::from_black_alpha(140),
                    })
                    .show(ui, |ui| {
                        ui.set_width(PEEK_MEDIA_SIZE.x);
                        peek.player.paint_media(
                            ui,
                            ctx,
                            &mut peek.preload,
                            variant,
                            entry.requirement_badge_text(),
                            PEEK_MEDIA_SIZE,
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(entry.title())
                                .size(13.5)
                                .color(theme::sand())
                                .strong(),
                        );
                        let desc = entry.description();
                        if !desc.is_empty() {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(desc).size(11.5).color(theme::dim()),
                                )
                                .wrap(),
                            );
                        }
                    });
            });

        peek.card_rect = Some(area_resp.response.rect);
    }

    fn show_modal(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.modal = None;
            return;
        }

        let Some(modal) = self.modal.as_mut() else {
            return;
        };
        let Some(entry) = self.registry.get(&modal.setting_key).cloned() else {
            self.modal = None;
            return;
        };

        // Dimmed backdrop covering the whole window.
        let screen = ctx.content_rect();
        let mut close_cancel = false;
        let mut save_commit = false;

        egui::Area::new(egui::Id::unique("setting_preview_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter()
                    .rect_filled(rect, 0.0, Color32::from_black_alpha(165));
                if resp.clicked() {
                    close_cancel = true;
                }
            });

        let window_frame = egui::Frame::new()
            .fill(theme::panel())
            .stroke(Stroke::new(1.0, theme::panel_hi()))
            .corner_radius(egui::CornerRadius::same(theme::corner().max(8)))
            .inner_margin(16.0)
            .shadow(egui::Shadow {
                offset: [0, 10],
                blur: 28,
                spread: 0,
                color: Color32::from_black_alpha(180),
            });

        egui::Window::new(entry.title())
            .id(egui::Id::unique("setting_preview_modal"))
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .default_width(MODAL_WIDTH)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .order(egui::Order::Foreground)
            .frame(window_frame)
            .show(ctx, |ui| {
                ui.set_width(MODAL_WIDTH);
                // Header with title and X close button.
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(entry.title())
                            .size(18.0)
                            .color(theme::sand())
                            .strong(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(egui::Button::new(RichText::new("X").size(13.0)).frame(false))
                            .clicked()
                        {
                            close_cancel = true;
                        }
                    });
                });
                ui.add_space(10.0);

                // 16:9 preview stage.
                if let Some(variant) = resolve_variant(&entry, modal.pending) {
                    modal.player.paint_media(
                        ui,
                        ctx,
                        &mut modal.preload,
                        variant,
                        entry.requirement_badge_text(),
                        MODAL_MEDIA_SIZE,
                    );
                }

                ui.add_space(10.0);

                // Short description.
                let desc = entry.description();
                if !desc.is_empty() {
                    ui.add(
                        egui::Label::new(RichText::new(desc).size(13.0).color(theme::text()))
                            .wrap(),
                    );
                    ui.add_space(8.0);
                }

                // Interactive mode-specific control + microcopy.
                match entry.mode {
                    PreviewMode::Toggle => {
                        let mut on = matches!(modal.pending, PreviewValue::Toggle(true));
                        ui.horizontal(|ui| {
                            if paint_toggle_switch(ui, &mut on) {
                                modal.pending = PreviewValue::Toggle(on);
                                if let Some(variant) = resolve_variant(&entry, modal.pending) {
                                    modal.player.switch_variant(&variant.id);
                                }
                                ctx.request_repaint();
                            }
                            ui.label(
                                RichText::new(localized(
                                    "setting_previews.hint_toggle",
                                    "Flip the switch to preview. Tap Save to apply.",
                                ))
                                .size(12.0)
                                .color(theme::dim()),
                            );
                        });
                    }
                    PreviewMode::Multi => {
                        ui.horizontal_wrapped(|ui| {
                            for variant in &entry.variants {
                                if let Some(tier) = variant.rt_tier {
                                    let selected = modal.pending == PreviewValue::Multi(tier);
                                    let text = RichText::new(variant.badge_text()).color(
                                        if selected {
                                            theme::bg()
                                        } else {
                                            theme::text()
                                        },
                                    );
                                    let fill = if selected {
                                        theme::gold()
                                    } else {
                                        theme::button()
                                    };
                                    let btn = egui::Button::new(text)
                                        .fill(fill)
                                        .corner_radius(egui::CornerRadius::same(12))
                                        .min_size(egui::vec2(76.0, 26.0));
                                    if ui.add(btn).clicked() && !selected {
                                        modal.pending = PreviewValue::Multi(tier);
                                        modal.player.switch_variant(&variant.id);
                                        ctx.request_repaint();
                                    }
                                }
                            }
                        });
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(localized(
                                "setting_previews.hint_multi",
                                "Pick an option to preview. Tap Save to apply.",
                            ))
                            .size(12.0)
                            .color(theme::dim()),
                        );
                    }
                    PreviewMode::Showcase => {}
                }

                ui.add_space(12.0);
                ui.separator();
                ui.add_space(8.0);

                // Bottom action bar.
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if entry.mode == PreviewMode::Showcase || !modal.can_commit {
                        let close_label = localized("setting_previews.btn_close", "Close");
                        if ui
                            .add(egui::Button::new(close_label).min_size(egui::vec2(84.0, 28.0)))
                            .clicked()
                        {
                            close_cancel = true;
                        }
                    } else {
                        let dirty = modal.pending != modal.initial;
                        let save_label = localized("setting_previews.btn_save", "Save");
                        let save_text = RichText::new(save_label)
                            .color(if dirty { theme::bg() } else { theme::dim() })
                            .strong();
                        let save_btn = egui::Button::new(save_text)
                            .fill(if dirty {
                                theme::yellow()
                            } else {
                                theme::button()
                            })
                            .min_size(egui::vec2(84.0, 28.0));
                        if ui.add_enabled(dirty, save_btn).clicked() {
                            save_commit = true;
                        }

                        let cancel_label = localized("setting_previews.btn_cancel", "Cancel");
                        if ui
                            .add(egui::Button::new(cancel_label).min_size(egui::vec2(84.0, 28.0)))
                            .clicked()
                        {
                            close_cancel = true;
                        }
                    }
                });
            });

        if save_commit {
            if let Some(mut m) = self.modal.take() {
                m.player.release();
                if m.can_commit && m.pending != m.initial {
                    self.pending_commit = Some(PendingCommit {
                        setting_key: m.setting_key,
                        value: m.pending,
                    });
                    ctx.request_repaint();
                }
            }
        } else if close_cancel {
            self.dismiss_all();
        }
    }

    fn show_phone_sheet(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::BrowserBack))
        {
            self.dismiss_all();
            return;
        }

        let Some(modal) = self.modal.as_mut() else {
            return;
        };
        let Some(entry) = self.registry.get(&modal.setting_key).cloned() else {
            self.dismiss_all();
            return;
        };

        let screen = ctx.content_rect();
        let [_pad_top, pad_bottom, _pad_left, _pad_right] =
            crate::phone::padding(crate::phone::system_insets(), ctx.pixels_per_point());
        let sheet_width = (screen.width() - 16.0).clamp(260.0, 520.0);
        let max_media_w = (sheet_width - 28.0).max(200.0);
        let max_media_h = (screen.height() * 0.36).max(120.0);
        let media_h = (max_media_w * 9.0 / 16.0).min(max_media_h);
        let media_w = media_h * 16.0 / 9.0;
        let media_size = egui::vec2(media_w, media_h);
        let scroll_max_h = (screen.height() - pad_bottom - 170.0).max(140.0);

        let mut close_cancel = false;
        let mut save_commit = false;

        egui::Area::new(egui::Id::unique("setting_preview_phone_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter()
                    .rect_filled(rect, 0.0, Color32::from_black_alpha(175));
                if resp.clicked() {
                    close_cancel = true;
                }
            });

        let sheet_frame = egui::Frame::new()
            .fill(theme::panel())
            .stroke(Stroke::new(1.0, theme::panel_hi()))
            .corner_radius(egui::CornerRadius {
                nw: 14,
                ne: 14,
                sw: 10,
                se: 10,
            })
            .inner_margin(14.0)
            .shadow(egui::Shadow {
                offset: [0, -4],
                blur: 24,
                spread: 0,
                color: Color32::from_black_alpha(190),
            });

        egui::Window::new(entry.title())
            .id(egui::Id::unique("setting_preview_phone_sheet"))
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .default_width(sheet_width)
            .anchor(
                egui::Align2::CENTER_BOTTOM,
                egui::vec2(0.0, -(pad_bottom + 8.0)),
            )
            .order(egui::Order::Foreground)
            .frame(sheet_frame)
            .show(ctx, |ui| {
                ui.set_width(sheet_width);

                // Subtle top grab-handle pill.
                let (handle_row, _) =
                    ui.allocate_exact_size(egui::vec2(ui.available_width(), 10.0), Sense::hover());
                let handle_rect =
                    egui::Rect::from_center_size(handle_row.center(), egui::vec2(38.0, 4.0));
                ui.painter()
                    .rect_filled(handle_rect, 2.0, theme::panel_hi());

                // Header with localized title and touch-sized close button.
                ui.horizontal(|ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(entry.title())
                                .size(18.0)
                                .color(theme::sand())
                                .strong(),
                        )
                        .wrap(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let close_x = egui::Button::new(RichText::new("X").size(15.0))
                            .frame(false)
                            .min_size(egui::vec2(40.0, 40.0));
                        if ui.add(close_x).clicked() {
                            close_cancel = true;
                        }
                    });
                });
                ui.add_space(6.0);

                // Scrollable middle body keeps the bottom action bar reachable in landscape.
                egui::ScrollArea::vertical()
                    .id_salt("setting_preview_phone_scroll")
                    .max_height(scroll_max_h)
                    .show(ui, |ui| {
                        if let Some(variant) = resolve_variant(&entry, modal.pending) {
                            ui.vertical_centered(|ui| {
                                modal.player.paint_media(
                                    ui,
                                    ctx,
                                    &mut modal.preload,
                                    variant,
                                    entry.requirement_badge_text(),
                                    media_size,
                                );
                            });
                        }

                        ui.add_space(10.0);

                        let desc = entry.description();
                        if !desc.is_empty() {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(desc).size(13.5).color(theme::text()),
                                )
                                .wrap(),
                            );
                            ui.add_space(8.0);
                        }

                        match entry.mode {
                            PreviewMode::Toggle => {
                                let mut on = matches!(modal.pending, PreviewValue::Toggle(true));
                                ui.horizontal(|ui| {
                                    if paint_phone_sheet_toggle(ui, &mut on) {
                                        modal.pending = PreviewValue::Toggle(on);
                                        if let Some(variant) =
                                            resolve_variant(&entry, modal.pending)
                                        {
                                            modal.player.switch_variant(&variant.id);
                                        }
                                        ctx.request_repaint();
                                    }
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(localized(
                                                "setting_previews.hint_toggle",
                                                "Flip the switch to preview. Tap Save to apply.",
                                            ))
                                            .size(12.5)
                                            .color(theme::dim()),
                                        )
                                        .wrap(),
                                    );
                                });
                            }
                            PreviewMode::Multi => {
                                ui.horizontal_wrapped(|ui| {
                                    for variant in &entry.variants {
                                        if let Some(tier) = variant.rt_tier {
                                            let selected =
                                                modal.pending == PreviewValue::Multi(tier);
                                            let text = RichText::new(variant.badge_text()).color(
                                                if selected {
                                                    theme::bg()
                                                } else {
                                                    theme::text()
                                                },
                                            );
                                            let fill = if selected {
                                                theme::gold()
                                            } else {
                                                theme::button()
                                            };
                                            let btn = egui::Button::new(text)
                                                .fill(fill)
                                                .corner_radius(egui::CornerRadius::same(16))
                                                .min_size(egui::vec2(88.0, 40.0));
                                            if ui.add(btn).clicked() && !selected {
                                                modal.pending = PreviewValue::Multi(tier);
                                                modal.player.switch_variant(&variant.id);
                                                ctx.request_repaint();
                                            }
                                        }
                                    }
                                });
                                ui.add_space(4.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(localized(
                                            "setting_previews.hint_multi",
                                            "Pick an option to preview. Tap Save to apply.",
                                        ))
                                        .size(12.5)
                                        .color(theme::dim()),
                                    )
                                    .wrap(),
                                );
                            }
                            PreviewMode::Showcase => {}
                        }
                    });

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);

                // Pinned bottom action bar.
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if entry.mode == PreviewMode::Showcase || !modal.can_commit {
                        let close_label = localized("setting_previews.btn_close", "Close");
                        if ui
                            .add(egui::Button::new(close_label).min_size(egui::vec2(104.0, 44.0)))
                            .clicked()
                        {
                            close_cancel = true;
                        }
                    } else {
                        let dirty = modal.pending != modal.initial;
                        let save_label = localized("setting_previews.btn_save", "Save");
                        let save_text = RichText::new(save_label)
                            .color(if dirty { theme::bg() } else { theme::dim() })
                            .strong();
                        let save_btn = egui::Button::new(save_text)
                            .fill(if dirty {
                                theme::yellow()
                            } else {
                                theme::button()
                            })
                            .min_size(egui::vec2(104.0, 44.0));
                        if ui.add_enabled(dirty, save_btn).clicked() {
                            save_commit = true;
                        }

                        let cancel_label = localized("setting_previews.btn_cancel", "Cancel");
                        if ui
                            .add(egui::Button::new(cancel_label).min_size(egui::vec2(104.0, 44.0)))
                            .clicked()
                        {
                            close_cancel = true;
                        }
                    }
                });
            });

        if save_commit {
            if let Some(mut m) = self.modal.take() {
                m.player.release();
                if m.can_commit && m.pending != m.initial {
                    self.pending_commit = Some(PendingCommit {
                        setting_key: m.setting_key,
                        value: m.pending,
                    });
                    ctx.request_repaint();
                }
            }
            self.hover = None;
            self.peek = None;
        } else if close_cancel {
            self.dismiss_all();
        }
    }
}

impl Drop for SettingPreviewUi {
    fn drop(&mut self) {
        self.dismiss_all();
    }
}

/// Renders a standard checkbox on PC modes or a touch-friendly, high-contrast
/// visual pill toggle switch on `Mode::Phone`.
pub fn setting_switch(
    ui: &mut egui::Ui,
    value: &mut bool,
    label: impl Into<egui::WidgetText>,
    mode: crate::Mode,
) -> egui::Response {
    setting_switch_enabled(ui, true, value, label, mode)
}

/// Like [`setting_switch`], with an explicit `enabled` state.
pub fn setting_switch_enabled(
    ui: &mut egui::Ui,
    enabled: bool,
    value: &mut bool,
    label: impl Into<egui::WidgetText>,
    mode: crate::Mode,
) -> egui::Response {
    if mode != crate::Mode::Phone {
        return ui.add_enabled(enabled, egui::Checkbox::new(value, label));
    }

    let widget_text = label.into();
    let mut toggled = false;
    let inner = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (hit_rect, track_resp) = ui.allocate_exact_size(egui::vec2(56.0, 44.0), sense);
        if enabled && track_resp.clicked() {
            toggled = true;
        }

        let wrap_w = ui.available_width().max(60.0);
        let galley = widget_text.into_galley(
            ui,
            Some(egui::TextWrapMode::Wrap),
            wrap_w,
            egui::TextStyle::Body,
        );
        let label_size = egui::vec2(galley.size().x, galley.size().y.max(44.0));
        let (label_rect, label_resp) = ui.allocate_exact_size(label_size, sense);
        if enabled && label_resp.clicked() {
            toggled = true;
        }

        let next_on = if toggled { !*value } else { *value };
        let how_on = ui.ctx().animate_bool_responsive(track_resp.id, next_on);
        let painter = ui.painter();

        let track_rect = egui::Rect::from_center_size(hit_rect.center(), egui::vec2(52.0, 30.0));
        let radius = track_rect.height() * 0.5;
        let alpha = if enabled { 1.0 } else { 0.55 };
        let track_fill = scale_alpha(lerp_color(theme::well(), theme::gold(), how_on), alpha);
        let stroke_color = scale_alpha(
            if next_on {
                theme::gold()
            } else {
                theme::panel_hi()
            },
            alpha,
        );
        painter.rect_filled(track_rect, radius, track_fill);
        painter.rect_stroke(
            track_rect,
            radius,
            Stroke::new(1.5, stroke_color),
            egui::StrokeKind::Inside,
        );

        let knob_x = egui::lerp(
            track_rect.left() + radius..=track_rect.right() - radius,
            how_on,
        );
        let knob_fill = scale_alpha(Color32::from_rgb(248, 250, 252), alpha);
        painter.circle_filled(
            egui::pos2(knob_x, track_rect.center().y),
            radius - 3.5,
            knob_fill,
        );

        let text_color = if enabled { theme::text() } else { theme::dim() };
        let galley_pos = egui::pos2(
            label_rect.left(),
            label_rect.center().y - galley.size().y * 0.5,
        );
        painter.galley(galley_pos, galley, text_color);

        track_resp.union(label_resp)
    });

    let mut response = inner.inner;
    if toggled {
        *value = !*value;
        response.mark_changed();
    }
    response
}

fn scale_alpha(color: Color32, factor: f32) -> Color32 {
    let a = (f32::from(color.a()) * factor.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a)
}

/// Large pill toggle switch inside a 44pt touch hit area for the phone preview sheet.
fn paint_phone_sheet_toggle(ui: &mut egui::Ui, on: &mut bool) -> bool {
    let (hit_rect, response) = ui.allocate_exact_size(egui::vec2(58.0, 44.0), Sense::click());
    let mut changed = false;
    if response.clicked() {
        *on = !*on;
        changed = true;
    }

    let how_on = ui.ctx().animate_bool_responsive(response.id, *on);
    let painter = ui.painter();
    let track_rect = egui::Rect::from_center_size(hit_rect.center(), egui::vec2(54.0, 32.0));
    let radius = track_rect.height() * 0.5;
    let track_fill = lerp_color(theme::well(), theme::gold(), how_on);
    let track_stroke = Stroke::new(1.5, if *on { theme::gold() } else { theme::panel_hi() });
    painter.rect_filled(track_rect, radius, track_fill);
    painter.rect_stroke(track_rect, radius, track_stroke, egui::StrokeKind::Inside);

    let knob_x = egui::lerp(
        track_rect.left() + radius..=track_rect.right() - radius,
        how_on,
    );
    painter.circle_filled(
        egui::pos2(knob_x, track_rect.center().y),
        radius - 3.5,
        Color32::from_rgb(248, 250, 252),
    );
    changed
}

/// Paints a subtle radial progress ring arc clockwise from 12 o'clock.
fn paint_progress_arc(painter: &egui::Painter, center: egui::Pos2, radius: f32, progress: f32) {
    let clamped = progress.clamp(0.0, 1.0);
    let segments = ((clamped * 28.0).ceil() as usize).max(2);
    let mut points = Vec::with_capacity(segments + 1);
    for i in 0..=segments {
        let t = i as f32 / segments as f32;
        let angle = -FRAC_PI_2 + t * clamped * TAU;
        points.push(egui::pos2(
            center.x + angle.cos() * radius,
            center.y + angle.sin() * radius,
        ));
    }
    painter.add(egui::Shape::line(points, Stroke::new(2.0, theme::gold())));
}

/// Paints a rounded pill badge anchored inside a media frame corner.
fn paint_corner_pill(
    painter: &egui::Painter,
    anchor: egui::Pos2,
    align: egui::Align2,
    text: &str,
    fill: Color32,
    text_color: Color32,
    stroke: Stroke,
) {
    let font = egui::FontId::proportional(11.0);
    let galley = painter.layout_no_wrap(text.to_owned(), font, text_color);
    let pad = egui::vec2(7.0, 3.0);
    let size = galley.size() + pad * 2.0;
    let rect = align.anchor_size(anchor, size);
    let corner = egui::CornerRadius::same(10);
    painter.rect_filled(rect, corner, fill);
    painter.rect_stroke(rect, corner, stroke, egui::StrokeKind::Inside);
    painter.galley(rect.min + pad, galley, text_color);
}

/// Custom painted pill toggle switch used in `PreviewMode::Toggle` modals.
fn paint_toggle_switch(ui: &mut egui::Ui, on: &mut bool) -> bool {
    let desired = egui::vec2(44.0, 24.0);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let mut changed = false;
    if response.clicked() {
        *on = !*on;
        changed = true;
    }

    let how_on = ui.ctx().animate_bool_responsive(response.id, *on);
    let painter = ui.painter();
    let radius = rect.height() * 0.5;
    let track_fill = lerp_color(theme::button(), theme::gold(), how_on);
    let track_stroke = Stroke::new(1.0, if *on { theme::gold() } else { theme::panel_hi() });
    painter.rect_filled(rect, radius, track_fill);
    painter.rect_stroke(rect, radius, track_stroke, egui::StrokeKind::Inside);

    let knob_x = egui::lerp(rect.left() + radius..=rect.right() - radius, how_on);
    let knob_center = egui::pos2(knob_x, rect.center().y);
    painter.circle_filled(knob_center, radius - 3.0, Color32::from_rgb(245, 246, 248));
    changed
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgb(ch(a.r(), b.r()), ch(a.g(), b.g()), ch(a.b(), b.b()))
}

/// Fits a texture of `tex_size` inside `bounds` while preserving aspect ratio.
fn fit_rect_preserve_aspect(bounds: egui::Rect, tex_size: egui::Vec2) -> egui::Rect {
    if tex_size.x <= 0.0 || tex_size.y <= 0.0 || bounds.width() <= 0.0 || bounds.height() <= 0.0 {
        return bounds;
    }
    let scale = (bounds.width() / tex_size.x).min(bounds.height() / tex_size.y);
    let fitted = tex_size * scale;
    egui::Rect::from_center_size(bounds.center(), fitted)
}

/// Places the hover peek card near `anchor`, clamped inside `screen`.
fn clamp_peek_pos(anchor: egui::Rect, card_size: egui::Vec2, screen: egui::Rect) -> egui::Pos2 {
    let gap = 8.0;
    let margin = 8.0;
    let mut x = anchor.right() + gap;
    if x + card_size.x > screen.right() - margin {
        x = anchor.left() - gap - card_size.x;
    }
    let mut y = anchor.top() - 12.0;
    let max_x = (screen.right() - card_size.x - margin).max(screen.left() + margin);
    let max_y = (screen.bottom() - card_size.y - margin).max(screen.top() + margin);
    x = x.clamp(screen.left() + margin, max_x);
    y = y.clamp(screen.top() + margin, max_y);
    egui::pos2(x, y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(3)
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."))
    }

    fn test_ui() -> SettingPreviewUi {
        let root = repo_root();
        let reg = SettingPreviewRegistry::load_from_root(&root)
            .unwrap_or_else(|e| panic!("manifest should load: {e}"));
        SettingPreviewUi::with_registry(reg, root)
    }

    #[test]
    fn resolves_variants_for_toggle_multi_and_showcase() {
        let ui = test_ui();

        let toggle_entry = ui.registry.get("blood");
        assert!(toggle_entry.is_some());
        if let Some(entry) = toggle_entry {
            assert_eq!(
                resolve_variant(entry, PreviewValue::Toggle(false)).map(|v| v.id.as_str()),
                Some("off")
            );
            assert_eq!(
                resolve_variant(entry, PreviewValue::Toggle(true)).map(|v| v.id.as_str()),
                Some("on")
            );
        }

        let hunt_entry = ui.registry.get("settings.hunt.enabled");
        assert!(hunt_entry.is_some());
        if let Some(entry) = hunt_entry {
            assert_eq!(
                resolve_variant(entry, PreviewValue::Toggle(false)).map(|v| v.id.as_str()),
                Some("disabled")
            );
            assert_eq!(
                resolve_variant(entry, PreviewValue::Toggle(true)).map(|v| v.id.as_str()),
                Some("enabled")
            );
        }

        let multi_entry = ui.registry.get("overhauled_graphics");
        assert!(multi_entry.is_some());
        if let Some(entry) = multi_entry {
            assert_eq!(
                resolve_variant(entry, PreviewValue::Multi(0)).map(|v| v.id.as_str()),
                Some("low")
            );
            assert_eq!(
                resolve_variant(entry, PreviewValue::Multi(1)).map(|v| v.id.as_str()),
                Some("standard")
            );
            assert_eq!(
                resolve_variant(entry, PreviewValue::Multi(2)).map(|v| v.id.as_str()),
                Some("high")
            );
        }

        let showcase_entry = ui.registry.get("settings.world.missions");
        assert!(showcase_entry.is_some());
        if let Some(entry) = showcase_entry {
            assert_eq!(
                resolve_variant(entry, PreviewValue::Showcase).map(|v| v.id.as_str()),
                Some("showcase")
            );
        }
    }

    #[test]
    fn preview_state_is_isolated_until_saved_and_take_commit_is_one_shot() {
        let mut ui = test_ui();
        assert!(ui.open_modal("blood", PreviewValue::Toggle(false), true));

        // Changing pending state does not commit yet.
        if let Some(modal) = ui.modal.as_mut() {
            modal.pending = PreviewValue::Toggle(true);
        }
        assert_eq!(ui.take_commit("blood"), None);

        // Canceling discards pending state.
        ui.modal = None;
        assert_eq!(ui.take_commit("blood"), None);

        // Saving produces a one-shot PendingCommit consumed by take_commit.
        ui.pending_commit = Some(PendingCommit {
            setting_key: "blood".into(),
            value: PreviewValue::Toggle(true),
        });
        assert_eq!(ui.take_commit("other"), None);
        assert_eq!(ui.take_commit("blood"), Some(PreviewValue::Toggle(true)));
        assert_eq!(ui.take_commit("blood"), None);
    }

    #[test]
    fn unregistered_setting_key_returns_none_and_does_not_open_modal() {
        let mut ui = test_ui();
        assert!(ui.registry.get("unknown.setting.key").is_none());
        assert!(!ui.open_modal("unknown.setting.key", PreviewValue::Toggle(false), true));
        assert!(ui.modal.is_none());
        assert_eq!(ui.take_commit("unknown.setting.key"), None);
    }

    #[test]
    fn phone_sheet_isolates_pending_and_dismiss_all_clears_all_state() {
        let mut ui = test_ui();
        assert!(ui.open_phone_sheet("settings.mobile_card_layout", PreviewValue::Toggle(false), true));
        assert!(ui.is_open());
        assert!(ui.has_modal());
        assert!(ui.modal.as_ref().is_some_and(|m| m.phone));

        if let Some(modal) = ui.modal.as_mut() {
            modal.pending = PreviewValue::Toggle(true);
        }
        assert_eq!(ui.take_commit("settings.mobile_card_layout"), None);

        ui.dismiss_all();
        assert!(!ui.is_open());
        assert!(!ui.has_modal());
        assert!(ui.hover.is_none());
        assert!(ui.peek.is_none());
        assert!(ui.modal.is_none());
        assert_eq!(ui.take_commit("settings.mobile_card_layout"), None);
    }

    #[test]
    fn read_only_phone_sheet_does_not_commit_on_close() {
        let mut ui = test_ui();
        assert!(ui.open_phone_sheet("settings.offer_survival", PreviewValue::Toggle(true), false));
        assert!(ui.modal.as_ref().is_some_and(|m| m.phone && !m.can_commit));
        ui.dismiss_all();
        assert_eq!(ui.take_commit("settings.offer_survival"), None);

        assert!(ui.open_phone_sheet("settings.hands", PreviewValue::Toggle(false), false));
        assert!(ui.modal.as_ref().is_some_and(|m| m.phone && !m.can_commit));
        ui.dismiss_all();
        assert_eq!(ui.take_commit("settings.hands"), None);
    }
}
