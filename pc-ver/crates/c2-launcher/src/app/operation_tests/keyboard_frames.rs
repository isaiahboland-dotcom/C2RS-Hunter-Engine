//! The keyboard over the instance editor's fields, through whole frames.

use super::phone_frames::Phone;
use super::*;
use crate::app::multiplayer::MultiplayerLaunchMode;
use crate::publish::tests::Temp;
use eframe::egui::{pos2, vec2, Pos2};

/// A phone `height` points tall in the editor of a new instance.
fn editor(t: &Temp, height: f32) -> Phone {
    let path = t.0.join("inst.toml");
    std::fs::write(&path, "[recipe]\nid = 'inst'\nname = 'Inst'\n").unwrap();
    let mut p = Phone::new(height);
    p.app.edit_recipe(&path);
    p.settle();
    p
}

/// Swipes the page up until `label` shows.
fn scroll_to(p: &mut Phone, label: &str) {
    for _ in 0..60 {
        if p.find(label).is_some() {
            return;
        }
        p.scroll(pos2(400.0, 300.0), 60.0);
    }
    panic!("{label} never showed");
}

/// A point in the field right of its label.
fn beside(p: &Phone, label: &str) -> Pos2 {
    let r = p.find(label).expect(label);
    pos2(r.right() + 40.0, r.center().y)
}

#[test]
fn a_field_at_the_bottom_edge_stays_in_view_under_the_keyboard() {
    let t = Temp::new();
    let mut tried = 0;
    // Window heights that put the Version box at different places near the
    // bottom of the page.
    for height in (500..=580).step_by(8) {
        let mut p = editor(&t, height as f32);
        let Some(label) = p.find("Version") else {
            continue;
        };
        p.tap(pos2(label.left() + 40.0, label.bottom() + 24.0), false);
        let Some((rect, shown)) = p.focused() else {
            continue;
        };
        tried += 1;
        assert!(p.up, "{height}");
        assert!(
            shown.height() >= rect.height() - 1.0,
            "{height}: {rect:?} shows only {shown:?}"
        );
    }
    assert!(tried >= 3, "the box was tapped {tried} times");
}

/// Settings > Hunts on the handheld's screen: a box in the middle of the page.
#[test]
fn a_box_in_mid_page_stays_in_view_under_the_keyboard() {
    for slide in [1000, 60] {
        let mut p = Phone::new(480.0);
        p.slide = slide;
        p.app.ui.tab = Tab::Settings;
        p.app.ui.settings_section = settings::Section::Hunts;
        p.settle();
        p.tap_text("256", false);
        let (rect, shown) = p.focused().expect("focused");
        assert!(p.up);
        assert!(
            shown.height() >= rect.height() - 1.0,
            "slide {slide}: {rect:?} shows only {shown:?}"
        );
    }
}

/// Taps the fields beside `labels` in turn; the keyboard must stay.
fn switches(p: &mut Phone, labels: [&str; 2]) {
    p.tap(beside(p, labels[0]), false);
    assert!(p.up, "{}", labels[0]);
    for label in labels.iter().cycle().skip(1).take(4) {
        for one_frame in [false, true] {
            p.tap(beside(p, label), one_frame);
            assert!(p.ctx.text_edit_focused(), "{label}, {one_frame}");
            assert_eq!((p.up, p.closed), (true, 0), "{label}, {one_frame}");
        }
    }
}

fn multiplayer(t: &Temp, mode: MultiplayerLaunchMode) -> Phone {
    let mut p = editor(t, 560.0);
    p.app.cfg.phone_multiplayer = true;
    p.app.cfg.multiplayer = true;
    p.app.ui.multiplayer.mode = mode;
    p.settle();
    p
}

/// A number box takes focus a pass after its tap.
#[test]
fn a_tap_from_a_text_field_to_a_number_and_back_keeps_the_keyboard() {
    let t = Temp::new();
    let mut p = multiplayer(
        &t,
        MultiplayerLaunchMode::Host {
            port: 29170,
            session_name: String::new(),
            bind_ip: std::net::Ipv4Addr::UNSPECIFIED,
            lan_only: true,
            auth_mode: c2_net::lan::host_bind::HostAuthMode::Pin,
            pin: "1234".into(),
        },
    );
    scroll_to(&mut p, "Session:");
    switches(&mut p, ["Session:", "Port:"]);
}

/// egui asks to interrupt the keyboard on each press in a text field.
#[test]
fn a_tap_from_one_text_field_to_another_keeps_the_keyboard() {
    let t = Temp::new();
    let mut p = multiplayer(
        &t,
        MultiplayerLaunchMode::Join {
            addr: "host".into(),
        },
    );
    scroll_to(&mut p, "Password:");
    switches(&mut p, ["Player name:", "Password:"]);
}

#[test]
fn a_swipe_keeps_the_keyboard() {
    let t = Temp::new();
    let mut p = editor(&t, 560.0);
    let label = p.find("Name").expect("Name");
    p.tap(pos2(label.left() + 40.0, label.bottom() + 24.0), false);
    assert!(p.up);
    let (field, _) = p.focused().expect("focused");
    // Over the field, then over bare page.
    for from in [field.center(), pos2(820.0, field.center().y)] {
        p.swipe(from, vec2(0.0, -30.0));
        assert_eq!((p.up, p.closed), (true, 0), "{from:?}");
    }
}

#[test]
fn the_phones_advanced_tab_opens() {
    let t = Temp::new();
    let mut p = editor(&t, 480.0);
    assert!(!p.app.cfg.show_advanced, "a phone has no switch for it");
    p.tap_text("Advanced", false);
    assert_eq!(p.app.ui.tab, Tab::Advanced);
}
