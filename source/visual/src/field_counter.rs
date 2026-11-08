//! The two number windows of the field HUD, built once by FUN_14017b1d0 and
//! shown on demand, both on the `fiel` sheet with x origin −85 (the left
//! edge of the 16:9 frame):
//!
//! - dk::NEXT_EXP (vtable 0x1405b2460, FUN_14018e120): the EXP Sora needs
//!   for his next level, opened by every dk::Exp popup (FUN_14017b890).
//!   Window group 0x30, digits 38..47 (DAT_14071bd20), HUD slot 14,
//!   priority 4500. A new value restarts the window and digits; the same
//!   value leaves it running.
//! - dk::GET_MUNNY (vtable 0x1405b2490, FUN_14018e520): the munny picked
//!   up since the window opened, raised by the prize pickup (FUN_1403dca50
//!   → FUN_14017b650). Window group 0x11, digits 28..37 (DAT_14071bda8),
//!   slot 17, priority 4600. Each pickup adds to the number and restarts it.
//!
//! Both register their window group's ui_padding (38) in sub-slot 0 at
//! open and ease to their stack each tick (FUN_140182c60); the window plays
//! once (131 ticks) and its end removes the object and clears the cell.
//! Digits are `"%d"`, left-aligned: digit i at the window's context plus
//! Σ widths − 85 (FUN_14018e330 / FUN_14018e720), widths being the digit
//! groups' text_position_x (16). Neither plays a sound.
use crate::gauge::Draw;
use crate::hud_slots::{self, HudSlots};
use data::sprite_sequence::{Modifiers, Player, Sequence};

const ORIGIN: f32 = -85.;
/// Seven digit players (+0xd90.. offsets, count +0xdb0).
const DIGITS: usize = 7;

/// Which window: its groups, slot and opening rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    NextExp,
    Munny,
}

impl Kind {
    fn window(self) -> usize {
        match self {
            Kind::NextExp => 0x30,
            Kind::Munny => 0x11,
        }
    }

    fn first_digit(self) -> usize {
        match self {
            Kind::NextExp => 38,
            Kind::Munny => 28,
        }
    }

    pub fn slot(self) -> usize {
        match self {
            Kind::NextExp => 14,
            Kind::Munny => 17,
        }
    }
}

struct Open {
    value: u32,
    window: Player,
    digits: Vec<(Player, f32)>,
    /// +0x30 and +0x2c.
    y: f32,
    whole: i32,
}

pub struct Counter {
    kind: Kind,
    open: Option<Open>,
}

impl Counter {
    pub fn new(kind: Kind) -> Self {
        Self { kind, open: None }
    }

    pub fn value(&self) -> Option<u32> {
        self.open.as_ref().map(|o| o.value)
    }

    fn digits(&self, seq: &Sequence, value: u32) -> Vec<(Player, f32)> {
        let mut x = ORIGIN;
        value
            .to_string()
            .bytes()
            .take(DIGITS)
            .filter_map(|c| {
                let g = self.kind.first_digit() + (c - b'0') as usize;
                let width = seq.groups.get(g)?.text_position_x as f32;
                x += width;
                Some((Player::new(seq, g), x))
            })
            .collect()
    }

    /// FUN_14018e120 (NEXT_EXP) / FUN_14018e520 (GET_MUNNY).
    pub fn show(&mut self, seq: &Sequence, slots: &mut HudSlots, amount: u32) {
        let window = self.kind.window();
        let Some(g) = seq.groups.get(window) else {
            return;
        };
        let value = match (&self.open, self.kind) {
            (Some(o), Kind::Munny) => o.value.saturating_add(amount),
            (Some(o), Kind::NextExp) if o.value == amount => return,
            _ => amount,
        };
        let digits = self.digits(seq, value);
        match self.open.as_mut() {
            Some(o) => {
                o.value = value;
                o.window = Player::new(seq, window);
                o.digits = digits;
            }
            None => {
                let (slot, height) = (self.kind.slot(), g.ui_padding as i16);
                slots.register(slot, 0, height);
                let y = slots.stack(slot, 0);
                self.open = Some(Open {
                    value,
                    window: Player::new(seq, window),
                    digits,
                    y: y as f32,
                    whole: y,
                });
            }
        }
    }

    /// FUN_14018e470 / FUN_14018e820 with the window sprite's own step.
    pub fn update(&mut self, seq: &Sequence, slots: &mut HudSlots) {
        let slot = self.kind.slot();
        let Some(o) = self.open.as_mut() else { return };
        hud_slots::ease(&mut o.y, &mut o.whole, slots.stack(slot, 0));
        o.window.update(seq, 1.);
        if o.window.finished() {
            self.open = None;
            slots.release(slot, 0);
            return;
        }
        for (d, _) in &mut o.digits {
            d.update(seq, 1.);
        }
    }

    /// The window art at (−85, y), then FUN_14018e270 / FUN_14018e660: the
    /// digits at the window's child context plus their offsets.
    pub fn draw(&self, seq: &Sequence, sheet: usize) -> Option<Draw> {
        let o = self.open.as_ref()?;
        let m = Modifiers::default();
        let y = o.whole as f32;
        let mut quads = seq.quads(&o.window, [ORIGIN, y], &m);
        let ctx = seq.child_context(&o.window, &m).unwrap_or([0.; 2]);
        for (d, x) in &o.digits {
            quads.extend(seq.quads(d, [ctx[0] + x, y + ctx[1]], &m));
        }
        Some(Draw::Quads { quads, z: 0, sheet })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_windows_keep_their_exe_groups_and_slots() {
        assert_eq!(Kind::NextExp.window(), 0x30);
        assert_eq!(Kind::NextExp.first_digit(), 0x26);
        assert_eq!(Kind::NextExp.slot(), 14);
        assert_eq!(Kind::Munny.window(), 0x11);
        assert_eq!(Kind::Munny.first_digit(), 0x1c);
        assert_eq!(Kind::Munny.slot(), 17);
    }
}
