//! Export a [`Car`] rest-pose mesh as a binary glTF 2.0 (`.glb`) file.

use super::bad;
use crate::car::Car;
use crate::car_edit::texture_to_rgba8;
use crate::error::FormatError;
use serde_json::json;

const GLB_MAGIC: u32 = 0x4654_6C67; // "glTF"
const GLB_VERSION: u32 = 2;
const CHUNK_JSON: u32 = 0x4E4F_534A; // "JSON"
const CHUNK_BIN: u32 = 0x004E_4942; // "BIN\0"

const ARRAY_BUFFER: u32 = 34_962;
const ELEMENT_ARRAY_BUFFER: u32 = 34_963;
const COMPONENT_FLOAT: u32 = 5_126;
const COMPONENT_UNSIGNED_INT: u32 = 5_125;

fn pad_bin(bin: &mut Vec<u8>) {
    let rem = bin.len() % 4;
    if rem != 0 {
        bin.resize(bin.len() + (4 - rem), 0);
    }
}

fn encode_png_rgba8(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, FormatError> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|e| bad(0, "glb.export.png", format!("PNG header error: {e}")))?;
        writer
            .write_image_data(rgba)
            .map_err(|e| bad(0, "glb.export.png", format!("PNG encode error: {e}")))?;
    }
    Ok(out)
}

/// Export the rest pose of `car` as a binary glTF 2.0 (`.glb`) document.
///
/// Positions are converted back from the engine's flipped-Z coordinate frame
/// and divided by `scale` (the inverse of [`super::car_from_glb`]). The
/// texture is embedded as a `256 x height` PNG base-color texture.
pub fn car_to_glb(car: &Car, scale: f32) -> Result<Vec<u8>, FormatError> {
    if !scale.is_finite() || scale <= 0.0 {
        return Err(bad(0, "glb.export.scale", "scale must be finite and > 0"));
    }
    let vcount = car.mesh.vertices.len();
    if vcount == 0 {
        return Err(bad(0, "glb.export.mesh", "car has no vertices"));
    }
    if car.mesh.faces.is_empty() {
        return Err(bad(0, "glb.export.mesh", "car has no faces"));
    }

    let (tex_w, tex_h, rgba) = texture_to_rgba8(car);
    let png_bytes = encode_png_rgba8(tex_w, tex_h, &rgba)?;

    // Build per-vertex POSITION and TEXCOORD_0 arrays (keeping vertex count
    // identical for clean round-tripping through `car_from_glb`).
    let mut positions = Vec::with_capacity(vcount * 3);
    let mut min_p = [f32::INFINITY; 3];
    let mut max_p = [f32::NEG_INFINITY; 3];
    let inv_scale = 1.0 / scale;
    for v in &car.mesh.vertices {
        let p = [v.x * inv_scale, v.y * inv_scale, -v.z * inv_scale];
        for k in 0..3 {
            min_p[k] = min_p[k].min(p[k]);
            max_p[k] = max_p[k].max(p[k]);
        }
        positions.extend_from_slice(&p);
    }

    let mut uvs = vec![[0.0f32; 2]; vcount];
    let mut uv_set = vec![false; vcount];
    let mut indices = Vec::with_capacity(car.mesh.faces.len() * 3);
    let fw = tex_w as f32;
    let fh = tex_h as f32;
    for face in &car.mesh.faces {
        // Validate vertex indices before emitting.
        for (corner, &vi) in face.v.iter().enumerate() {
            let Ok(idx) = usize::try_from(vi) else {
                return Err(bad(0, "glb.export.face", "negative vertex index"));
            };
            if idx >= vcount {
                return Err(bad(0, "glb.export.face", "vertex index out of range"));
            }
            if !uv_set[idx] {
                uvs[idx] = [
                    (face.tu[corner] as f32 + 0.5) / fw,
                    (face.tv[corner] as f32 + 0.5) / fh,
                ];
                uv_set[idx] = true;
            }
        }
        // Swap corners 1 and 2 to invert the z-flip winding swap in `car_from_glb`.
        indices.push(face.v[0] as u32);
        indices.push(face.v[2] as u32);
        indices.push(face.v[1] as u32);
    }

    let mut bin = Vec::new();

    // bufferView 0: POSITION (FLOAT VEC3)
    let pos_off = bin.len();
    for p in &positions {
        bin.extend_from_slice(&p.to_le_bytes());
    }
    let pos_len = bin.len() - pos_off;
    pad_bin(&mut bin);

    // bufferView 1: TEXCOORD_0 (FLOAT VEC2)
    let uv_off = bin.len();
    for uv in &uvs {
        bin.extend_from_slice(&uv[0].to_le_bytes());
        bin.extend_from_slice(&uv[1].to_le_bytes());
    }
    let uv_len = bin.len() - uv_off;
    pad_bin(&mut bin);

    // bufferView 2: indices (UNSIGNED_INT SCALAR)
    let idx_off = bin.len();
    for &i in &indices {
        bin.extend_from_slice(&i.to_le_bytes());
    }
    let idx_len = bin.len() - idx_off;
    pad_bin(&mut bin);

    // bufferView 3: embedded PNG texture
    let img_off = bin.len();
    bin.extend_from_slice(&png_bytes);
    let img_len = bin.len() - img_off;
    pad_bin(&mut bin);

    let doc = json!({
        "asset": {
            "version": "2.0",
            "generator": "c2-formats"
        },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0, "name": car.name() }],
        "materials": [{
            "name": "skin",
            "pbrMetallicRoughness": {
                "baseColorTexture": { "index": 0 },
                "metallicFactor": 0.0,
                "roughnessFactor": 1.0
            }
        }],
        "textures": [{ "source": 0 }],
        "images": [{
            "bufferView": 3,
            "mimeType": "image/png"
        }],
        "meshes": [{
            "name": car.name(),
            "primitives": [{
                "attributes": {
                    "POSITION": 0,
                    "TEXCOORD_0": 1
                },
                "indices": 2,
                "material": 0
            }]
        }],
        "accessors": [
            {
                "bufferView": 0,
                "componentType": COMPONENT_FLOAT,
                "count": vcount,
                "type": "VEC3",
                "min": min_p,
                "max": max_p
            },
            {
                "bufferView": 1,
                "componentType": COMPONENT_FLOAT,
                "count": vcount,
                "type": "VEC2"
            },
            {
                "bufferView": 2,
                "componentType": COMPONENT_UNSIGNED_INT,
                "count": indices.len(),
                "type": "SCALAR"
            }
        ],
        "bufferViews": [
            {
                "buffer": 0,
                "byteOffset": pos_off,
                "byteLength": pos_len,
                "target": ARRAY_BUFFER
            },
            {
                "buffer": 0,
                "byteOffset": uv_off,
                "byteLength": uv_len,
                "target": ARRAY_BUFFER
            },
            {
                "buffer": 0,
                "byteOffset": idx_off,
                "byteLength": idx_len,
                "target": ELEMENT_ARRAY_BUFFER
            },
            {
                "buffer": 0,
                "byteOffset": img_off,
                "byteLength": img_len
            }
        ],
        "buffers": [{ "byteLength": bin.len() }]
    });

    let mut json_bytes = serde_json::to_vec(&doc)
        .map_err(|e| bad(0, "glb.export.json", format!("JSON serialize error: {e}")))?;
    while !json_bytes.len().is_multiple_of(4) {
        json_bytes.push(b' ');
    }

    let total_len = 12 + 8 + json_bytes.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total_len);
    out.extend_from_slice(&GLB_MAGIC.to_le_bytes());
    out.extend_from_slice(&GLB_VERSION.to_le_bytes());
    out.extend_from_slice(&(total_len as u32).to_le_bytes());

    out.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&CHUNK_JSON.to_le_bytes());
    out.extend_from_slice(&json_bytes);

    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(&CHUNK_BIN.to_le_bytes());
    out.extend_from_slice(&bin);

    Ok(out)
}
