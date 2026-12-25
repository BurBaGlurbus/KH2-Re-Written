//! A code mod's own text box (`text_capture`, host API 1.22): while a mod
//! takes text, the keyboard and the pads' buttons are the mods' alone. A
//! letter typed opens no menu, moves nobody and reads no mods folder again
//! (M, N, Shift+R), and the buttons that pick letters on a pad work neither
//! the command menu nor the lock-on. [rewrite design: the original has no
//! text box in the field]
use bevy::input::ButtonState;
use bevy::input::gamepad::GamepadInput;
use bevy::input::keyboard::{KeyboardFocusLost, KeyboardInput};
use bevy::prelude::*;

/// The keyboard and the pads as the mods read them while one of them takes
/// text. What is still down when the box closes stays hidden from the game
/// until it is let go: the Enter (which the system repeats) or the South
/// that sent the text would be an attack.
#[derive(Resource, Default)]
pub struct TextBox {
    taken: bool,
    /// The keys down, followed here: the game's own hold none meanwhile.
    keys: ButtonInput<KeyCode>,
    late_keys: Vec<KeyCode>,
    /// The pads the game sees less of this frame, as the engine left them.
    pads: Vec<(Entity, Gamepad)>,
    late_buttons: Vec<(Entity, GamepadButton)>,
}

/// How far a trigger is down to count as held (the game's own readers take
/// it from half way).
const HELD: f32 = 0.4;

impl TextBox {
    /// The keyboard for the mods, while the game reads nothing of it.
    pub fn keyboard(&self) -> Option<&ButtonInput<KeyCode>> {
        self.taken.then_some(&self.keys)
    }

    /// The same of a pad.
    pub fn pad(&self, pad: Entity) -> Option<&Gamepad> {
        self.pads.iter().find(|(e, _)| *e == pad).map(|(_, p)| p)
    }

    /// One frame of the keyboard: `game` as the engine left it, with `events`
    /// (each key and whether it went down) in it already. `lost`: the window
    /// lost the keyboard, so every key counts as let go.
    fn step_keys(
        &mut self,
        was: bool,
        game: &mut ButtonInput<KeyCode>,
        events: impl Iterator<Item = (KeyCode, bool)>,
        lost: bool,
    ) {
        self.keys.clear();
        for (key, down) in events {
            if down {
                self.keys.press(key);
            } else {
                self.keys.release(key);
                self.late_keys.retain(|&k| k != key);
            }
        }
        if lost {
            self.keys.release_all();
            self.late_keys.clear();
        }
        if self.taken && !was {
            self.keys = game.clone();
        }
        if was && !self.taken {
            self.late_keys = self.keys.get_pressed().copied().collect();
        }
        if self.taken {
            self.late_keys.clear();
            game.reset_all();
        }
        for &key in &self.late_keys {
            game.reset(key);
        }
    }

    /// One frame of a pad, as the engine left it: its buttons are hidden from
    /// the game, all of them or those still held over the close.
    fn step_pad(&mut self, was: bool, entity: Entity, pad: &mut Gamepad) {
        let held = |b| pad.pressed(b) || pad.get(b).is_some_and(|v| v > HELD);
        let late = &self.late_buttons;
        let hidden: Vec<GamepadButton> = pad
            .get_analog_axes()
            .filter_map(|&input| match input {
                GamepadInput::Button(b) => Some(b),
                GamepadInput::Axis(_) => None,
            })
            .filter(|&b| self.taken || held(b) && (was || late.contains(&(entity, b))))
            .collect();
        self.late_buttons.retain(|(e, _)| *e != entity);
        if hidden.is_empty() {
            return;
        }
        self.pads.push((entity, copied(pad)));
        for &b in &hidden {
            pad.digital_mut().reset(b);
            pad.analog_mut().set(b, 0.);
        }
        if !self.taken {
            let hidden = hidden.into_iter().map(|b| (entity, b));
            self.late_buttons.extend(hidden);
        }
    }
}

/// `pad`'s buttons and sticks. (The engine's own has no `Clone`.)
fn copied(pad: &Gamepad) -> Gamepad {
    let mut out = Gamepad::default();
    put_back(&mut out, pad);
    out
}

fn put_back(pad: &mut Gamepad, from: &Gamepad) {
    *pad.digital_mut() = from.digital().clone();
    for (&input, value) in from.analog().all_axes_and_values() {
        pad.analog_mut().set(input, value);
    }
}

/// Right after the engine's own reading of the devices, each frame.
pub fn take(
    mut text: ResMut<TextBox>,
    mut game: ResMut<ButtonInput<KeyCode>>,
    mut pads: Query<(Entity, &mut Gamepad)>,
    mut events: MessageReader<KeyboardInput>,
    mut lost: MessageReader<KeyboardFocusLost>,
) {
    let taken = super::code::takes_text();
    let t = &mut *text;
    let was = std::mem::replace(&mut t.taken, taken);
    if !taken && !was && t.late_keys.is_empty() && t.late_buttons.is_empty() {
        events.clear();
        lost.clear();
        return;
    }
    let events = events
        .read()
        .map(|e| (e.key_code, e.state == ButtonState::Pressed));
    t.step_keys(was, &mut game, events, lost.read().count() > 0);
    t.late_buttons.retain(|(e, _)| pads.contains(*e));
    for (entity, mut pad) in &mut pads {
        t.step_pad(was, entity, &mut pad);
    }
}

/// At the start of the next frame, before the engine reads the pads: it goes
/// on from what it left (a pad tells only what changed).
pub fn give_back(mut text: ResMut<TextBox>, mut pads: Query<&mut Gamepad>) {
    if text.pads.is_empty() {
        return;
    }
    for (entity, real) in text.pads.drain(..) {
        if let Ok(mut pad) = pads.get_mut(entity) {
            put_back(&mut pad, &real);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use KeyCode::{Enter, KeyM, KeyT, KeyW};

    /// One frame as the engine runs it, then the mods' keyboard.
    fn frame(
        t: &mut TextBox,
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
        let was = std::mem::replace(&mut t.taken, taken);
        t.step_keys(was, game, events.iter().copied(), false);
    }

    #[test]
    fn what_a_text_box_takes_never_reaches_the_game() {
        let (mut t, mut game) = (TextBox::default(), ButtonInput::default());
        frame(&mut t, &mut game, false, &[(KeyT, true), (KeyW, true)]);
        assert!(game.just_pressed(KeyT) && t.keyboard().is_none());
        // The box opens with two keys down: the mods still see them.
        frame(&mut t, &mut game, true, &[]);
        assert!(game.get_pressed().next().is_none());
        let mods = t.keyboard().expect("taken");
        assert!(mods.pressed(KeyT) && mods.pressed(KeyW));
        frame(&mut t, &mut game, true, &[(KeyM, true), (KeyT, false)]);
        assert!(!game.pressed(KeyM) && !game.just_pressed(KeyM));
        let mods = t.keyboard().expect("taken");
        assert!(mods.pressed(KeyM) && !mods.pressed(KeyT));
        frame(&mut t, &mut game, true, &[(KeyM, false), (Enter, true)]);
        // The box closes under a held Enter: its repeats are not presses.
        frame(&mut t, &mut game, false, &[(Enter, true)]);
        assert!(t.keyboard().is_none() && !game.just_pressed(Enter));
        frame(&mut t, &mut game, false, &[(Enter, true), (KeyM, true)]);
        assert!(!game.pressed(Enter) && game.just_pressed(KeyM));
        // Let go and pressed again, it is the game's.
        frame(&mut t, &mut game, false, &[(Enter, false), (Enter, true)]);
        assert!(game.just_pressed(Enter));
    }

    /// The same of a pad's buttons, through the engine's own frames; its
    /// sticks stay the game's.
    #[test]
    fn a_pad_s_buttons_are_the_box_s_and_come_back() {
        use GamepadButton::{LeftTrigger2, South, West};
        let mut world = World::new();
        let e = world.spawn(Gamepad::default()).id();
        world.init_resource::<TextBox>();
        let mut frame = |taken: bool,
                         events: &[(GamepadButton, f32)],
                         see: &dyn Fn(&Gamepad, Option<&Gamepad>)| {
            world.run_system_cached(give_back).expect("given back");
            world.resource_scope(|world, mut t: Mut<TextBox>| {
                let mut pads = world.query::<&mut Gamepad>();
                let mut pad = pads.get_mut(world, e).expect("the pad");
                pad.digital_mut().clear();
                pad.analog_mut().set(GamepadAxis::LeftStickX, 0.7);
                for &(b, v) in events {
                    pad.analog_mut().set(b, v);
                    if v > 0.75 {
                        pad.digital_mut().press(b);
                    } else {
                        pad.digital_mut().release(b);
                    }
                }
                let was = std::mem::replace(&mut t.taken, taken);
                t.step_pad(was, e, &mut pad);
                assert_eq!(pad.left_stick().x, 0.7);
                see(&pad, t.pad(e));
            });
        };
        frame(false, &[(West, 1.)], &|game, mods| {
            assert!(game.just_pressed(West) && mods.is_none());
        });
        // (The trigger is past half way, not yet a press of the engine's.)
        frame(true, &[(South, 1.), (LeftTrigger2, 0.6)], &|game, mods| {
            assert!(game.get_pressed().next().is_none());
            assert_eq!(game.get(LeftTrigger2), Some(0.));
            let mods = mods.expect("taken");
            assert!(mods.just_pressed(South) && mods.pressed(West));
            assert_eq!(mods.get(LeftTrigger2), Some(0.6));
        });
        frame(true, &[(West, 0.)], &|_, mods| {
            let mods = mods.expect("taken");
            assert!(mods.pressed(South) && !mods.just_pressed(South));
            assert!(!mods.pressed(West));
        });
        // The box closes under the held button: the game sees it only once
        // it is pressed anew, and any other at once.
        frame(false, &[], &|game, mods| {
            assert!(!game.pressed(South) && game.get(South) == Some(0.));
            assert!(mods.is_some_and(|m| m.pressed(South)));
        });
        frame(false, &[(West, 1.)], &|game, _| {
            assert!(!game.pressed(South) && game.just_pressed(West));
        });
        frame(false, &[(South, 0.), (LeftTrigger2, 0.)], &|game, mods| {
            assert!(!game.pressed(South) && game.pressed(West) && mods.is_none());
        });
        frame(false, &[(South, 1.)], &|game, _| {
            assert!(game.just_pressed(South));
        });
    }
}
