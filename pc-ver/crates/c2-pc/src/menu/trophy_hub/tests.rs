use super::*;
use c2_core::trophy_collection::{TrophyPlatform, ARCHIVE_CAP_PC_ANDROID};

fn sample_trophy(ctype: i32, score: i32) -> Trophy {
    Trophy {
        ctype,
        weapon: 1,
        phase: 0,
        height: 200,
        weight: 1000,
        score,
        date: (2026 << 20) | (12 << 10) | 25,
        time: (14 << 10) | 30,
        scale: 1.0,
        range: 42.5,
        reserved: [0; 4],
    }
}

#[test]
fn header_and_unit_formatting_match_classic_style() {
    assert_eq!(
        archive_header_text(42, ARCHIVE_CAP_PC_ANDROID),
        "Archive - 42 / 200"
    );
    assert_eq!(room_slot_text(12, ROOM_SLOTS), "12 / 24");

    let (wm, lm) = format_weight_length(2.5, 8.0, 1.0, false);
    assert_eq!(wm, "2.50 T");
    assert_eq!(lm, "8.00 m");

    let (wu, lu) = format_weight_length(0.907, 0.3, 1.0, true);
    assert_eq!(wu, "1.00 t");
    assert_eq!(lu, "1.00 ft");

    let (dm, tm) = format_date_time((2026 << 20) | (12 << 10) | 5, (9 << 10) | 7, false);
    assert_eq!(dm, "5.12.2026");
    assert_eq!(tm, "9:07");

    let (du, _) = format_date_time((2026 << 20) | (12 << 10) | 5, (9 << 10) | 7, true);
    assert_eq!(du, "12.5.2026");
}

#[test]
fn collection_hub_flows_create_rename_move_swap_and_delete() {
    let mut col = TrophyCollection::new(TrophyPlatform::Pc);
    let t1 = sample_trophy(1, 100);
    let t2 = sample_trophy(2, 250);
    assert!(col.archive.push(t1).is_ok());
    assert!(col.archive.push(t2).is_ok());

    // Move archive trophy into a newly created room.
    let r2 = match col.create_room(None) {
        Ok(id) => id,
        Err(e) => panic!("create_room failed: {e}"),
    };
    assert_eq!(col.rename_room(r2, "North Hall".to_owned()), Ok(()));
    assert_eq!(col.move_archive_to_room(0, r2, 0), Ok(()));
    assert_eq!(col.room(r2).and_then(|r| r.trophies[0]), Some(t1));
    assert_eq!(col.archive.trophies, vec![t2]);

    // Atomic swap archive <-> room.
    assert_eq!(
        col.swap_with(TrophySource::Archive { index: 0 }, r2, 0),
        Ok(())
    );
    assert_eq!(col.room(r2).and_then(|r| r.trophies[0]), Some(t2));
    assert_eq!(col.archive.trophies, vec![t1]);

    // Delete from archive.
    assert_eq!(col.delete_from_archive(0), Ok(t1));
    assert!(col.archive.is_empty());

    // Delete non-empty room moving contents to archive.
    assert_eq!(
        col.delete_room(r2, DeleteRoomPolicy::MoveContentsToArchive),
        Ok(1)
    );
    assert_eq!(col.archive.trophies, vec![t2]);
    assert!(col.room(r2).is_none());
}

#[test]
fn wants_text_only_when_renaming_room() {
    let mut st = TrophyHubState::default();
    assert!(!st.wants_text());
    st.modal = Some(HubModal::RoomChoice { room_id: 1 });
    assert!(!st.wants_text());
    st.modal = Some(HubModal::RenameRoom {
        room_id: 1,
        draft: "Trophy Room #1".to_owned(),
    });
    assert!(st.wants_text());
}

#[test]
fn skin_tokens_resolve_registry_alias_variant_and_fallback() {
    let tokens = TrophySkinTokens {
        registry: vec![(0xAA11, 7), (0xBB22, 9)],
        variants: vec![(0xCC33, 12)],
    };

    // Registry token takes precedence.
    let mut reg = sample_trophy(2, 100);
    reg.set_registry_token(0xAA11);
    assert_eq!(tokens.resolve_ctype(&reg), Some(7));

    // Registry alias resolves to owning character index.
    let mut alias = sample_trophy(2, 100);
    alias.set_registry_token(0xBB22);
    assert_eq!(tokens.resolve_ctype(&alias), Some(9));

    // Legacy VARIANTS.TOML token resolves to member character index.
    let mut var = sample_trophy(2, 100);
    var.set_variant_token(0xCC33);
    assert_eq!(tokens.resolve_ctype(&var), Some(12));

    // No token falls back to raw ctype.
    let plain = sample_trophy(5, 100);
    assert_eq!(tokens.resolve_ctype(&plain), Some(5));

    // Empty / invalid ctype returns None.
    let empty = sample_trophy(0, 0);
    assert_eq!(tokens.resolve_ctype(&empty), None);
}

#[test]
fn dhc_theme_respects_recipe_overrides_and_theme_rotation() {
    use c2_formats::dhc_theme::{self as slots, Theme};
    let classic = draw::HubTheme::classic();

    palette::set_overrides(Theme::default());
    palette::set_theme(0);
    let green = draw::HubTheme::dhc();

    let mut custom = Theme::default();
    if let Some(i) = slots::find("hi") {
        custom.set(i, Some([255, 64, 32]));
    }
    if let Some(i) = slots::find("panel") {
        custom.set(i, Some([10, 20, 40]));
    }
    palette::set_overrides(custom);
    let overridden = draw::HubTheme::dhc();
    assert_ne!(overridden.heading, green.heading);
    assert!((overridden.heading[0] - 1.0).abs() < 0.01);
    assert!((overridden.panel_bg[2] - 40.0 / 255.0).abs() < 0.01);

    // Classic palette is never affected by DHC overrides.
    assert_eq!(draw::HubTheme::classic().heading, classic.heading);

    // Reset global palette state.
    palette::set_overrides(Theme::default());
    palette::set_theme(0);
}

#[test]
fn advanced_carousel_geometry_clips_neighbors_and_centers_active() {
    use super::super::terminal::geom::Geom;
    for win in [800.0, 1330.0] {
        let g = Geom::for_width(win);
        let ag = AdvGeom::new(g);
        let (c, info) = (ag.carousel, ag.info);
        // Full width, as the hunt menu's panels, with no left column.
        assert_eq!(c.0, g.l);
        assert_eq!(info.0 + info.2, g.right());
        assert!(c.0 + c.2 < info.0);

        let Some((center, c_lit)) = ag.item(0.0) else {
            panic!("center item missing");
        };
        assert_eq!(center, ag.centre());
        assert!((center.0 + center.2 / 2.0 - (c.0 + c.2 / 2.0)).abs() < 1e-3);
        assert!((c_lit - 1.0).abs() < 1e-4);

        let Some((left, l_lit)) = ag.item(-1.0) else {
            panic!("left neighbor missing");
        };
        let Some((right, r_lit)) = ag.item(1.0) else {
            panic!("right neighbor missing");
        };
        assert!(left.0 < c.0 && right.0 + right.2 > c.0 + c.2);
        assert!(left.2 < center.2 && right.2 < center.2);
        assert!((l_lit - 0.35).abs() < 1e-4);
        assert!((r_lit - 0.35).abs() < 1e-4);

        assert!(ag.item(-2.0).is_none());
        assert!(ag.item(2.0).is_none());

        // The panel's list stays on the panel.
        for r in [
            ag.dino_row(ADV_DINO_VISIBLE_ROWS - 1),
            ag.dino_down(),
            ag.pick_hint(),
        ] {
            assert!(r.0 >= info.0 && r.0 + r.2 <= info.0 + info.2, "{r:?}");
            assert!(r.1 >= info.1 && r.1 + r.3 <= info.1 + info.3, "{r:?}");
        }

        // The buttons' strip is under both panels and above the status bar.
        let strip = ag.strip;
        assert!(c.1 + c.3 < strip.1 && info.1 + info.3 < strip.1);
        assert!(strip.1 + strip.3 <= g.sized(true).status_y());

        // Each set is one row, filled leftwards from the hunt menu's corner.
        let (bar, main) = g.hunt_bar();
        assert_eq!((strip.0, strip.1, strip.2), (bar.0, bar.1, bar.2));
        for row in [
            vec![
                ag.view_btn(true),
                ag.edit_btn(true),
                ag.rename_btn(true),
                ag.delete_btn(),
            ],
            vec![ag.view_btn(false), ag.edit_btn(false), ag.rename_btn(false)],
            vec![ag.dino_move(), ag.dino_archive(), ag.dino_delete()],
            vec![ag.arch_move(), ag.arch_swap(), ag.arch_delete()],
        ] {
            let end = row[row.len() - 1];
            assert!((end.0 + end.2 - (main.0 + main.2)).abs() < 1e-3, "{end:?}");
            for r in &row {
                assert_eq!((r.1, r.3), (main.1, 32.0), "{r:?}");
                assert!(r.0 >= strip.0 && r.1 + r.3 <= strip.1 + strip.3, "{r:?}");
            }
            for pair in row.windows(2) {
                assert!((pair[1].0 - (pair[0].0 + pair[0].2) - 8.0).abs() < 1e-3);
            }
        }
        assert_eq!(ag.view_btn(true).2, 121.0);
        assert_eq!((ag.dino_move().2, ag.arch_move().2), (250.0, 250.0));

        // The chevrons stay where they were.
        assert_eq!((ag.prev().1, ag.next().1), (263.0, 263.0));
    }
}
