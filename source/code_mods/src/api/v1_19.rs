//! Host API 1.19: pictures and sound. The game's effect files by name and
//! a mod's own, started at a place or on a bone and moved, coloured and
//! stopped by handle; videos onto a texture; the player's language and
//! volumes; whether a voice still sounds; the party's voice lines; music
//! streamed from a file; a cover over the screen and a camera shake;
//! nested clip rectangles, HUD layers and other screens; where the game's
//! HUD parts are; marks on the navigation map; shadows under the mod's
//! models and a glTF model's own animations.
//! Reads come from the snapshot; changes are asks the game carries out
//! after the mods' tick (`frame`).

use super::*;
use crate::frame::{
    EffectAnchor, EffectOp, FileSource, VideoOp, field, hud_layer, hud_part, screen,
};
use std::collections::VecDeque;

/// What the 1.19 functions keep for one mod.
#[derive(Default)]
pub(crate) struct State19 {
    /// The clip rectangles pushed this tick (`hud_clip_push`), each
    /// already cut to the one under it.
    clips: Vec<[f32; 4]>,
    /// The cover over the screen (`screen_fade`, `screen_flash`): where it
    /// started, where it goes, and the ticks gone of how many.
    cover: Option<Cover>,
    /// The effect files asked for, by key; a file's number is its place
    /// plus one.
    effect_files: Vec<String>,
    /// The effects started and not yet seen ended: handle and the tick it
    /// was started.
    effects: Vec<(u32, u64)>,
    next_effect: u32,
    effect_starts: usize,
    /// `Host::next_voice` at the start of each of the last few ticks, the
    /// oldest first: a voice asked since then counts as sounding.
    voice_floors: VecDeque<u32>,
    /// The videos open: number and texture.
    videos: Vec<(u32, u32)>,
    next_video: u32,
    /// The streamed music (`music_stream`).
    music: Option<crate::music_stream::MusicStream>,
}

#[derive(Clone, Copy)]
struct Cover {
    from: [f32; 4],
    to: [f32; 4],
    at: u16,
    of: u16,
}

impl Cover {
    fn now(&self) -> [f32; 4] {
        let t = if self.of == 0 {
            1.
        } else {
            f32::from(self.at) / f32::from(self.of)
        };
        std::array::from_fn(|k| self.from[k] + (self.to[k] - self.from[k]) * t)
    }
}

/// 0xRRGGBBAA as four numbers, 0 to 255.
fn colour(rgba: u32) -> [f32; 4] {
    std::array::from_fn(|k| ((rgba >> (24 - 8 * k)) & 0xff) as f32)
}

fn packed(c: [f32; 4]) -> u32 {
    c.iter()
        .fold(0, |v, x| v << 8 | x.round().clamp(0., 255.) as u32)
}

/// Before a mod's tick: this tick's clip stack is empty, the cover moves
/// on and is drawn under the mod's own draws, effects that ended are
/// forgotten, and the streamed music is decoded a little further.
pub(crate) fn begin_1_19(h: &mut Host) {
    let s = &mut h.v19;
    s.clips.clear();
    s.effect_starts = 0;
    s.voice_floors.push_back(h.next_voice);
    while s.voice_floors.len() > VOICE_GRACE {
        s.voice_floors.pop_front();
    }
    if let Some(c) = s.cover.as_mut() {
        c.at = (c.at + 1).min(c.of);
        let now = c.now();
        if c.at >= c.of && c.to[3] <= 0. {
            s.cover = None;
        } else if now[3] > 0. {
            let [l, t, r, b] = h.snapshot.canvas;
            let rgba = packed(now);
            let v = |x, y| Vertex {
                x,
                y,
                u: 0.5,
                v: 0.5,
                rgba,
            };
            let (p, q, w, z) = (v(l, t), v(r, t), v(l, b), v(r, b));
            h.req.hud.push(HudDraw::Triangles {
                texture: 0,
                blend: 0,
                vertices: vec![p, q, w, q, z, w],
            });
        }
    }
    let (tick, slot) = (h.snapshot.tick, h.slot);
    let alive = &h.snapshot.effects.alive;
    s.effects.retain(|&(handle, from)| {
        tick.saturating_sub(from) < EFFECT_GRACE || alive.contains(&(slot, handle))
    });
    if let Some(m) = s.music.as_mut() {
        if let Ok(mut stream) = h.stream.lock() {
            m.fill(&mut stream.music);
        }
        if m.over() {
            s.music = None;
        }
    }
}

/// The mod's other music starts or stops (`music_play`, `music_play_game`,
/// `music_stop`): its streamed music fades out with it.
pub(crate) fn music_ends(h: &mut Host, fade: u16) {
    match h.v19.music.as_mut() {
        Some(m) if fade > 0 => m.fade(0., fade, true),
        Some(_) => {
            h.v19.music = None;
            if let Ok(mut s) = h.stream.lock() {
                s.music.clear();
            }
        }
        None => {}
    }
}

/// `music_pause` holds the streamed music too.
pub(crate) fn music_held(h: &mut Host, on: bool) {
    if let Ok(mut s) = h.stream.lock() {
        s.music_held = on;
    }
}

fn on_field(h: &Host) -> bool {
    matches!(h.snapshot.screen, screen::FIELD | screen::MINIGAME)
}

/// An effect file of the mod's in the snapshot (its state and its
/// elements; None while it is read), or -1 for a number the mod was not
/// given.
type EffectFileRead = std::result::Result<Option<(i8, Arc<Vec<u16>>)>, i32>;

fn effect_file(h: &Host, file: i32) -> EffectFileRead {
    let n = u32::try_from(file)
        .ok()
        .filter(|n| *n >= 1)
        .ok_or(ERR_ARG)?;
    if n as usize > h.v19.effect_files.len() {
        return Err(ERR_ARG);
    }
    Ok(h.snapshot
        .effects
        .files
        .iter()
        .find(|f| f.0 == h.slot && f.1 == n)
        .map(|f| (f.2, f.3.clone())))
}

/// A file a mod names for the first time: its number, or -3 past
/// `EFFECT_FILES`.
fn add_effect_file(h: &mut Host, key: String, source: FileSource) -> i32 {
    if h.v19.effect_files.len() >= EFFECT_FILES {
        return ERR_LIMIT;
    }
    h.v19.effect_files.push(key);
    let file = h.v19.effect_files.len() as u32;
    h.req.effect_files.push(frame::EffectFile { file, source });
    file as i32
}

/// A new effect of `file`'s `element` at `anchor`: its handle.
fn start_effect(h: &mut Host, file: i32, element: i32, anchor: EffectAnchor) -> i32 {
    if h.snapshot.field & field::RUNNING == 0 {
        return ERR_NONE;
    }
    let elements = match effect_file(h, file) {
        Err(e) => return e,
        Ok(None) => return ERR_NONE,
        Ok(Some((state, _))) if state < 0 => return ERR_MISSING,
        Ok(Some((_, e))) => e,
    };
    let Some(element) = u16::try_from(element).ok().filter(|e| elements.contains(e)) else {
        return ERR_MISSING;
    };
    let s = &mut h.v19;
    if s.effects.len() >= EFFECTS_RUNNING || s.effect_starts >= EFFECT_STARTS {
        return ERR_LIMIT;
    }
    s.effect_starts += 1;
    s.next_effect = s.next_effect.wrapping_add(1).max(1) & 0x7fff_ffff;
    let handle = s.next_effect.max(1);
    s.effects.push((handle, h.snapshot.tick));
    h.req.effect_ops.push(EffectOp::Start {
        handle,
        file: file as u32,
        element,
        anchor,
    });
    handle as i32
}

/// A change to a running effect of the mod's.
fn effect_op(h: &mut Host, handle: i32, op: impl FnOnce(u32) -> EffectOp) -> i32 {
    let handle = handle as u32;
    if !h.v19.effects.iter().any(|e| e.0 == handle) {
        return ERR_MISSING;
    }
    if h.req.effect_ops.len() >= EFFECT_OPS {
        return ERR_LIMIT;
    }
    h.req.effect_ops.push(op(handle));
    0
}

/// A video's number and its texture for the mod, or why not.
fn new_video(h: &mut Host) -> std::result::Result<(u32, u32), i32> {
    if h.v19.videos.len() >= VIDEOS || h.textures.len() >= TEXTURES {
        return Err(ERR_LIMIT);
    }
    let texture = h.next_texture;
    h.next_texture += 1;
    // (No size: `texture_update` on it is refused.)
    h.textures.insert(texture, (0, 0));
    h.v19.next_video += 1;
    let id = h.v19.next_video;
    h.v19.videos.push((id, texture));
    Ok((id, texture))
}

fn video(h: &Host, id: i32) -> Option<(u32, u32)> {
    h.v19.videos.iter().copied().find(|v| v.0 == id as u32)
}

/// The cover goes to `rgba` over `ticks`, or (a flash) starts at it and
/// clears.
fn cover(c: &mut C<'_>, rgba: i32, ticks: i32, flash: bool) -> i32 {
    if !(0..=COVER_TICKS).contains(&ticks) {
        return ERR_ARG;
    }
    let h = c.data_mut();
    let to = colour(rgba as u32);
    let clear = [to[0], to[1], to[2], 0.];
    let (from, to) = if flash {
        (to, clear)
    } else {
        // A cover coming in from nothing comes in its own colour.
        match h.v19.cover.map(|c| c.now()) {
            Some(now) if now[3] > 0. => (now, to),
            _ => (clear, to),
        }
    };
    h.v19.cover = Some(Cover {
        from,
        to,
        at: 0,
        of: ticks as u16,
    });
    0
}

fn clips(h: &Host) -> usize {
    h.req
        .hud
        .iter()
        .filter(|d| matches!(d, HudDraw::Clip(_)))
        .count()
}

/// The clips of one of the mod's models (None while it is read, or for a
/// model that is not a glTF), or -1 for a number `model_asset` did not
/// give.
fn clip_lengths(h: &Host, id: i32) -> std::result::Result<Option<Vec<u32>>, i32> {
    let name = asset_model(h, id).ok_or(ERR_ARG)?;
    Ok(h.snapshot.clips.get(&name).cloned())
}

pub(super) fn link(linker: &mut Linker<Host>, m: &str) -> Result<()> {
    settings_and_sound(linker, m)?;
    screen_and_hud(linker, m)?;
    models(linker, m)?;
    effects(linker, m)?;
    videos(linker, m)
}

fn settings_and_sound(linker: &mut Linker<Host>, m: &str) -> Result<()> {
    linker.func_wrap(
        m,
        "language",
        |mut c: C<'_>, out: i32, cap: i32| -> Result<i32> {
            let code = c.data().snapshot.language.clone();
            let n = usize::try_from(cap).unwrap_or(0).min(code.len());
            write_bytes(&mut c, out, &code.as_bytes()[..n], "language")?;
            Ok(code.len() as i32)
        },
    )?;
    linker.func_wrap(m, "volume_get", |c: C<'_>, which: i32| -> i32 {
        let s = &c.data().snapshot;
        match usize::try_from(which).ok().and_then(|i| s.volumes.get(i)) {
            None => ERR_ARG,
            Some(_) if s.language.is_empty() => ERR_NONE,
            Some(v) => i32::from(*v),
        }
    })?;
    linker.func_wrap(m, "sound_playing", |c: C<'_>, voice: i32| -> i32 {
        let h = c.data();
        let v = voice as u32;
        if v == 0 {
            return 0;
        }
        // Asked in the last few ticks: on its way to the mixer.
        let recent = h.v19.voice_floors.front().is_some_and(|&floor| {
            (v.wrapping_sub(floor) as i32) > 0 && (h.next_voice.wrapping_sub(v) as i32) >= 0
        });
        flag(recent || h.snapshot.playing.contains(&(h.slot, (v & 0xfff) as u16)))
    })?;
    linker.func_wrap(
        m,
        "sound_voice_of",
        |mut c: C<'_>, member: i32, kind: i32, line: i32, gain: f32, pitch: f32, pan: f32| -> i32 {
            let (Ok(kind), Ok(line)) = (u8::try_from(kind), usize::try_from(line)) else {
                return ERR_ARG;
            };
            let s = &c.data().snapshot;
            let voices = match member {
                0 => s.voices.clone(),
                1..=3 => {
                    let Some(party) = s.party.as_ref() else {
                        return ERR_NONE;
                    };
                    if member as usize > party.members.len() {
                        return ERR_MISSING;
                    }
                    party.voices.get(member as usize - 1).cloned().flatten()
                }
                _ => return ERR_ARG,
            };
            let Some(voices) = voices else {
                return ERR_NONE;
            };
            match voices.line(kind, line) {
                Some(id) => play_game_sound(&mut c, id, gain, pitch, pan),
                None => ERR_MISSING,
            }
        },
    )?;
    linker.func_wrap(
        m,
        "music_stream",
        |mut c: C<'_>, ptr: i32, len: i32, gain: f32, fade: i32, looped: i32| -> Result<i32> {
            let path = read_text(&mut c, ptr, len, ASSET_PATH + 4, "music_stream")?;
            if !gain.is_finite() || !(0..=MUSIC_FADE).contains(&fade) {
                return Ok(ERR_ARG);
            }
            let h = c.data_mut();
            let bytes = match h
                .asset_index(&path)
                .and_then(|i| h.asset_bytes(i, SOUND_FILE as u64))
            {
                Ok(b) => b,
                Err(e) => return Ok(e),
            };
            let music = match crate::music_stream::MusicStream::open(
                bytes,
                gain.clamp(0., 4.),
                fade as u16,
                looped != 0,
            ) {
                Ok(m) => m,
                Err(why) => {
                    h.log(2, &format!("music_stream: {path}: {why}"));
                    return Ok(ERR_IO);
                }
            };
            // In place of the music the mod played before.
            h.req.sounds.push(SoundOp::MusicStop(fade as u16));
            if let Ok(mut s) = h.stream.lock() {
                s.music.clear();
                s.music_held = false;
            }
            h.v19.music = Some(music);
            Ok(0)
        },
    )?;
    Ok(())
}

fn screen_and_hud(linker: &mut Linker<Host>, m: &str) -> Result<()> {
    linker.func_wrap(m, "screen_fade", |mut c: C<'_>, rgba: i32, ticks: i32| {
        cover(&mut c, rgba, ticks, false)
    })?;
    linker.func_wrap(m, "screen_flash", |mut c: C<'_>, rgba: i32, ticks: i32| {
        cover(&mut c, rgba, ticks, true)
    })?;
    linker.func_wrap(
        m,
        "camera_shake",
        |mut c: C<'_>, strength: f32, ticks: i32| -> i32 {
            if !strength.is_finite()
                || !(0. ..=SHAKE_STRENGTH).contains(&strength)
                || !(1..=SHAKE_TICKS).contains(&ticks)
            {
                return ERR_ARG;
            }
            let h = c.data_mut();
            if h.snapshot.field & field::RUNNING == 0 {
                return ERR_NONE;
            }
            h.req.shake = Some((strength, ticks as u16));
            0
        },
    )?;
    linker.func_wrap(
        m,
        "hud_clip_push",
        |mut c: C<'_>, x: f32, y: f32, w: f32, hh: f32| -> i32 {
            let h = c.data_mut();
            if ![x, y, w, hh].iter().all(|v| v.is_finite()) || w < 0. || hh < 0. {
                return ERR_ARG;
            }
            if h.v19.clips.len() >= CLIP_DEPTH || clips(h) >= HUD_CLIPS {
                return ERR_LIMIT;
            }
            // Cut to the rectangle under it.
            let rect = match h.v19.clips.last() {
                Some(&[px, py, pw, ph]) => {
                    let (l, t) = (x.max(px), y.max(py));
                    let (r, b) = ((x + w).min(px + pw), (y + hh).min(py + ph));
                    [l, t, (r - l).max(0.), (b - t).max(0.)]
                }
                None => [x, y, w, hh],
            };
            h.v19.clips.push(rect);
            h.req.hud.push(HudDraw::Clip(Some(rect)));
            0
        },
    )?;
    linker.func_wrap(m, "hud_clip_pop", |mut c: C<'_>| -> i32 {
        let h = c.data_mut();
        if h.v19.clips.pop().is_none() {
            return ERR_NONE;
        }
        let under = h.v19.clips.last().copied();
        h.req.hud.push(HudDraw::Clip(under));
        0
    })?;
    linker.func_wrap(m, "hud_layer", |mut c: C<'_>, layer: i32| -> i32 {
        let Some(layer) = u8::try_from(layer).ok().filter(|l| *l <= hud_layer::TOP) else {
            return ERR_ARG;
        };
        let h = c.data_mut();
        let layers = h
            .req
            .hud
            .iter()
            .filter(|d| matches!(d, HudDraw::Layer(_)))
            .count();
        if layers >= HUD_CLIPS {
            return ERR_LIMIT;
        }
        h.req.hud.push(HudDraw::Layer(layer));
        0
    })?;
    linker.func_wrap(m, "hud_screens", |mut c: C<'_>, mask: i32| -> i32 {
        if mask as u32 & !frame::hud_screen::ALL != 0 {
            return ERR_ARG;
        }
        c.data_mut().req.hud_screens = mask as u32;
        0
    })?;
    linker.func_wrap(
        m,
        "hud_part_rect",
        |mut c: C<'_>, part: i32, out: i32| -> Result<i32> {
            let Some(i) = usize::try_from(part).ok().filter(|i| *i < hud_part::COUNT) else {
                return Ok(ERR_ARG);
            };
            if !on_field(c.data()) {
                return Ok(ERR_NONE);
            }
            let Some(rect) = c.data().snapshot.hud_parts[i] else {
                return Ok(0);
            };
            write_f32s(&mut c, out, &rect, "hud_part_rect")?;
            Ok(1)
        },
    )?;
    linker.func_wrap(
        m,
        "map_marker",
        |mut c: C<'_>, key: i32, x: f32, y: f32, z: f32, rgba: i32| -> i32 {
            if ![x, y, z].iter().all(|v| v.is_finite()) {
                return ERR_ARG;
            }
            let h = c.data_mut();
            if h.snapshot.area.is_none() {
                return ERR_NONE;
            }
            let mark = frame::Marker {
                key: key as u32,
                at: [x, y, z],
                rgba: rgba as u32,
            };
            let marks = &mut h.req.markers;
            match marks.iter().position(|k| k.key == key as u32) {
                Some(i) => marks[i] = mark,
                None if marks.len() >= MARKERS => return ERR_LIMIT,
                None => marks.push(mark),
            }
            0
        },
    )?;
    linker.func_wrap(m, "map_marker_clear", |mut c: C<'_>, key: i32| -> i32 {
        let marks = &mut c.data_mut().req.markers;
        let n = marks.len();
        marks.retain(|k| k.key != key as u32);
        if marks.len() < n { 0 } else { ERR_NONE }
    })?;
    Ok(())
}

fn models(linker: &mut Linker<Host>, m: &str) -> Result<()> {
    linker.func_wrap(m, "model_shadows", |mut c: C<'_>, on: i32| {
        c.data_mut().req.shadows = on != 0;
    })?;
    linker.func_wrap(m, "model_asset_clip_count", |c: C<'_>, id: i32| -> i32 {
        match clip_lengths(c.data(), id) {
            Err(e) => e,
            Ok(clips) => clips.map_or(0, |c| c.len() as i32),
        }
    })?;
    linker.func_wrap(
        m,
        "model_asset_clip_ticks",
        |c: C<'_>, id: i32, clip: i32| -> i32 {
            match clip_lengths(c.data(), id) {
                Err(e) => e,
                Ok(None) => 0,
                Ok(Some(clips)) => usize::try_from(clip)
                    .ok()
                    .and_then(|i| clips.get(i))
                    .map_or(ERR_ARG, |t| *t as i32),
            }
        },
    )?;
    linker.func_wrap(
        m,
        "model_asset_clip",
        |mut c: C<'_>, id: i32, matrix: i32, clip: i32, time: f32, flags: i32| -> Result<i32> {
            let Some(name) = asset_model(c.data(), id) else {
                return Ok(ERR_ARG);
            };
            let Some(matrix) = read_matrix(&mut c, matrix, "model_asset_clip")? else {
                return Ok(ERR_ARG);
            };
            if !(0..GLTF_CLIPS).contains(&clip) || !time.is_finite() || flags & !MODEL_LOOP != 0 {
                return Ok(ERR_ARG);
            }
            Ok(draw_model(
                c.data_mut(),
                frame::ModelDraw {
                    name,
                    matrix,
                    motion: None,
                    lit: false,
                    bones: None,
                    shadow: false,
                    clip: Some(frame::ModelMotion {
                        slot: clip as u32,
                        time,
                        looped: flags & MODEL_LOOP != 0,
                    }),
                },
            ))
        },
    )?;
    Ok(())
}

fn effects(linker: &mut Linker<Host>, m: &str) -> Result<()> {
    linker.func_wrap(
        m,
        "effect_file",
        |mut c: C<'_>, ptr: i32, len: i32| -> Result<i32> {
            let name = read_text(&mut c, ptr, len, EFFECT_NAME + 4, "effect_file")?;
            let plain = !name.is_empty()
                && name.len() <= EFFECT_NAME
                && !name.starts_with('/')
                && !name.contains("..")
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-./".contains(&b));
            if !plain {
                return Ok(ERR_ARG);
            }
            let h = c.data_mut();
            // (As the game names it: its file names tell capitals apart.)
            let key = format!("g:{name}");
            if let Some(i) = h.v19.effect_files.iter().position(|k| *k == key) {
                return Ok(i as i32 + 1);
            }
            // (The game's files are read in the field.)
            if !on_field(h) {
                return Ok(ERR_NONE);
            }
            Ok(add_effect_file(h, key, FileSource::Game(name)))
        },
    )?;
    linker.func_wrap(
        m,
        "effect_asset",
        |mut c: C<'_>, ptr: i32, len: i32| -> Result<i32> {
            let path = read_text(&mut c, ptr, len, ASSET_PATH + 4, "effect_asset")?;
            let h = c.data_mut();
            let key = format!("a:{path}");
            if let Some(i) = h.v19.effect_files.iter().position(|k| *k == key) {
                return Ok(i as i32 + 1);
            }
            if !on_field(h) {
                return Ok(ERR_NONE);
            }
            let bytes = match h
                .asset_index(&path)
                .and_then(|i| h.asset_bytes(i, EFFECT_FILE as u64))
            {
                Ok(b) => b,
                Err(e) => return Ok(e),
            };
            // An effect container, or an archive that holds one.
            if !matches!(bytes.get(..4), Some(b"PAX_" | b"BAR\x01")) {
                return Ok(ERR_IO);
            }
            Ok(add_effect_file(h, key, FileSource::Asset(bytes)))
        },
    )?;
    linker.func_wrap(
        m,
        "effect_file_state",
        |mut c: C<'_>, file: i32, out: i32| -> Result<i32> {
            match effect_file(c.data(), file) {
                Err(e) => Ok(e),
                Ok(None) => Ok(0),
                Ok(Some((state, _))) if state < 0 => Ok(ERR_MISSING),
                Ok(Some((_, elements))) => {
                    let n = (elements.len() as i32).to_le_bytes();
                    write_bytes(&mut c, out, &n, "effect_file_state")?;
                    Ok(1)
                }
            }
        },
    )?;
    linker.func_wrap(
        m,
        "effect_element",
        |c: C<'_>, file: i32, index: i32| -> i32 {
            match effect_file(c.data(), file) {
                Err(e) => e,
                Ok(None) => ERR_NONE,
                Ok(Some((state, _))) if state < 0 => ERR_MISSING,
                Ok(Some((_, elements))) => usize::try_from(index)
                    .ok()
                    .and_then(|i| elements.get(i))
                    .map_or(ERR_ARG, |e| i32::from(*e)),
            }
        },
    )?;
    linker.func_wrap(
        m,
        "effect_start",
        |mut c: C<'_>, file: i32, element: i32, x: f32, y: f32, z: f32, yaw: f32| -> i32 {
            if ![x, y, z, yaw].iter().all(|v| v.is_finite()) {
                return ERR_ARG;
            }
            start_effect(
                c.data_mut(),
                file,
                element,
                EffectAnchor::At([x, y, z], yaw),
            )
        },
    )?;
    linker.func_wrap(
        m,
        "effect_start_on",
        |mut c: C<'_>, file: i32, element: i32, who: i32, id: i32, bone: i32| -> i32 {
            if !(-1..=EFFECT_BONE).contains(&bone) {
                return ERR_ARG;
            }
            let h = c.data_mut();
            let s = &h.snapshot;
            let anchor = match who {
                0 => EffectAnchor::Sora(bone),
                1 => {
                    let Some(party) = s.party.as_ref() else {
                        return ERR_NONE;
                    };
                    let here = usize::try_from(id - 1)
                        .ok()
                        .filter(|i| *i < 3)
                        .and_then(|i| party.members.get(i))
                        .is_some_and(|p| {
                            p.flags & (frame::party_flag::OUT | frame::party_flag::HELD) == 0
                        });
                    if !here {
                        return ERR_MISSING;
                    }
                    EffectAnchor::Member(id as u8, bone)
                }
                2 => {
                    if !s.enemies.iter().any(|e| e.id == id as u32 && e.alive) {
                        return ERR_MISSING;
                    }
                    EffectAnchor::Enemy(id as u32, bone)
                }
                _ => return ERR_ARG,
            };
            start_effect(h, file, element, anchor)
        },
    )?;
    linker.func_wrap(
        m,
        "effect_move",
        |mut c: C<'_>, handle: i32, x: f32, y: f32, z: f32| -> i32 {
            if ![x, y, z].iter().all(|v| v.is_finite()) {
                return ERR_ARG;
            }
            effect_op(c.data_mut(), handle, |e| EffectOp::Move(e, [x, y, z]))
        },
    )?;
    linker.func_wrap(
        m,
        "effect_face",
        |mut c: C<'_>, handle: i32, x: f32, y: f32, z: f32| -> i32 {
            if ![x, y, z].iter().all(|v| v.is_finite()) || x * x + y * y + z * z < 1e-12 {
                return ERR_ARG;
            }
            effect_op(c.data_mut(), handle, |e| EffectOp::Face(e, [x, y, z]))
        },
    )?;
    linker.func_wrap(
        m,
        "effect_scale",
        |mut c: C<'_>, handle: i32, x: f32, y: f32, z: f32| -> i32 {
            if ![x, y, z]
                .iter()
                .all(|v| (EFFECT_SCALE.0..=EFFECT_SCALE.1).contains(v))
            {
                return ERR_ARG;
            }
            effect_op(c.data_mut(), handle, |e| EffectOp::Scale(e, [x, y, z]))
        },
    )?;
    linker.func_wrap(
        m,
        "effect_colour",
        |mut c: C<'_>, handle: i32, rgba: i32| -> i32 {
            let colour = colour(rgba as u32).map(|v| v / 255.);
            effect_op(c.data_mut(), handle, |e| EffectOp::Colour(e, colour))
        },
    )?;
    linker.func_wrap(
        m,
        "effect_stop",
        |mut c: C<'_>, handle: i32, how: i32| -> i32 {
            if !(-1..=COVER_TICKS).contains(&how) {
                return ERR_ARG;
            }
            effect_op(c.data_mut(), handle, |e| EffectOp::Stop(e, how as i16))
        },
    )?;
    linker.func_wrap(m, "effect_alive", |c: C<'_>, handle: i32| -> i32 {
        flag(c.data().v19.effects.iter().any(|e| e.0 == handle as u32))
    })?;
    Ok(())
}

fn videos(linker: &mut Linker<Host>, m: &str) -> Result<()> {
    linker.func_wrap(
        m,
        "video_open",
        |mut c: C<'_>, ptr: i32, len: i32, gain: f32| -> Result<i32> {
            let path = read_text(&mut c, ptr, len, ASSET_PATH + 4, "video_open")?;
            if !gain.is_finite() {
                return Ok(ERR_ARG);
            }
            let h = c.data_mut();
            if h.v19.videos.len() >= VIDEOS || h.textures.len() >= TEXTURES {
                return Ok(ERR_LIMIT);
            }
            let bytes = match h
                .asset_index(&path)
                .and_then(|i| h.asset_bytes(i, VIDEO_FILE as u64))
            {
                Ok(b) => b,
                Err(e) => return Ok(e),
            };
            // An MP4 file (its `ftyp` box first).
            if bytes.get(4..8) != Some(b"ftyp") {
                return Ok(ERR_IO);
            }
            let (id, texture) = match new_video(h) {
                Ok(v) => v,
                Err(e) => return Ok(e),
            };
            h.req.videos.push(VideoOp::Open {
                id,
                texture,
                source: FileSource::Asset(bytes),
                gain: gain.clamp(0., 4.),
            });
            Ok(id as i32)
        },
    )?;
    linker.func_wrap(
        m,
        "video_open_game",
        |mut c: C<'_>, ptr: i32, len: i32, gain: f32| -> Result<i32> {
            let name = read_text(&mut c, ptr, len, VIDEO_NAME + 4, "video_open_game")?;
            if !gain.is_finite()
                || name.is_empty()
                || name.len() > VIDEO_NAME
                || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            {
                return Ok(ERR_ARG);
            }
            let h = c.data_mut();
            // (The game's files are read in the field.)
            if !on_field(h) {
                return Ok(ERR_NONE);
            }
            let (id, texture) = match new_video(h) {
                Ok(v) => v,
                Err(e) => return Ok(e),
            };
            h.req.videos.push(VideoOp::Open {
                id,
                texture,
                source: FileSource::Game(name),
                gain: gain.clamp(0., 4.),
            });
            Ok(id as i32)
        },
    )?;
    linker.func_wrap(m, "video_texture", |c: C<'_>, id: i32| -> i32 {
        video(c.data(), id).map_or(ERR_MISSING, |v| v.1 as i32)
    })?;
    linker.func_wrap(
        m,
        "video_state",
        |mut c: C<'_>, id: i32, out: i32| -> Result<i32> {
            let h = c.data();
            let Some((id, _)) = video(h, id) else {
                return Ok(ERR_MISSING);
            };
            let v = h
                .snapshot
                .videos
                .iter()
                .find(|v| v.slot == h.slot && v.id == id)
                .copied()
                .unwrap_or_default();
            let bytes: Vec<u8> = [
                i32::from(v.state),
                v.width as i32,
                v.height as i32,
                v.ms.min(i32::MAX as u32) as i32,
            ]
            .iter()
            .flat_map(|n| n.to_le_bytes())
            .collect();
            write_bytes(&mut c, out, &bytes, "video_state")?;
            Ok(1)
        },
    )?;
    linker.func_wrap(m, "video_close", |mut c: C<'_>, id: i32| -> i32 {
        let h = c.data_mut();
        let Some((id, texture)) = video(h, id) else {
            return ERR_MISSING;
        };
        h.v19.videos.retain(|v| v.0 != id);
        h.textures.remove(&texture);
        h.req.videos.push(VideoOp::Close(id));
        h.req.textures.push(TextureOp::Delete(texture));
        0
    })?;
    Ok(())
}
