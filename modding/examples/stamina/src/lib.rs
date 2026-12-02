//! Stamina: each attack costs stamina, which comes back while Sora does not
//! attack. At zero he cannot attack until it has refilled a little. A bar
//! under the HP gauge shows it.
//!
//! Example code mod for Kingdom Hearts II Re:Written (Apache-2.0). Terms for every
//! code mod: docs/modding/MOD-TERMS.md (open source, always free).

use kh2mod::control;
use kh2mod::prelude::*;

const MAX: f32 = 100.;
/// Per attack started (a combo's every swing is a new attack).
const COST: f32 = 22.;
/// Per tick once Sora has not attacked for `WAIT` ticks.
const REFILL: f32 = 0.6;
const WAIT: u32 = 30;
/// Attacking is allowed again from this much.
const RESUME: f32 = 30.;

struct Stamina {
    value: f32,
    last: player::Action,
    idle: u32,
    tired: bool,
}

impl Mod for Stamina {
    fn init() -> Result<Self, String> {
        Ok(Stamina {
            value: MAX,
            last: player::Action::Idle,
            idle: 0,
            tired: false,
        })
    }

    fn tick(&mut self) {
        if !Field::now().running() {
            return;
        }
        let action = player::action();
        // A new attack: the action became an attack, or another record.
        if action.is_attack() && action != self.last {
            self.value = (self.value - COST).max(0.);
            self.idle = 0;
        } else if !action.is_attack() {
            self.idle += 1;
            if self.idle > WAIT {
                self.value = (self.value + REFILL).min(MAX);
            }
        }
        self.last = action;
        if self.value <= 0. {
            self.tired = true;
        } else if self.value >= RESUME {
            self.tired = false;
        }
        // Too tired: the Attack button does nothing (needs "control").
        control::block(if self.tired || self.value < COST {
            control::ATTACK
        } else {
            0
        });
        self.draw();
    }
}

impl Stamina {
    fn draw(&self) {
        // Bottom centre, clear of the game's gauges and command menu.
        let [_, _, _, bottom] = hud::canvas();
        let (w, h) = (260., 14.);
        let (x, y) = (640. - w / 2., bottom - 30.);
        hud::rect(x - 3., y - 3., w + 6., h + 6., Color(0, 0, 0, 170));
        let fill = w * self.value / MAX;
        let color = if self.tired {
            Color::rgb(200, 60, 50)
        } else {
            Color::rgb(90, 200, 110)
        };
        hud::rect(x, y, fill, h, color);
        hud::text_with(
            640.,
            y - 30.,
            20.,
            Color::WHITE,
            0.5,
            hud::Face::Bold,
            "STAMINA",
        );
    }
}

export_mod!(Stamina);
