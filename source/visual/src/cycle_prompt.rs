//! The Light Cycle's turn prompt (FUN_140563050): one dk::SpriteImage and
//! two dk::Sprite, side 0 (left) and side 1 (right), from
//! `file/<lang>/tr_cy.2ld`'s `tr_c` sheet. The prompt task
//! (`player::light_cycle::Prompt`) says which group each side plays
//! (FUN_1405631f0); the sides sit where the layout's animations place
//! them, so both draw from the layout's origin.
use crate::gauge::Draw;
use data::sprite_sequence::{Modifiers, Player, Sequence};

pub struct CyclePrompt {
    sides: [Player; 2],
}

impl CyclePrompt {
    /// Both sides start on group 0, which is empty.
    pub fn new(seq: &Sequence) -> Option<Self> {
        let needed = player::light_cycle::PROMPT_GROUPS
            .iter()
            .flatten()
            .all(|&g| g < seq.groups.len());
        needed.then(|| CyclePrompt {
            sides: [Player::new(seq, 0), Player::new(seq, 0)],
        })
    }

    /// FUN_1405631f0(side, n): the side plays its group for `n`.
    pub fn play(&mut self, seq: &Sequence, side: usize, n: usize) {
        if let Some(&g) = player::light_cycle::PROMPT_GROUPS
            .get(side)
            .and_then(|t| t.get(n))
        {
            self.sides[side] = Player::new(seq, g);
        }
    }

    /// One 60 Hz frame of both sprites.
    pub fn update(&mut self, seq: &Sequence) {
        for p in &mut self.sides {
            p.update(seq, 1.);
        }
    }

    pub fn draw(&self, seq: &Sequence, sheet: usize) -> Vec<Draw> {
        let m = Modifiers::default();
        self.sides
            .iter()
            .map(|p| Draw::Quads {
                quads: seq.quads(p, [0., 0.], &m),
                z: 0,
                sheet,
            })
            .collect()
    }
}
