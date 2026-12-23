//! Trap implementations, one module per group. A group module exports
//! `lookup(table, index) -> Option<TrapFn>`; [`lookup`] asks each in turn,
//! once for every trap of the engine's tables, and keeps the answers.
//! Add a trap by adding its arm to the owning group's `lookup` and writing the
//! function in that module, citing the executable address it translates.

use crate::world::TrapFn;

pub mod attack;
pub mod flare;
pub mod friend;
pub mod gimmick;
pub mod homing;
pub mod laser;
pub mod limit;
pub mod math;
pub mod medal;
pub mod mission;
pub mod motion_effect;
pub mod object;
pub mod presentation;
pub mod query;
pub mod random_position;
pub mod route;
pub mod searcher;
pub mod service;
pub mod sheet;
pub mod state;
pub mod system;
pub mod target;
pub mod trinity;
pub mod weapon;

pub fn lookup(table: u16, index: u16) -> Option<TrapFn> {
    static KNOWN: std::sync::OnceLock<Vec<Vec<Option<TrapFn>>>> = std::sync::OnceLock::new();
    let known = KNOWN.get_or_init(|| {
        let mut all: Vec<Vec<Option<TrapFn>>> = Vec::new();
        for t in crate::trap_table::TRAPS {
            let (table, index) = (usize::from(t.table), usize::from(t.index));
            if all.len() <= table {
                all.resize_with(table + 1, Vec::new);
            }
            if all[table].len() <= index {
                all[table].resize(index + 1, None);
            }
            all[table][index] = ask(t.table, t.index);
        }
        all
    });
    match known
        .get(usize::from(table))
        .and_then(|t| t.get(usize::from(index)))
    {
        Some(Some(f)) => Some(*f),
        _ => ask(table, index),
    }
}

fn ask(table: u16, index: u16) -> Option<TrapFn> {
    math::lookup(table, index)
        .or_else(|| limit::lookup(table, index))
        .or_else(|| flare::lookup(table, index))
        .or_else(|| trinity::lookup(table, index))
        .or_else(|| friend::lookup(table, index))
        .or_else(|| weapon::lookup(table, index))
        .or_else(|| attack::lookup(table, index))
        .or_else(|| homing::lookup(table, index))
        .or_else(|| object::lookup(table, index))
        .or_else(|| target::lookup(table, index))
        .or_else(|| system::lookup(table, index))
        .or_else(|| sheet::lookup(table, index))
        .or_else(|| query::lookup(table, index))
        .or_else(|| searcher::lookup(table, index))
        .or_else(|| random_position::lookup(table, index))
        .or_else(|| route::lookup(table, index))
        .or_else(|| presentation::lookup(table, index))
        .or_else(|| mission::lookup(table, index))
        .or_else(|| medal::lookup(table, index))
        .or_else(|| motion_effect::lookup(table, index))
        .or_else(|| service::lookup(table, index))
        .or_else(|| gimmick::lookup(table, index))
        .or_else(|| state::lookup(table, index))
}
