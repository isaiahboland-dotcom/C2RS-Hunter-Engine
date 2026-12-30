//! `.WAV` sounds. Loaded by `Resources.cpp: LoadWav`.
//!
//! The original ignores the `fmt ` chunk: it scans forward from offset 36 for
//! the bytes `data`, reads a length and that many bytes of PCM, which the audio
//! layer plays as 16-bit mono at 22050 Hz. Every vanilla file is exactly that
//! format. We read `fmt ` when present so mismatched mod files can be flagged
//! (or resampled by the cooker), and fall back to the original scan otherwise.

use crate::error::{FormatError, FormatErrorKind};
use crate::reader::{Cursor, Reader};
use alloc::vec::Vec;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wav {
    /// `None` when the file had no readable `fmt ` chunk.
    pub format: Option<WavFormat>,
    pub pcm: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WavFormat {
    /// 1 = integer PCM.
    pub tag: u16,
    pub channels: u16,
    pub sample_rate: u32,
    pub bits: u16,
}

impl WavFormat {
    /// The only format the original engine plays correctly.
    pub const VANILLA: WavFormat = WavFormat {
        tag: 1,
        channels: 1,
        sample_rate: 22050,
        bits: 16,
    };
}

fn parse_fmt(data: &[u8]) -> Option<WavFormat> {
    // RIFF header (12 bytes), then walk chunks.
    if data.get(0..4) != Some(b"RIFF") || data.get(8..12) != Some(b"WAVE") {
        return None;
    }
    let mut pos = 12;
    while let Some(head) = data.get(pos..).and_then(|tail| tail.get(..8)) {
        let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
        if &head[..4] == b"fmt " {
            let b = data.get(pos + 8..pos + 24)?;
            return Some(WavFormat {
                tag: u16::from_le_bytes([b[0], b[1]]),
                channels: u16::from_le_bytes([b[2], b[3]]),
                sample_rate: u32::from_le_bytes([b[4], b[5], b[6], b[7]]),
                bits: u16::from_le_bytes([b[14], b[15]]),
            });
        }
        // Checked at each step: a length near 4 GiB wraps a 32-bit `usize`.
        pos = len
            .checked_add(8 + (len & 1))
            .and_then(|n| pos.checked_add(n))?;
    }
    None
}

pub fn parse(data: &[u8]) -> Result<Wav, FormatError> {
    let format = parse_fmt(data);
    let start = data
        .get(36..)
        .and_then(|tail| tail.windows(4).position(|w| w == b"data"))
        .map(|i| 36 + i + 4)
        .ok_or_else(|| FormatError {
            offset: data.len().min(36),
            context: "wav".into(),
            kind: FormatErrorKind::Syntax("no `data` chunk".into()),
        })?;
    let mut r = Reader::new(&data[start..]);
    let len = r.count(usize::MAX, "wav.data_length")?;
    // Some tools write a too-large length; the original's ReadFile just
    // returns what is there, so clamp the same way.
    let pcm = data[start + 4..]
        .get(..len)
        .unwrap_or(&data[start + 4..])
        .to_vec();
    Ok(Wav { format, pcm })
}

/// Write a RIFF/WAVE file with a 44-byte header (16-byte `fmt ` chunk + `data`
/// chunk) followed by `pcm`.
pub fn write(pcm: &[u8], fmt: WavFormat) -> Vec<u8> {
    let bytes_per_sample = u32::from(fmt.bits / 8);
    let block_align = fmt.channels.saturating_mul(fmt.bits / 8);
    let byte_rate = fmt
        .sample_rate
        .saturating_mul(u32::from(fmt.channels))
        .saturating_mul(bytes_per_sample);
    let data_len = pcm.len() as u32;
    let riff_len = 36u32.saturating_add(data_len);

    let mut out = Vec::with_capacity(44 + pcm.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_len.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&fmt.tag.to_le_bytes());
    out.extend_from_slice(&fmt.channels.to_le_bytes());
    out.extend_from_slice(&fmt.sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&fmt.bits.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(pcm);
    out
}

/// Write a RIFF/WAVE file in [`WavFormat::VANILLA`] (16-bit mono 22050 Hz PCM).
pub fn write_vanilla(pcm: &[u8]) -> Vec<u8> {
    write(pcm, WavFormat::VANILLA)
}

fn wav_err(msg: &str) -> FormatError {
    FormatError {
        offset: 0,
        context: "wav".into(),
        kind: FormatErrorKind::Syntax(msg.into()),
    }
}

/// Convert a parsed [`Wav`] to vanilla 16-bit signed LE mono PCM at 22050 Hz.
///
/// If `wav.format` is `None` or already [`WavFormat::VANILLA`], returns a clone
/// of `wav.pcm`. Supports integer PCM (`tag == 1`) at 8, 16, 24, or 32 bits,
/// and IEEE float (`tag == 3`) at 32 bits. Multi-channel audio is mixed down
/// to mono by averaging channels, then linearly resampled to 22050 Hz.
pub fn to_vanilla_pcm(wav: &Wav) -> Result<Vec<u8>, FormatError> {
    let Some(fmt) = wav.format else {
        return Ok(wav.pcm.clone());
    };
    if fmt == WavFormat::VANILLA {
        return Ok(wav.pcm.clone());
    }
    if fmt.channels == 0 {
        return Err(wav_err("channel count must be greater than 0"));
    }
    if fmt.sample_rate == 0 {
        return Err(wav_err("sample rate must be greater than 0"));
    }

    let bytes_per_sample = match (fmt.tag, fmt.bits) {
        (1, 8) => 1usize,
        (1, 16) => 2,
        (1, 24) => 3,
        (1, 32) => 4,
        (3, 32) => 4,
        (1, _) => return Err(wav_err("unsupported PCM bit depth")),
        (3, _) => return Err(wav_err("unsupported IEEE float bit depth")),
        _ => return Err(wav_err("unsupported WAV format tag")),
    };

    let channels = usize::from(fmt.channels);
    let frame_bytes = bytes_per_sample * channels;
    let frame_count = wav.pcm.len() / frame_bytes;
    if frame_count == 0 {
        return Ok(Vec::new());
    }

    let mut mono = Vec::with_capacity(frame_count);
    let inv_channels = 1.0 / (channels as f64);
    for frame in wav.pcm.chunks_exact(frame_bytes) {
        let mut sum = 0.0f64;
        for ch in frame.chunks_exact(bytes_per_sample) {
            let s = match (fmt.tag, fmt.bits) {
                (1, 8) => (f64::from(ch[0]) - 128.0) / 128.0,
                (1, 16) => f64::from(i16::from_le_bytes([ch[0], ch[1]])) / 32_768.0,
                (1, 24) => {
                    let raw = i32::from(ch[0]) | (i32::from(ch[1]) << 8) | (i32::from(ch[2]) << 16);
                    let signed = (raw << 8) >> 8;
                    f64::from(signed) / 8_388_608.0
                }
                (1, 32) => {
                    f64::from(i32::from_le_bytes([ch[0], ch[1], ch[2], ch[3]])) / 2_147_483_648.0
                }
                (3, 32) => {
                    let v = f64::from(f32::from_le_bytes([ch[0], ch[1], ch[2], ch[3]]));
                    if v.is_finite() {
                        v
                    } else {
                        0.0
                    }
                }
                _ => 0.0,
            };
            sum += s;
        }
        mono.push(sum * inv_channels);
    }

    let target_rate = u64::from(WavFormat::VANILLA.sample_rate);
    let src_rate = u64::from(fmt.sample_rate);

    let to_i16 = |sample: f64| -> i16 {
        let scaled = sample * 32_768.0;
        let clamped = scaled.clamp(f64::from(i16::MIN), f64::from(i16::MAX));
        clamped as i16
    };

    if src_rate == target_rate {
        let mut out = Vec::with_capacity(mono.len() * 2);
        for s in mono {
            out.extend_from_slice(&to_i16(s).to_le_bytes());
        }
        return Ok(out);
    }

    let dst_len = ((mono.len() as u64).saturating_mul(target_rate) / src_rate) as usize;
    let src_last = mono.len() - 1;
    let rate_ratio = (src_rate as f64) / (target_rate as f64);
    let mut out = Vec::with_capacity(dst_len * 2);
    for i in 0..dst_len {
        let pos = (i as f64) * rate_ratio;
        let idx = (libm::floor(pos) as usize).min(src_last);
        let next = (idx + 1).min(src_last);
        let frac = pos - (idx as f64);
        let sample = mono[idx] + (mono[next] - mono[idx]) * frac;
        out.extend_from_slice(&to_i16(sample).to_le_bytes());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_vanilla_round_trips_through_parse() {
        let pcm: Vec<u8> = [0i16, 1000, -1000, i16::MAX, i16::MIN]
            .iter()
            .flat_map(|s| s.to_le_bytes())
            .collect();
        let wav_bytes = write_vanilla(&pcm);
        assert_eq!(&wav_bytes[0..4], b"RIFF");
        assert_eq!(&wav_bytes[8..12], b"WAVE");
        assert_eq!(&wav_bytes[12..16], b"fmt ");
        assert_eq!(&wav_bytes[36..40], b"data");
        assert_eq!(wav_bytes.len(), 44 + pcm.len());

        let parsed = parse(&wav_bytes);
        assert!(parsed.is_ok());
        if let Ok(w) = parsed {
            assert_eq!(w.format, Some(WavFormat::VANILLA));
            assert_eq!(w.pcm, pcm);
        }
    }

    #[test]
    fn write_custom_format_sets_header_fields() {
        let fmt = WavFormat {
            tag: 1,
            channels: 2,
            sample_rate: 44100,
            bits: 16,
        };
        let pcm = [0u8; 8];
        let bytes = write(&pcm, fmt);
        assert_eq!(
            u32::from_le_bytes([bytes[28], bytes[29], bytes[30], bytes[31]]),
            176_400
        );
        assert_eq!(u16::from_le_bytes([bytes[32], bytes[33]]), 4);
        let parsed = parse(&bytes);
        assert!(parsed.is_ok());
        if let Ok(w) = parsed {
            assert_eq!(w.format, Some(fmt));
            assert_eq!(w.pcm, pcm);
        }
    }

    #[test]
    fn to_vanilla_pcm_passes_through_vanilla_and_none() {
        let pcm = alloc::vec![1, 2, 3, 4];
        let w_none = Wav {
            format: None,
            pcm: pcm.clone(),
        };
        assert_eq!(to_vanilla_pcm(&w_none).ok(), Some(pcm.clone()));

        let w_vanilla = Wav {
            format: Some(WavFormat::VANILLA),
            pcm: pcm.clone(),
        };
        assert_eq!(to_vanilla_pcm(&w_vanilla).ok(), Some(pcm));
    }

    #[test]
    fn to_vanilla_pcm_converts_8bit_unsigned() {
        let wav = Wav {
            format: Some(WavFormat {
                tag: 1,
                channels: 1,
                sample_rate: 22050,
                bits: 8,
            }),
            pcm: alloc::vec![0, 128, 255],
        };
        let out = to_vanilla_pcm(&wav);
        assert!(out.is_ok());
        if let Ok(pcm) = out {
            assert_eq!(pcm.len(), 6);
            let s0 = i16::from_le_bytes([pcm[0], pcm[1]]);
            let s1 = i16::from_le_bytes([pcm[2], pcm[3]]);
            let s2 = i16::from_le_bytes([pcm[4], pcm[5]]);
            assert_eq!(s0, i16::MIN);
            assert_eq!(s1, 0);
            assert!(s2 > 32_000);
        }
    }

    #[test]
    fn to_vanilla_pcm_converts_16bit_stereo_44100_to_mono_22050() {
        let mut pcm = Vec::new();
        for _ in 0..441 {
            pcm.extend_from_slice(&10_000i16.to_le_bytes());
            pcm.extend_from_slice(&20_000i16.to_le_bytes());
        }
        let wav = Wav {
            format: Some(WavFormat {
                tag: 1,
                channels: 2,
                sample_rate: 44100,
                bits: 16,
            }),
            pcm,
        };
        let out = to_vanilla_pcm(&wav);
        assert!(out.is_ok());
        if let Ok(res) = out {
            assert_eq!(res.len(), 220 * 2);
            let s = i16::from_le_bytes([res[0], res[1]]);
            assert!((s - 15_000).abs() <= 2);
        }
    }

    #[test]
    fn to_vanilla_pcm_converts_24bit_signed() {
        // +0.5 in 24-bit signed = 0x400000, -0.5 = 0xC00000
        let pcm = alloc::vec![0x00, 0x00, 0x40, 0x00, 0x00, 0xC0];
        let wav = Wav {
            format: Some(WavFormat {
                tag: 1,
                channels: 1,
                sample_rate: 22050,
                bits: 24,
            }),
            pcm,
        };
        let out = to_vanilla_pcm(&wav);
        assert!(out.is_ok());
        if let Ok(res) = out {
            assert_eq!(res.len(), 4);
            let s0 = i16::from_le_bytes([res[0], res[1]]);
            let s1 = i16::from_le_bytes([res[2], res[3]]);
            assert_eq!(s0, 16_384);
            assert_eq!(s1, -16_384);
        }
    }

    #[test]
    fn to_vanilla_pcm_converts_float32() {
        let mut pcm = Vec::new();
        pcm.extend_from_slice(&0.5f32.to_le_bytes());
        pcm.extend_from_slice(&(-1.5f32).to_le_bytes()); // clamped
        let wav = Wav {
            format: Some(WavFormat {
                tag: 3,
                channels: 1,
                sample_rate: 22050,
                bits: 32,
            }),
            pcm,
        };
        let out = to_vanilla_pcm(&wav);
        assert!(out.is_ok());
        if let Ok(res) = out {
            let s0 = i16::from_le_bytes([res[0], res[1]]);
            let s1 = i16::from_le_bytes([res[2], res[3]]);
            assert_eq!(s0, 16_384);
            assert_eq!(s1, i16::MIN);
        }
    }

    #[test]
    fn to_vanilla_pcm_rejects_unsupported_formats() {
        let bad_tag = Wav {
            format: Some(WavFormat {
                tag: 0x11,
                channels: 1,
                sample_rate: 22050,
                bits: 4,
            }),
            pcm: Vec::new(),
        };
        assert!(to_vanilla_pcm(&bad_tag).is_err());

        let zero_ch = Wav {
            format: Some(WavFormat {
                tag: 1,
                channels: 0,
                sample_rate: 22050,
                bits: 16,
            }),
            pcm: Vec::new(),
        };
        assert!(to_vanilla_pcm(&zero_ch).is_err());

        let zero_rate = Wav {
            format: Some(WavFormat {
                tag: 1,
                channels: 1,
                sample_rate: 0,
                bits: 16,
            }),
            pcm: Vec::new(),
        };
        assert!(to_vanilla_pcm(&zero_rate).is_err());

        let bad_bits = Wav {
            format: Some(WavFormat {
                tag: 1,
                channels: 1,
                sample_rate: 22050,
                bits: 12,
            }),
            pcm: Vec::new(),
        };
        assert!(to_vanilla_pcm(&bad_bits).is_err());
    }
}
