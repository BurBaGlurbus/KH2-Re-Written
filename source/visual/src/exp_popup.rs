//! dk::Exp (vtable 0x1405b2540): the EXP a kill grants, shown where the
//! enemy fell. The kill (FUN_140410af0, FUN_1404109b0) makes one with
//! FUN_14017ca70 only when FUN_1403ecf30 returns EXP still needed for Sora's
//! next level, so none appears at level 99. Each popup is its own object:
//! no queue, no HUD slot, no sound.
//!
//! FUN_14017ca70: the `fiel` sheet, root group 0x10 (priority 3800, x
//! origin 0) and one player per digit of `"%d"` on groups 6..15
//! (DAT_14071acb8). The digits are 14 wide and the root 4 (their groups'
//! text_position_x), centred: with n digits, half = (4 + 14n) / 2, the root
//! at half − 4 and digit i at 14i − half.
//!
//! FUN_14017ccc0 projects the kill's point every tick (FUN_14016b350, the
//! same projection as the lock-on reticle), so the number stays on the
//! world point; FUN_14017c8d0 draws only for depth 1..4e6. The groups'
//! own animation lifts it 70 units, bounces and fades; the object dies with
//! the root group after 71 ticks.
use crate::gauge::Draw;
use data::sprite_sequence::{Modifiers, Player, Sequence};

pub const ROOT_GROUP: usize = 0x10;
/// DAT_14071acb8: '0'..'9'.
pub const DIGIT_GROUPS: [usize; 10] = [6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
/// FUN_14017ca70 keeps seven digit players.
const DIGITS: usize = 7;
const DIGIT_WIDTH: i32 = 14;
const ROOT_WIDTH: i32 = 4;

struct Popup {
    /// The kill's point in the game's world space.
    world: [f32; 3],
    root: Player,
    root_offset: i32,
    digits: Vec<(Player, i32)>,
    /// The last projection, truncated (+0x1c0, +0x1c4, +0x208).
    screen: [i32; 3],
}

/// The root and digit offsets for `n` digits (FUN_14017ca70).
fn offsets(n: usize) -> (i32, Vec<i32>) {
    let half = (ROOT_WIDTH + DIGIT_WIDTH * n as i32) / 2;
    (
        half - ROOT_WIDTH,
        (0..n as i32).map(|i| DIGIT_WIDTH * i - half).collect(),
    )
}

#[derive(Default)]
pub struct ExpPopups {
    popups: Vec<Popup>,
}

impl ExpPopups {
    /// FUN_14017ca70 for `exp` at the kill's world point. A sheet without the
    /// groups makes nothing.
    pub fn push(&mut self, seq: &Sequence, world: [f32; 3], exp: u32) {
        if seq.groups.len() <= ROOT_GROUP {
            return;
        }
        let text = exp.to_string();
        let digits: Vec<usize> = text
            .bytes()
            .take(DIGITS)
            .map(|c| DIGIT_GROUPS[(c - b'0') as usize])
            .collect();
        let (root_offset, at) = offsets(digits.len());
        self.popups.push(Popup {
            world,
            root: Player::new(seq, ROOT_GROUP),
            root_offset,
            digits: digits
                .into_iter()
                .zip(at)
                .map(|(g, x)| (Player::new(seq, g), x))
                .collect(),
            screen: [0; 3],
        });
    }

    pub fn len(&self) -> usize {
        self.popups.len()
    }

    pub fn is_empty(&self) -> bool {
        self.popups.is_empty()
    }

    /// FUN_14017ccc0: the digits step, the point is projected (`project`
    /// gives layout units and depth), then the root steps and a finished
    /// root removes the popup.
    pub fn update(&mut self, seq: &Sequence, project: impl Fn([f32; 3]) -> [f32; 3]) {
        for p in &mut self.popups {
            for (d, _) in &mut p.digits {
                d.update(seq, 1.);
            }
            p.screen = project(p.world).map(|v| v as i32);
            p.root.update(seq, 1.);
        }
        self.popups.retain(|p| !p.root.finished());
    }

    /// FUN_14017c8d0: root then digits, at the projected point with no x
    /// origin (the projection is already in layout units).
    pub fn draw(&self, seq: &Sequence, sheet: usize) -> Vec<Draw> {
        let m = Modifiers::default();
        let mut out = Vec::new();
        for p in &self.popups {
            let [x, y, z] = p.screen;
            if !(1..=4_000_000).contains(&z) {
                continue;
            }
            let mut quads = seq.quads(&p.root, [(x + p.root_offset) as f32, y as f32], &m);
            for (d, dx) in &p.digits {
                quads.extend(seq.quads(d, [(x + dx) as f32, y as f32], &m));
            }
            out.push(Draw::Quads { quads, z: 0, sheet });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_number_is_centred_with_the_root_after_it() {
        // One digit: half = 9, root at 5, the digit at -9.
        assert_eq!(offsets(1), (5, vec![-9]));
        // Three digits: half = 23, root at 19 (right of 14*2-23+14 = 19).
        assert_eq!(offsets(3), (19, vec![-23, -9, 5]));
        // Four: half = (4 + 56) / 2 = 30.
        assert_eq!(offsets(4), (26, vec![-30, -16, -2, 12]));
    }
}
