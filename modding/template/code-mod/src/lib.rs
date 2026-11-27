//! A code mod for Kingdom Hearts II Re:Written.
//!
//! Terms (docs/modding/MOD-TERMS.md): publish this mod's source under an
//! open-source license, and give it away free: never sold, never
//! paywalled. Post it anywhere. Never put another game's files in it.
//!
//! This one shows Sora's HP and the area's name while F7 is held, and logs
//! each area he enters. Change it into yours: docs/modding/tutorial.md.

use kh2mod::prelude::*;

struct MyMod {
    show: Binding,
}

impl Mod for MyMod {
    fn init() -> Result<Self, String> {
        // A key and a button for one action (needs "input").
        let show = Binding::new("Show info", Some(Key::F7), Some(Button::Select))
            .ok_or("no binding left")?;
        log::info("My code mod is ready: hold F7 (or Select).");
        Ok(MyMod { show })
    }

    fn tick(&mut self) {
        for e in events::all() {
            if let Event::AreaChanged { world, area } = e {
                kh2mod::info!("Entered world {world}, area {area}");
            }
        }
        if !Field::now().running() || !self.show.down() {
            return;
        }
        // Needs "player" and "hud".
        let text = format!("HP {} / {}", player::hp(), player::max_hp());
        hud::rect(40., 40., 260., 56., Color(0, 0, 0, 160));
        hud::text(56., 52., 28., Color::WHITE, &text);
    }
}

export_mod!(MyMod);
