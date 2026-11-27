//! HUD counter: counts the enemies defeated and the hits landed this
//! session, in a small box at the top right. F6 hides and shows it.
//!
//! Example code mod for Kingdom Hearts II Re:Written (Apache-2.0). Terms for every
//! code mod: docs/modding/MOD-TERMS.md (open source, always free).

use kh2mod::prelude::*;

struct Counter {
    toggle: Binding,
    shown: bool,
    defeated: u32,
    hits: u32,
    damage: i64,
    /// Ticks left of the box's flash after a defeat.
    flash: u32,
}

impl Mod for Counter {
    fn init() -> Result<Self, String> {
        let toggle = Binding::new("Show or hide the counter", Some(Key::F6), None)
            .ok_or("no binding left")?;
        Ok(Counter {
            toggle,
            shown: true,
            defeated: 0,
            hits: 0,
            damage: 0,
            flash: 0,
        })
    }

    fn tick(&mut self) {
        for e in events::all() {
            match e {
                Event::EnemyDefeated { .. } => {
                    self.defeated += 1;
                    self.flash = 20;
                }
                Event::HitDealt { damage, .. } => {
                    self.hits += 1;
                    self.damage += damage as i64;
                }
                _ => {}
            }
        }
        if self.toggle.pressed() {
            self.shown = !self.shown;
        }
        self.flash = self.flash.saturating_sub(1);
        if !self.shown || Field::now().menu() {
            return;
        }
        let [_, top, right, _] = hud::canvas();
        let (w, h) = (250., 92.);
        let (x, y) = (right - w - 24., top + 24.);
        let glow = (self.flash * 6) as u8;
        hud::rect(x, y, w, h, Color(glow / 2, glow / 3, 0, 170));
        hud::rect(x, y, w, 3., Color::rgb(255, 210, 90));
        hud::text(
            x + 14.,
            y + 12.,
            26.,
            Color::WHITE,
            &format!("Defeated  {}", self.defeated),
        );
        hud::text(
            x + 14.,
            y + 50.,
            22.,
            Color::rgb(200, 200, 200),
            &format!("Hits {}   Damage {}", self.hits, self.damage),
        );
    }
}

export_mod!(Counter);
