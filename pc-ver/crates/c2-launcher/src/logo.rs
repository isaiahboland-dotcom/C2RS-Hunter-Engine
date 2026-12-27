//! The C2RS logo (`assets/logo-icon.png`): the launcher's window and taskbar
//! icon, and the optional home-menu icon of the 3DS and Wii U builds (picked
//! in the 3DS and Wii U tabs, then used in place of a picked icon).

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
}
