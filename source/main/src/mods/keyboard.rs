//! A code mod's own text box (`text_capture`, host API 1.22): while a mod
//! takes text the keyboard is the mods' alone, so a letter typed opens no
//! menu, moves nobody and reads no mods folder again (M, N, Shift+R).
//! [rewrite design: the original has no text box in the field]
use bevy::input::ButtonState;
use bevy::input::keyboard::{KeyboardFocusLost, KeyboardInput};
use bevy::prelude::*;

/// The keyboard as the mods read it while one of them takes text.
#[derive(Resource, Default)]
pub struct Keyboard {
    /// The keys down, followed here: the game's own hold none meanwhile.
    keys: ButtonInput<KeyCode>,
    taken: bool,
    /// Keys still down when the box closed. The game does not see them
    /// until they are let go: the system's key repeat would press the Enter
    /// that sent the text as Attack.
    late: Vec<KeyCode>,
}

impl Keyboard {
    /// What the mods read, while the game reads nothing.
    pub fn for_mods(&self) -> Option<&ButtonInput<KeyCode>> {
        self.taken.then_some(&self.keys)
    }

    /// One frame: `game` as the engine left it, with `events` (each key and
    /// whether it went down) in it already. `lost`: the window lost the
    /// keyboard, so every key counts as let go.
    fn step(
        &mut self,
        taken: bool,
        game: &mut ButtonInput<KeyCode>,
        events: impl Iterator<Item = (KeyCode, bool)>,
        lost: bool,
    ) {
        let was = std::mem::replace(&mut self.taken, taken);
        self.keys.clear();
        for (key, down) in events {
            if down {
                self.keys.press(key);
            } else {
                self.keys.release(key);
                self.late.retain(|&k| k != key);
            }
        }
        if lost {
            self.keys.release_all();
            self.late.clear();
        }
        if taken && !was {
            self.keys = game.clone();
        }
        if was && !taken {
            self.late = self.keys.get_pressed().copied().collect();
        }
        if taken {
            self.late.clear();
            game.reset_all();
        }
        for &key in &self.late {
            game.reset(key);
        }
    }
}

/// Right after the engine's own reading of the keyboard, each frame.
pub fn take(
    mut keyboard: ResMut<Keyboard>,
    mut game: ResMut<ButtonInput<KeyCode>>,
    mut events: MessageReader<KeyboardInput>,
    mut lost: MessageReader<KeyboardFocusLost>,
) {
    let taken = super::code::takes_text();
    let k = &mut *keyboard;
    if !taken && !k.taken && k.late.is_empty() {
        events.clear();
        lost.clear();
        return;
    }
    let events = events
        .read()
        .map(|e| (e.key_code, e.state == ButtonState::Pressed));
    k.step(taken, &mut game, events, lost.read().count() > 0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use KeyCode::{Enter, KeyM, KeyT, KeyW};

    /// One frame as the engine runs it, then the mods' keyboard.
    fn frame(
        k: &mut Keyboard,
        game: &mut ButtonInput<KeyCode>,
        taken: bool,
        events: &[(KeyCode, bool)],
    ) {
        game.clear();
        for &(key, down) in events {
            if down {
                game.press(key);
            } else {
                game.release(key);
            }
        }
        k.step(taken, game, events.iter().copied(), false);
    }

    #[test]
    fn what_a_text_box_takes_never_reaches_the_game() {
        let (mut k, mut game) = (Keyboard::default(), ButtonInput::default());
        frame(&mut k, &mut game, false, &[(KeyT, true), (KeyW, true)]);
        assert!(game.just_pressed(KeyT) && k.for_mods().is_none());
        // The box opens with two keys down: the mods still see them.
        frame(&mut k, &mut game, true, &[]);
        assert!(game.get_pressed().next().is_none());
        let mods = k.for_mods().expect("taken");
        assert!(mods.pressed(KeyT) && mods.pressed(KeyW));
        frame(&mut k, &mut game, true, &[(KeyM, true), (KeyT, false)]);
        assert!(!game.pressed(KeyM) && !game.just_pressed(KeyM));
        let mods = k.for_mods().expect("taken");
        assert!(mods.pressed(KeyM) && !mods.pressed(KeyT));
        frame(&mut k, &mut game, true, &[(KeyM, false), (Enter, true)]);
        // The box closes under a held Enter: its repeats are not presses.
        frame(&mut k, &mut game, false, &[(Enter, true)]);
        assert!(k.for_mods().is_none() && !game.just_pressed(Enter));
        frame(&mut k, &mut game, false, &[(Enter, true), (KeyM, true)]);
        assert!(!game.pressed(Enter) && game.just_pressed(KeyM));
        // Let go and pressed again, it is the game's.
        frame(&mut k, &mut game, false, &[(Enter, false), (Enter, true)]);
        assert!(game.just_pressed(Enter));
    }
}
