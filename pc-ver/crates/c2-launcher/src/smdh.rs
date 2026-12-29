//! The title and icons a `.3dsx` shows in the Homebrew Launcher. They are its
//! SMDH block, which devkitPro's `smdhtool` makes when the app is built; here
//! the block of an app already built is rewritten, so each install has its own
//! name and icon with no tool to download. The program itself is not touched.
//!
//! Layout (little-endian): a `.3dsx` with the 44-byte extended header gives the
//! block's offset and size at 32 and 36. The block is `SMDH`, a version, 16
//! language titles (UTF-16: short 64, long 128, publisher 64 units), settings,
//! then a 24x24 and a 48x48 icon, RGB565 in 8x8 tiles of Z-ordered pixels.

use std::ops::Range;

/// An SMDH block's size.
pub const LEN: usize = 0x36C0;
/// The `.3dsx` header that has an SMDH block.
const HEADER: usize = 44;
const TITLES: usize = 8;
const TITLE_LEN: usize = 0x200;
const LANGUAGES: usize = 16;
/// Each icon's offset in the block and its side.
const ICONS: [(usize, usize); 2] = [(0x2040, 24), (0x24C0, 48)];

/// What the Homebrew Launcher shows beside the icon.
pub struct Title<'a> {
    pub short: &'a str,
    pub long: &'a str,
    pub publisher: &'a str,
}

/// An RGBA8 picture.
pub struct Picture<'a> {
    pub width: usize,
    pub height: usize,
    pub rgba: &'a [u8],
}

/// Where the SMDH block of the `.3dsx` `app` is.
fn block(app: &[u8]) -> Result<Range<usize>, String> {
    let word = |at: usize| {
        let b = app.get(at..at + 4)?;
        b.try_into().ok().map(u32::from_le_bytes)
    };
    if app.get(..4) != Some(b"3DSX".as_slice()) {
        return Err("not a .3dsx".into());
    }
    let header = word(4).map_or(0, |v| (v & 0xFFFF) as usize);
    let (Some(at), Some(len)) = (word(32), word(36)) else {
        return Err("the .3dsx header is cut short".into());
    };
    if header < HEADER || len == 0 {
        return Err("the .3dsx has no title block".into());
    }
    let (at, len) = (at as usize, len as usize);
    let range = at..at.saturating_add(len);
    match app.get(range.clone()) {
        Some(b) if len == LEN && b.starts_with(b"SMDH") => Ok(range),
        _ => Err("the .3dsx title block is damaged".into()),
    }
}

/// `text` as a zero-filled UTF-16 field, cut to leave its closing zero.
fn put_text(field: &mut [u8], text: &str) {
    field.fill(0);
    let room = (field.len() / 2).saturating_sub(1);
    let mut at = 0;
    for c in text.chars() {
        let mut units = [0; 2];
        let units = c.encode_utf16(&mut units);
        if at + units.len() > room {
            break;
        }
        for u in units {
            field[at * 2..at * 2 + 2].copy_from_slice(&u.to_le_bytes());
            at += 1;
        }
    }
}

/// `p` at `side` x `side`, over white, as the home menu's tiled RGB565.
fn tiled(p: &Picture, side: usize) -> Vec<u8> {
    let whole = (0, 0, p.width, p.height);
    let px = crate::cia::scaled(p.rgba, p.width, whole, (side as u32, side as u32));
    let mut out = Vec::with_capacity(side * side * 2);
    for i in 0..side * side {
        let (tile, n) = (i / 64, i % 64);
        // The even bits of a pixel's place in its tile are x, the odd ones y.
        let bits = |n: usize| (n & 1) | (n >> 1 & 2) | (n >> 2 & 4);
        let x = tile % (side / 8) * 8 + bits(n);
        let y = tile / (side / 8) * 8 + bits(n >> 1);
        let s = &px[(y * side + x) * 4..][..4];
        let a = u32::from(s[3]);
        let c = |i: usize| ((u32::from(s[i]) * a + 255 * (255 - a)) / 255) as u16;
        let v = (c(0) >> 3) << 11 | (c(1) >> 2) << 5 | c(2) >> 3;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

/// Writes `title` (in every language) and `icon` into the `.3dsx` `app`. On an
/// error `app` is unchanged.
pub fn patch(app: &mut [u8], title: &Title, icon: &Picture) -> Result<(), String> {
    if icon.width == 0 || icon.rgba.len() != icon.width * icon.height * 4 {
        return Err("the icon is not a whole picture".into());
    }
    let range = block(app)?;
    let b = &mut app[range];
    for language in 0..LANGUAGES {
        let t = &mut b[TITLES + language * TITLE_LEN..][..TITLE_LEN];
        put_text(&mut t[..0x80], title.short);
        put_text(&mut t[0x80..0x180], title.long);
        put_text(&mut t[0x180..], title.publisher);
    }
    for (at, side) in ICONS {
        let pixels = tiled(icon, side);
        b[at..at + pixels.len()].copy_from_slice(&pixels);
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests;
