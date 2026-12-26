//! Screens shown around a hunt: loading, and the low-memory notice.

use c2_vfs::Vfs;
use ctru::prelude::*;

use crate::draw2d::{Canvas, WHITE};
use crate::gpu::Gpu;
use crate::input::{read_pad, Io};
use crate::ui;

/// The low-memory trophy room's notice, shown on entering it until A,
/// START or a tap.
pub(crate) fn low_memory_notice(vfs: &Vfs, gpu: &mut Gpu, io: &mut Io) {
    let lines = [
        c2_core::text::tr(c2_core::text::Key::TrophyRoomLowmemSorry),
        c2_core::text::tr(c2_core::text::Key::TrophyRoomLowmemFor),
        "",
        c2_core::text::tr(c2_core::text::Key::TrophyRoomLowmemPanic),
        c2_core::text::tr(c2_core::text::Key::TrophyRoomLowmemEnabled),
        c2_core::text::tr(c2_core::text::Key::TrophyRoomLowmem2d),
        c2_core::text::tr(c2_core::text::Key::TrophyRoomLowmem3d),
    ];
    let mut c = Canvas::new(ui::load(vfs, "C2RS/FONT.TX"));
    while io.apt.main_loop() {
        let (_, down) = io.keys();
        let tapped = read_pad(io.hid, KeyPad::empty(), down, &mut io.touch)
            .1
            .is_some();
        if down.intersects(KeyPad::A | KeyPad::START) || tapped {
            return;
        }
        c.new_frame();
        gpu.begin([0, 0, 0]);
        gpu.begin_2d(None);
        c.text_c(
            gpu,
            200.0,
            40.0,
            2.0,
            [240, 200, 70, 255],
            c2_core::text::tr(c2_core::text::Key::TrophyRoomTitle),
        );
        for (k, line) in lines.iter().enumerate() {
            c.text_c(gpu, 200.0, 84.0 + 14.0 * k as f32, 1.0, WHITE, line);
        }
        c.text_c(
            gpu,
            200.0,
            200.0,
            1.0,
            [150, 150, 150, 255],
            c2_core::text::tr(c2_core::text::Key::TrophyRoomPressAContinue),
        );
        gpu.begin_2d(Some([0, 0, 0]));
        gpu.end();
        io.frame += 1;
    }
}

/// "Loading..." on both screens while a hunt loads.
pub(crate) fn loading_screen(vfs: &Vfs, gpu: &mut Gpu, what: &str) {
    let mut c = Canvas::new(ui::load(vfs, "C2RS/FONT.TX"));
    // Two frames, so both framebuffers show it.
    for _ in 0..2 {
        c.new_frame();
        gpu.begin([0, 0, 0]);
        gpu.begin_2d(None);
        c.text_c(
            gpu,
            200.0,
            112.0,
            2.0,
            WHITE,
            c2_core::text::tr(c2_core::text::Key::CommonLoading),
        );
        c.text_c(gpu, 200.0, 136.0, 1.0, WHITE, what);
        gpu.begin_2d(Some([0, 0, 0]));
        gpu.end();
    }
}
