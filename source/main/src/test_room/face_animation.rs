//! Texture animation (TEXA) on the room's models: blinking eyes and the
//! faces a motion asks for.
//!
//! Each texture node of a model plays its idle animation from the model's
//! spawn (FUN_1401c0310 per tick): a record shows its image over the texture
//! (control 0) or the texture's own pixels (control 1, FUN_1401bfe60) for a
//! random time in its range (FUN_14019bed0), a jump moves on, a stop holds.
//! A motion's range trigger 0x17 (FUN_14040d810 -> FUN_1403cd890 ->
//! FUN_1401a8a20) asks for an animation by number on every node whose id map
//! holds it; the node plays that from its top, and goes back to its idle
//! animation the first tick nothing asks.
//!
//! The pictures: the remaster keeps a node's images as one strip at a whole
//! multiple of the patch (`TexturePlay::strip`, the picture made for the
//! node's own chunk), and the page's own replacement at the same multiple;
//! a page in a given state is that replacement with each node's
//! strip image over its rectangle. Pages are made when first shown and
//! shared by every model of the same textures.
//! [rewrite design: the exe patches the texture as it draws each object]
//!
//! [I] The exe's durations come from the unseeded CRT `rand`; here each
//! model draws its own from a small generator, so two of a kind do not
//! blink together.
use super::FogMaterial;
use super::room_spawn::model_texture;
use bevy::prelude::*;
use data::model_inspection_textures::{InspectionTextures, TextureMode};
use data::model_texture_play::Patch;
use std::collections::HashMap;
use std::sync::{Arc, Weak};

/// The animation numbers a model's playing motions ask for this frame (range
/// trigger 0x17), on the entity its parts are children of. A presenter that
/// knows the motion writes it each frame; without one the faces idle.
#[derive(Component, Default)]
pub struct FaceAsks(pub Vec<u16>);

/// One texture page of a spawned model that has animated nodes, on one of
/// the page's part entities.
#[derive(Component)]
pub struct FacePage {
    set: Arc<InspectionTextures>,
    environment: usize,
    /// The materials of the page's parts.
    materials: Vec<Handle<FogMaterial>>,
    nodes: Vec<Node>,
    /// The state the materials show now (each node's image; none for the
    /// texture's own pixels).
    shown: Vec<Option<u16>>,
    random: u64,
}

/// One node's player (an imported model's patches play with it too:
/// `imported_model::MovingPictures`).
pub(crate) struct Node {
    /// Index into the set's `play`.
    play: usize,
    animation: Option<usize>,
    record: usize,
    /// Ticks left of the current record.
    left: f32,
    image: Option<u16>,
    stopped: bool,
    /// The current animation was asked for by a motion.
    asked: bool,
}

/// Sora's faces: the numbers his shown motion asks for at its frame.
pub fn sora_asks(
    mut commands: Commands,
    game: Res<super::Game>,
    mut roots: Query<(Entity, Option<&mut FaceAsks>), With<super::SoraRoot>>,
) {
    let frame = game.sora.player.motion_frame(&game.clips);
    let asked: Vec<u16> = game
        .poses
        .get(&game.sora.player.pose_key())
        .and_then(|&clip| game.clip_poses.get(clip))
        .map(|clip| {
            clip.faces
                .iter()
                .filter(|(start, end, _)| (*start..=*end).contains(&frame))
                .map(|f| f.2)
                .collect()
        })
        .unwrap_or_default();
    for (entity, asks) in &mut roots {
        hand(&mut commands, entity, asks, &asked);
    }
}

/// Gives a model's root this frame's numbers.
pub(super) fn hand(
    commands: &mut Commands,
    entity: Entity,
    asks: Option<Mut<FaceAsks>>,
    asked: &[u16],
) {
    match asks {
        Some(mut asks) => {
            if asks.0 != asked {
                asks.0 = asked.to_vec();
            }
        }
        None => {
            commands.entity(entity).insert(FaceAsks(asked.to_vec()));
        }
    }
}

/// The party members' faces: the numbers each one's shown motion asks for
/// at its frame (its clip's range triggers 0x17).
pub fn member_asks(
    mut commands: Commands,
    game: Res<super::Game>,
    mut roots: Query<(Entity, &super::party_room::PartyRoot, Option<&mut FaceAsks>)>,
) {
    for (entity, root, asks) in &mut roots {
        let asked: Vec<u16> = game
            .party
            .get(root.0)
            .and_then(|m| m.shown())
            .map(|(data, frame)| {
                data.events
                    .ranges
                    .iter()
                    .filter(|r| {
                        r.kind == 0x17
                            && usize::from(r.start) <= frame
                            && (r.end == 0xffff || frame <= usize::from(r.end))
                    })
                    .filter_map(|r| r.params.first().copied())
                    .collect()
            })
            .unwrap_or_default();
        hand(&mut commands, entity, asks, &asked);
    }
}

/// The numbers a motion's range triggers 0x17 ask for at event frame
/// `frame` (its parameter 0), as an enemy's playing motion holds them.
pub(super) fn motion_asks(motion: &data::motion::SelectedMotion, frame: f32) -> Vec<u16> {
    let frame = frame.max(0.) as i32;
    motion
        .triggers
        .iter()
        .flat_map(|t| &t.records.ranges)
        .filter(|r| {
            r.trigger == 0x17
                && i32::from(r.start_frame) <= frame
                && (r.end_frame < 0 || frame <= i32::from(r.end_frame))
        })
        .filter_map(|r| r.parameters.first().map(|&n| n as u16))
        .collect()
}

/// The townspeople's faces: the numbers each one's motion asks for at its
/// frame (a talking mouth, a gesture's look).
pub fn npc_asks(
    mut commands: Commands,
    area: Option<Res<super::room_area::AreaRes>>,
    mut roots: Query<(
        Entity,
        &super::field_npcs::FieldNpcRoot,
        Option<&mut FaceAsks>,
    )>,
) {
    let Some(area) = area else { return };
    for (entity, root, asks) in &mut roots {
        let asked: Vec<u16> = area
            .current
            .npcs
            .get(root.0)
            .and_then(|npc| {
                let anims = &area.source.kinds.get(npc.kind)?.anims;
                let anim = anims.by_id(npc.ctl.motion).unwrap_or(&anims.idle);
                let frame = npc.ctl.frame().max(0.) as i32;
                let triggers = &anim.source.as_ref()?.motion.triggers;
                Some(
                    triggers
                        .iter()
                        .flat_map(|t| &t.records.ranges)
                        .filter(|r| {
                            r.trigger == 0x17
                                && i32::from(r.start_frame) <= frame
                                && (r.end_frame < 0 || frame <= i32::from(r.end_frame))
                        })
                        .filter_map(|r| r.parameters.first().map(|&n| n as u16))
                        .collect(),
                )
            })
            .unwrap_or_default();
        hand(&mut commands, entity, asks, &asked);
    }
}

/// The pages a spawn made, by environment, while it runs.
#[derive(Default)]
pub struct Spawning {
    pages: HashMap<usize, (Entity, Vec<Handle<FogMaterial>>)>,
}

impl Spawning {
    /// A part of `environment` was spawned as `entity` with `material`.
    pub fn part(
        &mut self,
        set: &InspectionTextures,
        environment: usize,
        entity: Entity,
        material: &Handle<FogMaterial>,
    ) {
        if !set.play.iter().any(|p| p.patch.environment == environment) {
            return;
        }
        let (_, materials) = self
            .pages
            .entry(environment)
            .or_insert_with(|| (entity, Vec::new()));
        if !materials.contains(material) {
            materials.push(material.clone());
        }
    }

    /// Puts each page's player on its first part.
    pub fn finish(self, commands: &mut Commands, set: &Arc<InspectionTextures>, parent: Entity) {
        for (environment, (entity, materials)) in self.pages {
            let nodes: Vec<Node> = set
                .play
                .iter()
                .enumerate()
                .filter(|(_, p)| p.patch.environment == environment)
                .map(|(play, _)| Node {
                    play,
                    animation: None,
                    record: 0,
                    left: 0.,
                    image: None,
                    stopped: true,
                    asked: false,
                })
                .collect();
            commands.entity(entity).insert(FacePage {
                set: set.clone(),
                environment,
                materials,
                shown: vec![None; nodes.len()],
                nodes,
                // The same for every pass of one model, so its passes stay
                // together.
                random: (parent.to_bits() ^ (environment as u64) << 48) | 1,
            });
        }
    }
}

pub(crate) fn next_random(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

impl Node {
    /// A player of no animation yet.
    pub(crate) fn idle() -> Self {
        Self {
            play: 0,
            animation: None,
            record: 0,
            left: 0.,
            image: None,
            stopped: true,
            asked: false,
        }
    }

    /// The image shown now (none: the texture's own pixels).
    pub(crate) fn image(&self) -> Option<u16> {
        self.image
    }

    /// One frame of `ticks`: the last number in `asked` the patch answers
    /// plays from its top, else its idle animation (as `animate` does).
    pub(crate) fn step(&mut self, patch: &Patch, asked: &[u16], ticks: f32, random: &mut u64) {
        let wanted = asked.iter().rev().find_map(|&n| patch.animation_for(n));
        match wanted {
            Some(animation) if self.animation != Some(animation) || !self.asked => {
                self.start(patch, Some(animation), true, random);
            }
            Some(_) => self.advance(patch, ticks, random),
            None if self.asked || self.animation.is_none() && patch.default_animation.is_some() => {
                self.start(patch, patch.default_animation, false, random);
            }
            None => self.advance(patch, ticks, random),
        }
    }

    /// Makes `animation` current from its first record.
    fn start(&mut self, patch: &Patch, animation: Option<usize>, asked: bool, random: &mut u64) {
        self.animation = animation;
        self.asked = asked;
        self.record = 0;
        self.left = 0.;
        self.stopped = animation.is_none();
        if animation.is_some() {
            self.enter(patch, random);
        } else {
            self.image = None;
        }
    }

    /// Takes up the record at `self.record`, following jumps.
    fn enter(&mut self, patch: &Patch, random: &mut u64) {
        let Some(records) = self.animation.and_then(|a| patch.animations.get(a)) else {
            self.stopped = true;
            return;
        };
        // A list of nothing but jumps and empty records holds.
        for _ in 0..records.len() * 2 + 2 {
            let Some(r) = records.get(self.record) else {
                self.stopped = true;
                return;
            };
            match r.control {
                0 | 1 => {
                    self.image = (r.control == 0).then_some(r.image);
                    let (low, high) = (r.min_ticks.min(r.max_ticks), r.min_ticks.max(r.max_ticks));
                    let span = u64::from(high - low) + 1;
                    let ticks = u64::from(low) + next_random(random) % span;
                    if ticks > 0 {
                        self.left += ticks as f32;
                        return;
                    }
                    self.record += 1;
                }
                2 => {
                    let next = self.record as i64 + i64::from(r.jump);
                    if next < 0 || next as usize >= records.len() {
                        self.stopped = true;
                        return;
                    }
                    self.record = next as usize;
                }
                _ => {
                    self.stopped = true;
                    return;
                }
            }
        }
        self.stopped = true;
    }

    fn advance(&mut self, patch: &Patch, ticks: f32, random: &mut u64) {
        if self.stopped {
            return;
        }
        self.left -= ticks;
        // At most a few records a frame.
        for _ in 0..16 {
            if self.left > 0. || self.stopped {
                break;
            }
            self.record += 1;
            self.enter(patch, random);
        }
    }
}

/// The shared pictures of pages in a state: (the set, its environment, each
/// node's image), the picture and whether it has holes.
type Pictures = Vec<(
    Weak<InspectionTextures>,
    usize,
    Vec<Option<u16>>,
    Handle<Image>,
    bool,
)>;

/// The most pictures kept; the oldest goes first (a part showing it keeps it).
const PICTURES: usize = 96;

/// The remaster's page of an animated environment: its multiple of the
/// original and its image in the set, when the page's replacement and every
/// node's strip are at that one multiple.
pub fn remaster_page(set: &InspectionTextures, environment: usize) -> Option<(u32, usize)> {
    let original = set
        .bind(environment, TextureMode::OriginalIndexed)
        .ok()?
        .image_index?;
    let original = &set.images[original].levels[0];
    let mut nodes = set
        .play
        .iter()
        .filter(|p| p.patch.environment == environment)
        .map(|p| p.strip);
    let (k, _) = nodes.next()??;
    if !nodes.all(|s| s.is_some_and(|(sk, _)| sk == k)) {
        return None;
    }
    let page = set.bind_hd_or_original(environment).ok()?.image_index?;
    let level = &set.images[page].levels[0];
    (level.width == original.width * k && level.height == original.height * k).then_some((k, page))
}

/// A page in a state: its size, its pixels, and whether a node's image has
/// holes (the crown's empty image, a cut-out mouth).
struct Picture {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
    holes: bool,
}

/// Whether the rectangle has a pixel under half alpha.
fn holes(rgba: &[u8], texture_width: u32, rect: [u32; 4]) -> bool {
    let [x, y, width, height] = rect;
    (0..height).any(|row| {
        let from = (((y + row) * texture_width + x) * 4) as usize;
        rgba.get(from..from + (width * 4) as usize)
            .is_some_and(|line| line.as_chunks::<4>().0.iter().any(|p| p[3] < 0x80))
    })
}

/// The page of `environment` with each node's image on it.
fn picture(
    set: &InspectionTextures,
    environment: usize,
    nodes: &[Node],
    state: &[Option<u16>],
) -> Option<Picture> {
    let original = set
        .bind(environment, TextureMode::OriginalIndexed)
        .ok()?
        .image_index?;
    let original = &set.images[original].levels[0];
    let strips: Vec<Option<(u32, usize)>> = nodes.iter().map(|n| set.play[n.play].strip).collect();
    // The remaster's strips at one multiple; else the original page with
    // the original images.
    let k = strips
        .first()
        .copied()
        .flatten()
        .map(|(k, _)| k)
        .filter(|k| strips.iter().all(|s| s.is_some_and(|(sk, _)| sk == *k)));
    let Some(k) = k else {
        let mut rgba = original.pixels_rgba.clone();
        let mut open = false;
        for (node, image) in nodes.iter().zip(state) {
            if let Some(image) = image {
                let play = &set.play[node.play];
                let patch = &play.patch;
                patch.paint(&mut rgba, original.width, *image, &play.clut_rgba);
                open |= holes(
                    &rgba,
                    original.width,
                    [patch.x, patch.y, patch.width, patch.height],
                );
            }
        }
        return Some(Picture {
            width: original.width,
            height: original.height,
            rgba,
            holes: open,
        });
    };
    // Under the strips, the remaster's page when it is at their multiple,
    // else the original page brought to it.
    let (width, height) = (original.width * k, original.height * k);
    let page = set
        .bind_hd_or_original(environment)
        .ok()
        .and_then(|b| b.image_index)
        .map(|i| &set.images[i].levels[0])
        .filter(|page| page.width == width && page.height == height);
    let mut rgba = match page {
        Some(page) => page.pixels_rgba.clone(),
        None => {
            let mut rgba = vec![0u8; (width * height * 4) as usize];
            for y in 0..height {
                for x in 0..width {
                    let from = (((y / k) * original.width + x / k) * 4) as usize;
                    let to = ((y * width + x) * 4) as usize;
                    if let (Some(s), Some(d)) = (
                        original.pixels_rgba.get(from..from + 4),
                        rgba.get_mut(to..to + 4),
                    ) {
                        d.copy_from_slice(s);
                    }
                }
            }
            rgba
        }
    };
    let mut open = false;
    for ((node, image), strip) in nodes.iter().zip(state).zip(&strips) {
        let (Some(image), Some((_, strip))) = (image, strip) else {
            continue;
        };
        let patch = &set.play[node.play].patch;
        let strip = &set.images[*strip].levels[0];
        patch.paint_strip(
            &mut rgba,
            width,
            *image,
            &strip.pixels_rgba,
            (strip.width, strip.height),
            k,
        );
        open |= holes(
            &rgba,
            width,
            [patch.x * k, patch.y * k, patch.width * k, patch.height * k],
        );
    }
    Some(Picture {
        width,
        height,
        rgba,
        holes: open,
    })
}

/// Steps every page's nodes and gives its materials the page's picture when
/// its state changes.
pub fn animate(
    time: Res<Time>,
    mut pages: Query<(&mut FacePage, &ChildOf)>,
    asks: Query<&FaceAsks>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut pictures: Local<Pictures>,
) {
    // One tick is a 60th of a second (half an event frame).
    let ticks = (time.delta_secs() * 60.).min(8.);
    pictures.retain(|(set, ..)| set.strong_count() > 0);
    // `KH2RW_FACE_ASK=<number>` [test aid]: every model is asked for this
    // animation number all the time, so a capture at any tick shows it.
    let test_ask: Option<[u16; 1]> = std::env::var("KH2RW_FACE_ASK")
        .ok()
        .and_then(|v| v.parse().ok())
        .map(|n| [n]);
    for (mut page, parent) in &mut pages {
        let page = &mut *page;
        let asked = match &test_ask {
            Some(n) => Ok(n.as_slice()),
            None => asks.get(parent.parent()).map(|a| a.0.as_slice()),
        };
        for node in &mut page.nodes {
            let patch = &page.set.play[node.play].patch;
            // The last number asked that this node holds.
            let wanted = asked
                .ok()
                .and_then(|a| a.iter().rev().find_map(|&n| patch.animation_for(n)));
            match wanted {
                Some(animation) if node.animation != Some(animation) || !node.asked => {
                    node.start(patch, Some(animation), true, &mut page.random);
                }
                Some(_) => node.advance(patch, ticks, &mut page.random),
                None if node.asked
                    || node.animation.is_none() && patch.default_animation.is_some() =>
                {
                    node.start(patch, patch.default_animation, false, &mut page.random);
                }
                None => node.advance(patch, ticks, &mut page.random),
            }
        }
        let state: Vec<Option<u16>> = page.nodes.iter().map(|n| n.image).collect();
        if state == page.shown {
            continue;
        }
        let handle = if state.iter().all(Option::is_none) {
            // The texture's own pixels: the model's page as it was spawned.
            page.set
                .bind_hd_or_original(page.environment)
                .ok()
                .and_then(|b| b.image_index)
                .map(|i| (model_texture(&page.set, i, &mut images), false))
        } else {
            let known = pictures.iter().position(|(set, environment, s, ..)| {
                *environment == page.environment
                    && *s == state
                    && set.upgrade().is_some_and(|s| Arc::ptr_eq(&s, &page.set))
            });
            match known {
                Some(i) => Some((pictures[i].3.clone(), pictures[i].4)),
                None => picture(&page.set, page.environment, &page.nodes, &state).map(|made| {
                    let handle = visual::room::static_rgba_image(
                        made.width,
                        made.height,
                        made.rgba,
                        &mut images,
                    );
                    if pictures.len() >= PICTURES {
                        pictures.remove(0);
                    }
                    pictures.push((
                        Arc::downgrade(&page.set),
                        page.environment,
                        state.clone(),
                        handle.clone(),
                        made.holes,
                    ));
                    (handle, made.holes)
                }),
            }
        };
        if visual::env::is_set("KH2RW_FACE_LOG") {
            eprintln!(
                "{}",
                serde_json::json!({"event":"face_page","parent":parent.parent().to_bits(),
                "environment":page.environment,"images":state,"picture":handle.is_some(),
                "asked":page.nodes.iter().any(|n| n.asked)})
            );
        }
        page.shown = state;
        let Some((handle, holes)) = handle else {
            continue;
        };
        for material in &page.materials {
            if let Some(mut m) = materials.get_mut(material) {
                m.base.base_color_texture = Some(handle.clone());
                // An image with holes is cut out on a part drawn solid (the
                // crown's empty image hides the crown).
                if holes && matches!(m.base.alpha_mode, AlphaMode::Opaque) {
                    m.base.alpha_mode = AlphaMode::Mask(0.5);
                }
            }
        }
    }
}
