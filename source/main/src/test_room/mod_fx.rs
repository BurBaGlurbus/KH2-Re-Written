//! What code mods ask of the field's pictures (host API 1.19): the game's
//! effect files by name and a mod's own, started at a place or on a bone
//! and moved, coloured and stopped by handle (through the spells' effect
//! calls, `spell_fx`); a camera shake; marks on the navigation map; and
//! whether the models they show cast shadows.
//! [rewrite design: the original has no mods]

use super::room_state::Game;
use super::spell_fx;
use code_mods::frame as f;
use data::object_effect::Pax;
use player::magic::{Anchor, Fx};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

/// An effect file being read on its thread (None: not one the game can
/// read).
type Reading = Arc<OnceLock<Option<Arc<Pax>>>>;

enum File {
    Reading(Reading),
    Read(Arc<Pax>, Arc<Vec<u16>>),
    Bad,
}

/// The most marks drawn on the navigation map, all mods together.
const MARKS: usize = 64;
/// Ticks an effect counts as running before the effects' own tick has it.
const STARTING: u64 = 3;

#[derive(Default)]
pub struct ModFx {
    files: HashMap<(usize, u32), File>,
    /// This tick's asks, in order.
    asks: Vec<(usize, f::EffectFile)>,
    ops: Vec<(usize, f::EffectOp)>,
    /// The effects started: mod, handle and the tick.
    running: Vec<(usize, u32, u64)>,
    view: Arc<f::EffectsView>,
    /// The strongest shake asked this tick.
    shake: Option<(f32, u16)>,
    /// This tick's marks while the mods run; `marks` the last whole tick's.
    marks_next: Vec<f::Marker>,
    marks: Vec<f::Marker>,
}

/// The effect handle's key among the effects' (`Fx`'s `key`).
fn key(slot: usize, handle: u32) -> u64 {
    0x4d46_0000_0000_0000 | (slot as u64 & 0xff) << 32 | u64::from(handle)
}

/// An effect file's bytes as its container: the file itself, or the first
/// one an archive holds (BAR type 18).
fn read_bytes(bytes: &[u8]) -> Option<Pax> {
    if bytes.get(..4) == Some(b"PAX_") {
        return data::object_effect::read_pax(bytes).ok();
    }
    let table = data::bar::read_bar(bytes).ok()?;
    let e = table
        .entries
        .iter()
        .find(|e| e.entry_type == 18 && e.size > 0)?;
    let at = e.offset as usize;
    data::object_effect::read_pax(bytes.get(at..at + e.size as usize)?).ok()
}

/// Reads an effect file on a worker thread: one of the game's by its path
/// in the install (with its remaster pages), or a mod's own bytes.
fn read(source: &Arc<data::probe_source::ProbeSource>, from: f::FileSource) -> Reading {
    let cell: Reading = Arc::new(OnceLock::new());
    let (source, done) = (source.clone(), cell.clone());
    let spawned = std::thread::Builder::new()
        .name("mod effect file".into())
        .spawn(move || {
            let read = match &from {
                f::FileSource::Asset(bytes) => read_bytes(bytes),
                f::FileSource::Game(name) => data::path_lookup::Library::open(&source)
                    .ok()
                    .and_then(|mut library| {
                        if name.ends_with(".pax") {
                            data::object_effect::read_pax_file(&mut library, name).ok()
                        } else {
                            data::object_effect::read_file_pax(&mut library, name)
                        }
                    }),
            };
            if read.is_none() {
                match &from {
                    f::FileSource::Game(name) => {
                        eprintln!("Code mods: {name} is not an effect file in the game's files.")
                    }
                    f::FileSource::Asset(_) => {
                        eprintln!("Code mods: a mod's effect file cannot be read.")
                    }
                }
            }
            let _ = done.set(read.map(Arc::new));
        });
    if spawned.is_err() {
        let _ = cell.set(None);
    }
    cell
}

impl ModFx {
    /// One mod's asks of this tick.
    pub fn take(&mut self, slot: usize, r: &mut f::Requests) {
        self.asks
            .extend(r.effect_files.drain(..).map(|a| (slot, a)));
        self.ops.extend(r.effect_ops.drain(..).map(|o| (slot, o)));
        if let Some(s) = r.shake.take()
            && self.shake.is_none_or(|had| s.0 > had.0)
        {
            self.shake = Some(s);
        }
        let room = MARKS.saturating_sub(self.marks_next.len());
        self.marks_next.extend(r.markers.iter().take(room).copied());
    }

    /// The mods' tick is over.
    pub fn end(&mut self) {
        self.marks = std::mem::take(&mut self.marks_next);
    }

    /// The mods' marks on the navigation map.
    pub fn marks(&self) -> &[f::Marker] {
        &self.marks
    }

    /// What the mods read of their effects (the last tick's).
    pub fn view(&self) -> Arc<f::EffectsView> {
        self.view.clone()
    }

    /// The effects of the mods in `slots` end and their files are let go
    /// (None: every mod's, as the mods stop).
    pub fn drop_mods(&mut self, game_calls: &mut Vec<spell_fx::Call>, slots: Option<&[usize]>) {
        let gone = |slot: usize| slots.is_none_or(|s| s.contains(&slot));
        for &(slot, handle, _) in self.running.iter().filter(|r| gone(r.0)) {
            game_calls.push(spell_fx::Call {
                pax: None,
                fx: Fx::Kill(key(slot, handle)),
            });
        }
        self.running.retain(|r| !gone(r.0));
        self.files.retain(|k, _| !gone(k.0));
        self.asks.retain(|a| !gone(a.0));
        self.ops.retain(|o| !gone(o.0));
        if slots.is_none() {
            self.marks.clear();
            self.marks_next.clear();
            self.shake = None;
        }
    }

    /// Another room: the effects of the one left are gone with it (the
    /// files stay read).
    pub fn room_left(&mut self) {
        self.running.clear();
        self.ops.clear();
        self.marks.clear();
        self.marks_next.clear();
    }
}

/// After the mods' tick: the files asked for are read, the effects asked
/// for start and change, the camera shakes, and what the mods read next
/// tick is made.
pub fn apply(game: &mut Game, source: &Arc<data::probe_source::ProbeSource>, running: bool) {
    let tick = game.tick;
    let mut log = Vec::new();
    let fx = &mut game.mod_ui.fx;
    for (slot, ask) in std::mem::take(&mut fx.asks) {
        log.push(
            serde_json::json!({"event":"mod_effect_file","tick":tick,"slot":slot,
            "file":ask.file,"game":match &ask.source {
                f::FileSource::Game(name) => Some(name.clone()),
                f::FileSource::Asset(_) => None,
            }}),
        );
        fx.files
            .insert((slot, ask.file), File::Reading(read(source, ask.source)));
    }
    let mut changed = false;
    for (&(slot, file), state) in fx.files.iter_mut() {
        let File::Reading(cell) = state else {
            continue;
        };
        let Some(read) = cell.get() else {
            continue;
        };
        *state = match read {
            Some(pax) => {
                let ids: Vec<u16> = pax.elements.iter().map(|e| e.id).collect();
                log.push(
                    serde_json::json!({"event":"mod_effect_file_read","tick":tick,
                    "slot":slot,"file":file,"elements":ids.len()}),
                );
                File::Read(pax.clone(), Arc::new(ids))
            }
            None => File::Bad,
        };
        changed = true;
    }
    let ops = std::mem::take(&mut fx.ops);
    let mut started = false;
    let calls = &mut game.fx_state.fx_calls;
    let binds = &mut game.fx_state.fx_binds;
    for (slot, op) in ops {
        // (A menu or an area change: the effects stand still, and an ask
        // made then is dropped as the game's own are.)
        if !running {
            continue;
        }
        let fx = &mut game.mod_ui.fx;
        let call = |fx: Fx| spell_fx::Call { pax: None, fx };
        match op {
            f::EffectOp::Start {
                handle,
                file,
                element,
                anchor,
            } => {
                let Some(File::Read(pax, _)) = fx.files.get(&(slot, file)) else {
                    continue;
                };
                let key = key(slot, handle);
                let (bound, at, yaw, bone) = match anchor {
                    f::EffectAnchor::At(at, yaw) => (None, Some(at), Some(yaw), None),
                    f::EffectAnchor::Sora(bone) => (Some(Anchor::Caster), None, None, Some(bone)),
                    f::EffectAnchor::Member(n, bone) => {
                        (Some(Anchor::Party(usize::from(n))), None, None, Some(bone))
                    }
                    f::EffectAnchor::Enemy(id, bone) => {
                        (Some(Anchor::Actor(u64::from(id))), None, None, Some(bone))
                    }
                };
                if let Some(bone) = bone {
                    binds.push((key, i16::try_from(bone).ok().filter(|b| *b >= 0)));
                }
                calls.push(spell_fx::Call {
                    pax: Some(pax.clone()),
                    fx: Fx::Start {
                        key,
                        id: element,
                        bound,
                        at,
                    },
                });
                if let Some(yaw) = yaw.filter(|y| *y != 0.) {
                    calls.push(call(Fx::Dir(key, [yaw.sin(), 0., yaw.cos()])));
                }
                fx.running.retain(|r| (r.0, r.1) != (slot, handle));
                fx.running.push((slot, handle, tick));
                started = true;
                log.push(serde_json::json!({"event":"mod_effect_start","tick":tick,
                    "slot":slot,"handle":handle,"file":file,"element":element,
                    "anchor":format!("{anchor:?}")}));
            }
            f::EffectOp::Move(handle, at) => calls.push(call(Fx::Pos(key(slot, handle), at))),
            f::EffectOp::Face(handle, dir) => calls.push(call(Fx::Dir(key(slot, handle), dir))),
            f::EffectOp::Scale(handle, s) => calls.push(call(Fx::Scale(key(slot, handle), s))),
            f::EffectOp::Colour(handle, c) => calls.push(call(Fx::Colour(key(slot, handle), c))),
            f::EffectOp::Stop(handle, how) => {
                let key = key(slot, handle);
                calls.push(call(match how {
                    h if h < 0 => Fx::LoopEnd(key),
                    0 => Fx::Kill(key),
                    // (A fade's frames are two ticks each.)
                    h => Fx::Fade(key, f32::from(h) / 2.),
                }));
                log.push(serde_json::json!({"event":"mod_effect_stop","tick":tick,
                    "slot":slot,"handle":handle,"how":how}));
            }
        }
    }
    let fx = &mut game.mod_ui.fx;
    // The effects still running, by the effects' own last tick.
    let live = &game.fx_state.fx_live;
    let before = fx.running.len();
    fx.running.retain(|&(slot, handle, from)| {
        tick.saturating_sub(from) < STARTING
            || live.get(&key(slot, handle)).is_some_and(|l| l.alive)
    });
    if changed || started || before != fx.running.len() {
        fx.view = Arc::new(f::EffectsView {
            files: fx
                .files
                .iter()
                .filter_map(|(&(slot, file), state)| match state {
                    File::Reading(_) => None,
                    File::Read(_, ids) => Some((slot, file, 1, ids.clone())),
                    File::Bad => Some((slot, file, -4, Arc::new(Vec::new()))),
                })
                .collect(),
            alive: fx.running.iter().map(|r| (r.0, r.1)).collect(),
        });
    }
    if let Some((strength, ticks)) = fx.shake.take().filter(|_| running) {
        game.move_runner.shakes.push((tick, strength, ticks));
        log.push(serde_json::json!({"event":"mod_camera_shake","tick":tick,
            "strength":strength,"ticks":ticks}));
    }
    for line in log {
        game.event(line);
    }
}

/// The effects of the mods in `slots` end (None: every mod's, as the mods
/// stop).
pub fn stop(game: &mut Game, slots: Option<&[usize]>) {
    game.mod_ui.fx.drop_mods(&mut game.fx_state.fx_calls, slots);
}
