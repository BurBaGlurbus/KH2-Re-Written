//! The mission's dk::TIMER readouts on the HUD: the timer's (a kind-4
//! record, the game clock) and the stopwatch's (a kind-9 record, a fixed
//! time). Both are the same widget (FUN_14018d1b0): its show registers the
//! frame group's height in the HUD slot table at the record's slot and side
//! (FUN_140182b10), and every frame its y follows the stack of the lower
//! slots on that side (FUN_14018d830 -> FUN_140182c60), so a timer below a
//! stopwatch, a gauge or a count sits under them and the widgets above it
//! move down by its height.
//!
//! The timer's readout is the global one (DAT_140abe820, FUN_14017b8a0 ->
//! FUN_14018d1a0: +0x1ea0 = -1, the clock); the stopwatch's is a dk::TIMER
//! of its own (FUN_1403fb100 -> FUN_14017b660 -> FUN_14018d490: +0x1ea0 =
//! the watch's value as it is shown), so it shows that time and never the
//! last seconds' numerals (FUN_14018d830 plays them only for -1).
use super::*;
use visual::hud_slots::HudSlots;
use visual::mission_timer::{self, Side};

pub struct Readout {
    pub sheet: Arc<visual::hud::Sheet>,
    side: Side,
    slot: usize,
    /// Frames since it was shown.
    age: u32,
    /// +0x30 and +0x2c: the float and whole stacking y.
    y: f32,
    whole: i32,
    /// +0x1ea0: the stopwatch's time; None for the clock (-1).
    fixed: Option<u32>,
    /// Shown this frame and not yet placed.
    fresh: bool,
}

fn side_of(side: u8) -> Side {
    match side {
        0 => Side::Left,
        1 => Side::Right,
        _ => Side::Centre,
    }
}

impl Readout {
    /// FUN_14018d1b0's registration (FUN_140182b10): the height in the
    /// cell (slot, side), the y the stack below it.
    pub fn show(
        sheet: Arc<visual::hud::Sheet>,
        side: u8,
        slot: usize,
        fixed: Option<u32>,
        slots: &mut HudSlots,
    ) -> Self {
        let side = side_of(side);
        let height = mission_timer::height(&sheet.sequence);
        slots.register(slot, side as usize, height.clamp(0, i16::MAX as i32) as i16);
        let whole = slots.stack(slot, side as usize);
        Readout {
            sheet,
            side,
            slot,
            age: 0,
            y: whole as f32,
            whole,
            fixed,
            fresh: true,
        }
    }

    /// FUN_140182b80 when it goes.
    pub fn release(&self, slots: &mut HudSlots) {
        slots.release(self.slot, self.side as usize);
    }

    /// A frame of FUN_14018d830: the stack followed first, then the age.
    pub fn step(&mut self, slots: &HudSlots) {
        let target = slots.stack(self.slot, self.side as usize);
        visual::hud_slots::ease(&mut self.y, &mut self.whole, target);
        self.age = self.age.saturating_add(1);
    }

    /// The sprites, the clock's `frames` unless it is the stopwatch.
    pub fn quads(&self, frames: i32) -> Vec<data::sprite_sequence::Quad> {
        let ticks = self.fixed.unwrap_or(frames.max(0) as u32);
        mission_timer::quads_at(
            &self.sheet.sequence,
            self.side,
            ticks,
            self.age,
            self.whole as f32,
        )
    }

    pub fn y(&self) -> i32 {
        self.whole
    }
}

/// Shows or takes down a readout as `want` says. A new one is `fresh`:
/// `update` places it once the frame's other widgets have registered.
fn keep(
    shown: &mut Option<Readout>,
    want: Option<&boss::CountWidget>,
    fixed: Option<u32>,
    slots: &mut HudSlots,
) {
    match (shown.is_some(), want) {
        (false, Some(w)) => {
            *shown = Some(Readout::show(w.sheet.clone(), w.side, w.slot, fixed, slots));
        }
        (true, None) => {
            if let Some(r) = shown.take() {
                r.release(slots);
            }
        }
        _ => {}
    }
}

/// The timer's and the stopwatch's readouts are up while the mission has
/// their widget and it is shown and not taken down (4:49 / 4:45,
/// FUN_1403fa070 -> vtable +0x18). Called before the mission's gauges and
/// counts are made, so that they, like the readouts, register in the
/// list's order (FUN_1403fc080 shows the widgets in record order, which is
/// the slots' order): a widget's first y then already counts every lower
/// slot.
pub fn register(game: &Game, hud: &mut Hud) {
    let Hud {
        mission_timer,
        mission_watch,
        slots,
        ..
    } = hud;
    let (timer, watch) = enemy_script::fighters_teamwork()
        .lock()
        .map(|t| (t.timer, t.watch))
        .unwrap_or_default();
    let widget = |f: fn(&boss::CountWidget) -> bool| {
        game.mission
            .as_ref()
            .and_then(|m| m.count_widgets.iter().find(|w| f(w)))
    };
    let timer_widget = widget(|w| w.timer).filter(|_| timer.shown && !timer.disabled);
    let watch_widget = widget(|w| w.watch).filter(|_| watch.shown && !watch.disabled);
    keep(
        mission_watch,
        watch_widget,
        Some(watch.value.max(0) as u32),
        slots,
    );
    keep(mission_timer, timer_widget, None, slots);
}

/// After the gauges and counts: a readout shown this frame takes its
/// slot's stack as its y (FUN_140182b10), the others follow it a step
/// (FUN_14018d830).
pub fn update(game: &mut Game, hud: &mut Hud) {
    let Hud {
        mission_timer,
        mission_watch,
        slots,
        ..
    } = hud;
    let mut shown = Vec::new();
    for (kind, r) in [("timer", mission_timer), ("watch", mission_watch)] {
        let Some(r) = r.as_mut() else {
            continue;
        };
        if std::mem::take(&mut r.fresh) {
            r.whole = slots.stack(r.slot, r.side as usize);
            r.y = r.whole as f32;
            shown.push(
                serde_json::json!({"kind":kind,"slot":r.slot,"side":r.side as u8,
                "y":r.whole,"frames":r.fixed}),
            );
        } else {
            r.step(slots);
        }
    }
    for s in shown {
        let tick = game.tick;
        game.event(serde_json::json!({"event":"mission_readout","tick":tick,"readout":s}));
    }
}

/// [tour aid] `KH2RW_TOUR_RECORD=<index>:<state>:<value>`: the save's
/// minigame record `index` (save+0x3db4 + 8 n, the score natives' records)
/// is set as the mission loads, so a job's best time (state 4) can be seen
/// on its stopwatch without clearing the job first.
pub fn tour_record(game: &mut Game) {
    let Ok(v) = std::env::var("KH2RW_TOUR_RECORD") else {
        return;
    };
    let n: Vec<u32> = v.split(':').filter_map(|p| p.trim().parse().ok()).collect();
    if let [index, state, value] = n[..]
        && (index as usize) < save::state::MINIGAME_COUNT
    {
        let at = save::state::MINIGAMES + 8 * index as usize;
        game.save.base.set_u8(at, state as u8);
        game.save.base.set_u32(at + 4, value);
        let tick = game.tick;
        game.event(serde_json::json!({"event":"tour_record","tick":tick,
            "record":index,"state":state,"value":value}));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Synthetic: no sprites, every group `height` tall.
    fn sheet(height: i32) -> Arc<visual::hud::Sheet> {
        use data::sprite_sequence::{AnimationGroup, Sequence};
        let group = AnimationGroup {
            animations: 0..0,
            play_count: 0,
            loop_frames: [0, 0],
            light_position_x: 0,
            text_position_y: 0,
            text_scale: 0,
            ui_padding: height,
            text_position_x: 0,
        };
        Arc::new(visual::hud::Sheet {
            sequence: Sequence {
                sprites: Vec::new(),
                parts: Vec::new(),
                sprite_groups: Vec::new(),
                animations: Vec::new(),
                groups: vec![group; 4],
            },
            texture_rgba: Vec::new(),
            texture_size: [0, 0],
            texel_scale: 1,
        })
    }

    #[test]
    fn a_readout_stacks_below_the_lower_slots_and_frees_its_cell() {
        let mut slots = HudSlots::default();
        // A stopwatch at slot 3 on the left, then the timer at slot 4.
        let watch = Readout::show(sheet(40), 0, 3, Some(1234), &mut slots);
        let timer = Readout::show(sheet(40), 0, 4, None, &mut slots);
        assert_eq!((watch.y(), timer.y()), (0, 40));
        // A count at slot 5 on the right does not move them.
        slots.register(5, 1, 30);
        assert_eq!(slots.stack(4, 0), 40);
        // The stopwatch goes: the timer eases up to the top.
        watch.release(&mut slots);
        let mut timer = timer;
        for _ in 0..200 {
            timer.step(&slots);
        }
        assert_eq!(timer.y(), 0);
        timer.release(&mut slots);
        assert_eq!(slots.stack(18, 0), 0);
    }
}
