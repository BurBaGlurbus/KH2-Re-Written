//! Models and animations from 3D programs (Mythril Studio's docs/creator-kit.md, "Imports"):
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
    /// The material's name (the file's own, or "material N").
    pub material: String,
    /// Vertex colours (COLOR_0), when the file has them.
    pub colours: Vec<[f32; 4]>,
    /// The file's mesh this part is a primitive of.
    pub mesh: usize,
    /// Drawn from its front only (back faces culled), as a Birth by Sleep
    /// map's walls and furniture are; false: from both sides. Read from
    /// the material's `extras.kh2_one_sided` (a glTF's own `doubleSided`
    /// is left as models have always been drawn: both sides).
    pub one_sided: bool,
    /// Drawn without the area's or scene's fog, as a sky is (the fog's
    /// colour would hide it): the material's `extras.kh2_no_fog`.
    pub no_fog: bool,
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
    /// The nodes that place a mesh: (node, mesh). A mesh no node names is
    /// where the file has it.
    pub mesh_nodes: Vec<(usize, usize)>,
    /// Each animated picture's texture footer (`texture_animation`): the
    /// picture and its patches and scrolls.
    pub texture_footers: Vec<(usize, data::texture_footer::Footer)>,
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
    // The pictures' texture footers (`texture_animation::embed`).
    for f in json["extras"]["kh2_texture_footers"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let (Some(picture), Some(text)) = (f["picture"].as_u64(), f["footer"].as_str()) else {
            continue;
        };
        let footer = data::texture_footer::read(&base64(text)?).map_err(|e| e.to_string())?;
        out.texture_footers.push((picture as usize, footer));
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
        // A node is placed by its three parts or by one matrix (which is
        // taken apart into them).
        let (t, r, s) = match vec_of(&n["matrix"], 16, &[]).as_slice() {
            m if m.len() == 16 => {
                let (t, q, s) = untrs(&std::array::from_fn(|k| m[k]));
                (t.to_vec(), q.to_vec(), s.to_vec())
            }
            _ => (
                vec_of(&n["translation"], 3, &[0.; 3]),
                vec_of(&n["rotation"], 4, &[0., 0., 0., 1.]),
                vec_of(&n["scale"], 3, &[1.; 3]),
            ),
        };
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
    for (i, n) in nodes.iter().enumerate() {
        if let Some(m) = n["mesh"].as_u64() {
            out.mesh_nodes.push((i, m as usize));
        }
    }
    // Meshes: every primitive of triangles.
    for (mesh_index, mesh) in json["meshes"].as_array().into_iter().flatten().enumerate() {
        for prim in mesh["primitives"].as_array().into_iter().flatten() {
            if prim["mode"].as_u64().unwrap_or(4) != 4 {
                continue;
            }
            let attrs = &prim["attributes"];
            let get = |name: &str| attrs.get(name).and_then(Value::as_u64).map(|a| a as usize);
            let Some(pos) = get("POSITION") else { continue };
            let mut part = Part {
                colour: [1.; 4],
                mesh: mesh_index,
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
            if let Some(a) = get("COLOR_0") {
                part.colours = floats(a)?
                    .into_iter()
                    .map(|v| [v[0], v[1], v[2], v.get(3).copied().unwrap_or(1.)])
                    .collect();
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
            part.material = match prim["material"].as_u64() {
                Some(m) => materials
                    .get(m as usize)
                    .and_then(|v| v["name"].as_str())
                    .map_or_else(|| format!("material {}", m + 1), str::to_owned),
                None => "no material".to_owned(),
            };
            if let Some(m) = prim["material"]
                .as_u64()
                .and_then(|m| materials.get(m as usize))
            {
                let pbr = &m["pbrMetallicRoughness"];
                let c = vec_of(&pbr["baseColorFactor"], 4, &[1.; 4]);
                part.colour = [c[0], c[1], c[2], c[3]];
                part.one_sided = m["extras"]["kh2_one_sided"].as_bool() == Some(true);
                part.no_fog = m["extras"]["kh2_no_fog"].as_bool() == Some(true);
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

/// Game units in a 3D program's metre: the rig is exported in metres and
/// clips come back in them.
pub const UNITS_PER_METRE: f32 = 100.;

type Matrix = data::clip_import::Matrix;

/// A column-major matrix from a translation, a rotation (x y z w) and a
/// scale.
pub fn trs(t: [f32; 3], q: [f32; 4], s: [f32; 3]) -> Matrix {
    let [x, y, z, w] = q;
    [
        (1. - 2. * (y * y + z * z)) * s[0],
        2. * (x * y + w * z) * s[0],
        2. * (x * z - w * y) * s[0],
        0.,
        2. * (x * y - w * z) * s[1],
        (1. - 2. * (x * x + z * z)) * s[1],
        2. * (y * z + w * x) * s[1],
        0.,
        2. * (x * z + w * y) * s[2],
        2. * (y * z - w * x) * s[2],
        (1. - 2. * (x * x + y * y)) * s[2],
        0.,
        t[0],
        t[1],
        t[2],
        1.,
    ]
}

/// A matrix's translation, rotation (x y z w) and scale.
pub fn untrs(m: &Matrix) -> ([f32; 3], [f32; 4], [f32; 3]) {
    let len = |c: usize| (m[c * 4].powi(2) + m[c * 4 + 1].powi(2) + m[c * 4 + 2].powi(2)).sqrt();
    let s = [len(0), len(1), len(2)].map(|v| if v > 1e-8 { v } else { 1. });
    let r = |row: usize, col: usize| m[col * 4 + row] / s[col];
    let trace = r(0, 0) + r(1, 1) + r(2, 2);
    let q = if trace > 0. {
        let k = (trace + 1.).sqrt() * 2.;
        [
            (r(2, 1) - r(1, 2)) / k,
            (r(0, 2) - r(2, 0)) / k,
            (r(1, 0) - r(0, 1)) / k,
            k / 4.,
        ]
    } else if r(0, 0) > r(1, 1) && r(0, 0) > r(2, 2) {
        let k = (1. + r(0, 0) - r(1, 1) - r(2, 2)).sqrt() * 2.;
        [
            k / 4.,
            (r(0, 1) + r(1, 0)) / k,
            (r(0, 2) + r(2, 0)) / k,
            (r(2, 1) - r(1, 2)) / k,
        ]
    } else if r(1, 1) > r(2, 2) {
        let k = (1. + r(1, 1) - r(0, 0) - r(2, 2)).sqrt() * 2.;
        [
            (r(0, 1) + r(1, 0)) / k,
            k / 4.,
            (r(1, 2) + r(2, 1)) / k,
            (r(0, 2) - r(2, 0)) / k,
        ]
    } else {
        let k = (1. + r(2, 2) - r(0, 0) - r(1, 1)).sqrt() * 2.;
        [
            (r(0, 2) + r(2, 0)) / k,
            (r(1, 2) + r(2, 1)) / k,
            k / 4.,
            (r(1, 0) - r(0, 1)) / k,
        ]
    };
    ([m[12], m[13], m[14]], q, s)
}

/// A channel's value at `time` (seconds): keys interpolated, rotations
/// along the shorter way and normalised.
pub(crate) fn sample(channel: &Channel, time: f32) -> Option<Vec<f32>> {
    let last = channel.times.len().checked_sub(1)?;
    let after = channel
        .times
        .iter()
        .position(|&t| t >= time)
        .unwrap_or(last);
    if after == 0 || channel.times[after] <= time {
        return channel.values.get(after).cloned();
    }
    let (a, b) = (&channel.values[after - 1], &channel.values[after]);
    let (t0, t1) = (channel.times[after - 1], channel.times[after]);
    let f = ((time - t0) / (t1 - t0).max(1e-6)).clamp(0., 1.);
    let rotation = channel.path == "rotation";
    let flip = if rotation && a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>() < 0. {
        -1.
    } else {
        1.
    };
    let mut v: Vec<f32> = a
        .iter()
        .zip(b)
        .map(|(x, y)| x + (y * flip - x) * f)
        .collect();
    if rotation {
        let n = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-8);
        v.iter_mut().for_each(|x| *x /= n);
    }
    Some(v)
}

/// Clip `index` of a model, sampled at 60 frames a second, as the game
/// takes it: every node a joint (name, parent), its rest and its local
/// matrix each frame, translations in game units.
pub fn clip(model: &Imported, index: usize) -> Result<data::clip_import::Clip, String> {
    let c = model
        .clips
        .get(index)
        .ok_or_else(|| bad("the file has no animation of that number"))?;
    let unit = UNITS_PER_METRE;
    let rest_of = |n: &Node| trs(n.translation.map(|v| v * unit), n.rotation, n.scale);
    let frames = ((c.duration * 60.).round() as usize).max(1) + 1;
    let mut out = data::clip_import::Clip {
        name: c.name.clone(),
        joints: model
            .nodes
            .iter()
            .map(|n| (n.name.clone(), n.parent))
            .collect(),
        rest: model.nodes.iter().map(rest_of).collect(),
        frames: Vec::with_capacity(frames),
        map: Vec::new(),
    };
    for f in 0..frames {
        let time = f as f32 / 60.;
        let frame = model
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let (mut t, mut q, mut s) = (n.translation, n.rotation, n.scale);
                for ch in c.channels.iter().filter(|ch| ch.node == i) {
                    let Some(v) = sample(ch, time) else { continue };
                    match (ch.path.as_str(), v.as_slice()) {
                        ("translation", [x, y, z]) => t = [*x, *y, *z],
                        ("rotation", [x, y, z, w]) => q = [*x, *y, *z, *w],
                        ("scale", [x, y, z]) => s = [*x, *y, *z],
                        _ => {}
                    }
                }
                trs(t.map(|v| v * unit), q, s)
            })
            .collect();
        out.frames.push(frame);
    }
    Ok(out)
}

/// A rig for 3D programs: a `.glb` with one joint per bone of a skeleton
/// (`bone_000`, `bone_001`, ...; parents -1 for none, rest model-space
/// matrices in game units), in metres, skinned to a small marker at each
/// joint so programs read it as an armature. Clips made on it come back
/// bone for bone (`clip`, `data::clip_import`).
pub fn rig_glb(parents: &[i32], rest: &[Matrix]) -> Vec<u8> {
    use serde_json::json;
    let unit = UNITS_PER_METRE;
    let locals = data::clip_import::rest_locals(parents, rest);
    let bones = rest.len();
    let mut nodes = Vec::with_capacity(bones + 1);
    for (i, local) in locals.iter().enumerate() {
        let (t, q, s) = untrs(local);
        let children: Vec<usize> = (0..bones).filter(|&c| parents[c] == i as i32).collect();
        let mut node = json!({
            "name": format!("bone_{i:03}"),
            "translation": t.map(|v| v / unit),
            "rotation": q,
            "scale": s,
        });
        if !children.is_empty() {
            node["children"] = json!(children);
        }
        nodes.push(node);
    }
    let roots: Vec<usize> = (0..bones).filter(|&i| parents[i] < 0).collect();
    // Markers: a small four-sided shape at each joint, all of it on that
    // joint.
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut joints: Vec<[u16; 4]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let size = 0.015;
    let corners = [
        [size, 0., 0.],
        [-size, 0., size],
        [-size, 0., -size],
        [0., size * 2., 0.],
    ];
    for (i, m) in rest.iter().enumerate() {
        let at = [m[12] / unit, m[13] / unit, m[14] / unit];
        let base = positions.len() as u32;
        for d in corners {
            positions.push([at[0] + d[0], at[1] + d[1], at[2] + d[2]]);
            joints.push([i as u16, 0, 0, 0]);
        }
        indices.extend([0, 1, 2, 0, 1, 3, 1, 2, 3, 2, 0, 3].map(|k| base + k));
    }
    let weights: Vec<[f32; 4]> = vec![[1., 0., 0., 0.]; positions.len()];
    let inverse_binds: Vec<Matrix> = rest
        .iter()
        .map(|m| {
            let mut metres = *m;
            for v in &mut metres[12..15] {
                *v /= unit;
            }
            data::clip_import::inverse(&metres).unwrap_or(data::clip_import::IDENTITY)
        })
        .collect();
    let mut bin: Vec<u8> = Vec::new();
    let mut views = Vec::new();
    let mut push = |bytes: Vec<u8>, target: Option<u32>| -> usize {
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }
        let mut view = json!({ "buffer": 0, "byteOffset": bin.len(), "byteLength": bytes.len() });
        if let Some(t) = target {
            view["target"] = json!(t);
        }
        bin.extend(bytes);
        views.push(view);
        views.len() - 1
    };
    let floats = |v: &[f32]| v.iter().flat_map(|f| f.to_le_bytes()).collect::<Vec<u8>>();
    let pos_view = push(floats(&positions.concat()), Some(34962));
    let joint_view = push(
        joints
            .concat()
            .iter()
            .flat_map(|j| j.to_le_bytes())
            .collect(),
        Some(34962),
    );
    let weight_view = push(floats(&weights.concat()), Some(34962));
    let index_view = push(
        indices.iter().flat_map(|i| i.to_le_bytes()).collect(),
        Some(34963),
    );
    let ibm_view = push(floats(&inverse_binds.concat()), None);
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in &positions {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let count = positions.len();
    nodes.push(json!({ "name": "markers", "mesh": 0, "skin": 0 }));
    let mut scene_nodes = roots.clone();
    scene_nodes.push(bones);
    let description = json!({
        "asset": { "version": "2.0", "generator": "Mythril Studio rig" },
        "scene": 0,
        "scenes": [{ "nodes": scene_nodes }],
        "nodes": nodes,
        "skins": [{
            "joints": (0..bones).collect::<Vec<_>>(),
            "inverseBindMatrices": 4,
            "skeleton": roots.first().copied().unwrap_or(0),
        }],
        "meshes": [{ "name": "markers", "primitives": [{
            "attributes": { "POSITION": 0, "JOINTS_0": 1, "WEIGHTS_0": 2 },
            "indices": 3,
        }] }],
        "accessors": [
            { "bufferView": pos_view, "componentType": 5126, "count": count, "type": "VEC3", "min": lo, "max": hi },
            { "bufferView": joint_view, "componentType": 5123, "count": count, "type": "VEC4" },
            { "bufferView": weight_view, "componentType": 5126, "count": count, "type": "VEC4" },
            { "bufferView": index_view, "componentType": 5125, "count": indices.len(), "type": "SCALAR" },
            { "bufferView": ibm_view, "componentType": 5126, "count": bones, "type": "MAT4" },
        ],
        "bufferViews": views,
        "buffers": [{ "byteLength": bin.len() }],
    });
    glb(&description, bin)
}

/// A binary glTF of a description and its data.
pub(crate) fn glb(description: &Value, mut bin: Vec<u8>) -> Vec<u8> {
    let mut text = serde_json::to_vec(description).unwrap_or_default();
    while !text.len().is_multiple_of(4) {
        text.push(b' ');
    }
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    let total = 12 + 8 + text.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend(b"glTF");
    out.extend(2u32.to_le_bytes());
    out.extend((total as u32).to_le_bytes());
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(b"JSON");
    out.extend(text);
    out.extend((bin.len() as u32).to_le_bytes());
    out.extend(b"BIN\0");
    out.extend(bin);
    out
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
