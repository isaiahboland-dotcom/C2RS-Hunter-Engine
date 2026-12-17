//! Unit tests for `run_ticks` (single-player baseline and multiplayer observer).

use c2_core::area::{Area, TimeOfDay, NO_OBJECT, NO_WATER};
use c2_core::dino::Herd;
use c2_core::game::{Hunt, HuntInput, HuntOptions, Weapons};
use c2_core::player::Player;
use c2_core::rng::MsRand;
use c2_formats::bits::Bits;
use c2_formats::map::{Map, CELLS, HALF_CELLS};
use c2_formats::rsc::Rsc;
use c2_formats::sav::{Save, TrophyItem};

use super::update::run_tick_loop;
use super::TICK_MS;

fn minimal_area() -> Area {
    let map = Map {
        height: vec![64; CELLS],
        texture1: vec![0; CELLS],
        texture2: vec![0; CELLS],
        objects: vec![NO_OBJECT; CELLS],
        flags: vec![0; CELLS],
        light: [vec![128; CELLS], vec![128; CELLS], vec![128; CELLS]],
        water: vec![NO_WATER; CELLS],
        object_height: vec![0; CELLS],
        fogs: vec![0; HALF_CELLS],
        ambient: vec![0; HALF_CELLS],
    };
    let rsc = Rsc {
        fade_rgb: [[0; 3]; 3],
        trans_rgb: [[0; 3]; 3],
        textures: vec![vec![0; 128 * 128]],
        objects: vec![],
        skies: [vec![0; 256 * 256], vec![0; 256 * 256], vec![0; 256 * 256]],
        sky_map: vec![0; 128 * 128],
        fogs: vec![],
        random_sounds: vec![],
        ambients: vec![],
        waters: vec![],
    };
    Area::new(map, rsc, TimeOfDay::Day)
}

fn minimal_hunt(area: &Area) -> Hunt {
    Hunt::new(
        area,
        Player::new(area, (512, 512)),
        Herd::default(),
        Weapons::new(Vec::new(), Vec::new(), Bits::default(), false),
        MsRand::new(1),
        HuntOptions::default(),
        Save {
            player_name_raw: [0; 128],
            reg_number: 0,
            score: 0,
            rank: 0,
            last: Default::default(),
            total: Default::default(),
            bodies: [TrophyItem::default(); 24],
            options: Default::default(),
        },
    )
}

#[test]
fn run_ticks_single_player_accumulator_and_one_shot_inputs() {
    let area = minimal_area();
    let mut hunt = minimal_hunt(&area);
    let mut acc_ms = 0.0f32;
    let mut empty_reload = None;
    let mut pending = HuntInput::default();
    let mut events = Vec::new();

    // 25ms -> 2 ticks of 10ms, 5ms remainder; one-shot inputs only on tick 0.
    let mut hin = HuntInput {
        toggle_map: true,
        call: true,
        ..Default::default()
    };
    hin.controls.mouse = (12.0, -4.0);

    let mut seen_toggles = Vec::new();
    let mut seen_mouse = Vec::new();
    run_tick_loop(
        &mut acc_ms,
        &mut hunt,
        &mut empty_reload,
        &mut pending,
        hin,
        0.025,
        |h, input| {
            seen_toggles.push(input.toggle_map);
            seen_mouse.push(input.controls.mouse);
            h.tick(&area, &[], input, TICK_MS as i32, &mut events);
        },
    );

    assert_eq!(seen_toggles, vec![true, false]);
    assert_eq!(seen_mouse, vec![(12.0, -4.0), (0.0, 0.0)]);
    assert!((acc_ms - 5.0).abs() < 1e-4);
    assert_eq!(hunt.real_time, 20);

    // Huge dt clamps accumulator to 250ms (25 ticks).
    let mut ticks = 0usize;
    run_tick_loop(
        &mut acc_ms,
        &mut hunt,
        &mut empty_reload,
        &mut pending,
        HuntInput::default(),
        10.0,
        |h, input| {
            ticks += 1;
            h.tick(&area, &[], input, TICK_MS as i32, &mut events);
        },
    );
    assert_eq!(ticks, 25);
    assert!((acc_ms - 0.0).abs() < 1e-4);
}

#[cfg(feature = "multiplayer")]
#[test]
fn run_ticks_observer_updates_puppets_from_virtual_link_host() {
    use c2_multiplayer::hnet::clock::Clock;
    use c2_multiplayer::hnet::session::{Host, HostConfig, SessionData};
    use c2_multiplayer::hnet::socket::DatagramSocket;
    use c2_multiplayer::hnet_mods::ModSettings;
    use c2_multiplayer::hnet_proto::clip::ClipTriple;
    use c2_multiplayer::hnet_proto::msg::{
        CreatureFlags, IdEntry, IdKind, IdTable, SoundMode, SpeciesClips, BASE_GAME_MOD,
    };
    use c2_multiplayer::hnet_proto::snapshot::{AiFlags, CreatureEntry, WorldState};
    use c2_multiplayer::hnet_proto::types::{
        ContentId, Engine, Frac8, Heading, Life, Pos, Ref, Scale, Tilt,
    };
    use c2_multiplayer::observer::{
        BoxedObserverClient, ObserverClient, ObserverConfig, ObserverState,
    };
    use c2_multiplayer::sim::{SimClock, VirtualNet, VirtualSocket};
    use c2_multiplayer::synthetic::{SyntheticBase, SYNTHETIC_SPECIES};

    use crate::net::ObserverSession;

    let clock = SimClock::new();
    let net = VirtualNet::new();
    let Ok(host_addr) = "127.0.0.1:29170".parse() else {
        panic!("valid host addr");
    };
    let Ok(client_addr) = "127.0.0.1:40002".parse() else {
        panic!("valid client addr");
    };
    let Ok(host_sock) = net.bind(host_addr) else {
        panic!("bind host");
    };
    let Ok(client_sock) = net.bind(client_addr) else {
        panic!("bind client");
    };

    let mut entries: Vec<IdEntry> = SYNTHETIC_SPECIES
        .iter()
        .map(|(name, clips)| {
            let Some(id) = ContentId::new(name) else {
                panic!("valid content id");
            };
            IdEntry {
                kind: IdKind::Species,
                mod_index: BASE_GAME_MOD,
                id,
                species: Some(SpeciesClips {
                    clips: vec![500; *clips],
                    sounds: SoundMode::Derived,
                }),
            }
        })
        .collect();
    let Some(map_id) = ContentId::new("dh:area1") else {
        panic!("valid map id");
    };
    entries.push(IdEntry {
        kind: IdKind::Map,
        mod_index: BASE_GAME_MOD,
        id: map_id,
        species: None,
    });

    let data = SessionData {
        game_id: "c2-test".to_owned(),
        base_hash: [7u8; 32],
        engine: Engine::Test,
        engine_version: "0.11.0".to_owned(),
        mod_settings: ModSettings::default(),
        mods: Vec::new(),
    };
    let host_cfg = HostConfig::new("TestHost", "Host", data, IdTable { entries });
    let Ok(mut host) = Host::<VirtualSocket, SimClock>::open(host_cfg, host_sock, clock.clone())
    else {
        panic!("open host");
    };

    let mut cfg = ObserverConfig::new("Obs", "0.11.0", "c2-test", [7u8; 32]);
    cfg.engine = Engine::Test;
    let boxed_sock: Box<dyn DatagramSocket> = Box::new(client_sock);
    let boxed_clock: Box<dyn Clock> = Box::new(clock.clone());
    let Ok(client): std::io::Result<BoxedObserverClient> =
        ObserverClient::connect(host_addr, cfg, boxed_sock, boxed_clock)
    else {
        panic!("connect observer");
    };

    let Ok(mut base) = SyntheticBase::new() else {
        panic!("synthetic base");
    };
    let species_ids: Vec<String> = SYNTHETIC_SPECIES
        .iter()
        .map(|(s, _)| (*s).to_owned())
        .collect();
    let Ok(mut obs) = ObserverSession::with_client(client, &base.area.map, species_ids) else {
        panic!("observer session");
    };

    let mut acc_ms = 0.0f32;
    let mut empty_reload = None;
    let mut pending = HuntInput::default();
    let mut events = Vec::new();

    // Pump via run_tick_loop until observer enters lobby.
    for _ in 0..10 {
        run_tick_loop(
            &mut acc_ms,
            &mut base.hunt,
            &mut empty_reload,
            &mut pending,
            HuntInput::default(),
            0.1,
            |hunt, input| {
                clock.advance_ms(TICK_MS as u64);
                let _ = host.update();
                while host.poll_event().is_some() {}
                hunt.tick(&base.area, &[], input, TICK_MS as i32, &mut events);
                let _ = obs.step(hunt);
                host.flush();
            },
        );
        if *obs.state() == ObserverState::Lobby {
            break;
        }
    }
    assert_eq!(*obs.state(), ObserverState::Lobby);

    // Start hunt and spawn a puppet creature on the host.
    let _ = host.session_mut().start_hunt(&[], &[]);
    let _ = host.session_mut().spawn(
        7,
        Ref(0),
        0,
        CreatureEntry {
            flags: CreatureFlags(u8::from(Life::Alive) | CreatureFlags::GROUNDED),
            pos: Pos::from_units(64.0, 0.0, 96.0),
            heading: Heading::from_degrees(45.0),
            tilt_pitch: Tilt::default(),
            tilt_roll: Tilt::default(),
            clip: ClipTriple {
                clip: 1,
                time: 50,
                at: 0,
            },
            health: Frac8(100),
            ai: AiFlags::default(),
            ai_player: c2_multiplayer::hnet_proto::snapshot::NO_AI_PLAYER,
            scale: Scale::ONE,
        },
    );
    let _ = host.session_mut().set_world(WorldState {
        rain: Frac8(150),
        ..Default::default()
    });

    for _ in 0..15 {
        run_tick_loop(
            &mut acc_ms,
            &mut base.hunt,
            &mut empty_reload,
            &mut pending,
            HuntInput::default(),
            0.1,
            |hunt, input| {
                clock.advance_ms(TICK_MS as u64);
                let _ = host.update();
                while host.poll_event().is_some() {}
                hunt.tick(&base.area, &[], input, TICK_MS as i32, &mut events);
                let _ = obs.step(hunt);
                host.flush();
            },
        );
    }

    assert_eq!(*obs.state(), ObserverState::Hunting);
    assert_eq!(base.hunt.herd.chars.len(), 1);
    assert!(base.hunt.herd.chars[0].puppet);
    assert_eq!(base.hunt.herd.chars[0].ctype, 0);
    assert_eq!(base.hunt.herd.chars[0].health, 100);
    assert!(obs.world().is_some_and(|w| w.rain > 0.5));
}
