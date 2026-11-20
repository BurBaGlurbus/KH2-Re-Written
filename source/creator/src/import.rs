//! Models and animations from 3D programs (docs/creator-kit.md, "Imports"):
//! a binary glTF (`.glb`) or a glTF with its buffers inside (`.gltf`) read
//! here; `.blend`, `.fbx` and `.obj` turned into `.glb` first by the user's
//! own Blender, run without a window. What is read is the mesh (positions,
//! normals, texture coordinates, joints and weights), the pictures (PNG or
//! JPEG bytes as stored), the skeleton (nodes of the skin, with their rest
//! transforms) and the animation clips (per-node translation, rotation and
//! scale keys). [rewrite design: the original has no importer]
use serde_json::Value;
use std::path::{Path, PathBuf};

/// One mesh part: triangles of one material.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Part {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    /// Up to four joints (indices into `Imported::joints`) and weights.
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
    /// The picture its material shows (index into `Imported::images`).
    pub image: Option<usize>,
    /// The material's base colour.
    pub colour: [f32; 4],
}

/// A node of the file: its name, parent and rest transform.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub name: String,
    pub parent: Option<usize>,
    pub translation: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
}

/// Keys of one channel of one node.
#[derive(Debug, Clone, PartialEq)]
pub struct Channel {
    pub node: usize,
    /// "translation", "rotation" or "scale".
    pub path: String,
    pub times: Vec<f32>,
    /// Three values a key (four for rotation, x y z w).
    pub values: Vec<Vec<f32>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    pub name: String,
    pub duration: f32,
    pub channels: Vec<Channel>,
}

/// What a file holds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Imported {
    pub parts: Vec<Part>,
    pub nodes: Vec<Node>,
    /// The skin's joints (node indices), with their inverse bind matrices
    /// (column-major).
    pub joints: Vec<usize>,
    pub inverse_binds: Vec<[f32; 16]>,
    /// Pictures as stored (PNG or JPEG).
    pub images: Vec<Vec<u8>>,
    pub clips: Vec<Clip>,
}

impl Imported {
    /// The corners of the box around every position.
    pub fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        let mut lo = [f32::MAX; 3];
        let mut hi = [f32::MIN; 3];
        for p in self.parts.iter().flat_map(|p| &p.positions) {
            for i in 0..3 {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
            }
        }
        if lo[0] > hi[0] {
            ([0.; 3], [0.; 3])
        } else {
            (lo, hi)
        }
    }

    pub fn triangles(&self) -> usize {
        self.parts.iter().map(|p| p.indices.len() / 3).sum()
    }
}

/// The file kinds the importer takes, and whether each needs Blender.
pub const KINDS: [(&str, bool); 5] = [
    ("glb", false),
    ("gltf", false),
    ("obj", true),
    ("fbx", true),
    ("blend", true),
];

fn bad(why: impl Into<String>) -> String {
    why.into()
}

/// The `.glb` (or self-contained `.gltf`) at `bytes`.
pub fn read_gltf(bytes: &[u8]) -> Result<Imported, String> {
    let (json, bin): (Value, Vec<u8>) = if bytes.starts_with(b"glTF") {
        let word = |at: usize| -> Result<usize, String> {
            bytes
                .get(at..at + 4)
                .map(|w| u32::from_le_bytes(w.try_into().unwrap()) as usize)
                .ok_or_else(|| bad("the file is cut short"))
        };
        let json_len = word(12)?;
        let json = bytes
            .get(20..20 + json_len)
            .ok_or_else(|| bad("the file's description is cut short"))?;
        let json: Value = serde_json::from_slice(json).map_err(|e| e.to_string())?;
        let at = 20 + json_len;
        let bin = if at + 8 <= bytes.len() {
            let len = word(at)?;
            bytes
                .get(at + 8..at + 8 + len)
                .ok_or_else(|| bad("the file's data is cut short"))?
                .to_vec()
        } else {
            Vec::new()
        };
        (json, bin)
    } else {
        let json: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        (json, Vec::new())
    };
    // Buffers: the binary chunk, or data URIs.
    let mut buffers: Vec<Vec<u8>> = Vec::new();
    for (i, b) in json["buffers"].as_array().into_iter().flatten().enumerate() {
        match b.get("uri").and_then(Value::as_str) {
            None if i == 0 => buffers.push(bin.clone()),
            Some(uri) if uri.starts_with("data:") => {
                let data = uri.split_once(',').map_or("", |(_, d)| d);
                buffers.push(base64(data)?);
            }
            _ => {
                return Err(bad(
                    "the glTF names a buffer in another file: export it as one .glb",
                ));
            }
        }
    }
    let views = json["bufferViews"].as_array().cloned().unwrap_or_default();
    let view = |i: usize| -> Result<(&[u8], usize), String> {
        let v = views
            .get(i)
            .ok_or_else(|| bad("a buffer view is missing"))?;
        let buffer = buffers
            .get(v["buffer"].as_u64().unwrap_or(0) as usize)
            .ok_or_else(|| bad("a buffer is missing"))?;
        let start = v["byteOffset"].as_u64().unwrap_or(0) as usize;
        let len = v["byteLength"].as_u64().unwrap_or(0) as usize;
        let stride = v["byteStride"].as_u64().unwrap_or(0) as usize;
        Ok((
            buffer
                .get(start..start + len)
                .ok_or_else(|| bad("a buffer view runs past its buffer"))?,
            stride,
        ))
    };
    let accessors = json["accessors"].as_array().cloned().unwrap_or_default();
    // An accessor's values as floats (normalized integers scaled), each of
    // `n` components.
    let floats = |i: usize| -> Result<Vec<Vec<f32>>, String> {
        let a = accessors
            .get(i)
            .ok_or_else(|| bad("an accessor is missing"))?;
        let count = a["count"].as_u64().unwrap_or(0) as usize;
        let n = match a["type"].as_str().unwrap_or("SCALAR") {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            "MAT4" => 16,
            other => return Err(format!("accessors of type {other} are not read")),
        };
        let kind = a["componentType"].as_u64().unwrap_or(5126);
        let normalized = a["normalized"].as_bool().unwrap_or(false);
        let size = match kind {
            5120 | 5121 => 1,
            5122 | 5123 => 2,
            _ => 4,
        };
        let Some(v) = a["bufferView"].as_u64() else {
            return Ok(vec![vec![0.; n]; count]);
        };
        let (data, stride) = view(v as usize)?;
        let offset = a["byteOffset"].as_u64().unwrap_or(0) as usize;
        let stride = if stride == 0 { n * size } else { stride };
        let mut out = Vec::with_capacity(count);
        for k in 0..count {
            let mut item = Vec::with_capacity(n);
            for c in 0..n {
                let at = offset + k * stride + c * size;
                let b = data
                    .get(at..at + size)
                    .ok_or_else(|| bad("an accessor runs past its data"))?;
                let value = match kind {
                    5120 => {
                        let x = b[0] as i8 as f32;
                        if normalized { (x / 127.).max(-1.) } else { x }
                    }
                    5121 => {
                        let x = f32::from(b[0]);
                        if normalized { x / 255. } else { x }
                    }
                    5122 => {
                        let x = f32::from(i16::from_le_bytes([b[0], b[1]]));
                        if normalized { (x / 32767.).max(-1.) } else { x }
                    }
                    5123 => {
                        let x = f32::from(u16::from_le_bytes([b[0], b[1]]));
                        if normalized { x / 65535. } else { x }
                    }
                    5125 => u32::from_le_bytes(b.try_into().unwrap()) as f32,
                    _ => f32::from_le_bytes(b.try_into().unwrap()),
                };
                item.push(value);
            }
            out.push(item);
        }
        Ok(out)
    };
    let mut out = Imported::default();
    // Pictures.
    for img in json["images"].as_array().into_iter().flatten() {
        let bytes = match (
            img.get("bufferView"),
            img.get("uri").and_then(Value::as_str),
        ) {
            (Some(v), _) => view(v.as_u64().unwrap_or(0) as usize)?.0.to_vec(),
            (None, Some(uri)) if uri.starts_with("data:") => {
                base64(uri.split_once(',').map_or("", |(_, d)| d))?
            }
            _ => Vec::new(),
        };
        out.images.push(bytes);
    }
    let textures = json["textures"].as_array().cloned().unwrap_or_default();
    let materials = json["materials"].as_array().cloned().unwrap_or_default();
    // Nodes and parents.
    let nodes = json["nodes"].as_array().cloned().unwrap_or_default();
    let mut parent = vec![None; nodes.len()];
    for (i, n) in nodes.iter().enumerate() {
        for c in n["children"].as_array().into_iter().flatten() {
            if let Some(c) = c.as_u64().map(|c| c as usize).filter(|c| *c < nodes.len()) {
                parent[c] = Some(i);
            }
        }
    }
    let vec_of = |v: &Value, n: usize, default: &[f32]| -> Vec<f32> {
        v.as_array()
            .map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.) as f32).collect())
            .filter(|a: &Vec<f32>| a.len() == n)
            .unwrap_or_else(|| default.to_vec())
    };
    for (i, n) in nodes.iter().enumerate() {
        let t = vec_of(&n["translation"], 3, &[0.; 3]);
        let r = vec_of(&n["rotation"], 4, &[0., 0., 0., 1.]);
        let s = vec_of(&n["scale"], 3, &[1.; 3]);
        out.nodes.push(Node {
            name: n["name"]
                .as_str()
                .map_or_else(|| format!("node {i}"), str::to_owned),
            parent: parent[i],
            translation: [t[0], t[1], t[2]],
            rotation: [r[0], r[1], r[2], r[3]],
            scale: [s[0], s[1], s[2]],
        });
    }
    // The first skin.
    if let Some(skin) = json["skins"].as_array().and_then(|s| s.first()) {
        out.joints = skin["joints"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|j| j.as_u64().map(|j| j as usize))
            .collect();
        if let Some(a) = skin["inverseBindMatrices"].as_u64() {
            out.inverse_binds = floats(a as usize)?
                .into_iter()
                .map(|m| std::array::from_fn(|i| m.get(i).copied().unwrap_or(0.)))
                .collect();
        }
    }
    // Meshes: every primitive of triangles.
    for mesh in json["meshes"].as_array().into_iter().flatten() {
        for prim in mesh["primitives"].as_array().into_iter().flatten() {
            if prim["mode"].as_u64().unwrap_or(4) != 4 {
                continue;
            }
            let attrs = &prim["attributes"];
            let get = |name: &str| attrs.get(name).and_then(Value::as_u64).map(|a| a as usize);
            let Some(pos) = get("POSITION") else { continue };
            let mut part = Part {
                colour: [1.; 4],
                ..Part::default()
            };
            part.positions = floats(pos)?
                .into_iter()
                .map(|v| [v[0], v[1], v[2]])
                .collect();
            if let Some(a) = get("NORMAL") {
                part.normals = floats(a)?.into_iter().map(|v| [v[0], v[1], v[2]]).collect();
            }
            if let Some(a) = get("TEXCOORD_0") {
                part.uvs = floats(a)?.into_iter().map(|v| [v[0], v[1]]).collect();
            }
            if let Some(a) = get("JOINTS_0") {
                part.joints = floats(a)?
                    .into_iter()
                    .map(|v| std::array::from_fn(|i| v.get(i).copied().unwrap_or(0.) as u16))
                    .collect();
            }
            if let Some(a) = get("WEIGHTS_0") {
                part.weights = floats(a)?
                    .into_iter()
                    .map(|v| std::array::from_fn(|i| v.get(i).copied().unwrap_or(0.)))
                    .collect();
            }
            part.indices = match prim["indices"].as_u64() {
                Some(a) => floats(a as usize)?
                    .into_iter()
                    .map(|v| v[0] as u32)
                    .collect(),
                None => (0..part.positions.len() as u32).collect(),
            };
            if let Some(m) = prim["material"]
                .as_u64()
                .and_then(|m| materials.get(m as usize))
            {
                let pbr = &m["pbrMetallicRoughness"];
                let c = vec_of(&pbr["baseColorFactor"], 4, &[1.; 4]);
                part.colour = [c[0], c[1], c[2], c[3]];
                part.image = pbr["baseColorTexture"]["index"]
                    .as_u64()
                    .and_then(|t| textures.get(t as usize))
                    .and_then(|t| t["source"].as_u64())
                    .map(|s| s as usize);
            }
            out.parts.push(part);
        }
    }
    if out.parts.is_empty() && json["animations"].as_array().is_none_or(Vec::is_empty) {
        return Err(bad("the file holds no mesh and no animation"));
    }
    // Animation clips.
    for (k, anim) in json["animations"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        let samplers = anim["samplers"].as_array().cloned().unwrap_or_default();
        let mut clip = Clip {
            name: anim["name"]
                .as_str()
                .map_or_else(|| format!("clip {}", k + 1), str::to_owned),
            duration: 0.,
            channels: Vec::new(),
        };
        for ch in anim["channels"].as_array().into_iter().flatten() {
            let Some(node) = ch["target"]["node"].as_u64() else {
                continue;
            };
            let path = ch["target"]["path"].as_str().unwrap_or("").to_owned();
            if !matches!(path.as_str(), "translation" | "rotation" | "scale") {
                continue;
            }
            let Some(s) = ch["sampler"]
                .as_u64()
                .and_then(|s| samplers.get(s as usize))
            else {
                continue;
            };
            let times: Vec<f32> = floats(s["input"].as_u64().unwrap_or(0) as usize)?
                .into_iter()
                .map(|v| v[0])
                .collect();
            let mut values = floats(s["output"].as_u64().unwrap_or(0) as usize)?;
            // Cubic splines keep in-tangent, value, out-tangent per key.
            if s["interpolation"].as_str() == Some("CUBICSPLINE") && values.len() == times.len() * 3
            {
                values = values.chunks(3).map(|c| c[1].clone()).collect();
            }
            clip.duration = clip.duration.max(times.last().copied().unwrap_or(0.));
            clip.channels.push(Channel {
                node: node as usize,
                path,
                times,
                values,
            });
        }
        out.clips.push(clip);
    }
    Ok(out)
}

fn base64(text: &str) -> Result<Vec<u8>, String> {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let mut acc = 0u32;
    let mut bits = 0;
    for c in text
        .bytes()
        .filter(|c| !c.is_ascii_whitespace() && *c != b'=')
    {
        let v = ALPHABET
            .iter()
            .position(|a| *a == c)
            .ok_or_else(|| bad("the glTF's embedded data is not base64"))? as u32;
        acc = acc << 6 | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Ok(out)
}

/// Where Blender is: the one named (the Studio's setting), else the newest
/// in the usual install folders, else on PATH.
pub fn find_blender(named: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = named.filter(|p| p.is_file()) {
        return Some(p.to_path_buf());
    }
    let mut found: Vec<PathBuf> = Vec::new();
    for root in [
        std::env::var_os("ProgramFiles"),
        std::env::var_os("ProgramW6432"),
        std::env::var_os("ProgramFiles(x86)"),
    ]
    .into_iter()
    .flatten()
    {
        let base = PathBuf::from(root).join("Blender Foundation");
        for e in std::fs::read_dir(&base).into_iter().flatten().flatten() {
            let exe = e.path().join("blender.exe");
            if exe.is_file() {
                found.push(exe);
            }
        }
    }
    if let Some(steam) = std::env::var_os("ProgramFiles(x86)") {
        let exe = PathBuf::from(steam).join("Steam/steamapps/common/Blender/blender.exe");
        if exe.is_file() {
            found.push(exe);
        }
    }
    found.sort();
    if let Some(newest) = found.pop() {
        return Some(newest);
    }
    let name = if cfg!(windows) {
        "blender.exe"
    } else {
        "blender"
    };
    std::env::var_os("PATH").and_then(|path| {
        std::env::split_paths(&path)
            .map(|d| d.join(name))
            .find(|p| p.is_file())
    })
}

/// The Python Blender runs: open or import the file, then export one `.glb`
/// with its meshes, materials, skin and every action.
const TO_GLB: &str = r#"
import bpy, sys
args = sys.argv[sys.argv.index("--") + 1:]
src, dst = args[0], args[1]
low = src.lower()
if low.endswith(".blend"):
    bpy.ops.wm.open_mainfile(filepath=src)
else:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    if low.endswith(".fbx"):
        bpy.ops.import_scene.fbx(filepath=src)
    elif low.endswith(".obj"):
        bpy.ops.wm.obj_import(filepath=src)
    else:
        bpy.ops.import_scene.gltf(filepath=src)
bpy.ops.export_scene.gltf(filepath=dst, export_format="GLB", export_animations=True,
    export_skins=True, export_apply=False, export_yup=True)
"#;

/// A file Blender opens or imports, written as a `.glb` beside the Studio's
/// other temporary files, and its bytes.
pub fn through_blender(blender: &Path, file: &Path) -> Result<Vec<u8>, String> {
    let dir = std::env::temp_dir().join("kh2-mod-studio-import");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let script = dir.join("to_glb.py");
    std::fs::write(&script, TO_GLB).map_err(|e| e.to_string())?;
    let out = dir.join("import.glb");
    let _ = std::fs::remove_file(&out);
    let mut command = std::process::Command::new(blender);
    command
        .arg("--background")
        .arg("--factory-startup")
        .arg("--python")
        .arg(&script)
        .arg("--")
        .arg(file)
        .arg(&out);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let result = command
        .output()
        .map_err(|e| format!("Blender could not be started: {e}"))?;
    match std::fs::read(&out) {
        Ok(bytes) => Ok(bytes),
        Err(_) => {
            let said = String::from_utf8_lossy(&result.stderr);
            let last = said
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("");
            Err(format!("Blender did not write the model ({last})"))
        }
    }
}

/// Reads a model or animation file: `.glb`/`.gltf` directly, the others
/// through Blender (`blender`: where it is, when known).
pub fn read_file(file: &Path, blender: Option<&Path>) -> Result<Imported, String> {
    let ext = file
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let Some((_, needs_blender)) = KINDS.iter().find(|(k, _)| *k == ext) else {
        return Err(format!(
            ".{ext} files are not read: use .glb, .gltf, .obj, .fbx or .blend"
        ));
    };
    let bytes = if *needs_blender {
        let blender = find_blender(blender).ok_or_else(|| {
            format!(".{ext} files need Blender installed (blender.org); choose blender.exe in Settings, or export a .glb")
        })?;
        through_blender(&blender, file)?
    } else {
        std::fs::read(file).map_err(|e| e.to_string())?
    };
    read_gltf(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A one-triangle `.glb` written here reads back as one part of three
    /// positions and three indices.
    #[test]
    fn a_small_glb_reads_back() {
        let mut bin = Vec::new();
        for v in [[0f32, 0., 0.], [1., 0., 0.], [0., 1., 0.]] {
            for c in v {
                bin.extend(c.to_le_bytes());
            }
        }
        for i in [0u16, 1, 2] {
            bin.extend(i.to_le_bytes());
        }
        bin.extend([0, 0]);
        let json = serde_json::json!({
            "asset": {"version": "2.0"},
            "buffers": [{"byteLength": bin.len()}],
            "bufferViews": [{"buffer": 0, "byteOffset": 0, "byteLength": 36},
                            {"buffer": 0, "byteOffset": 36, "byteLength": 6}],
            "accessors": [{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3"},
                          {"bufferView": 1, "componentType": 5123, "count": 3, "type": "SCALAR"}],
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "indices": 1}]}],
            "nodes": [{"mesh": 0, "name": "tri"}],
        });
        let mut text = json.to_string().into_bytes();
        while !text.len().is_multiple_of(4) {
            text.push(b' ');
        }
        let mut glb = Vec::new();
        glb.extend(b"glTF");
        glb.extend(2u32.to_le_bytes());
        glb.extend(((12 + 8 + text.len() + 8 + bin.len()) as u32).to_le_bytes());
        glb.extend((text.len() as u32).to_le_bytes());
        glb.extend(b"JSON");
        glb.extend(&text);
        glb.extend((bin.len() as u32).to_le_bytes());
        glb.extend(b"BIN\0");
        glb.extend(&bin);
        let m = read_gltf(&glb).unwrap();
        assert_eq!(m.parts.len(), 1);
        assert_eq!(m.parts[0].positions[1], [1., 0., 0.]);
        assert_eq!(m.parts[0].indices, vec![0, 1, 2]);
        assert_eq!(m.nodes[0].name, "tri");
        assert_eq!(m.triangles(), 1);
    }
}
