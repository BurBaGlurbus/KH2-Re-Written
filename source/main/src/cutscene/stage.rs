//! The event records that run beside the timeline: balloon windows that
//! hold the clock (0x2D), the game speed (0x20), voice fade-outs (0x53),
//! pad rumble (0x35) and the pre-rendered movie (0x44) whose picture
//! replaces the scene and whose sound drives the event clock.
use super::{Audio, EVENT_FPS, Event, TICK_HZ, VOICE_KEY};
use bevy::{
    asset::RenderAssetUsages,
    input::gamepad::{Gamepad, GamepadButton, GamepadRumbleIntensity, GamepadRumbleRequest},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use visual::dialogue::TalkWindow;
use visual::overlay::Ui2dFrame;

/// Balloon text colour: WINDOW_BALLOON asks for `ftst` colour id 5 of the
/// world (FUN_1403bb270, [`Balloons::balloon_colour`]); this, Twilight
/// Town's and Hollow Bastion's (dark red-brown), only where the world's
/// table could not be read.
const BALLOON_COLOUR: u32 = 0x8005_0520;
/// Unattended runs read a balloon for this many ticks.
const AUTOPLAY_READ_TICKS: u32 = 60;

/// The open balloon windows (FUN_1402d0100's 32-slot table).
#[derive(Resource, Default)]
pub struct Balloons {
    pub sheet: Option<visual::hud::Sheet>,
    pub art: Option<usize>,
    /// The font image's `icon` plane and its sheet (code 0x09).
    pub icon_plane: Option<visual::hud::SystemFont>,
    pub icons: Option<usize>,
    /// WINDOW_TUTORIAL's text colour (`ftst` 6 of the world).
    pub tutorial_colour: u32,
    /// WINDOW_BALLOON's text colour (`ftst` 5 of the world).
    pub balloon_colour: Option<u32>,
    /// The event font as program 5 samples it (`event_font_rgba`), which
    /// the balloons draw with, as the field's talk window does.
    pub event_font: Option<usize>,
    /// ((put, message), window, ticks it has waited in state 2).
    pub windows: Vec<((i16, i16), TalkWindow, u32)>,
    /// Dialog records already carried out, by index.
    pub done: Vec<usize>,
}

/// A sound source drained by hand.
pub type Drain = Box<dyn FnMut(&mut [f32]) + Send + Sync>;

/// The movie of a movie event (op 0x44).
#[derive(Resource)]
pub struct MovieState {
    pub movie: Option<movie::Movie>,
    pub picture: Handle<Image>,
    pub sheet: Option<usize>,
    /// A picture has been shown (the screen is black until then).
    pub shown: bool,
    /// The sound when there is no output device: drained by the clock.
    pub drain: Option<Drain>,
    /// The title's attract demo: any button skips after frame 9
    /// (FUN_1402db0e0).
    pub demo: bool,
    /// The movie volume (config slider / 10).
    pub gain: f32,
}

/// The movie's sound at `gain`.
fn gained(movie: &movie::Movie, gain: f32) -> impl FnMut(&mut [f32]) + Send + Sync + 'static {
    let mut inner = movie.sound();
    move |out: &mut [f32]| {
        inner(out);
        for v in out.iter_mut() {
            *v *= gain;
        }
    }
}

impl MovieState {
    pub fn none() -> Self {
        Self {
            movie: None,
            picture: Handle::default(),
            sheet: None,
            shown: false,
            drain: None,
            demo: false,
            gain: 1.,
        }
    }
}

fn decide(keys: &ButtonInput<KeyCode>, pads: &Query<&Gamepad>) -> bool {
    keys.any_just_pressed([KeyCode::Enter, KeyCode::Space])
        || pads
            .iter()
            .any(|p| p.just_pressed(GamepadButton::South) || p.just_pressed(GamepadButton::East))
}

fn any_button(keys: &ButtonInput<KeyCode>, pads: &Query<&Gamepad>) -> bool {
    keys.get_pressed().next().is_some() || pads.iter().any(|p| p.get_pressed().next().is_some())
}

/// Starts the movie's sound (the mixer's stream, which also drives the
/// clock) and its picture.
pub fn setup_movie(
    event: Res<Event>,
    mut state: ResMut<MovieState>,
    audio: Res<Audio>,
    mut images: ResMut<Assets<Image>>,
    mut frame: ResMut<Ui2dFrame>,
) {
    // The movie's own voice at the movie volume slider (v / 10).
    state.gain = crate::pc_controls::movie_gain(event.autoplay.is_some());
    let Some(movie) = state.movie.as_ref() else {
        return;
    };
    let f = movie.format;
    let sound = gained(movie, state.gain);
    let image = Image::new(
        Extent3d {
            width: f.width,
            height: f.height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        vec![0; (f.width * f.height * 4) as usize],
        TextureFormat::Bgra8UnormSrgb,
        RenderAssetUsages::default(),
    );
    let handle = images.add(image);
    state.sheet = Some(frame.add_image(handle.clone(), [f.width, f.height], true));
    state.picture = handle;
    match audio.output.as_ref().and_then(|o| o.mixer.lock().ok()) {
        Some(mut mixer) => mixer.set_stream(Some(Box::new(sound))),
        None => state.drain = Some(Box::new(sound)),
    }
}

/// The newest decoded picture into the movie image.
pub fn movie_picture(mut state: ResMut<MovieState>, mut images: ResMut<Assets<Image>>) {
    let Some(picture) = state.movie.as_ref().and_then(|m| m.picture()) else {
        return;
    };
    if let Some(mut image) = images.get_mut(&state.picture) {
        image.data = Some(picture.bgra);
        state.shown = true;
    }
}

/// The movie's picture over the whole window (no bars: the exe draws it
/// at 570 x 348 of the 640 x 416 layout [O FUN_140122890]; here it fills
/// the window at the owner's request).
pub fn compose_movie(state: &MovieState, frame: &mut Ui2dFrame) -> bool {
    let (Some(movie), Some(sheet)) = (state.movie.as_ref(), state.sheet) else {
        return false;
    };
    let f = movie.format;
    let half = visual::overlay::WIDE_WIDTH / 2.;
    let (l, r) = (256. - half, 256. + half);
    let colour = if state.shown { 1. } else { 0. };
    // Kept 16:9 (black at the sides of an ultrawide window).
    frame.push_fitted(
        sheet,
        vec![data::sprite_sequence::Quad {
            corners: [
                [l, 0.],
                [r, 0.],
                [l, visual::overlay::HEIGHT],
                [r, visual::overlay::HEIGHT],
            ],
            uv: [0, 0, f.width as i32, f.height as i32],
            colors: [[colour, colour, colour, 1.]; 4],
            blend: 0,
        }],
    );
    true
}

/// One clock tick of a movie event: the event frame is the movie's
/// (FUN_1402cf980 reads FUN_140528090(7)), and the event ends with it.
/// Returns true when this tick was a movie tick.
pub fn movie_tick(
    event: &mut Event,
    state: &mut MovieState,
    keys: &ButtonInput<KeyCode>,
    pads: &Query<&Gamepad>,
) -> bool {
    let Some(movie) = state.movie.as_ref() else {
        return false;
    };
    if let Some(drain) = state.drain.as_mut() {
        let mut buffer = [0f32; 2 * 800];
        drain(&mut buffer);
    }
    event.tick += 1;
    event.frame = (movie.clock() * movie.format.fps) as f32;
    if state.demo && event.frame > 9. && any_button(keys, pads) {
        event.skipped = true;
        event.finished = true;
    }
    if movie.finished() {
        if let Some(e) = movie.error() {
            eprintln!("Movie stopped: {e}");
        }
        event.finished = true;
    }
    if event.finished {
        let tick = event.tick;
        let frame = event.frame;
        event
            .log
            .push(serde_json::json!({"event":"movie_end","tick":tick,"frame":frame}));
    }
    true
}

/// Holds or releases the movie with the pause menu (the exe pauses it with
/// movie command 3 and resumes it with 4, FUN_1405375d0): without its
/// sound the clock stands and the decoder waits.
pub fn hold_movie(state: &MovieState, audio: &Audio, held: bool) {
    let (Some(movie), Some(mut mixer)) = (
        state.movie.as_ref(),
        audio.output.as_ref().and_then(|o| o.mixer.lock().ok()),
    ) else {
        return;
    };
    mixer.set_stream(if held {
        None
    } else {
        Some(Box::new(gained(movie, state.gain)))
    });
}

/// Stops the movie's sound and decoder.
pub fn end_movie(state: &mut MovieState, audio: &Audio) {
    if state.movie.take().is_some()
        && let Some(mut mixer) = audio.output.as_ref().and_then(|o| o.mixer.lock().ok())
    {
        mixer.set_stream(None);
    }
}

/// The balloon windows' records up to this frame, then their steps. True
/// while a wait (mode 2) holds the clock (FUN_1402d0100: `DAT_140b655f9`).
pub fn balloons(
    event: &mut Event,
    balloons: &mut Balloons,
    messages: &std::collections::HashMap<u16, Vec<u8>>,
    widths: &[u8],
    advance: bool,
    audio: &mut Audio,
) -> bool {
    let frame = event.frame;
    let Balloons {
        sheet,
        windows,
        done,
        tutorial_colour,
        balloon_colour,
        event_font,
        ..
    } = balloons;
    for (i, d) in event.timeline.screen.dialogs.iter().enumerate() {
        if d.frame as f32 > frame || done.contains(&i) || d.mode == 2 {
            continue;
        }
        done.push(i);
        let key = (d.put, d.message);
        match d.mode {
            0 => {
                // Kind 0 YS::WINDOW_BALLOON (FUN_1403bb270), kind 1
                // YS::WINDOW_TUTORIAL (FUN_1403bb790: type 4, 432 wide, top
                // at 52, `ftst` 6, the picture code; it waits in state 3).
                if let (Some(sheet), Some(text)) =
                    (sheet.as_ref(), messages.get(&(d.message as u16)))
                {
                    let window = match d.kind {
                        0 => {
                            let w = TalkWindow::balloon(
                                &sheet.sequence,
                                text.clone(),
                                balloon_colour.unwrap_or(BALLOON_COLOUR),
                                widths,
                            );
                            if event_font.is_some() {
                                w.with_event_font()
                            } else {
                                w
                            }
                        }
                        1 => TalkWindow::tutorial(
                            &sheet.sequence,
                            text.clone(),
                            *tutorial_colour,
                            widths,
                            false,
                        ),
                        _ => continue,
                    };
                    event.log.push(serde_json::json!({"event":"dialog_open",
                        "frame":frame,"kind":d.kind,"message":d.message}));
                    windows.push((key, window, 0));
                }
            }
            // FUN_1402d0100 mode 1: the window's slot 7 (FUN_1403bc170).
            1 => {
                for (k, w, _) in windows.iter_mut() {
                    if *k == key {
                        w.dismiss();
                    }
                }
            }
            _ => {}
        }
    }
    let autoplay = event.autoplay.is_some();
    let mut sounds = Vec::new();
    for (_, w, waited) in windows.iter_mut() {
        if w.state == 2 {
            *waited += 1;
        }
        let read = advance || (autoplay && *waited >= AUTOPLAY_READ_TICKS);
        if read {
            *waited = 0;
        }
        sounds.extend(w.step(read));
    }
    windows.retain(|(_, w, _)| !w.deleted());
    for id in sounds {
        if let Ok(Some(request)) = audio.banks.request(id)
            && let Some(out) = audio.output.as_ref()
            && let Ok(mut mixer) = out.mixer.lock()
        {
            for clip in request.layers {
                mixer.play(clip, super::MENU_KEY, request.volume, 1.);
            }
        }
    }
    // A wait holds until its window reaches state 3 (the last page read).
    let Some(i) = event.timeline.screen.wait_at(frame, done) else {
        return false;
    };
    let d = event.timeline.screen.dialogs[i];
    let read = windows
        .iter()
        .find(|(k, ..)| *k == (d.put, d.message))
        .is_none_or(|(_, w, _)| w.state >= 3);
    if read {
        done.push(i);
        return false;
    }
    true
}

/// This tick's advance of the event clock: two ticks per event frame,
/// scaled by the game speed (0x20 → DAT_140717424 scales the update step).
pub fn step(event: &Event) -> f32 {
    EVENT_FPS / TICK_HZ as f32 * event.timeline.screen.speed(event.frame)
}

/// Voice fade-outs (0x53, FUN_1402d8210) that fall in (before, now].
pub fn voice_fades(event: &Event, audio: &Audio, before: f32, now: f32) {
    for &(at, time) in &event.timeline.screen.voice_fades {
        if (at as f32) > before
            && at as f32 <= now
            && let Some(mut mixer) = audio.output.as_ref().and_then(|o| o.mixer.lock().ok())
        {
            mixer.fade(
                VOICE_KEY,
                0.,
                time.max(1) as f32 / EVENT_FPS,
                audio::FadeEnd::Stop,
            );
        }
    }
}

/// The pad's motors from the event's rumble (0x35), one tick's worth
/// (FUN_14019bbe0 sends them each update).
pub fn rumble(
    event: Res<Event>,
    pads: Query<(Entity, &Gamepad), Without<crate::touch_controls::VirtualPad>>,
    mut requests: MessageWriter<GamepadRumbleRequest>,
) {
    if event.timeline.screen.rumbles.is_empty() {
        return;
    }
    let motors = event.timeline.screen.rumble(event.frame);
    let (strong_motor, weak_motor) = player::vibration::motors(motors);
    for (gamepad, _) in &pads {
        requests.write(if strong_motor == 0. && weak_motor == 0. {
            GamepadRumbleRequest::Stop { gamepad }
        } else {
            GamepadRumbleRequest::Add {
                gamepad,
                duration: std::time::Duration::from_secs_f32(1. / 60.),
                intensity: GamepadRumbleIntensity {
                    strong_motor,
                    weak_motor,
                },
            }
        });
    }
}

/// Whether the decide button went down this tick (the talk window's
/// trigger & 0x40c).
pub fn advance(keys: &ButtonInput<KeyCode>, pads: &Query<&Gamepad>) -> bool {
    decide(keys, pads)
}

/// The balloon windows' draws.
pub fn compose_balloons(balloons: &Balloons, font_sheet: usize, frame: &mut Ui2dFrame) {
    let Some(art) = balloons.art else {
        return;
    };
    for (_, w, _) in &balloons.windows {
        let font_sheet = match balloons.event_font {
            Some(sheet) if w.event_font() => sheet,
            _ => font_sheet,
        };
        for draw in w.draw_with_icons(art, font_sheet, balloons.icons) {
            if let visual::gauge::Draw::Quads { quads, sheet, .. } = draw {
                frame.draws.push((sheet, quads));
            }
        }
    }
}
