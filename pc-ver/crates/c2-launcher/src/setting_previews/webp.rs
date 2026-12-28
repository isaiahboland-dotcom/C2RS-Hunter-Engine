//! WebP preview media: still and animated files from `assets/setting_previews/`.
//! Frames are expanded to RGBA so the player draws them like APNG frames.

use std::io::Cursor;
use std::num::NonZeroU16;
use std::time::Duration;

use image_webp::{LoopCount, WebPDecoder};

use super::{DecodedClip, DecodedFrame, MAX_DIMENSION};

/// Frame time used when the file gives none (WebP stores milliseconds).
const MIN_FRAME_DELAY_MS: u32 = 10;

/// Whether `bytes` start with a RIFF container of type `WEBP`.
pub(super) fn is_webp(bytes: &[u8]) -> bool {
    bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP"
}

/// Decodes a still or animated WebP into a clip. `None` if the file is
/// corrupt, empty, or larger than the preview limit.
pub(super) fn decode(bytes: &[u8]) -> Option<DecodedClip> {
    let mut decoder = WebPDecoder::new(Cursor::new(bytes)).ok()?;
    let (width, height) = decoder.dimensions();
    if width == 0 || height == 0 || width > MAX_DIMENSION || height > MAX_DIMENSION {
        return None;
    }
    let channels = if decoder.has_alpha() { 4 } else { 3 };
    let mut buf = vec![0u8; decoder.output_buffer_size()?];

    let animated = decoder.is_animated();
    let num_plays = match decoder.loop_count() {
        LoopCount::Forever => 0,
        LoopCount::Times(n) => u32::from(NonZeroU16::get(n)),
    };

    let mut frames = Vec::new();
    if animated {
        for _ in 0..decoder.num_frames() {
            let Ok(delay_ms) = decoder.read_frame(&mut buf) else {
                break;
            };
            frames.push(frame(width, height, channels, &buf, delay_ms));
        }
    } else {
        decoder.read_image(&mut buf).ok()?;
        frames.push(frame(width, height, channels, &buf, 0));
    }

    (!frames.is_empty()).then_some(DecodedClip { frames, num_plays })
}

fn frame(width: u32, height: u32, channels: usize, src: &[u8], delay_ms: u32) -> DecodedFrame {
    DecodedFrame {
        width,
        height,
        rgba: to_rgba(src, channels),
        delay: Duration::from_millis(u64::from(delay_ms.max(MIN_FRAME_DELAY_MS))),
    }
}

fn to_rgba(src: &[u8], channels: usize) -> Vec<u8> {
    if channels == 4 {
        return src.to_vec();
    }
    src.as_chunks::<3>()
        .0
        .iter()
        .flat_map(|&[r, g, b]| [r, g, b, u8::MAX])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb_frames_gain_an_opaque_alpha_channel() {
        assert_eq!(
            to_rgba(&[1, 2, 3, 4, 5, 6], 3),
            vec![1, 2, 3, 255, 4, 5, 6, 255]
        );
    }

    #[test]
    fn rgba_frames_are_copied_as_they_are() {
        assert_eq!(to_rgba(&[1, 2, 3, 4], 4), vec![1, 2, 3, 4]);
    }

    #[test]
    fn detects_the_riff_webp_header_only() {
        assert!(is_webp(b"RIFF\x00\x00\x00\x00WEBPVP8 "));
        assert!(!is_webp(b"RIFF\x00\x00\x00\x00WAVEfmt "));
        assert!(!is_webp(b"\x89PNG\r\n\x1a\n"));
    }
}
