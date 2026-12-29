//! The Advanced DHC OS UI's bottom bar (spec §7, §8; ref4): the points
//! remaining, the permits and earnings and the last refusal at the left;
//! at the right the stage's buttons. A red one adds (USE THIS MAP, ADD TO
//! HUNT, REMOVE) and a plain one goes on (NEXT); on the equipment stage
//! the two launch buttons, BEGIN HUNT (red) and the observation probe
//! (yellow).

use c2_core::dhc::prep::Stage;
use c2_core::dhc::terminal::Terminal;

use super::super::skin::{hot, Button, Look};
use super::draw::{PX, SMALL};
use super::palette::*;
use super::prep_draw::{points_colour, PrepGeom};
use super::*;

impl Menu {
    /// The points remaining (orange towards red as the balance is spent),
    /// the permits and earnings, the last refusal, and the buttons.
    pub(super) fn prep_bottom(
        &self,
        out: &mut Vec<Sprite>,
        t: &Terminal,
        pg: PrepGeom,
        stage: Stage,
    ) {
        let b = pg.bottom;
        self.term_panel(out, b);
        let left = t.remaining();
        let pts = c2_core::text::trf(c2_core::text::Key::DhcOsPointsRemaining, &[&left]);
        self.text(
            out,
            b.0 + 12.0,
            b.1 + 10.0,
            PX,
            points_colour(t.score, left),
            &pts,
        );
        let k = t.earnings();
        let line = c2_core::text::trf(
            c2_core::text::Key::DhcOsPermitsEarningsX,
            &[&t.spent(), &format_args!("{k:.2}")],
        );
        self.text(out, b.0 + 12.0, b.1 + 32.0, SMALL, WHITE(), &line);
        if let Some(n) = t.notice {
            let room = pg.buttons_left(stage) - b.0 - 24.0;
            self.term_text(
                out,
                b.0 + 12.0,
                b.1 + 52.0,
                SMALL,
                AMBER(),
                &format!("! {}", n.text()),
                room,
            );
        }
        self.prep_actions(out, t, pg, stage);
    }

    /// The bar's buttons. With the button hints on, each shows its key (the
    /// pad's button while a pad is in use) in parentheses under its label.
    fn prep_actions(&self, out: &mut Vec<Sprite>, t: &Terminal, pg: PrepGeom, stage: Stage) {
        let h = t.rows[t.tab.index()];
        let (allowed, afford, picked) = (
            t.allowed(t.tab, h),
            t.affordable(t.tab, h),
            t.picked(t.tab, h),
        );
        let pad = self.pad_used;
        let finger = self.ui.finger;
        let key = |kb: &'static str, pd: &'static str| match (finger, pad) {
            (true, _) => "",
            (false, true) => pd,
            (false, false) => kb,
        };
        match stage {
            Stage::World => {
                let hint = key("(ENTER)", "(A)");
                self.prep_button(
                    out,
                    pg.button(stage),
                    true,
                    c2_core::text::tr(c2_core::text::Key::DhcOsUseThisWorld),
                    hint,
                );
            }
            Stage::Map => {
                let hint = key("(ENTER)", "(A)");
                let b = pg.button(stage);
                self.prep_button(
                    out,
                    b,
                    allowed && afford,
                    c2_core::text::tr(c2_core::text::Key::DhcOsUseThisMap),
                    hint,
                );
            }
            Stage::Dinos | Stage::Guns => {
                let add = if stage == Stage::Dinos {
                    c2_core::text::tr(c2_core::text::Key::DhcOsAddToHunt)
                } else {
                    c2_core::text::tr(c2_core::text::Key::DhcOsAddToLoadout)
                };
                let label = if picked {
                    c2_core::text::tr(c2_core::text::Key::DhcOsRemove)
                } else {
                    add
                };
                let ok = allowed && (afford || picked);
                self.prep_button(out, pg.button(stage), ok, label, key("(SPACE)", "(A)"));
                if let Some(n) = pg.side_button(stage) {
                    let hot = inside(self.cursor, n);
                    let slot = Button::Neutral.slot(super::super::skin::hot(hot));
                    self.ui_box(out, slot, n, if hot { PANEL() } else { BG() }, MD());
                    let c = if hot { HI() } else { WHITE() };
                    self.button_label(
                        out,
                        n,
                        c2_core::text::tr(c2_core::text::Key::DhcOsNext),
                        key("(ENTER)", "(R)"),
                        c,
                    );
                }
            }
            Stage::Gear => {
                let hunt = pg.button(stage);
                self.prep_button(
                    out,
                    hunt,
                    true,
                    c2_core::text::tr(c2_core::text::Key::DhcOsBeginHunt),
                    key("(F)", "(START)"),
                );
                if let Some(p) = pg.side_button(stage) {
                    let label = if self.pc.advanced_observer != 0 {
                        c2_core::text::tr(c2_core::text::Key::DhcOsDeployObservationProbe)
                    } else {
                        c2_core::text::tr(c2_core::text::Key::DhcOsBeginObserverMode)
                    };
                    let over = inside(self.cursor, p);
                    let fill = if over { PROBE_HI() } else { PROBE() };
                    let slot = Button::Secondary.slot(hot(over));
                    self.ui_box(out, slot, p, fill, YELLOW());
                    self.button_label(out, p, label, key("(O)", "(Y)"), WHITE());
                }
            }
        }
    }

    /// A red action button, greyed when it can't be used.
    pub(super) fn prep_button(
        &self,
        out: &mut Vec<Sprite>,
        b: Rect,
        ok: bool,
        label: &str,
        hint: &str,
    ) {
        let fill = match (ok, inside(self.cursor, b)) {
            (false, _) => PANEL(),
            (true, true) => BUTTON_HI(),
            (true, false) => BUTTON(),
        };
        let look = match ok {
            false => Look::Disabled,
            true => hot(inside(self.cursor, b)),
        };
        let line = if ok { RED() } else { LINE() };
        self.ui_box(out, Button::Primary.slot(look), b, fill, line);
        self.button_label(out, b, label, hint, if ok { WHITE() } else { FAINT() });
    }

    /// A button's label, centred; its key under it in parentheses when
    /// the button hints are on.
    pub(super) fn button_label(
        &self,
        out: &mut Vec<Sprite>,
        b: Rect,
        label: &str,
        hint: &str,
        c: [f32; 4],
    ) {
        let hinted = self.pc.hints != 0;
        let y = if hinted {
            b.1 + 10.0
        } else {
            b.1 + (b.3 - 14.0) / 2.0
        };
        let x = |t: &str, px| b.0 + (b.2 - self.text_width(px, t).min(b.2 - 8.0)) / 2.0;
        self.term_text(out, x(label, PX), y, PX, c, label, b.2 - 8.0);
        if hinted {
            self.text(out, x(hint, SMALL), y + 22.0, SMALL, c, hint);
        }
    }
}
