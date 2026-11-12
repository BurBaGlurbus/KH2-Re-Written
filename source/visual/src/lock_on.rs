//! The lock-on reticle, translated from the executable's dk::LockOn object
//! (vtable 0x1405b24f8, a dk::Sprite3D, priority 4000, pool of 34 created by
//! FUN_14017c1e0): creation FUN_14017c570 / FUN_14017bc60, per-frame
//! position FUN_14017c520 and projection FUN_14016b350 / FUN_140166a20, scale
//! FUN_14017c630, and the lock manager's choice of group in FUN_1403dd770.
//!
//! The art is the `fiel` sequence's groups 1, 5, 23 and 27 (additive rings and
//! four corner marks). Auto target: group 5 for the primary HP pool, 1 for
//! others. Manual lock: 27 (blue) for the primary pool, 23 (red) for others.
//! A side panel (group 20, a second Sprite3D at the same point and scale) is
//! shown only for a flagged target (FUN_1403dd770 -> FUN_14017bf20).
use crate::gauge::Draw;
use data::sprite_sequence::{Modifiers, Player, Sequence};

/// The side panel's group (FUN_14017bc60 creates it with id 0x14).
const PANEL_GROUP: usize = 20;

/// Groups by (manual, primary pool): FUN_1403dd770 / FUN_1403dd650.
pub fn group_for(manual: bool, primary_pool: bool) -> usize {
    match (manual, primary_pool) {
        (false, false) => 1,
        (false, true) => 5,
        (true, false) => 0x17,
        (true, true) => 0x1b,
    }
}

/// Scale applied by FUN_14017c630: the projected depth times 1e-5 plus 0.4
/// (0x1405b2530, 0x1405b1d8c), kept within 0.5..=1.
fn scale_for(depth: i32) -> f32 {
    let scale = depth as f32 * 1.0e-5 + 0.4;
    let upper = if scale <= 1. { scale } else { 1. };
    if 0.5 <= upper { upper } else { 0.5 }
}

pub struct LockOn {
    group: usize,
    player: Player,
    /// Projected position truncated to integers, as the object stores it
    /// (+0x1c0, +0x1c4, +0x208).
    screen: [i32; 3],
    scale: f32,
}

impl LockOn {
    pub fn new(seq: &Sequence, group: usize) -> Self {
        Self {
            group,
            player: Player::new(seq, group),
            screen: [0, 0, 0],
            scale: 1.,
        }
    }

    pub fn group(&self) -> usize {
        self.group
    }

    /// FUN_14016b350: the target's projected screen position (layout units and
    /// depth) is truncated, the depth sets the scale, and the group plays one
    /// frame.
    pub fn update(&mut self, seq: &Sequence, screen: [f32; 3]) {
        self.screen = screen.map(|v| v as i32);
        self.scale = scale_for(self.screen[2]);
        self.player.update(seq, 1.);
    }

    /// Drawn only while the depth is within the projection's near and far
    /// bounds (FUN_14016abc0). The X origin is zero: the projection already
    /// is in layout units.
    pub fn draw(&self, seq: &Sequence, sheet: usize) -> Option<Draw> {
        let [x, y, depth] = self.screen;
        if !(1..=4_000_000).contains(&depth) {
            return None;
        }
        let modifiers = Modifiers {
            scale: self.scale,
            ..Modifiers::default()
        };
        Some(Draw::Quads {
            quads: seq.quads(&self.player, [x as f32, y as f32], &modifiers),
            z: 0,
            sheet,
        })
    }
}

/// The lock manager's reticle: created when a target is acquired, replaced
/// when the target or the lock state changes (the animation restarts), and
/// destroyed with the target. A release (FUN_14017bfe0) does not delete the
/// sprite: it restarts it on the group before its own (1 -> 0, 5 -> 4,
/// 0x17 -> 0x16, 0x1b -> 0x1a, ten frames each in the `fiel` sheet) and the
/// object deletes itself when that ends, still following its 3D point.
#[derive(Default)]
pub struct Reticle {
    shown: Option<Shown>,
    outros: Vec<Outro>,
}

struct Shown {
    key: u64,
    lock: LockOn,
    /// The side panel, created hidden and frozen: it plays only while shown.
    panel: LockOn,
    /// The target point in game space, for the outro.
    world: [f32; 3],
}

struct Outro {
    lock: LockOn,
    world: [f32; 3],
}

/// What the lock manager is holding this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Held {
    /// Identity of the held target and shape; a change replaces the reticle.
    pub key: u64,
    pub manual: bool,
    pub primary_pool: bool,
    /// The target actor's flag +0x6c8 bit 1 with its counters +0xd1c or
    /// +0xd20 above zero (placement byte +0x31 of its spawn record): the
    /// side panel is shown. The test room's actors carry no such counters.
    pub flagged: bool,
    /// The manager's hide flag (+0x40 bit 0): no reticle is kept.
    pub hidden: bool,
}

impl Reticle {
    /// One frame: `held` carries the target shape centre in game space and
    /// `project` maps a game-space point through the camera as last applied
    /// to layout units and depth. Returns the drawable when anything shows.
    pub fn step(
        &mut self,
        seq: &Sequence,
        held: Option<(Held, [f32; 3])>,
        project: &dyn Fn([f32; 3]) -> [f32; 3],
        sheet: usize,
    ) -> Option<Draw> {
        let held = held.filter(|(held, _)| !held.hidden);
        let wanted = held.map(|(held, _)| {
            let group = group_for(held.manual, held.primary_pool);
            (held.key << 8 | group as u64, group)
        });
        // Same group, another target: FUN_14017bb80 re-creates the sprite at
        // once. Anything else retires the old one through its outro.
        let replaced = match (&self.shown, wanted) {
            (Some(shown), Some((key, _))) => shown.key != key,
            (Some(_), None) => true,
            _ => false,
        };
        if replaced && let Some(old) = self.shown.take() {
            let group = (old.key & 0xff) as usize;
            if wanted.is_none_or(|(_, new_group)| new_group != group) {
                let mut lock = LockOn::new(seq, group - 1);
                lock.screen = old.lock.screen;
                lock.scale = old.lock.scale;
                self.outros.push(Outro {
                    lock,
                    world: old.world,
                });
            }
        }
        let mut quads = Vec::new();
        let mut z = 0;
        let mut collect = |draw: Option<Draw>, sheet_out: &mut usize| {
            if let Some(Draw::Quads {
                quads: more,
                z: draw_z,
                sheet,
            }) = draw
            {
                z = draw_z;
                *sheet_out = sheet;
                quads.extend(more);
            }
        };
        let mut sheet_out = sheet;
        if let (Some((held, world)), Some((key, group))) = (held, wanted) {
            if self.shown.is_none() {
                self.shown = Some(Shown {
                    key,
                    lock: LockOn::new(seq, group),
                    panel: LockOn::new(seq, PANEL_GROUP),
                    world,
                });
            }
            if let Some(shown) = self.shown.as_mut() {
                shown.world = world;
                shown.lock.update(seq, project(world));
                // FUN_14017bf20: a flagged target shows and unfreezes the
                // panel, an unflagged one hides and freezes it.
                shown.panel.screen = shown.lock.screen;
                shown.panel.scale = shown.lock.scale;
                if held.flagged {
                    shown.panel.player.update(seq, 1.);
                }
                collect(shown.lock.draw(seq, sheet), &mut sheet_out);
                if held.flagged {
                    collect(shown.panel.draw(seq, sheet), &mut sheet_out);
                }
            }
        }
        // FUN_14016b3c0 deletes an outro sprite once its animation ends.
        self.outros.retain_mut(|outro| {
            outro.lock.update(seq, project(outro.world));
            if outro.lock.player.finished() {
                return false;
            }
            collect(outro.lock.draw(seq, sheet), &mut sheet_out);
            true
        });
        (!quads.is_empty()).then_some(Draw::Quads {
            quads,
            z,
            sheet: sheet_out,
        })
    }
}

#[cfg(test)]
mod tests;

/// The reaction command's target marker: the slot (FUN_140408520) creates a
/// dk::LockOn with its mark's group (FUN_14017c570, 0x1405cca14) at the
/// target, moves it to the target every frame (vt+0x30), and releases it
/// (FUN_14017bfe0) when the command, the target or the mark changes. A
/// release plays the group before the marker's own and deletes it at the
/// end, as the reticle's does.
#[derive(Default)]
pub struct Marker {
    shown: Option<(u32, LockOn, [f32; 3])>,
    outros: Vec<Outro>,
}

impl Marker {
    /// One frame: `wanted` is the slot's marker (its creation serial, group
    /// and the target point in game space).
    pub fn step(
        &mut self,
        seq: &Sequence,
        wanted: Option<(u32, usize, [f32; 3])>,
        project: &dyn Fn([f32; 3]) -> [f32; 3],
        sheet: usize,
    ) -> Option<Draw> {
        if self
            .shown
            .as_ref()
            .is_some_and(|(serial, ..)| wanted.is_none_or(|w| w.0 != *serial))
            && let Some((_, old, world)) = self.shown.take()
        {
            let mut lock = LockOn::new(seq, old.group.saturating_sub(1));
            lock.screen = old.screen;
            lock.scale = old.scale;
            self.outros.push(Outro { lock, world });
        }
        let mut quads = Vec::new();
        if let Some((serial, group, world)) = wanted {
            let (_, lock, at) = self
                .shown
                .get_or_insert_with(|| (serial, LockOn::new(seq, group), world));
            *at = world;
            lock.update(seq, project(world));
            if let Some(Draw::Quads { quads: q, .. }) = lock.draw(seq, sheet) {
                quads.extend(q);
            }
        }
        self.outros.retain_mut(|outro| {
            outro.lock.update(seq, project(outro.world));
            if outro.lock.player.finished() {
                return false;
            }
            if let Some(Draw::Quads { quads: q, .. }) = outro.lock.draw(seq, sheet) {
                quads.extend(q);
            }
            true
        });
        (!quads.is_empty()).then_some(Draw::Quads { quads, z: 0, sheet })
    }
}
