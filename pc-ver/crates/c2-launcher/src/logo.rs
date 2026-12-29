//! The C2RS logo (`assets/logo-icon.png`): the launcher's window and taskbar
//! icon, and the default home-menu art of the 3DS and Wii U builds (a game's
//! own art or the user's files can be picked in the 3DS and Wii U tabs).

use eframe::egui;

use crate::cia::{self, placeholder, scaled};

/// The logo's master, 512x512 RGBA.
const MASTER: &[u8] = include_bytes!("../assets/logo-icon.png");

/// Sets the Dock icon on macOS, where a window icon does not exist. Called
/// on the main thread when the launcher starts (its app creator); a binary
/// run outside an `.app` bundle shows the logo in the Dock this way.
pub fn set_dock_icon() {
    #[cfg(target_os = "macos")]
    {
        use objc2::{AnyThread, MainThreadMarker};
        use objc2_app_kit::{NSApplication, NSImage};
        use objc2_foundation::NSData;

        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let data = NSData::with_bytes(MASTER);
        let Some(image) = NSImage::initWithData(NSImage::alloc(), &data) else {
            return;
        };
        // SAFETY: called on the main thread (`mtm`), with a live image that
        // AppKit retains for the application's Dock icon.
        unsafe { NSApplication::sharedApplication(mtm).setApplicationIconImage(Some(&image)) };
    }
}

/// The master's width (it is square) and its RGBA8 pixels.
fn master() -> Option<(u32, Vec<u8>)> {
    let mut d = png::Decoder::new(std::io::Cursor::new(MASTER));
    d.set_transformations(png::Transformations::normalize_to_color8());
    let mut r = d.read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()?];
    let info = r.next_frame(&mut buf).ok()?;
    if info.color_type != png::ColorType::Rgba || info.width != info.height {
        return None;
    }
    buf.truncate(info.buffer_size());
    Some((info.width, buf))
}

/// The window icon: the master, as the window and taskbar show it.
pub fn window_icon() -> Option<egui::IconData> {
    let (width, rgba) = master()?;
    Some(egui::IconData {
        rgba,
        width,
        height: width,
    })
}

/// The logo as a `side` x `side` PNG (the home-menu icon's size).
pub fn png(side: u32) -> Vec<u8> {
    let Some((w, px)) = master() else {
        return placeholder((side, side));
    };
    let out = scaled(
        &px,
        w as usize,
        (0, 0, w as usize, w as usize),
        (side, side),
    );
    cia::png(side, side, &out)
}

/// The logo in the middle of a white `w` x `h` PNG (the logo's own
/// background): a home-menu banner or start screen.
pub fn centred((w, h): (u32, u32)) -> Vec<u8> {
    let Some((mw, px)) = master() else {
        return placeholder((w, h));
    };
    let (side, mw) = (w.min(h), mw as usize);
    let logo = scaled(&px, mw, (0, 0, mw, mw), (side, side));
    let mut out = vec![255; (w * h * 4) as usize];
    let (x, y) = ((w - side) / 2, (h - side) / 2);
    for (row, line) in logo.chunks_exact((side * 4) as usize).enumerate() {
        let at = (((y + row as u32) * w + x) * 4) as usize;
        out[at..at + line.len()].copy_from_slice(line);
    }
    cia::png(w, h, &out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size_of(bytes: &[u8]) -> Option<(u32, u32)> {
        let r = png::Decoder::new(std::io::Cursor::new(bytes))
            .read_info()
            .ok()?;
        Some((r.info().width, r.info().height))
    }

    #[test]
    fn the_master_decodes_as_a_square_rgba_image() {
        let Some(icon) = window_icon() else {
            panic!("the logo master decodes")
        };
        assert_eq!(icon.width, 512);
        assert_eq!(icon.height, 512);
        assert_eq!(icon.rgba.len(), 512 * 512 * 4);
    }

    #[test]
    fn home_menu_icons_are_pngs_of_the_asked_size() {
        assert_eq!(size_of(&png(48)), Some((48, 48)));
        assert_eq!(size_of(&png(128)), Some((128, 128)));
    }

    #[test]
    fn the_centred_logo_has_its_ink_in_the_middle() {
        for size in [cia::BANNER, cia::WIIU_TV, cia::WIIU_DRC, (32, 64)] {
            let (w, h, px) = c2_mods::mobile::decode_png(&centred(size)).unwrap_or_default();
            assert_eq!((w as u32, h as u32), size);
            let side = w.min(h);
            let middle = |i: usize| {
                (i % w).abs_diff(w / 2) <= side / 2 && (i / w).abs_diff(h / 2) <= side / 2
            };
            let ink = |p: &[u8]| p[0] < 128;
            let pixels = px.as_chunks::<4>().0;
            assert!(pixels.iter().enumerate().all(|(i, p)| !ink(p) || middle(i)));
            assert!(pixels.iter().any(|p| ink(p)));
        }
    }
}
