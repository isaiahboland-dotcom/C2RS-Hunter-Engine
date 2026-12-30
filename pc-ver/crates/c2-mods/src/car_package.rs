//! Folder-based `.CAR` package format: unpacks a `.CAR` into editable files
//! (`car.toml`, `texture.png`, `mesh.glb`, `sounds/*.wav`) and packs it back.

use std::io::{BufReader, BufWriter};
use std::path::Path;

use c2_formats::car::{Car, ANIFX_SLOTS};
use c2_formats::{car_edit, gltf, wav};
use serde::{Deserialize, Serialize};

use crate::{io, output_path, ModError};

/// Metadata stored in `car.toml` inside an unpacked `.CAR` folder.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CarManifest {
    pub name: String,
    #[serde(default)]
    pub animations: Vec<AnimMeta>,
    #[serde(default)]
    pub sounds: Vec<SoundMeta>,
}

/// Metadata for one vertex-animation clip inside `car.toml`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AnimMeta {
    pub name: String,
    pub kps: i32,
    pub sound_idx: i32,
}

/// Metadata for one embedded sound inside `car.toml`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SoundMeta {
    pub name: String,
    pub file: String,
}

fn manifest_err(path: &Path, message: impl Into<String>) -> ModError {
    ModError::Manifest {
        path: path.to_path_buf(),
        message: message.into(),
    }
}

fn safe_file_stem(name: &str, fallback: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if (c == '_' || c == '-' || c == ' ') && !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

fn write_png_rgba8(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<(), ModError> {
    let file = std::fs::File::create(path).map_err(io(path))?;
    let w = BufWriter::new(file);
    let mut encoder = png::Encoder::new(w, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .map_err(|e| manifest_err(path, format!("PNG header error: {e}")))?;
    writer
        .write_image_data(rgba)
        .map_err(|e| manifest_err(path, format!("PNG write error: {e}")))?;
    Ok(())
}

fn read_png_rgba8(path: &Path) -> Result<(u32, u32, Vec<u8>), ModError> {
    let file = std::fs::File::open(path).map_err(io(path))?;
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|e| manifest_err(path, format!("PNG decode error: {e}")))?;
    let buf_size = reader
        .output_buffer_size()
        .ok_or_else(|| manifest_err(path, "PNG output buffer size overflow"))?;
    let mut buf = vec![0u8; buf_size];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| manifest_err(path, format!("PNG frame error: {e}")))?;
    let raw = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => raw.to_vec(),
        png::ColorType::Rgb => raw
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => raw
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        png::ColorType::Grayscale => raw.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => {
            return Err(manifest_err(path, "unsupported indexed PNG after expand"));
        }
    };
    Ok((info.width, info.height, rgba))
}

/// Unpack a [`Car`] into `dir`:
/// - `car.toml`: model name, animation metadata (with `sound_idx`), and sound manifest
/// - `texture.png`: RGBA8 image decoded from the `.CAR` RGB555 texture
/// - `mesh.glb`: rest-pose binary glTF mesh
/// - `sounds/<idx>_<safe_name>.wav`: vanilla 16-bit mono 22050 Hz WAV files
pub fn unpack_car(car: &Car, dir: &Path) -> Result<(), ModError> {
    let sounds_dir = dir.join("sounds");
    std::fs::create_dir_all(&sounds_dir).map_err(io(&sounds_dir))?;

    let mut animations = Vec::with_capacity(car.animations.len());
    for (i, anim) in car.animations.iter().enumerate() {
        let sound_idx = car
            .anim_sounds
            .as_ref()
            .and_then(|t| t.get(i).copied())
            .unwrap_or(-1);
        animations.push(AnimMeta {
            name: anim.name(),
            kps: anim.kps,
            sound_idx,
        });
    }

    let mut sounds = Vec::with_capacity(car.sounds.len());
    for (i, sound) in car.sounds.iter().enumerate() {
        let sname = sound.name();
        let safe = safe_file_stem(&sname, "sound");
        let rel = format!("sounds/{i}_{safe}.wav");
        let wav_path = dir.join(&rel);
        let bytes = wav::write_vanilla(&sound.pcm);
        std::fs::write(&wav_path, bytes).map_err(io(&wav_path))?;
        sounds.push(SoundMeta {
            name: sname,
            file: rel,
        });
    }

    let manifest = CarManifest {
        name: car.name(),
        animations,
        sounds,
    };
    let toml_path = dir.join("car.toml");
    let toml_text = toml::to_string_pretty(&manifest)
        .map_err(|e| manifest_err(&toml_path, format!("failed to serialize car.toml: {e}")))?;
    std::fs::write(&toml_path, toml_text).map_err(io(&toml_path))?;

    let (w, h, rgba) = car_edit::texture_to_rgba8(car);
    write_png_rgba8(&dir.join("texture.png"), w, h, &rgba)?;

    let glb_bytes = gltf::car_to_glb(car, 1.0)?;
    let glb_path = dir.join("mesh.glb");
    std::fs::write(&glb_path, glb_bytes).map_err(io(&glb_path))?;

    Ok(())
}

/// Pack an unpacked `.CAR` folder back into a [`Car`].
///
/// Starts from `base.cloned()` if provided, otherwise imports `mesh.glb` via
/// [`gltf::car_from_glb`] with `scale: 1.0`. Applies `texture.png` if present,
/// then applies `car.toml` metadata (model name, animation names/kps/sound_idx,
/// and any referenced `sounds/*.wav` files normalized via [`wav::to_vanilla_pcm`]).
pub fn pack_car(dir: &Path, base: Option<&Car>) -> Result<Car, ModError> {
    let toml_path = dir.join("car.toml");
    let manifest: Option<CarManifest> = if toml_path.is_file() {
        let text = std::fs::read_to_string(&toml_path).map_err(io(&toml_path))?;
        let m = toml::from_str(&text)
            .map_err(|e| manifest_err(&toml_path, format!("invalid car.toml: {e}")))?;
        Some(m)
    } else {
        None
    };

    let mut car = match base {
        Some(b) => b.clone(),
        None => {
            let glb_path = dir.join("mesh.glb");
            let bytes = std::fs::read(&glb_path).map_err(io(&glb_path))?;
            gltf::car_from_glb(&bytes, &gltf::Options { scale: 1.0 })?
        }
    };

    let tex_path = dir.join("texture.png");
    if tex_path.is_file() {
        let (w, h, rgba) = read_png_rgba8(&tex_path)?;
        car_edit::replace_texture_rgba8(&mut car, &rgba, w, h);
    }

    if let Some(m) = manifest {
        if !m.name.is_empty() {
            car_edit::set_name(&mut car, &m.name);
        }

        for (i, anim) in m.animations.iter().enumerate() {
            if i < car.animations.len() {
                car_edit::set_anim_name(&mut car, i, &anim.name);
                car_edit::set_anim_kps(&mut car, i, anim.kps);
            }
            if i < ANIFX_SLOTS {
                car_edit::set_anim_sound(&mut car, i, anim.sound_idx);
            }
        }

        for (i, sound) in m.sounds.iter().enumerate() {
            let sound_path = output_path(dir, &sound.file)?;
            let pcm = if sound_path.is_file() {
                let raw = std::fs::read(&sound_path).map_err(io(&sound_path))?;
                let parsed = wav::parse(&raw)?;
                Some(wav::to_vanilla_pcm(&parsed)?)
            } else {
                None
            };
            if i < car.sounds.len() {
                car_edit::set_sound_name(&mut car, i, &sound.name);
                if let Some(pcm) = pcm {
                    car_edit::replace_sound_pcm(&mut car, i, pcm);
                }
            } else if let Some(pcm) = pcm {
                car_edit::add_sound_pcm(&mut car, &sound.name, pcm);
            }
        }
    }

    Ok(car)
}

#[cfg(test)]
mod tests {
    use super::*;
    use c2_formats::car::{Animation, Sound};
    use c2_formats::model::{Face, Mesh, Vertex, TEXTURE_WIDTH};

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("c2_mods_car_pkg_{tag}_{nanos}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).ok();
        dir
    }

    fn sample_car() -> Car {
        let vertices = vec![
            Vertex {
                x: 0.0,
                y: 0.0,
                z: 0.0,
                owner: 0,
                hide: 0,
            },
            Vertex {
                x: 10.0,
                y: 0.0,
                z: 0.0,
                owner: 0,
                hide: 0,
            },
            Vertex {
                x: 0.0,
                y: 10.0,
                z: 0.0,
                owner: 0,
                hide: 0,
            },
        ];
        let faces = vec![Face {
            v: [0, 1, 2],
            tu: [0, 128, 0],
            tv: [0, 0, 128],
            flags: 0x0010,
            dmask: 0,
            distant: 0,
            next: 0,
            group: 0,
            reserved: [0; 12],
        }];
        let texture = vec![0x7C00u16; TEXTURE_WIDTH * 16]; // solid red in RGB555
        let mut name_raw = [0u8; 32];
        name_raw[..5].copy_from_slice(b"Rappy");
        let mut anim_name = [0u8; 32];
        anim_name[..4].copy_from_slice(b"Walk");
        let mut sfx_name = [0u8; 32];
        sfx_name[..4].copy_from_slice(b"Roar");
        let pcm: Vec<u8> = [0i16, 500, -500, 1000]
            .iter()
            .flat_map(|s| s.to_le_bytes())
            .collect();
        let mut anim_sounds = [-1i32; ANIFX_SLOTS];
        anim_sounds[0] = 0;
        Car {
            name_raw,
            mesh: Mesh {
                vertices,
                faces,
                texture,
            },
            animations: vec![Animation {
                name_raw: anim_name,
                kps: 12,
                frames: 1,
                data: vec![0, 0, 0, 10, 0, 0, 0, 10, 0],
            }],
            sounds: vec![Sound {
                name_raw: sfx_name,
                pcm,
            }],
            anim_sounds: Some(anim_sounds),
            trailing: Vec::new(),
        }
    }

    #[test]
    fn unpack_and_repack_with_base_round_trips() {
        let dir = temp_dir("base");
        let car = sample_car();
        assert!(unpack_car(&car, &dir).is_ok());
        assert!(dir.join("car.toml").is_file());
        assert!(dir.join("texture.png").is_file());
        assert!(dir.join("mesh.glb").is_file());
        assert!(dir.join("sounds/0_roar.wav").is_file());

        let repacked = pack_car(&dir, Some(&car));
        assert!(repacked.is_ok(), "{repacked:?}");
        if let Ok(r) = repacked {
            assert_eq!(r.name(), "Rappy");
            assert_eq!(r.animations.len(), 1);
            assert_eq!(r.animations[0].name(), "Walk");
            assert_eq!(r.animations[0].kps, 12);
            assert_eq!(r.anim_sounds.map(|t| t[0]), Some(0));
            assert_eq!(r.sounds.len(), 1);
            assert_eq!(r.sounds[0].name(), "Roar");
            assert_eq!(r.sounds[0].pcm, car.sounds[0].pcm);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unpack_and_repack_from_glb_restores_mesh_and_sounds() {
        let dir = temp_dir("glb");
        let car = sample_car();
        assert!(unpack_car(&car, &dir).is_ok());

        let repacked = pack_car(&dir, None);
        assert!(repacked.is_ok(), "{repacked:?}");
        if let Ok(r) = repacked {
            assert_eq!(r.name(), "Rappy");
            assert_eq!(r.mesh.vertices.len(), car.mesh.vertices.len());
            assert_eq!(r.mesh.faces.len(), car.mesh.faces.len());
            assert_eq!(r.sounds.len(), 1);
            assert_eq!(r.sounds[0].pcm, car.sounds[0].pcm);
            assert_eq!(r.anim_sounds.map(|t| t[0]), Some(0));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
