//! The consoles' far-animal stagger ([`Herd::step_scheduled`]).

use super::tests::herd_with;
use super::*;
use crate::area::Area;
use crate::rng::MsRand;

/// The 3DS's tick and an Old 3DS's stride.
const TICK_MS: i32 = 20;
const EVERY: u32 = 8;

const POS: [f32; 3] = [131_072.0, 0.0, 131_072.0];
/// Beyond (`view_r` + 16) cells of [`POS`], and well within them.
const FAR: f32 = POS[0] + 60_000.0;
const NEAR: f32 = POS[0] + 15_000.0;

/// `n` calm plant eaters in a row at [`POS`].
fn calm_herd(area: &Area, n: usize) -> Herd {
    let mut herd = herd_with(area, ai::PARA, 24, POS);
    let first = herd.chars[0].clone();
    for i in 1..n {
        let mut c = first.clone();
        c.pos[2] += i as f32 * 2048.0;
        herd.chars.push(c);
    }
    herd
}

/// One tick of `dt` ms with the hunter at x `hunter_x`.
fn tick(herd: &mut Herd, area: &Area, rng: &mut MsRand, hunter_x: f32, dt: i32) {
    let mut events = Vec::new();
    let mut ctx = Ctx {
        area,
        rng,
        dt,
        real_time: 0,
        hunter: HunterView {
            x: hunter_x,
            z: POS[2],
            alive: true,
            ..Default::default()
        },
        others: &[],
        target: Default::default(),
        struck: None,
        opt_agres: 128,
        tranq: false,
        view_r: 56,
        render_r: 56,
        run_k: 1.0,
        path_checks: PathChecks::Full,
        flee: None,
        eco: None,
        events: &mut events,
    };
    herd.step_scheduled(&mut ctx, EVERY);
}

#[test]
fn each_far_animal_steps_once_in_every_stride_of_3ds_ticks() {
    let area = Area::flat(10);
    let mut rng = MsRand::new(3);
    let mut herd = calm_herd(&area, EVERY as usize);
    let mut steps = vec![0; herd.chars.len()];
    for _ in 0..3 * EVERY {
        tick(&mut herd, &area, &mut rng, FAR, TICK_MS);
        let mut stepped = 0;
        for (c, n) in herd.chars.iter().zip(&mut steps) {
            assert!(c.pending_ai_ms < EVERY as i32 * TICK_MS);
            if c.pending_ai_ms == 0 {
                *n += 1;
                stepped += 1;
            }
        }
        assert_eq!(stepped, 1, "the work is spread evenly over the ticks");
    }
    assert!(steps.iter().all(|&n| n == 3), "{steps:?}");
}

#[test]
fn skipped_time_is_carried_over_not_lost() {
    let area = Area::flat(10);
    let mut rng = MsRand::new(3);
    let mut herd = calm_herd(&area, 1);
    // On its way somewhere: reaching the target would restart its timer.
    herd.chars[0].tgx = POS[0] - 40_000.0;
    let before = herd.chars[0].tgtime;
    let ticks = 2 * EVERY as i32 + 3;
    for _ in 0..ticks {
        tick(&mut herd, &area, &mut rng, FAR, TICK_MS);
    }
    let c = &herd.chars[0];
    assert!(c.pending_ai_ms > 0);
    assert_eq!(c.tgtime - before + c.pending_ai_ms, ticks * TICK_MS);
}

#[test]
fn an_alarmed_or_near_animal_steps_on_the_next_tick() {
    let area = Area::flat(10);
    let mut rng = MsRand::new(3);
    let mut herd = calm_herd(&area, 2);
    tick(&mut herd, &area, &mut rng, FAR, TICK_MS);
    assert!(herd.chars.iter().all(|c| c.pending_ai_ms > 0));
    herd.chars[0].afraid_time = 1000;
    tick(&mut herd, &area, &mut rng, FAR, TICK_MS);
    assert_eq!(herd.chars[0].pending_ai_ms, 0);
    assert!(herd.chars[1].pending_ai_ms > 0);
    for _ in 0..EVERY {
        tick(&mut herd, &area, &mut rng, NEAR, TICK_MS);
        assert!(herd.chars.iter().all(|c| c.pending_ai_ms == 0));
    }
}

#[test]
fn a_longer_tick_steps_every_animal() {
    let area = Area::flat(10);
    let mut rng = MsRand::new(3);
    let mut herd = calm_herd(&area, 2);
    for _ in 0..EVERY {
        tick(&mut herd, &area, &mut rng, FAR, TICK_MS + 1);
        assert!(herd.chars.iter().all(|c| c.pending_ai_ms == 0));
    }
}
