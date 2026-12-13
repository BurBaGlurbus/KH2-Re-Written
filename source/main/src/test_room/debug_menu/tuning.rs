//! Tuning: the 03system `pref` values the game reads while playing (PRTY,
//! SSTM, PLYR, FMAB and MAGI), changed in place for this session only.
//! The game's files are never written; Reset puts back what they held.
//! Where our exe-checked offsets differ from OpenKH's field names, the
//! offsets in `player` are the ones kept.
use super::super::enemy_gallery::EnemyGallery;
use super::super::room_state::Game;
use player::{Params, growth, magic, targeting};

/// One block of values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Block {
    /// Sora's PRTY record.
    Prty,
    /// SSTM: the fall speed, the ledge search box and the lock-on range.
    Sstm,
    /// PLYR: the target search.
    Plyr,
    /// One FMAB row, by level (1-based).
    Fmab(u8),
    /// One MAGI row, by index.
    Magi(u16),
}

/// One value of a block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field {
    pub block: Block,
    pub index: u8,
}

macro_rules! fields {
    ($t:ty; $($label:literal => $($f:ident).+),+ $(,)?) => {
        &[$(($label, {
            fn get(p: &mut $t) -> &mut f32 {
                &mut p.$($f).+
            }
            get as fn(&mut $t) -> &mut f32
        })),+]
    };
}

type Of<T> = &'static [(&'static str, fn(&mut T) -> &mut f32)];

const PRTY: Of<Params> = fields![Params;
    "Walk speed" => walk_speed,
    "Run speed" => run_speed,
    "Jump height" => jump_height,
    "Turn speed" => turn_speed,
    "Landing inertia" => land_inertia,
    "Landing drag" => land_drag,
    "Head height" => head_height,
    "Hang height" => hang.height,
    "Hang ledge margin" => hang.margin,
];

/// SSTM's values on the player record; the lock-on range follows them.
const SSTM: Of<Params> = fields![Params;
    "Fall speed limit" => fall_max,
    "Ledge search above" => hang.above,
    "Ledge search below" => hang.below,
    "Ledge search side" => hang.side,
];

const PLYR: Of<targeting::Params> = fields![targeting::Params;
    "Target range" => range,
    "Target height below" => dy_min,
    "Target height above" => dy_max,
    "Target hold" => hold,
    "Height weight" => height_weight,
    "Angle weight" => angle_weight,
];

const FMAB: Of<growth::Row> = fields![growth::Row;
    "High Jump height" => high_jump,
    "Aerial Dodge height" => dodge_height,
    "Aerial Dodge speed" => dodge_speed,
    "Quick Run hold" => run_hold,
    "Quick Run speed" => run_speed,
    "Quick Run decay" => run_decay,
    "Quick Run decay after" => run_decay_after,
    "Quick Run invulnerable" => run_invulnerable,
    "Glide speed" => glide_speed,
    "Glide descent" => glide_descent,
    "Glide floor" => glide_floor,
    "Glide max descent" => glide_max_descent,
    "Glide keep" => glide_keep,
    "Glide start height" => glide_start,
    "Glide end height" => glide_end,
    "Glide turn" => glide_turn,
    "Dodge Roll invulnerable" => roll_invulnerable,
];

/// MAGI words read as integers (the rest are floats).
const MAGI_INTEGERS: [u8; 2] = [25, 28];
const MAGI_WORDS: u8 = 31;

impl Block {
    /// The file's own name for the block (03system `pref`), shown small.
    pub fn code(self) -> &'static str {
        match self {
            Self::Prty => "PRTY",
            Self::Sstm => "SSTM",
            Self::Plyr => "PLYR",
            Self::Fmab(_) => "FMAB",
            Self::Magi(_) => "MAGI",
        }
    }

    pub fn title(self) -> String {
        match self {
            Self::Prty => "Sora's Movement".into(),
            Self::Sstm => "Falling and Ledges".into(),
            Self::Plyr => "Lock-on Targeting".into(),
            Self::Fmab(level) => format!("Growth Level {level}"),
            Self::Magi(row) => format!("Spell Record {row}"),
        }
    }

    /// How many values the block has.
    pub fn len(self) -> u8 {
        match self {
            Self::Prty => PRTY.len() as u8,
            Self::Sstm => SSTM.len() as u8 + 1,
            Self::Plyr => PLYR.len() as u8,
            Self::Fmab(_) => FMAB.len() as u8,
            Self::Magi(_) => MAGI_WORDS,
        }
    }

    pub fn label(self, index: u8) -> String {
        let i = usize::from(index);
        match self {
            Self::Prty => PRTY.get(i).map(|f| f.0.into()),
            Self::Sstm if i == SSTM.len() => Some("Lock-on range".into()),
            Self::Sstm => SSTM.get(i).map(|f| f.0.into()),
            Self::Plyr => PLYR.get(i).map(|f| f.0.into()),
            Self::Fmab(_) => FMAB.get(i).map(|f| f.0.into()),
            Self::Magi(_) => Some(format!("Value {index}")),
        }
        .unwrap_or_default()
    }
}

/// A value as shown and nudged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Num {
    Float(f32),
    Int(u32),
}

impl Num {
    pub fn text(self) -> String {
        match self {
            Self::Float(v) if v.abs() >= 100. => format!("{v:.1}"),
            Self::Float(v) => format!("{v:.3}"),
            Self::Int(v) => v.to_string(),
        }
    }

    /// 5% of the value up or down (0.05 from zero); integers by one.
    fn nudged(self, step: i32) -> Self {
        match self {
            Self::Float(v) => Self::Float(v + step.signum() as f32 * (v.abs() * 0.05).max(0.05)),
            Self::Int(v) => Self::Int(v.saturating_add_signed(step.signum())),
        }
    }
}

/// The value of `field` now, if the room has it.
pub fn get(field: Field, game: &Game, gallery: &EnemyGallery) -> Option<Num> {
    let i = usize::from(field.index);
    let float = |v: f32| Some(Num::Float(v));
    match field.block {
        Block::Prty => float(*(PRTY.get(i)?.1)(&mut game.params.clone())),
        Block::Sstm if i == SSTM.len() => float(gallery.lock_range?),
        Block::Sstm => float(*(SSTM.get(i)?.1)(&mut game.params.clone())),
        Block::Plyr => float(*(PLYR.get(i)?.1)(&mut gallery.target_params?)),
        Block::Fmab(level) => {
            let level = usize::from(level).checked_sub(1)?;
            let mut row = (*game.sora.player.fmab.rows().get(level)?)?;
            float(*(FMAB.get(i)?.1)(&mut row))
        }
        Block::Magi(row) => {
            let word = *game
                .magic
                .as_ref()?
                .src
                .rows
                .get(usize::from(row))?
                .0
                .get(i)?;
            Some(if MAGI_INTEGERS.contains(&field.index) {
                Num::Int(word)
            } else {
                Num::Float(f32::from_bits(word))
            })
        }
    }
}

fn put(field: Field, game: &mut Game, gallery: &mut EnemyGallery, value: Num) -> Option<()> {
    let i = usize::from(field.index);
    let Num::Float(v) = value else {
        let Block::Magi(row) = field.block else {
            return None;
        };
        let Num::Int(n) = value else { return None };
        *game
            .magic
            .as_mut()?
            .src
            .rows
            .get_mut(usize::from(row))?
            .0
            .get_mut(i)? = n;
        return Some(());
    };
    match field.block {
        Block::Prty => *(PRTY.get(i)?.1)(&mut game.params) = v,
        Block::Sstm if i == SSTM.len() => *gallery.lock_range.as_mut()? = v,
        Block::Sstm => *(SSTM.get(i)?.1)(&mut game.params) = v,
        Block::Plyr => *(PLYR.get(i)?.1)(gallery.target_params.as_mut()?) = v,
        Block::Fmab(level) => {
            let rows = game.sora.player.fmab.rows_mut();
            let row = rows.get_mut(usize::from(level).checked_sub(1)?)?.as_mut()?;
            *(FMAB.get(i)?.1)(row) = v;
        }
        Block::Magi(row) => {
            *game
                .magic
                .as_mut()?
                .src
                .rows
                .get_mut(usize::from(row))?
                .0
                .get_mut(i)? = v.to_bits();
        }
    }
    Some(())
}

/// Moves `field` one step; returns the new value's text.
pub fn nudge(
    field: Field,
    step: i32,
    game: &mut Game,
    gallery: &mut EnemyGallery,
) -> Option<String> {
    let value = get(field, game, gallery)?.nudged(step);
    put(field, game, gallery, value)?;
    Some(value.text())
}

/// What the game's files held when Tuning first opened.
#[derive(Clone)]
pub struct Snapshot {
    params: Params,
    target: Option<targeting::Params>,
    lock: Option<f32>,
    fmab: Vec<Option<growth::Row>>,
    magi: Vec<magic::Row>,
}

impl Snapshot {
    pub fn take(game: &Game, gallery: &EnemyGallery) -> Self {
        Self {
            params: game.params,
            target: gallery.target_params,
            lock: gallery.lock_range,
            fmab: game.sora.player.fmab.rows().to_vec(),
            magi: game
                .magic
                .as_ref()
                .map(|m| m.src.rows.clone())
                .unwrap_or_default(),
        }
    }

    /// Puts every value back.
    pub fn restore(&self, game: &mut Game, gallery: &mut EnemyGallery) {
        game.params = self.params;
        gallery.target_params = self.target;
        gallery.lock_range = self.lock;
        let rows = game.sora.player.fmab.rows_mut();
        if rows.len() == self.fmab.len() {
            rows.copy_from_slice(&self.fmab);
        }
        if let Some(m) = game.magic.as_mut()
            && m.src.rows.len() == self.magi.len()
        {
            m.src.rows.clone_from(&self.magi);
        }
    }
}

/// How many FMAB levels and MAGI rows the room has.
pub fn counts(game: &Game) -> (usize, usize) {
    (
        game.sora.player.fmab.rows().len(),
        game.magic.as_ref().map_or(0, |m| m.src.rows.len()),
    )
}
