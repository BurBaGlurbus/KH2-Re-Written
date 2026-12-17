//! A map recipe's `model` block (Mythril Studio's map maker,
//! docs/creator-kit.md): a playable room's map archive built from a model of
//! a 3D program, in the manner of OpenKH's MapGen (`mapdef.yml`). The
//! archive takes the place of the room's `map/<room>.map` as an ordinary
//! file of the mod. [rewrite design: the original has no such tool]
//!
//! ```json
//! "model": {
//!   "file": "models/my-room.glb", "scale": 100,
//!   "rotate": [0, 0, 0], "offset": [0, 0, 0],
//!   "sky": "map/tt05.map",
//!   "materials": {
//!     "Grass": { "collision": "walk", "camera": true, "shown": true, "surface": 11 },
//!     "Fence": { "collision": "wall" },
//!     "Blocker": { "collision": "wall", "shown": false }
//!   }
//! }
//! ```
//!
//! and in the recipe's `area.things`, map objects of other rooms:
//! `{ "kind": "prop", "from": "map/tt05.map", "object": 3, "at": [0, 0, 0], "turn": 90 }`.
//!
//! Each material is walked on (`walk`: surface flags 0x3F1), a wall (`wall`:
//! 0x0F1, which no foot is placed on) or passed through (`none`); its
//! `camera` collision keeps the camera out (0x3F0, `CH_e`), `shown` draws it,
//! and `surface` is the footstep sound (`ground`, 1 stone to 30, as in
//! MapGen's list). What is made (`data::map_write`): the `MAP` model and
//! textures, cut into cells under a DOCT so the room is drawn cell by cell,
//! the body collision (`ID_e`), the camera collision, the light floor
//! (`COL_`, every walked polygon on light 0), the environment record (the
//! sky's room's, else the replaced room's, then the recipe's own `light`),
//! the sky models (`SK0`, `SK1`) of the `sky` room, the props with their
//! models copied from their rooms, the navigation map drawn from the floors
//! (`"minimap": false` leaves it out) and, for a picture the indexed
//! texture cannot hold whole, its HD picture (`Built::hd`).
//!
//! The room's own light, at the recipe's top:
//!
//! ```json
//! "light": {
//!   "background": "#101622",
//!   "characters": "#808080", "shadow": 128,
//!   "fog": { "colour": "#8090a0", "near": 1000, "far": 9000, "strength": 80 }
//! }
//! ```
//!
//! `background` is the colour behind everything; `characters` the colour
//! everyone in the room is lit with (the light table's entry 0, where
//! #808080 leaves them as drawn) and `shadow` how dark their shadows are
//! (0 to 255, 128 as drawn); `fog` its colour, where it starts and where it
//! is thickest, and how much it covers there (`"fog": false` for none).
//! Each key left out stays as the environment record had it.
//!
//! Layers, at the recipe's top: what is shown and hidden together in play,
//! each one of the map's background groups (63 and down; what names no
//! layer is group 0, always there). A material's `"layer": "Bridge"` puts it on
//! one: its triangles are drawn, and collide, only while the layer is
//! shown. The room's script shows the layers as `shown` says when the room
//! is entered (`VisibilityOn` and `VisibilityOff`, `creator::area`), and a
//! box of the area block shows or hides one as Sora walks in.
//!
//! ```json
//! "layers": [ { "name": "Bridge", "shown": false } ]
//! ```
//!
//! A material's `"scroll": [0.5, 0]` slides its picture (pictures a
//! second, across and down; `UVSC`), and its frames (set by the room
//! maker's parts, `Material::frames`) show other pictures after its own,
//! over and over (`TEXA`).
//!
//! `"base": "map/tt05.map"` starts from a game room: the built archive is
//! that room's own, whole, with the recipe's model beside it (a second map
//! model, `PRT`, with its own textures and draw table), the collisions
//! made again from the room's own polygons and the model's, and the
//! recipe's props after the room's. The sky, the navigation map and the
//! light are the room's own (the recipe's `light` still goes over them).
use crate::import::Imported;
use crate::recipe::Problem;
use data::bar::{self, Bar, BarData, BarItem};
use data::map_write::{
    self, Frames, Look, Moving, Picture, Placement, Polygon, RadarMark, Triangle,
};
use serde_json::Value;

/// How a material collides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Collision {
    Walk,
    Wall,
    None,
}

impl Collision {
    pub const ALL: [Collision; 3] = [Collision::Walk, Collision::Wall, Collision::None];

    pub fn word(self) -> &'static str {
        match self {
            Collision::Walk => "walk",
            Collision::Wall => "wall",
            Collision::None => "none",
        }
    }
}

/// What the recipe says of one material.
#[derive(Clone, Debug, PartialEq)]
pub struct Material {
    pub collision: Collision,
    pub camera: bool,
    pub shown: bool,
    pub surface: u8,
    /// The map's background group it is on: 0 is always there, the others
    /// a layer of the recipe (`layer_group`), shown and hidden in play.
    pub group: u8,
    /// How its picture slides: pictures a second, across and down.
    pub scroll: [f32; 2],
    /// The pictures shown after its own, over and over (each a place in
    /// the model's images), and how long each is shown, in sixtieths of a
    /// second.
    pub frames: Vec<usize>,
    pub frame_ticks: u16,
    /// Its picture is drawn texel by texel, not smoothed (pixel art).
    pub sharp: bool,
}

impl Default for Material {
    fn default() -> Self {
        Material {
            collision: Collision::Walk,
            camera: true,
            shown: true,
            surface: 1,
            group: 0,
            scroll: [0.; 2],
            frames: Vec::new(),
            frame_ticks: 8,
            sharp: false,
        }
    }
}

/// A layer of the room: what is shown and hidden together in play.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layer {
    pub name: String,
    /// Shown when the room is entered.
    pub shown: bool,
}

/// The most layers a room has (the map's background groups 1 to 63).
pub const LAYERS: usize = 63;

/// The recipe's `layers` (none without the key).
pub fn layers(recipe: &Value) -> Result<Vec<Layer>, Problem> {
    let Some(list) = recipe.get("layers").filter(|l| !l.is_null()) else {
        return Ok(Vec::new());
    };
    let list = list.as_array().ok_or_else(|| {
        problem(
            "layers",
            "is not a list",
            "[{ \"name\": \"Bridge\", \"shown\": false }]",
        )
    })?;
    if list.len() > LAYERS {
        return Err(problem(
            "layers",
            &format!("has {} layers", list.len()),
            "at most 63",
        ));
    }
    let mut out: Vec<Layer> = Vec::new();
    for (i, l) in list.iter().enumerate() {
        let name = l
            .get("name")
            .and_then(Value::as_str)
            .filter(|n| !n.is_empty())
            .ok_or_else(|| problem(&format!("layers[{i}].name"), "is missing", "\"Bridge\""))?;
        if out.iter().any(|o| o.name == name) {
            return Err(problem(
                &format!("layers[{i}].name"),
                "is a name another layer has",
                "a name of its own",
            ));
        }
        out.push(Layer {
            name: name.to_owned(),
            shown: l.get("shown").and_then(Value::as_bool).unwrap_or(true),
        });
    }
    Ok(out)
}

/// The background group of the layer named `name`: the first layer is
/// group 63 and they go down from there (a game room's own groups go up
/// from 0, so a room that starts from one keeps clear of them).
pub fn layer_group(layers: &[Layer], name: &str) -> Option<u8> {
    layers
        .iter()
        .take(LAYERS)
        .position(|l| l.name == name)
        .map(|i| 63 - i as u8)
}

/// The game room the recipe starts from (`base`).
pub fn base(recipe: &Value) -> Option<String> {
    recipe
        .get("base")
        .and_then(Value::as_str)
        .filter(|b| b.starts_with("map/") && b.ends_with(".map"))
        .map(str::to_owned)
}

/// Two numbers of a recipe (a scroll), [0, 0] when left out.
pub fn two(v: Option<&Value>, field: &str) -> Result<[f32; 2], Problem> {
    match v {
        None | Some(Value::Null) => Ok([0.; 2]),
        Some(Value::Array(a)) if a.len() == 2 && a.iter().all(Value::is_number) => {
            Ok(std::array::from_fn(|i| a[i].as_f64().unwrap_or(0.) as f32))
        }
        _ => Err(problem(field, "is not two numbers", "[0.5, 0]")),
    }
}

/// Surface flags of walked and wall polygons, and of camera and light ones
/// (MapGen's defaults and `mapdef.yml` examples).
pub const WALK_FLAGS: u32 = 0x3F1;
pub const WALL_FLAGS: u32 = 0x0F1;
pub const CAMERA_FLAGS: u32 = 0x3F0;
pub const LIGHT_FLAGS: u32 = 0x8_03F1;

/// MapGen's footstep sounds (`ground`), from 1.
pub const SURFACES: [&str; 30] = [
    "Stone",
    "Stone (special)",
    "Dirt",
    "Dirt (special)",
    "Sand",
    "Sand (special)",
    "Wood",
    "Board",
    "Creaky wood",
    "Lawn",
    "Grass",
    "Dry grass",
    "Water",
    "Deep water",
    "Snow",
    "Metal",
    "Iron wire",
    "Carpet",
    "Cloth",
    "Sofa",
    "Roof",
    "Roof (special)",
    "Electric",
    "Electric (special)",
    "Glass",
    "Rubber",
    "Bone",
    "Paper",
    "Fragment",
    "Last",
];

/// A map object placed from another room.
#[derive(Clone, Debug, PartialEq)]
pub struct Prop {
    pub from: String,
    pub object: usize,
    pub at: [f32; 3],
    pub turn: f32,
    /// Whether it is bumped into and stood on (`"collide"`).
    pub collide: Collide,
}

/// What of a prop the room's collision holds. [rewrite design: the game's
/// own rooms have their map objects' collision among the room's own, made
/// by hand]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Collide {
    /// Nothing: it is walked through.
    #[default]
    None,
    /// The box around it: four walls, and its top walked on.
    Box,
    /// Its own shape: what is steep is a wall, what lies flat is walked on.
    Shape,
}

impl Collide {
    pub const ALL: [Collide; 3] = [Collide::None, Collide::Box, Collide::Shape];

    pub fn word(self) -> &'static str {
        match self {
            Collide::None => "none",
            Collide::Box => "box",
            Collide::Shape => "shape",
        }
    }
}

/// The room's fog (`light.fog`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fog {
    pub colour: [u8; 3],
    pub near: f32,
    pub far: f32,
    /// How much of what is far the fog covers, 0 to 100.
    pub strength: f32,
}

/// A recipe's `light` block: what it changes of the environment record.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Light {
    pub background: Option<[u8; 3]>,
    pub characters: Option<[u8; 3]>,
    pub shadow: Option<u8>,
    /// `Some(None)`: no fog.
    pub fog: Option<Option<Fog>>,
}

impl Light {
    /// The environment record `record` (type 14, 0x58 bytes or more) with
    /// this light's values.
    pub fn apply(&self, record: &mut [u8]) {
        if record.len() < 0x58 {
            return;
        }
        if let Some(c) = self.background {
            record[..3].copy_from_slice(&c);
        }
        // The light table's entry 0: the one a floor built here is on.
        if let Some(c) = self.characters {
            record[4..7].copy_from_slice(&c);
        }
        if let Some(a) = self.shadow {
            record[7] = a;
        }
        if let Some(fog) = self.fog {
            // (No fog: the neutral grey from 0 to 255, `area_fog`.)
            let (colour, range) = match fog {
                Some(f) => (
                    f.colour,
                    [
                        f.near,
                        f.far,
                        (255. * (1. - f.strength / 100.)).round().clamp(0., 255.),
                        255.,
                    ],
                ),
                None => ([0x80; 3], [1000., 1_000_000., 0., 255.]),
            };
            record[0x44..0x47].copy_from_slice(&colour);
            for (k, v) in range.iter().enumerate() {
                record[0x48 + k * 4..0x4c + k * 4].copy_from_slice(&v.to_le_bytes());
            }
        }
    }
}

/// `#rrggbb` as its three bytes.
pub fn colour_of(text: &str) -> Option<[u8; 3]> {
    let hex = text.strip_prefix('#')?;
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

/// The recipe's `light` block (None without one).
pub fn light(recipe: &Value) -> Result<Option<Light>, Problem> {
    let Some(l) = recipe.get("light").filter(|l| !l.is_null()) else {
        return Ok(None);
    };
    if !l.is_object() {
        return Err(problem(
            "light",
            "is not a block",
            "{ \"background\": \"#101622\" }",
        ));
    }
    let colour = |v: &Value, field: &str| -> Result<[u8; 3], Problem> {
        v.as_str()
            .and_then(colour_of)
            .ok_or_else(|| problem(field, "is not a colour", "\"#rrggbb\""))
    };
    let mut out = Light::default();
    if let Some(v) = l.get("background") {
        out.background = Some(colour(v, "light.background")?);
    }
    if let Some(v) = l.get("characters") {
        out.characters = Some(colour(v, "light.characters")?);
    }
    if let Some(v) = l.get("shadow") {
        out.shadow = Some(
            v.as_u64()
                .filter(|a| *a <= 255)
                .ok_or_else(|| problem("light.shadow", "is not a number from 0 to 255", "128"))?
                as u8,
        );
    }
    match l.get("fog") {
        None | Some(Value::Null) => {}
        Some(Value::Bool(false)) => out.fog = Some(None),
        Some(f) if f.is_object() => {
            let number = |key: &str, default: f64, most: f64| -> Result<f32, Problem> {
                match f.get(key) {
                    None | Some(Value::Null) => Ok(default as f32),
                    Some(v) => v
                        .as_f64()
                        .filter(|n| (0. ..=most).contains(n))
                        .map(|n| n as f32)
                        .ok_or_else(|| {
                            problem(
                                &format!("light.fog.{key}"),
                                "is not a number it can be",
                                &format!("{default}"),
                            )
                        }),
                }
            };
            let near = number("near", 1000., 1_000_000.)?;
            let far = number("far", 10_000., 1_000_000.)?;
            if far <= near {
                return Err(problem(
                    "light.fog.far",
                    "is not past near",
                    "a distance greater than near",
                ));
            }
            out.fog = Some(Some(Fog {
                colour: match f.get("colour") {
                    Some(v) => colour(v, "light.fog.colour")?,
                    None => [0x80, 0x90, 0xa0],
                },
                near,
                far,
                strength: number("strength", 100., 100.)?,
            }));
        }
        Some(_) => {
            return Err(problem(
                "light.fog",
                "is not a block or false",
                "{ \"colour\": \"#8090a0\" }",
            ));
        }
    }
    Ok(Some(out))
}

/// The ways out the recipe's `area.things` place (its doors), for the
/// navigation map.
pub fn exits(recipe: &Value) -> Vec<RadarMark> {
    let things = recipe
        .get("area")
        .and_then(|a| a.get("things"))
        .and_then(Value::as_array);
    let mut out = Vec::new();
    for t in things.into_iter().flatten() {
        if t.get("kind").and_then(Value::as_str) != Some("door") {
            continue;
        }
        let at = three(t.get("at"), "", [0.; 3]).unwrap_or([0.; 3]);
        let size = three(t.get("size"), "", [300., 200., 100.]).unwrap_or([300., 200., 100.]);
        out.push(RadarMark {
            at: [at[0], at[2]],
            half: [size[0] / 2., size[2] / 2.],
            turn: t.get("turn").and_then(Value::as_f64).unwrap_or(0.) as f32,
        });
    }
    out
}

/// Whether the room gets a navigation map (`"minimap": false` for none).
pub fn minimap(recipe: &Value) -> bool {
    recipe
        .get("minimap")
        .and_then(Value::as_bool)
        .unwrap_or(true)
}

/// A recipe's `model` block, with the recipe's own light, ways out and
/// navigation map choice.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub file: String,
    pub scale: f32,
    pub rotate: [f32; 3],
    pub offset: [f32; 3],
    pub sky: Option<String>,
    pub materials: Vec<(String, Material)>,
    pub props: Vec<Prop>,
    pub light: Option<Light>,
    pub exits: Vec<RadarMark>,
    pub minimap: bool,
    /// The game room it starts from (`base`).
    pub base: Option<String>,
}

impl Settings {
    /// The material's settings, the defaults where the recipe has none.
    pub fn material(&self, name: &str) -> Material {
        self.materials
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, m)| m.clone())
            .unwrap_or_default()
    }
}

fn problem(field: &str, what: &str, expected: &str) -> Problem {
    Problem::new(field, what, expected)
}

fn three(v: Option<&Value>, field: &str, default: [f32; 3]) -> Result<[f32; 3], Problem> {
    match v {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Array(a)) if a.len() == 3 && a.iter().all(Value::is_number) => {
            Ok(std::array::from_fn(|i| a[i].as_f64().unwrap_or(0.) as f32))
        }
        _ => Err(problem(field, "is not three numbers", "[0, 0, 0]")),
    }
}

/// The recipe's `model` block (None without one).
pub fn read(recipe: &Value) -> Result<Option<Settings>, Problem> {
    let Some(m) = recipe.get("model").filter(|m| !m.is_null()) else {
        return Ok(None);
    };
    let file = m
        .get("file")
        .and_then(Value::as_str)
        .ok_or_else(|| problem("model.file", "is missing", "\"models/my-room.glb\""))?
        .to_owned();
    let scale = match m.get("scale") {
        None | Some(Value::Null) => 100.,
        Some(v) => v
            .as_f64()
            .filter(|s| *s > 0. && *s <= 100_000.)
            .ok_or_else(|| problem("model.scale", "is not a size above 0", "100"))?
            as f32,
    };
    let layers = layers(recipe)?;
    let mut materials = Vec::new();
    if let Some(list) = m.get("materials").and_then(Value::as_object) {
        for (name, v) in list {
            let at = |key: &str| format!("model.materials.{name}.{key}");
            let mut mat = Material::default();
            if let Some(word) = v.get("collision").and_then(Value::as_str) {
                mat.collision = Collision::ALL
                    .into_iter()
                    .find(|c| c.word() == word)
                    .ok_or_else(|| {
                        problem(&at("collision"), "is not a collision", "walk, wall or none")
                    })?;
            }
            if let Some(b) = v.get("camera") {
                mat.camera = b
                    .as_bool()
                    .ok_or_else(|| problem(&at("camera"), "is not true or false", "true"))?;
            }
            if let Some(b) = v.get("shown") {
                mat.shown = b
                    .as_bool()
                    .ok_or_else(|| problem(&at("shown"), "is not true or false", "true"))?;
            }
            if let Some(s) = v.get("surface") {
                mat.surface =
                    s.as_u64().filter(|s| (1..=30).contains(s)).ok_or_else(|| {
                        problem(&at("surface"), "is not a surface from 1 to 30", "1")
                    })? as u8;
            }
            if let Some(l) = v
                .get("layer")
                .and_then(Value::as_str)
                .filter(|l| !l.is_empty())
            {
                mat.group = layer_group(&layers, l).ok_or_else(|| {
                    problem(
                        &at("layer"),
                        "is not a layer of the recipe",
                        "a name of layers",
                    )
                })?;
            }
            mat.scroll = two(v.get("scroll"), &at("scroll"))?;
            // An animated picture's frames: places in the model's images
            // (a Source map's materials, `games::source_map`).
            if let Some(list) = v.get("frames").filter(|f| !f.is_null()) {
                mat.frames = list
                    .as_array()
                    .and_then(|l| {
                        l.iter()
                            .map(|i| i.as_u64().map(|i| i as usize))
                            .collect::<Option<Vec<_>>>()
                    })
                    .ok_or_else(|| {
                        problem(
                            &at("frames"),
                            "is not a list of picture numbers",
                            "[3, 4, 5]",
                        )
                    })?;
            }
            if let Some(t) = v.get("frame_time") {
                mat.frame_ticks =
                    t.as_u64()
                        .filter(|t| (1..=6000).contains(t))
                        .ok_or_else(|| {
                            problem(
                                &at("frame_time"),
                                "is not sixtieths of a second from 1 to 6000",
                                "8",
                            )
                        })? as u16;
            }
            if let Some(sharp) = v.get("sharp") {
                mat.sharp = sharp
                    .as_bool()
                    .ok_or_else(|| problem(&at("sharp"), "is not true or false", "true"))?;
            }
            materials.push((name.clone(), mat));
        }
    }
    let mut props = Vec::new();
    let things = recipe
        .get("area")
        .and_then(|a| a.get("things"))
        .and_then(Value::as_array);
    for (i, t) in things.into_iter().flatten().enumerate() {
        if t.get("kind").and_then(Value::as_str) != Some("prop") {
            continue;
        }
        let at = |key: &str| format!("area.things[{i}].{key}");
        props.push(Prop {
            from: t
                .get("from")
                .and_then(Value::as_str)
                .filter(|f| f.starts_with("map/") && f.ends_with(".map"))
                .ok_or_else(|| {
                    problem(&at("from"), "is not a room's map file", "\"map/tt05.map\"")
                })?
                .to_owned(),
            object: t
                .get("object")
                .and_then(Value::as_u64)
                .ok_or_else(|| problem(&at("object"), "is not a map object's number", "0"))?
                as usize,
            at: three(t.get("at"), &at("at"), [0.; 3])?,
            turn: t.get("turn").and_then(Value::as_f64).unwrap_or(0.) as f32,
            collide: match t.get("collide") {
                None | Some(Value::Null) | Some(Value::Bool(false)) => Collide::None,
                Some(Value::Bool(true)) => Collide::Box,
                Some(v) => v
                    .as_str()
                    .and_then(|word| Collide::ALL.into_iter().find(|c| c.word() == word))
                    .ok_or_else(|| {
                        problem(
                            &at("collide"),
                            "is not a way to collide",
                            "none, box or shape",
                        )
                    })?,
            },
        });
    }
    Ok(Some(Settings {
        file,
        scale,
        rotate: three(m.get("rotate"), "model.rotate", [0.; 3])?,
        offset: three(m.get("offset"), "model.offset", [0.; 3])?,
        sky: m
            .get("sky")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_owned),
        materials,
        props,
        light: light(recipe)?,
        exits: exits(recipe),
        minimap: minimap(recipe),
        base: base(recipe),
    }))
}

/// The model's material names, in the order they first come.
pub fn materials(model: &Imported) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in &model.parts {
        if !out.contains(&p.material) {
            out.push(p.material.clone());
        }
    }
    out
}

type Matrix = [f32; 16];

fn mul(a: &Matrix, b: &Matrix) -> Matrix {
    let mut out = [0.; 16];
    for c in 0..4 {
        for r in 0..4 {
            out[c * 4 + r] = (0..4).map(|k| a[k * 4 + r] * b[c * 4 + k]).sum();
        }
    }
    out
}

fn apply(m: &Matrix, p: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|r| m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r])
}

/// A node's matrix in the file's world.
fn world(model: &Imported, node: usize) -> Matrix {
    let mut m = crate::import::trs([0.; 3], [0., 0., 0., 1.], [1.; 3]);
    let mut at = Some(node);
    let mut guard = 0;
    while let Some(n) = at.and_then(|i| model.nodes.get(i)) {
        m = mul(&crate::import::trs(n.translation, n.rotation, n.scale), &m);
        at = n.parent;
        guard += 1;
        if guard > 256 {
            break;
        }
    }
    m
}

/// The recipe's placement of the whole model: scale, then turns about x, y
/// and z (degrees), then the offset (game units, the stage's axes).
fn placement(s: &Settings) -> Matrix {
    let [rx, ry, rz] = s.rotate.map(f32::to_radians);
    let q = |axis: [f32; 3], a: f32| {
        let h = a / 2.;
        [
            axis[0] * h.sin(),
            axis[1] * h.sin(),
            axis[2] * h.sin(),
            h.cos(),
        ]
    };
    let one = |rot: [f32; 4]| crate::import::trs([0.; 3], rot, [1.; 3]);
    let turned = mul(
        &one(q([0., 0., 1.], rz)),
        &mul(&one(q([0., 1., 0.], ry)), &one(q([1., 0., 0.], rx))),
    );
    let scaled = mul(
        &turned,
        &crate::import::trs([0.; 3], [0., 0., 0., 1.], [s.scale; 3]),
    );
    let mut m = scaled;
    m[12] += s.offset[0];
    m[13] += s.offset[1];
    m[14] += s.offset[2];
    m
}

/// A built map archive and what went into it.
#[derive(Clone, Debug, Default)]
pub struct Built {
    pub bytes: Vec<u8>,
    pub triangles: usize,
    pub walked: usize,
    pub walls: usize,
    pub camera: usize,
    pub textures: usize,
    pub props: usize,
    pub sky: bool,
    /// The cells the model is drawn in (the DOCT's entries).
    pub cells: usize,
    /// The navigation map's side in pixels (0 without one).
    pub minimap: usize,
    /// The HD pictures to store beside the map: each one's name under
    /// `remastered/<the map's path>/` and its DDS bytes.
    pub hd: Vec<(String, Vec<u8>)>,
    /// Lowest and highest corner of the model in the room (stage axes).
    pub bounds: ([f32; 3], [f32; 3]),
    /// What was left out and why.
    pub notes: Vec<String>,
    /// The entries copied whole from the game's rooms (the base, the sky,
    /// the props): their HD pictures are the game's own, found by where
    /// each entry was in its room and is here.
    pub copied: Vec<Copied>,
    /// The triangles drawn on a layer (not group 0).
    pub layered: usize,
    /// The scroll records and animated pictures written.
    pub scrolls: usize,
    pub animated: usize,
    /// It starts from a game room (`base`): the model is the archive's
    /// `PRT`, when it has triangles at all.
    pub based: bool,
}

/// An entry of the built archive copied whole from a game room.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Copied {
    /// The room it is from, like `map/tt05.map`.
    pub from: String,
    /// Where it was in that room's archive, where it is in the built one
    /// and its size.
    pub source: usize,
    pub at: usize,
    pub size: usize,
}

/// An entry of a BAR: type, name and bytes.
type Entry = (u16, [u8; 4], Vec<u8>);

/// The entries of a BAR, each with where it is in the archive.
fn entries_at(archive: &[u8]) -> Vec<(usize, Entry)> {
    let Ok(table) = bar::read_bar(archive) else {
        return Vec::new();
    };
    table
        .entries
        .iter()
        .filter(|e| e.offset > 0)
        .filter_map(|e| {
            archive
                .get(e.offset as usize..e.offset as usize + e.size as usize)
                .map(|b| (e.offset as usize, (e.entry_type, e.name_bytes, b.to_vec())))
        })
        .collect()
}

/// The entries of a BAR.
fn entries(archive: &[u8]) -> Vec<Entry> {
    entries_at(archive).into_iter().map(|(_, e)| e).collect()
}

/// The entries of the archive being built, each with the game room it was
/// copied from (and where it was there) when it was.
#[derive(Default)]
struct Items {
    list: Vec<Entry>,
    from: Vec<Option<(String, usize)>>,
}

impl Items {
    fn made(&mut self, entry: Entry) {
        self.list.push(entry);
        self.from.push(None);
    }

    fn copied(&mut self, room: &str, at: usize, entry: Entry) {
        self.list.push(entry);
        self.from.push(Some((room.to_owned(), at)));
    }
}

/// A level container's first level (`visual::scenery::level_payload`: the
/// model data's first word -1, then u32 offsets from the data's +0x10 to
/// each level's whole model); any other payload is itself.
fn first_level(payload: &[u8]) -> &[u8] {
    const MODEL_DATA: usize = 0x90;
    let word = |at: usize| -> Option<u32> {
        Some(u32::from_le_bytes(
            payload
                .get(MODEL_DATA + at..MODEL_DATA + at + 4)?
                .try_into()
                .ok()?,
        ))
    };
    if word(0) != Some(u32::MAX) {
        return payload;
    }
    let Some(first) = word(0x10).filter(|&o| o != 0) else {
        return payload;
    };
    let end = word(0x14)
        .filter(|&o| o != 0)
        .map_or(payload.len(), |o| MODEL_DATA + o as usize);
    payload
        .get(MODEL_DATA + first as usize..end)
        .unwrap_or(payload)
}

/// How steep a prop's face may be and still be walked on: its normal's
/// part along up (the game's own walls start where a floor's falls under
/// about 0.7).
const PROP_FLOOR: f32 = 0.7;

/// A prop's collision in the room (stage axes): each triangle, and whether
/// it is walked on; and whether the prop moves. The box around the prop as
/// it stands, or its own triangles: a flat one walked on from above, a steep
/// one a wall from both its sides (the model does not say which side is
/// out). None when its model does not read.
#[allow(clippy::type_complexity)]
fn prop_shape(archive: &[u8], p: &Prop) -> Option<(Vec<([[f32; 3]; 3], bool)>, bool)> {
    let (entries, record) = bob_of(archive, p.object)?;
    let payload = &entries.first()?.1.2;
    let model = data::model_inspection::model_from_payload(first_level(payload), None, &[]).ok()?;
    let (scale, moves) = match &record {
        Some(r) => {
            let f = |o: usize| f32::from_le_bytes(r[o..o + 4].try_into().unwrap());
            (
                [f(0x18), f(0x1c), f(0x20)],
                i32::from_le_bytes(r[0x2c..0x30].try_into().unwrap()) >= 0,
            )
        }
        None => ([1.; 3], false),
    };
    let points: Vec<[f32; 3]> = model
        .poses
        .first()?
        .position_bits
        .iter()
        .map(|v| [0, 1, 2].map(|k| f32::from_bits(v[k]) * scale[k]))
        .collect();
    if points.is_empty() || points.iter().flatten().any(|x| !x.is_finite()) {
        return None;
    }
    // Where the placement puts a point of the model: turned about up, then
    // moved (`visual::scenery::Placement::transform`).
    let (sin, cos) = p.turn.to_radians().sin_cos();
    let placed = |v: [f32; 3]| {
        [
            p.at[0] + v[0] * cos + v[2] * sin,
            p.at[1] + v[1],
            p.at[2] - v[0] * sin + v[2] * cos,
        ]
    };
    let normal = |[a, b, c]: [[f32; 3]; 3]| -> Option<[f32; 3]> {
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        (len.is_finite() && len > 1e-6).then(|| n.map(|x| x / len))
    };
    let mut out = Vec::new();
    match p.collide {
        Collide::None => {}
        Collide::Box => {
            let mut lo = [f32::MAX; 3];
            let mut hi = [f32::MIN; 3];
            for v in &points {
                for k in 0..3 {
                    lo[k] = lo[k].min(v[k]);
                    hi[k] = hi[k].max(v[k]);
                }
            }
            let corner = |x: bool, y: bool, z: bool| {
                placed([
                    if x { hi[0] } else { lo[0] },
                    if y { hi[1] } else { lo[1] },
                    if z { hi[2] } else { lo[2] },
                ])
            };
            // Each side seen from outside, its corners going round to the left.
            let mut side = |four: [[f32; 3]; 4], walked: bool| {
                out.push(([four[0], four[1], four[2]], walked));
                out.push(([four[0], four[2], four[3]], walked));
            };
            side(
                [
                    corner(false, true, false),
                    corner(false, true, true),
                    corner(true, true, true),
                    corner(true, true, false),
                ],
                true,
            );
            side(
                [
                    corner(true, false, false),
                    corner(true, true, false),
                    corner(true, true, true),
                    corner(true, false, true),
                ],
                false,
            );
            side(
                [
                    corner(false, false, true),
                    corner(false, true, true),
                    corner(false, true, false),
                    corner(false, false, false),
                ],
                false,
            );
            side(
                [
                    corner(true, false, true),
                    corner(true, true, true),
                    corner(false, true, true),
                    corner(false, false, true),
                ],
                false,
            );
            side(
                [
                    corner(false, false, false),
                    corner(false, true, false),
                    corner(true, true, false),
                    corner(true, false, false),
                ],
                false,
            );
        }
        Collide::Shape => {
            for part in &model.parts {
                for t in part.indices.chunks_exact(3) {
                    let Some(corners) = (|| {
                        Some([
                            placed(*points.get(t[0] as usize)?),
                            placed(*points.get(t[1] as usize)?),
                            placed(*points.get(t[2] as usize)?),
                        ])
                    })() else {
                        continue;
                    };
                    let Some(n) = normal(corners) else {
                        continue;
                    };
                    let turned = [corners[0], corners[2], corners[1]];
                    if n[1].abs() >= PROP_FLOOR {
                        out.push((if n[1] > 0. { corners } else { turned }, true));
                    } else {
                        out.push((corners, false));
                        out.push((turned, false));
                    }
                }
            }
        }
    }
    (!out.is_empty()).then_some((out, moves))
}

/// The polygons of a game room's collision (a COCT), as `map_write::coct`
/// takes them: each triangle (a four-cornered polygon is two) with its
/// flags, sound, floor level and background group, wound as its own plane
/// looks.
fn polygons_of(coct: &[u8]) -> Result<Vec<Polygon>, String> {
    let c = data::room_collision::read(coct).map_err(|e| e.to_string())?;
    let point = |i: u32| -> Option<[f32; 3]> {
        let v = c.vertex_bits.get(i as usize)?;
        Some([0, 1, 2].map(|k| f32::from_bits(v[k])))
    };
    let mut group_of = vec![0u8; c.polygons.len()];
    for m in &c.meshes {
        for i in m.polygon_range[0]..m.polygon_range[1] {
            if let Some(g) = group_of.get_mut(i as usize) {
                *g = m.group;
            }
        }
    }
    let mut out = Vec::new();
    for (i, corners) in c.triangle_indices().map_err(|e| e.to_string())? {
        let p = &c.polygons[i];
        let (Some(a), Some(b), Some(d)) = (point(corners[0]), point(corners[1]), point(corners[2]))
        else {
            continue;
        };
        // The way the polygon's own plane looks.
        let own: Option<[f32; 3]> = usize::try_from(p.plane)
            .ok()
            .and_then(|k| c.plane_bits.get(k))
            .map(|v| [0, 1, 2].map(|k| f32::from_bits(v[k])));
        let (u, v) = (
            [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
            [d[0] - a[0], d[1] - a[1], d[2] - a[2]],
        );
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let against = own.is_some_and(|o| n[0] * o[0] + n[1] * o[1] + n[2] * o[2] < 0.);
        out.push(Polygon {
            corners: if against { [a, d, b] } else { [a, b, d] },
            flags: usize::try_from(p.attribute)
                .ok()
                .and_then(|k| c.attributes.get(k))
                .copied()
                .unwrap_or(0),
            ground: p.ground,
            floor_level: p.floor_level,
            group: group_of[i],
        });
    }
    Ok(out)
}

/// The `n`th map object's model of a map archive: its type-4 'BOB' entry
/// and the 'BOB' entries after it up to the next type 4 (its textures and
/// motions), and the first placement of it, when there is one.
fn bob_of(archive: &[u8], n: usize) -> Option<(Vec<(usize, Entry)>, Option<Vec<u8>>)> {
    let list = entries_at(archive);
    let starts: Vec<usize> = list
        .iter()
        .enumerate()
        .filter(|(_, (_, (t, name, b)))| *t == 4 && name[..3] == *b"BOB" && !b.is_empty())
        .map(|(i, _)| i)
        .collect();
    let first = *starts.get(n)?;
    let mut out = vec![list[first].clone()];
    for e in &list[first + 1..] {
        if e.1.0 == 4 {
            break;
        }
        if e.1.1[..3] == *b"BOB" {
            out.push(e.clone());
        }
    }
    let record = list
        .iter()
        .find(|e| e.1.0 == 21)
        .and_then(|(_, (_, _, d))| {
            let word = |at: usize| Some(i32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?));
            let (off, size) = (word(0)?.max(0) as usize, word(4)?.max(0) as usize);
            d.get(off..off + size)?
                .as_chunks::<0x68>()
                .0
                .iter()
                .find(|r| i32::from_le_bytes(r[0x24..0x28].try_into().unwrap()) == n as i32)
                .map(|r| r.to_vec())
        });
    Some((out, record))
}

/// The number of map objects (type-4 'BOB' entries) of a map archive.
pub fn bob_count(archive: &[u8]) -> usize {
    entries(archive)
        .iter()
        .filter(|(t, name, b)| *t == 4 && name[..3] == *b"BOB" && !b.is_empty())
        .count()
}

/// A picture of the file as RGBA (PNG; another kind is left out).
fn picture(bytes: &[u8]) -> Option<Picture> {
    map_write::decode_png(bytes)
}

/// The map archive of `model` placed by `s`. `room` is the replaced room's
/// own archive (for its environment); `read_map` reads another room's map
/// archive (the sky's, the props', the base's).
pub fn build(
    model: &Imported,
    s: &Settings,
    room: Option<&[u8]>,
    read_map: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Result<Built, String> {
    let mut built = Built::default();
    // The game room this one starts from.
    let base =
        match &s.base {
            Some(path) => Some(read_map(path).ok_or_else(|| {
                format!("{path}, the room this one starts from, could not be read")
            })?),
            None => None,
        };
    let whole = placement(s);
    // Each mesh where its nodes put it (or where the file has it).
    let mut placed: Vec<(usize, Matrix)> = Vec::new();
    for (i, part) in model.parts.iter().enumerate() {
        let nodes: Vec<usize> = model
            .mesh_nodes
            .iter()
            .filter(|(_, m)| *m == part.mesh)
            .map(|(n, _)| *n)
            .collect();
        if nodes.is_empty() {
            placed.push((i, whole));
        }
        for n in nodes {
            placed.push((i, mul(&whole, &world(model, n))));
        }
    }
    // Textures: one per picture a shown material uses, and one white one
    // for parts with none (their colour goes on the vertices).
    let mut pictures: Vec<Picture> = Vec::new();
    let mut picture_of: Vec<Option<usize>> = vec![None; model.images.len()];
    let mut white: Option<usize> = None;
    let mut triangles: Vec<Triangle> = Vec::new();
    let mut floors: Vec<[[f32; 3]; 3]> = Vec::new();
    let mut body = Vec::new();
    let mut camera = Vec::new();
    let mut light = Vec::new();
    let mut lo = [f32::MAX; 3];
    let mut hi = [f32::MIN; 3];
    // Triangles past the game's reach (a far coast or sea around a whole
    // world's map, as Birth by Sleep's have) are left out, and said.
    let mut far = 0usize;
    // What moves the pictures: the scroll records (a texture and its
    // pictures a second) and the animated textures.
    let mut scrolls: Vec<(usize, [f32; 2])> = Vec::new();
    let mut frames: Vec<Frames> = Vec::new();
    let mut scrolls_left = false;
    for (i, m) in &placed {
        let part = &model.parts[*i];
        let mat = s.material(&part.material);
        let texture = if mat.shown {
            let from_picture = part.image.and_then(|img| {
                if let Some(t) = picture_of.get(img).copied().flatten() {
                    return Some(t);
                }
                let p = picture(model.images.get(img)?);
                if p.is_none() {
                    built.notes.push(format!(
                        "The picture of {} is not a PNG: it is drawn in its colour. Export the model with PNG textures.",
                        part.material
                    ));
                }
                let p = p?;
                pictures.push(p);
                picture_of[img] = Some(pictures.len() - 1);
                Some(pictures.len() - 1)
            });
            Some(from_picture.unwrap_or_else(|| {
                *white.get_or_insert_with(|| {
                    pictures.push(Picture {
                        width: 128,
                        height: 128,
                        rgba: vec![255; 128 * 128 * 4],
                    });
                    pictures.len() - 1
                })
            }))
        } else {
            None
        };
        let with_picture = texture.is_some() && part.image.is_some() && texture != white;
        let scroll = match texture {
            Some(t) if mat.scroll != [0.; 2] => {
                let at = scrolls
                    .iter()
                    .position(|x| *x == (t, mat.scroll))
                    .or_else(|| {
                        (scrolls.len() < 31).then(|| {
                            scrolls.push((t, mat.scroll));
                            scrolls.len() - 1
                        })
                    });
                scrolls_left |= at.is_none();
                at.map_or(0, |i| i as u8 + 1)
            }
            _ => 0,
        };
        if let Some(t) = texture.filter(|t| {
            with_picture && !mat.frames.is_empty() && !frames.iter().any(|f| f.picture == *t)
        }) {
            let images: Vec<Picture> = mat
                .frames
                .iter()
                .filter_map(|&i| picture(model.images.get(i)?))
                .collect();
            if images.len() < mat.frames.len() {
                built.notes.push(format!(
                    "A picture {} is animated with is not a PNG: it is left out.",
                    part.material
                ));
            }
            if !images.is_empty() {
                frames.push(Frames {
                    picture: t,
                    images,
                    ticks: mat.frame_ticks,
                });
            }
        }
        for tri in part.indices.as_chunks::<3>().0 {
            let idx = tri.map(|v| v as usize);
            if idx.iter().any(|&v| v >= part.positions.len()) {
                continue;
            }
            let corners = idx.map(|v| apply(m, part.positions[v]));
            if corners.iter().flatten().any(|v| v.abs() > 32000.) {
                far += 1;
                continue;
            }
            for c in &corners {
                for k in 0..3 {
                    lo[k] = lo[k].min(c[k]);
                    hi[k] = hi[k].max(c[k]);
                }
            }
            if let Some(texture) = texture {
                let colour = |v: usize| -> [u8; 4] {
                    let base = if with_picture { [1.; 4] } else { part.colour };
                    let vc = part.colours.get(v).copied().unwrap_or([1.; 4]);
                    std::array::from_fn(|k| (base[k] * vc[k] * 128.).round().clamp(0., 255.) as u8)
                };
                triangles.push(Triangle {
                    corners,
                    uvs: idx.map(|v| part.uvs.get(v).copied().unwrap_or([0., 0.])),
                    colours: idx.map(colour),
                    texture,
                    group: mat.group,
                    scroll,
                    one_sided: part.one_sided,
                    sharp: mat.sharp,
                });
                built.layered += usize::from(mat.group != 0);
            }
            let engine = map_write::engine(corners);
            match mat.collision {
                Collision::Walk => {
                    built.walked += 1;
                    floors.push(corners);
                    body.push(Polygon {
                        corners: engine,
                        flags: WALK_FLAGS,
                        ground: mat.surface,
                        floor_level: 0,
                        group: mat.group,
                    });
                    light.push(Polygon {
                        corners: engine,
                        flags: LIGHT_FLAGS,
                        ground: 0,
                        floor_level: 0,
                        group: 0,
                    });
                }
                Collision::Wall => {
                    built.walls += 1;
                    body.push(Polygon {
                        corners: engine,
                        flags: WALL_FLAGS,
                        ground: mat.surface,
                        floor_level: 0,
                        group: mat.group,
                    });
                }
                Collision::None => {}
            }
            // (What is on a layer does not keep the camera out: the
            // camera's collision is not switched with the layers.)
            if mat.camera && mat.collision != Collision::None && mat.group == 0 {
                built.camera += 1;
                camera.push(Polygon {
                    corners: engine,
                    flags: CAMERA_FLAGS,
                    ground: 0,
                    floor_level: 0,
                    group: 0,
                });
            }
        }
    }
    // Props that collide: their box or their own shape among the room's
    // collision (and the camera's, which they keep out as walls do).
    let mut prop_archives: Vec<(String, Option<Vec<u8>>)> = Vec::new();
    for p in s.props.iter().filter(|p| p.collide != Collide::None) {
        if !prop_archives.iter().any(|(f, _)| *f == p.from) {
            prop_archives.push((p.from.clone(), read_map(&p.from)));
        }
        let shape = prop_archives
            .iter()
            .find(|(f, _)| *f == p.from)
            .and_then(|(_, a)| a.as_deref())
            .and_then(|archive| prop_shape(archive, p));
        let Some((faces, moves)) = shape else {
            built.notes.push(format!(
                "The shape of map object {} of {} could not be read: it is walked through.",
                p.object, p.from
            ));
            continue;
        };
        if moves {
            built.notes.push(format!(
                "Map object {} of {} moves: its collision stays where it first stands.",
                p.object, p.from
            ));
        }
        for (corners, walked) in faces {
            let engine = map_write::engine(corners);
            if walked {
                built.walked += 1;
                floors.push(corners);
                body.push(Polygon {
                    corners: engine,
                    flags: WALK_FLAGS,
                    ground: 0,
                    floor_level: 0,
                    group: 0,
                });
                light.push(Polygon {
                    corners: engine,
                    flags: LIGHT_FLAGS,
                    ground: 0,
                    floor_level: 0,
                    group: 0,
                });
            } else {
                built.walls += 1;
                body.push(Polygon {
                    corners: engine,
                    flags: WALL_FLAGS,
                    ground: 0,
                    floor_level: 0,
                    group: 0,
                });
            }
            built.camera += 1;
            camera.push(Polygon {
                corners: engine,
                flags: CAMERA_FLAGS,
                ground: 0,
                floor_level: 0,
                group: 0,
            });
        }
    }
    let nothing = lo[0] > hi[0];
    if nothing && far > 0 {
        return Err("the whole model is past 32000 units from the room's middle, as far as the game's map can reach: make it smaller (Size) or move it".into());
    }
    if nothing && base.is_none() {
        return Err("the model has no triangles".into());
    }
    if far > 0 {
        built.notes.push(format!(
            "{far} triangles past 32000 units from the room's middle (as far as the game's map reaches) are left out: make the model smaller (Size) or move it to keep them."
        ));
    }
    if !nothing && lo.iter().chain(&hi).any(|v| v.abs() > 32000.) {
        return Err(format!(
            "the model reaches {:.0} units from the room's middle; the game's map can reach 32000: make it smaller (Size) or move it",
            lo.iter().chain(&hi).map(|v| v.abs()).fold(0., f32::max)
        ));
    }
    if base.is_none() && triangles.is_empty() {
        return Err("no material of the model is shown".into());
    }
    if base.is_none() && body.is_empty() {
        return Err("no material of the model can be walked on or bumped into".into());
    }
    if scrolls_left {
        built.notes.push(
            "More than 31 pictures slide: a map holds 31 scrolls, and the rest stand still.".into(),
        );
    }
    built.bounds = if nothing {
        ([0.; 3], [0.; 3])
    } else {
        (lo, hi)
    };
    built.based = base.is_some();
    built.triangles = triangles.len();
    built.textures = pictures.len();
    built.scrolls = scrolls.len();
    built.animated = frames.len();
    let looks: Vec<Look> = pictures
        .iter()
        .enumerate()
        .map(|(i, p)| Look {
            texture: i,
            alpha: map_write::has_alpha(p),
        })
        .collect();
    let animated: Vec<bool> = (0..pictures.len())
        .map(|i| frames.iter().any(|f| f.picture == i))
        .collect();
    let moving = Moving {
        scrolls: scrolls
            .iter()
            .map(|(t, speed)| {
                let [w, h] = map_write::texture_size(&pictures[*t]);
                [speed[0] * w as f32, speed[1] * h as f32]
            })
            .collect(),
        frames,
    };
    // The model in cells, each a rendering group under the draw table.
    let tree = map_write::draw_tree(&triangles);
    built.cells = tree.cells.len();
    // Collision: more than one holds has its flat faces joined, and said;
    // more than it holds even so is refused, never cut short.
    let joins: std::cell::RefCell<Vec<String>> = Default::default();
    let coct_of = |what: &str, polygons: &[Polygon]| -> Result<Option<Vec<u8>>, String> {
        match map_write::coct_noted(polygons) {
            Ok(None) => Ok(None),
            Ok(Some((bytes, joined))) => {
                if let Some([before, after]) = joined {
                    let mut what = what.to_owned();
                    if let Some(first) = what.get_mut(..1) {
                        first.make_ascii_uppercase();
                    }
                    joins.borrow_mut().push(format!(
                        "{what} has {before} triangles, more than a collision holds: its flat faces are joined into {after}. It is walked and bumped into as before."
                    ));
                }
                Ok(Some(bytes))
            }
            Err(why) => Err(format!(
                "{what} {why}. What lies flat is joined already; what is left is curved or bumpy. Mark some materials as passed through (or not blocking the camera), or use fewer triangles for what is walked on and bumped into: a plain shape under the detailed one, the detailed one passed through"
            )),
        }
    };
    let mut items = Items::default();
    // The model's own entries: the room's map model, or beside a base
    // room's a second one of its own name.
    let own = if base.is_some() { *b"PRT\0" } else { *b"MAP\0" };
    let mut bank: Option<usize> = None;
    let mut own_model = |items: &mut Items| -> Result<(), String> {
        if triangles.is_empty() {
            return Ok(());
        }
        items.made((
            4,
            own,
            map_write::model(&triangles, &looks, pictures.len() as u16, &tree.cells)?,
        ));
        bank = Some(items.list.len());
        items.made((7, own, map_write::textures(&pictures, &moving)));
        items.made((
            5,
            if base.is_some() { own } else { *b"eh_1" },
            map_write::doct(&tree),
        ));
        Ok(())
    };
    if let (Some(archive), Some(path)) = (&base, &s.base) {
        // The room's own entries, whole; its collisions made again with
        // the model's polygons among its own.
        let mut done = [false; 3];
        for (at, (kind, name, bytes)) in entries_at(archive) {
            let slot = match kind {
                6 => Some((0, &body, "the room's collision")),
                11 => Some((1, &camera, "the camera's collision")),
                15 => Some((2, &light, "the light floor")),
                _ => None,
            };
            match slot {
                Some((k, mine, what)) if !done[k] => {
                    done[k] = true;
                    if mine.is_empty() {
                        items.copied(path, at, (kind, name, bytes));
                        continue;
                    }
                    let mut all =
                        polygons_of(&bytes).map_err(|why| format!("{what} of {path}: {why}"))?;
                    all.extend(mine.iter().copied());
                    match coct_of(what, &all)? {
                        Some(made) => items.made((kind, name, made)),
                        None => items.copied(path, at, (kind, name, bytes)),
                    }
                }
                _ if kind == 14 => {
                    let mut record = bytes;
                    if let Some(light) = &s.light {
                        light.apply(&mut record);
                    }
                    items.made((kind, name, record));
                }
                _ => items.copied(path, at, (kind, name, bytes)),
            }
        }
        for (k, (kind, name, mine, what)) in [
            (6u16, *b"ID_e", &body, "the room's collision"),
            (11, *b"CH_e", &camera, "the camera's collision"),
            (15, *b"COL_", &light, "the light floor"),
        ]
        .into_iter()
        .enumerate()
        {
            if !done[k]
                && let Some(made) = coct_of(what, mine)?
            {
                items.made((kind, name, made));
            }
        }
        built.sky = items
            .list
            .iter()
            .any(|(t, n, _)| *t == 4 && n[..2] == *b"SK");
        own_model(&mut items)?;
    } else {
        own_model(&mut items)?;
        let made = coct_of("the room's collision", &body)?;
        items.made((6, *b"ID_e", made.ok_or("the collision could not be made")?));
        if let Some(c) = coct_of("the camera's collision", &camera)? {
            items.made((11, *b"CH_e", c));
        }
        if let Some(c) = coct_of("the light floor", &light)? {
            items.made((15, *b"COL_", c));
        }
        // The sky and the environment: the sky's room's, else this room's.
        let sky_archive = s.sky.as_deref().and_then(read_map);
        if s.sky.is_some() && sky_archive.is_none() {
            built.notes.push(format!(
                "{} could not be read: no sky.",
                s.sky.as_deref().unwrap_or("")
            ));
        }
        let environment_of = |a: &[u8]| {
            entries(a)
                .into_iter()
                .find(|(t, _, b)| *t == 14 && b.len() >= 0x58)
        };
        let environment = sky_archive
            .as_deref()
            .and_then(environment_of)
            .or_else(|| room.and_then(environment_of));
        let mut environment = environment.unwrap_or_else(|| {
            (
                14,
                *b"eh_1",
                // (Plain light and no fog: near, far, then the fog's
                // least and most, `visual::room::Environment`.)
                map_write::environment(
                    [0, 0, 0, 0x80],
                    [[0x80; 4]; 16],
                    [0x80, 0x80, 0x80, 0x80],
                    [1000., 1_000_000., 0., 255.],
                ),
            )
        });
        // The room's own light over it.
        if let Some(light) = &s.light {
            light.apply(&mut environment.2);
        }
        items.made(environment);
        if let (Some(a), Some(path)) = (&sky_archive, &s.sky) {
            let list = entries_at(a);
            for name in [*b"SK0\0", *b"SK1\0"] {
                let model = list
                    .iter()
                    .find(|(_, (t, n, b))| *t == 4 && n[..3] == name[..3] && !b.is_empty());
                let tex = list
                    .iter()
                    .find(|(_, (t, n, b))| *t == 7 && n[..3] == name[..3] && !b.is_empty());
                if let (Some(m), Some(t)) = (model, tex) {
                    items.copied(path, m.0, m.1.clone());
                    items.copied(path, t.0, t.1.clone());
                    built.sky = true;
                }
            }
            if !built.sky {
                built.notes.push(format!("{path} has no sky."));
            }
        }
    }
    // Props: each map object's model copied once (after a base room's
    // own), then the placements.
    let first_bob = items
        .list
        .iter()
        .filter(|(t, name, b)| *t == 4 && name[..3] == *b"BOB" && !b.is_empty())
        .count();
    let mut copied: Vec<(String, usize)> = Vec::new();
    let mut placements = Vec::new();
    let mut archives: Vec<(String, Option<Vec<u8>>)> = Vec::new();
    for p in &s.props {
        if !archives.iter().any(|(f, _)| *f == p.from) {
            archives.push((p.from.clone(), read_map(&p.from)));
        }
        let Some(archive) = archives
            .iter()
            .find(|(f, _)| *f == p.from)
            .and_then(|(_, a)| a.as_deref())
        else {
            built.notes.push(format!(
                "{} could not be read: its prop is left out.",
                p.from
            ));
            continue;
        };
        let Some((model_entries, record)) = bob_of(archive, p.object) else {
            built.notes.push(format!(
                "{} has no map object {}: it is left out.",
                p.from, p.object
            ));
            continue;
        };
        let index = match copied.iter().position(|c| *c == (p.from.clone(), p.object)) {
            Some(i) => i,
            None => {
                for (at, e) in model_entries {
                    items.copied(&p.from, at, e);
                }
                copied.push((p.from.clone(), p.object));
                copied.len() - 1
            }
        };
        let f = |r: &[u8], o: usize| f32::from_le_bytes(r[o..o + 4].try_into().unwrap());
        let i = |r: &[u8], o: usize| i32::from_le_bytes(r[o..o + 4].try_into().unwrap());
        let (scale, motion, flags, levels, rest) = match &record {
            Some(r) => (
                [f(r, 0x18), f(r, 0x1c), f(r, 0x20)],
                i(r, 0x2c),
                i(r, 0x34),
                [f(r, 0x38), f(r, 0x3c), f(r, 0x40), f(r, 0x44)],
                r[0x48..0x68].try_into().unwrap(),
            ),
            None => ([1.; 3], -1, 0, [0.; 4], [0; 0x20]),
        };
        placements.push(Placement {
            model: (first_bob + index) as i32,
            at: p.at,
            rotation: [0., -p.turn.to_radians(), 0.],
            scale,
            motion,
            flags,
            levels,
            rest,
        });
    }
    built.props = placements.len();
    built.notes.extend(joins.take());
    if !placements.is_empty() {
        let made = map_write::placements(&placements);
        // A base room's own placements first, in the list it has.
        let word = |d: &[u8], at: usize| {
            d.get(at..at + 4)
                .map(|b| i32::from_le_bytes(b.try_into().unwrap()))
        };
        let own_list = items.list.iter().position(|(t, _, d)| {
            *t == 21
                && matches!((word(d, 0), word(d, 4)), (Some(o), Some(n)) if o >= 8 && n >= 0 && (o + n) as usize <= d.len())
        });
        match own_list {
            Some(k) => {
                let d = &mut items.list[k].2;
                let (offset, size) = (
                    word(d, 0).unwrap_or(8) as usize,
                    word(d, 4).unwrap_or(0) as usize,
                );
                let end = offset + size;
                d.splice(end..end, made[8..].iter().copied());
                d[4..8].copy_from_slice(&((size + made.len() - 8) as i32).to_le_bytes());
                items.from[k] = None;
            }
            None => items.made((21, *b"out\0", made)),
        }
    }
    // The navigation map: one picture, as many times as the replaced room
    // has pictures (its scripts name one by its place among them). A base
    // room keeps its own.
    if s.minimap && base.is_none() {
        match map_write::radar(&floors, &s.exits) {
            Some(picture) => {
                let pictures = room
                    .map_or(0, |r| entries(r).iter().filter(|e| e.0 == 10).count())
                    .max(1);
                built.minimap = usize::from(u16::from_le_bytes([picture[0x24], picture[0x25]]));
                for _ in 0..pictures {
                    items.made((10, *b"rada", picture.clone()));
                }
            }
            None => built.notes.push(
                "No navigation map: nothing level is walked on, or the room lies too far from the middle of its space."
                    .into(),
            ),
        }
    }
    let origins = std::mem::take(&mut items.from);
    built.bytes = bar::write_bar(&Bar {
        header_field_8: 0,
        header_field_12: 0,
        items: items
            .list
            .into_iter()
            .map(|(entry_type, name_bytes, data)| BarItem {
                entry_type,
                index: 0,
                name_bytes,
                data: BarData::Bytes(data),
            })
            .collect(),
        layout: None,
    });
    // Where everything is in the archive: each copied entry, for the
    // game's own HD pictures of it, and the model's own pictures' places
    // among the archive's HD pictures (`hd_asset_scan`: a picture's HD
    // picture is found by where the picture is in the file).
    let table = bar::read_bar(&built.bytes).map_err(|e| e.to_string())?;
    for (entry, origin) in table.entries.iter().zip(&origins) {
        if let Some((from, source)) = origin {
            built.copied.push(Copied {
                from: from.clone(),
                source: *source,
                at: entry.offset as usize,
                size: entry.size as usize,
            });
        }
    }
    if let Some(entry) = bank.and_then(|k| table.entries.get(k)) {
        let inside = entry.offset as usize..entry.offset as usize + entry.size as usize;
        let slots: Vec<usize> = data::hd_asset_scan::scan("room.map", &built.bytes)
            .map(|scan| {
                scan.offsets
                    .iter()
                    .enumerate()
                    .filter(|(_, o)| inside.contains(&((**o & 0x1fff_ffff) as usize)))
                    .map(|(i, _)| i)
                    .collect()
            })
            .unwrap_or_default();
        // (An animated picture takes a second place, for its frames: it
        // is drawn from the map's own texture, with no HD picture.)
        let mut next = 0;
        for (i, p) in pictures.iter().enumerate() {
            let slot = slots.get(next).copied();
            next += 1 + usize::from(animated[i]);
            if animated[i] {
                continue;
            }
            if let (Some(slot), Some(hd)) = (slot, map_write::hd(p)) {
                built.hd.push((format!("-{slot}.dds"), map_write::dds(&hd)));
            }
        }
    }
    Ok(built)
}
