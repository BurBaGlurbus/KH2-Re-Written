//! API tour: calls every function host API 1.13, 1.14 and 1.15 added and
//! listens for every event that came with them, and says what each gave,
//! one line a function, on the
//! HUD and in the game's log (`tour: <function>: PASS | FAIL | SEEN | WAIT`).
//! It is a check of the game, for mod makers and for the game's own tests.
//!
//! What it changes while it runs: one enemy's HP (down by one) and place
//! (a little to the side), one enemy brought in and taken out again, the
//! Drive gauge (one part of a bar more), and its own setting; for a few
//! seconds the field's music is held and the tour's own plays. With 1.15
//! it opens two talk windows, puts a line on the information bar and one
//! among the "Obtained" lines, places a Triangle prompt beside Sora and
//! strikes him once as an enemy would; the bytes it keeps with the save
//! are put back as they were. With its setting "Cutscene" above 0 it
//! plays that event of the room once. F8 hides it.
//!
//! Its picture, sounds, text, model and font are its own, in `assets/`,
//! made by `make_assets.py`.
//!
//! Example code mod for Kingdom Hearts II Re:Written (Apache-2.0). Terms for every
//! code mod: docs/modding/MOD-TERMS.md (open source, always free).

use kh2mod::hud::{Button, Face, Font, PadKind, Texture};
use kh2mod::prelude::*;
use kh2mod::save::Magic;
use kh2mod::sound::{Follow, Sound, music};
use kh2mod::world::PrizeKind;

/// One of the game's music tracks (`bgm/music<NNN>`), for `music_play_game`.
const GAME_TRACK: u32 = 52;
/// One of the game's models, for `model_texture`: Twilight Town's
/// skateboard.
const GAME_MODEL: &str = "F_TT010";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Verdict {
    /// Not called yet, or its answer is still awaited.
    Wait,
    /// Called, and nothing says whether the answer is right (a pad that
    /// may not be there, an event that came).
    Seen,
    Pass,
    Fail,
}

struct Line {
    name: &'static str,
    verdict: Verdict,
    text: String,
}

/// A change asked for, looked at again a few ticks later.
enum Later {
    EnemyHp {
        id: u32,
        want: i32,
    },
    EnemyAt {
        id: u32,
        want: Vec3,
    },
    Brought {
        since: u64,
    },
    Gone {
        id: u32,
    },
    Setting {
        want: i32,
        back: i32,
    },
    Drive {
        want: (u8, u8),
    },
    Magic {
        want: u8,
        back: u8,
    },
    MemberHp {
        character: u8,
        want: i32,
    },
    Prizes {
        before: usize,
    },
    Stop {
        voice: kh2mod::sound::Voice,
    },
    /// Host API 1.15: the tour closes its own talk window.
    CloseTalk,
}

struct Tour {
    toggle: Binding,
    shown: bool,
    lines: Vec<Line>,
    ring: Option<(Texture, [u32; 2])>,
    beep: Option<Sound>,
    hum: Option<Sound>,
    font: Option<Font>,
    gem: Option<model::Asset>,
    /// Ticks the field has run.
    field: u64,
    later: Vec<(u64, Later)>,
    enemy_done: bool,
    spawn_asked: bool,
    typed: String,
    summary_at: u64,
    /// Host API 1.15: the talk windows, the bar's line and the cutscene
    /// asked for, by the numbers the game gave them.
    choice: Option<u32>,
    window: Option<u32>,
    line: Option<u32>,
    refused: [Option<u32>; 2],
    scene: Option<u32>,
    scene_asked: bool,
    /// Sora was struck by the tour's own enemy-side sphere.
    struck: bool,
    /// The tour's prompt stands (until it is taken, or the tour is over).
    prompt: bool,
}

/// The tour's prompt's key and its enemy-side sphere's.
const PROMPT: u32 = 7;
const CLAW: u32 = 9;

const NAMES: &[&str] = &[
    "api_minor",
    "game_version",
    "asset_count",
    "asset_name",
    "asset_size",
    "asset_read",
    "asset path checks",
    "texture_asset",
    "texture_load",
    "sound_asset",
    "hud_text_size",
    "pad_count",
    "pad_state",
    "pad_rumble",
    "text_typed",
    "field_state bit 4",
    "player_stats",
    "equipment",
    "lock_target",
    "sound_play_at",
    "effect_play",
    "settings_value",
    "settings_set",
    "enemy_state",
    "enemy_set_hp",
    "enemy_move",
    "enemy_remove (area's own)",
    "enemy_remove (brought)",
    "drive_gauge_fill",
    "event 15 scene",
    "event 16 drive form",
    "event 17 level up",
    "event 18 lock-on",
    "event 19 magic cast",
    "event 20 item used",
    "event 21 chest opened",
    "event 22 reaction used",
    "font_asset",
    "hud_text_font_size",
    "model_asset",
    "model_asset_bounds",
    "model_asset_show",
    "model_asset_texture",
    "model_texture",
    "music_play",
    "music_pause",
    "music_play_game",
    "music_stop",
    "game_music_hold",
    "hud_game_text",
    "hud_game_text_size",
    "hud_icon",
    "hud_pad_icon",
    "item_icon",
    "hud_clip",
    "magic_level",
    "magic_level_set",
    "form_state",
    "summon_state",
    "party_stats",
    "party_set_hp",
    "npcs",
    "chests",
    "prize_drop",
    "sound_follow",
    "sound_move",
    "touches",
    "players_version",
    "event 23 save made",
    "event 24 talk started",
    "event 25 menu",
    "save_data_size",
    "save_data_write",
    "save_data_read",
    "info_show",
    "info_show (obtained)",
    "prompt_set",
    "prompt_clear",
    "talk_choice",
    "talk_show",
    "talk_close",
    "enemy_attack_sphere",
    "cutscene_play",
    "cutscene_play_made",
    "event 26 talk closed",
    "event 27 info closed",
    "event 28 prompt taken",
    "event 29 save loaded",
    "event 30 new game",
    "event 31 cutscene",
];

impl Tour {
    fn note(&mut self, name: &'static str, verdict: Verdict, text: String) {
        let Some(line) = self.lines.iter_mut().find(|l| l.name == name) else {
            log::warn(&format!("tour: no line named {name}"));
            return;
        };
        // A failure stays; a pass is not taken back by a later "seen".
        if line.verdict == Verdict::Fail || (line.verdict == verdict && line.text == text) {
            return;
        }
        if line.verdict == Verdict::Pass && verdict != Verdict::Fail {
            return;
        }
        line.verdict = verdict;
        line.text = text;
        let word = match verdict {
            Verdict::Wait => "WAIT",
            Verdict::Seen => "SEEN",
            Verdict::Pass => "PASS",
            Verdict::Fail => "FAIL",
        };
        log::info(&format!("tour: {name}: {word} {}", line.text));
    }

    fn judge(&mut self, name: &'static str, ok: bool, text: String) {
        self.note(name, if ok { Verdict::Pass } else { Verdict::Fail }, text);
    }

    fn waiting(&self, name: &str) -> bool {
        self.lines
            .iter()
            .any(|l| l.name == name && l.verdict == Verdict::Wait)
    }

    /// What needs no field: versions, the mod's own files, text sizes.
    fn at_start(&mut self) {
        let minor = kh2mod::api_minor();
        self.judge("api_minor", minor >= 13, format!("{minor}"));
        let version = kh2mod::game_version();
        self.judge("game_version", version != (0, 0, 0), format!("{version:?}"));

        let count = assets::count();
        self.judge("asset_count", count == 6, format!("{count} (6 packed)"));
        let names = assets::list();
        let all = [
            "data/hello.txt",
            "fonts/dots.ttf",
            "images/ring.png",
            "models/gem.glb",
            "sounds/beep.wav",
            "sounds/hum.wav",
        ]
        .iter()
        .all(|n| names.iter().any(|m| m.eq_ignore_ascii_case(n)));
        self.judge("asset_name", all, format!("{names:?}"));
        let size = assets::size("data/hello.txt");
        self.judge("asset_size", size == Ok(17), format!("{size:?} (17 bytes)"));
        let text = assets::text("data/hello.txt");
        self.judge(
            "asset_read",
            text.as_deref() == Ok("hello from assets"),
            format!("{text:?}"),
        );
        let outside = [
            assets::size("../mod.json"),
            assets::size("/data/hello.txt"),
            assets::size("C:/data/hello.txt"),
            assets::size("data/./hello.txt"),
            assets::size(""),
        ];
        let missing = assets::size("data/none.txt");
        self.judge(
            "asset path checks",
            outside.iter().all(|r| *r == Err(kh2mod::Error::Argument))
                && missing == Err(kh2mod::Error::Missing),
            format!("outside {outside:?}, missing {missing:?}"),
        );

        let ring = Texture::from_asset("images/ring.png");
        self.judge(
            "texture_asset",
            matches!(ring, Ok((_, [8, 8]))),
            format!("{ring:?} (8 x 8)"),
        );
        self.ring = ring.ok();
        let again = assets::read("images/ring.png")
            .map_err(|e| format!("{e}"))
            .and_then(|bytes| Texture::load(&bytes).map_err(|e| format!("{e}")));
        self.judge(
            "texture_load",
            matches!(again, Ok((_, [8, 8]))),
            format!("{again:?}"),
        );
        if let Ok((texture, _)) = again {
            texture.delete();
        }
        let beep = Sound::from_asset("sounds/beep.wav", None);
        self.judge(
            "sound_asset",
            matches!(beep, Ok((_, 2205))),
            format!("{beep:?} (2205 frames)"),
        );
        self.beep = beep.ok().map(|(sound, _)| sound);

        let small = hud::text_size(20., Face::Body, "Hello");
        let wide = hud::text_size(20., Face::Body, "Hello, hello");
        let fits = match (small, wide) {
            (Some(a), Some(b)) => {
                a.width > 0. && b.width > a.width && a.height > 0. && a.ascent > 0.
            }
            _ => false,
        };
        self.judge("hud_text_size", fits, format!("{small:?}, longer {wide:?}"));
        self.assets_1_14();
    }

    /// Host API 1.14: the mod's own font, model and music, by their paths.
    fn assets_1_14(&mut self) {
        let font = Font::from_asset("fonts/dots.ttf");
        let again = Font::from_asset("fonts/dots.ttf");
        let other = Font::from_asset("data/hello.txt");
        self.judge(
            "font_asset",
            font.is_ok() && font == again && other == Err(kh2mod::Error::Argument),
            format!("{font:?}, again {again:?}, a text file {other:?}"),
        );
        self.font = font.ok();
        if let Some(font) = self.font {
            // Every letter of this font is 0.75 of the size wide.
            let size = font.text_size(40., "TOUR");
            self.judge(
                "hud_text_font_size",
                size.is_some_and(|s| (s.width - 120.).abs() < 0.5 && s.height > 0.),
                format!("{size:?} (120 wide)"),
            );
        }
        let gem = model::Asset::load("models/gem.glb");
        let again = model::Asset::load("models/gem.glb");
        let other = model::Asset::load("data/hello.txt");
        let none = model::Asset::load("models/none.glb");
        self.judge(
            "model_asset",
            gem.is_ok()
                && gem == again
                && other == Err(kh2mod::Error::Argument)
                && none == Err(kh2mod::Error::Missing),
            format!("{gem:?}, again {again:?}, a text file {other:?}, no file {none:?}"),
        );
        self.gem = gem.ok();
        // A second of sound that goes round: the tour's music.
        self.hum = Sound::from_asset("sounds/hum.wav", Some((0, 22050)))
            .ok()
            .map(|(sound, _)| sound);
    }

    /// Host API 1.14 in the field: the gem turning beside Sora and one of
    /// the game's models on his other side, each wearing the tour's
    /// picture for a while; the field's music held while the tour's own
    /// plays, then one of the game's tracks, then the field's again.
    fn field_1_14(&mut self, at: Vec3) {
        let tick = self.field;
        let ring = self.ring.map(|(texture, _)| texture);
        if let Some(gem) = self.gem {
            let turn = tick as f32 * 0.03;
            let shown = gem.show(&model::place([at[0] + 150., at[1], at[2]], turn, 1.), 0);
            if self.waiting("model_asset_show") || shown.is_err() {
                self.judge("model_asset_show", shown.is_ok(), format!("{shown:?}"));
            }
            if self.waiting("model_asset_bounds") {
                match gem.bounds() {
                    // 0.6 m wide and 0.8 m tall, a metre 100 of the game's.
                    Ok(Some((lo, hi))) => self.judge(
                        "model_asset_bounds",
                        (hi[0] - lo[0] - 60.).abs() < 1. && (hi[1] - lo[1] - 80.).abs() < 1.,
                        format!("{lo:.0?} to {hi:.0?} (60 wide, 80 tall)"),
                    ),
                    Ok(None) => {}
                    Err(e) => self.judge("model_asset_bounds", false, format!("{e}")),
                }
            }
            if tick == 60 {
                let put = gem.texture(0, ring);
                let far = gem.texture(64, ring);
                self.judge(
                    "model_asset_texture",
                    put.is_ok() && far == Err(kh2mod::Error::Argument),
                    format!("{put:?}, place 64 {far:?}"),
                );
            }
            if tick == 340 {
                let _ = gem.texture(0, None);
            }
        }
        let _ = model::show(
            GAME_MODEL,
            &model::place([at[0] - 150., at[1], at[2]], 0., 1.),
        );
        if tick == 60 {
            let put = model::texture(GAME_MODEL, 0, ring);
            self.judge("model_texture", put.is_ok(), format!("{put:?}"));
        }
        if tick == 340 {
            let _ = model::texture(GAME_MODEL, 0, None);
        }
        match tick {
            100 => {
                let held = music::hold_game(true, 30);
                let played = self.hum.map(|hum| music::play(hum, 0.5, 30));
                self.judge("music_play", played == Some(Ok(())), format!("{played:?}"));
                self.note(
                    "game_music_hold",
                    if held.is_ok() {
                        Verdict::Wait
                    } else {
                        Verdict::Fail
                    },
                    format!("held {held:?}"),
                );
            }
            200 => music::pause(true),
            230 => {
                music::pause(false);
                self.note("music_pause", Verdict::Seen, "held half a second".into());
            }
            260 => {
                let played = music::play_game(GAME_TRACK, 0.8, 30);
                let far = music::play_game(1000, 1., 0);
                self.judge(
                    "music_play_game",
                    played.is_ok() && far == Err(kh2mod::Error::Argument),
                    format!("track {GAME_TRACK} {played:?}, track 1000 {far:?}"),
                );
            }
            480 => {
                let stopped = music::stop(30);
                let far = music::stop(601);
                self.judge(
                    "music_stop",
                    stopped.is_ok() && far == Err(kh2mod::Error::Argument),
                    format!("{stopped:?}, a fade of 601 {far:?}"),
                );
                let back = music::hold_game(false, 60);
                self.judge(
                    "game_music_hold",
                    back.is_ok(),
                    format!("given back {back:?}"),
                );
            }
            _ => {}
        }
    }

    /// Host API 1.14 in the field: a box at the bottom of the screen with a
    /// line in the game's own font running through it, the game's icons
    /// (an item's, and four buttons as each kind of pad shows them) and a
    /// red bar, all cut to the box by a clip rectangle.
    fn game_hud(&mut self) {
        let first = self.waiting("hud_clip");
        let (x, y, w, h) = (440., 626., 400., 70.);
        hud::rect(x - 4., y - 4., w + 8., h + 8., Color(0, 0, 0, 170));
        let clipped = hud::clip(x, y, w, h);
        // The line runs right to left through the box.
        let line = "Kingdom Hearts II in the game's own font";
        let wide = hud::game_text_size(18., line).map_or(0., |s| s.width);
        let run = (self.field as f32 * 2.) % (w + wide);
        let drawn = hud::game_text(x + w - run, y + 4., 18., Color::WHITE, 0., line);
        // An item's icon, then the buttons of each kind of pad.
        let potion = names::find("Potion");
        let item = potion.and_then(names::icon);
        let mut icon = hud::icon(item.unwrap_or(0), x + 6., y + 36., 28., Color::WHITE);
        let buttons = [
            Button::Cross,
            Button::Circle,
            Button::Square,
            Button::Triangle,
        ];
        let kinds = [PadKind::Xbox, PadKind::PlayStation, PadKind::Generic];
        for (k, kind) in kinds.into_iter().enumerate() {
            for (b, button) in buttons.into_iter().enumerate() {
                if let Some(n) = hud::pad_icon(button, kind) {
                    let at = x + 50. + (k * 4 + b) as f32 * 28.;
                    icon = icon.and(hud::icon(n, at, y + 36., 28., Color::WHITE));
                }
            }
        }
        // A bar that sticks out of the box on the right and below.
        hud::rect(x + w - 30., y + h - 16., 90., 40., Color::rgb(230, 40, 40));
        hud::clip_clear();
        if !first {
            return;
        }
        let small = hud::game_text_size(18., "Potion");
        let big = hud::game_text_size(36., "Potion");
        self.judge(
            "hud_game_text_size",
            matches!((small, big), (Some(s), Some(b))
                if s.width > 0. && (b.width - s.width * 2.).abs() < 6. && s.height == 24.),
            format!("{small:?}, twice the size {big:?}"),
        );
        let huge = hud::game_text(0., 0., 500., Color::WHITE, 0., "x");
        self.judge(
            "hud_game_text",
            drawn.is_ok() && huge == Err(kh2mod::Error::Argument),
            format!("{drawn:?}, size 500 {huge:?}"),
        );
        self.judge("hud_icon", icon.is_ok(), format!("{icon:?}"));
        let cross = hud::pad_icon(Button::Cross, PadKind::PlayStation);
        let key = hud::pad_icon(Button::Cross, PadKind::Keyboard);
        self.judge(
            "hud_pad_icon",
            cross == Some(68) && key.is_none(),
            format!(
                "PlayStation cross {cross:?}, a key {key:?}; in use {:?}",
                hud::pad_kind()
            ),
        );
        let none = names::icon(0xffff);
        self.judge(
            "item_icon",
            item.is_some() && none.is_none(),
            format!("Potion ({potion:?}) {item:?}, item 65535 {none:?}"),
        );
        let bad = hud::clip(0., 0., -1., 1.);
        self.judge(
            "hud_clip",
            clipped.is_ok() && bad == Err(kh2mod::Error::Argument),
            format!("{clipped:?}, a width of -1 {bad:?}"),
        );
    }

    /// Host API 1.14, the game's state, once the field has run a while:
    /// spell, form and summon levels, the party's numbers, the room's
    /// people, chests and prizes, and the players' state version.
    fn state_1_14(&mut self, at: Vec3) {
        let tick = self.field;
        let spells = [
            Magic::Fire,
            Magic::Blizzard,
            Magic::Thunder,
            Magic::Cure,
            Magic::Magnet,
            Magic::Reflect,
        ]
        .map(save::magic_level);
        self.judge(
            "magic_level",
            spells.iter().all(|l| l.is_some_and(|l| l <= 3)),
            format!("Fire to Reflect {spells:?}"),
        );
        if let Some(back) = spells[0] {
            // One level up (or down from the top), looked at two ticks on.
            let want = if back < 3 { back + 1 } else { 2 };
            let far = save::set_magic_level(Magic::Fire, 4);
            match save::set_magic_level(Magic::Fire, want) {
                Ok(()) if far == Err(kh2mod::Error::Argument) => {
                    self.later.push((tick + 2, Later::Magic { want, back }));
                }
                r => self.judge("magic_level_set", false, format!("{r:?}, level 4 {far:?}")),
            }
        }
        let forms = [1, 2, 3, 4, 5, 6].map(save::form);
        self.judge(
            "form_state",
            forms.iter().all(|f| f.is_some_and(|f| f.level >= 1))
                && save::form(0).is_none()
                && save::form(7).is_none(),
            format!(
                "levels {:?}, owned {:?}",
                forms.map(|f| f.map(|f| f.level)),
                forms.map(|f| f.is_some_and(|f| f.owned))
            ),
        );
        let summon = save::summon_level();
        self.judge(
            "summon_state",
            summon.is_some_and(|(level, _)| level >= 1),
            format!("level and EXP {summon:?}"),
        );
        let members = party::members().unwrap_or_default();
        let stats = party::stats(0);
        let past = party::stats(members.len());
        self.judge(
            "party_stats",
            stats.is_some() == !members.is_empty() && past.is_none(),
            format!("{} members; the first {stats:?}", members.len()),
        );
        match members.iter().find(|m| !m.down && !m.out && m.hp > 1) {
            Some(m) => {
                let want = m.hp - 1;
                let hp = party::set_hp(m.character, want);
                let mp = party::set_mp(m.character, m.mp);
                let none = party::set_hp(200, 1);
                if hp.is_ok() && mp.is_ok() && none == Err(kh2mod::Error::Argument) {
                    let character = m.character;
                    self.later
                        .push((tick + 2, Later::MemberHp { character, want }));
                } else {
                    self.judge(
                        "party_set_hp",
                        false,
                        format!("HP {hp:?}, MP {mp:?}, character 200 {none:?}"),
                    );
                }
            }
            None => self.note(
                "party_set_hp",
                Verdict::Seen,
                "no member in the field to set".into(),
            ),
        }
        // (The test room's arena is no area of the game: it keeps no lists.)
        let npcs = world::npcs();
        self.note(
            "npcs",
            if npcs.is_some() {
                Verdict::Pass
            } else {
                Verdict::Seen
            },
            format!(
                "{:?}",
                npcs.map(|all| all
                    .iter()
                    .map(|n| (n.name.clone(), n.talk, n.talks))
                    .collect::<Vec<_>>())
            ),
        );
        let chests = world::chests();
        self.note(
            "chests",
            if chests.is_some() {
                Verdict::Pass
            } else {
                Verdict::Seen
            },
            format!(
                "{:?}",
                chests.map(|all| all.iter().map(|c| (c.item, c.state)).collect::<Vec<_>>())
            ),
        );
        // Two orbs ahead of Sora; the room's list has them two ticks on.
        let before = world::prizes().map_or(0, |p| p.len());
        let ahead = [at[0], at[1] + 40., at[2] + 120.];
        let big = spawn::drop_prize(PrizeKind::BigHp, ahead);
        let small = spawn::drop_prize(PrizeKind::SmallMunny, ahead);
        let item = spawn::drop_prize(PrizeKind::Item(1), ahead);
        if big.is_ok() && small.is_ok() && item == Err(kh2mod::Error::Argument) {
            self.later.push((tick + 2, Later::Prizes { before }));
        } else {
            self.judge(
                "prize_drop",
                false,
                format!("{big:?}, {small:?}, an item box {item:?}"),
            );
        }
        let version = players::version();
        self.judge(
            "players_version",
            version.is_some(),
            format!("{:#x?}", version.unwrap_or(0)),
        );
    }

    /// Host API 1.15, once the field has run a second: the mod's own bytes
    /// in the save, a line on the information bar and one among the
    /// "Obtained" lines, a Triangle prompt beside Sora, and two cutscenes
    /// the game has not got, which it must refuse.
    fn start_1_15(&mut self, at: Vec3) {
        // The bytes kept with the save: written, read back, put back.
        let before = save_data::read();
        let wrote = save_data::write(&[1, 2, 3, 4, 5]);
        let (size, now) = (save_data::size(), save_data::read());
        let big = save_data::write(&vec![0; save_data::LIMIT + 1]);
        self.judge(
            "save_data_write",
            wrote.is_ok() && big == Err(kh2mod::Error::Limit),
            format!("5 bytes {wrote:?}, one past the limit {big:?}"),
        );
        self.judge("save_data_size", size == 5, format!("{size} (5 written)"));
        self.judge(
            "save_data_read",
            now == [1, 2, 3, 4, 5],
            format!("{now:?}; {} bytes were there before", before.len()),
        );
        let _ = save_data::write(&before);

        // A line on the bar; `InfoClosed` passes it when it has gone.
        let empty = hud::info_bar("");
        match hud::info_bar("API tour: a line on the information bar") {
            Ok(line) if empty == Err(kh2mod::Error::Argument) => {
                self.line = Some(line);
                self.note("info_show", Verdict::Seen, format!("line {line} asked for"));
            }
            Err(kh2mod::Error::Unavailable) => self.note(
                "info_show",
                Verdict::Seen,
                "this room has no information bar".into(),
            ),
            r => self.judge("info_show", false, format!("{r:?}, no text {empty:?}")),
        }
        let obtained = hud::obtained(0, "API tour");
        match obtained {
            Err(kh2mod::Error::Unavailable) => self.note(
                "info_show (obtained)",
                Verdict::Seen,
                "this room has no HUD for it".into(),
            ),
            r => self.judge("info_show (obtained)", r.is_ok(), format!("{r:?}")),
        }

        // A prompt on Sora, and one more set and taken away again.
        let on_sora = [at[0], at[1] + 80., at[2]];
        let set = prompt::set(PROMPT, "API tour", on_sora, 250.);
        let none = prompt::set(PROMPT + 1, "", on_sora, 250.);
        match set {
            Err(kh2mod::Error::Unavailable) => self.note(
                "prompt_set",
                Verdict::Seen,
                "this room has no reaction commands".into(),
            ),
            r => {
                self.prompt = r.is_ok();
                self.judge(
                    "prompt_set",
                    r.is_ok() && none == Err(kh2mod::Error::Argument),
                    format!("{r:?}, no label {none:?}"),
                );
            }
        }
        if self.prompt {
            let other = prompt::set(PROMPT + 1, "Other", on_sora, 100.);
            let (gone, again) = (prompt::clear(PROMPT + 1), prompt::clear(PROMPT + 1));
            self.judge(
                "prompt_clear",
                other.is_ok() && gone && !again,
                format!("set {other:?}, cleared {gone}, cleared again {again}"),
            );
        } else {
            self.note("prompt_clear", Verdict::Seen, "no prompt to clear".into());
        }

        // Two scenes the game has not got: each must come back refused.
        let (world, area) = world::area().unwrap_or((2, 0));
        let bad = cutscene::play(world, area, "none");
        let long = cutscene::play(world, area, "12345");
        let made = cutscene::play_made("no_such_scene");
        let odd = cutscene::play_made("../odd");
        match bad {
            Ok(ask) => self.refused[0] = Some(ask),
            Err(kh2mod::Error::Unavailable) => self.note(
                "cutscene_play",
                Verdict::Seen,
                "this run cannot leave the room for a cutscene".into(),
            ),
            Err(e) => self.judge("cutscene_play", false, format!("{e}")),
        }
        if long != Err(kh2mod::Error::Argument) {
            self.judge("cutscene_play", false, format!("a name of five: {long:?}"));
        }
        // (One ask a tick: the second waits for `later_1_15`.)
        let second = matches!(made, Err(kh2mod::Error::Limit)) || made.is_ok();
        if let Ok(ask) = made {
            self.refused[1] = Some(ask);
        }
        if odd != Err(kh2mod::Error::Argument) || !(second || bad.is_err()) {
            self.judge(
                "cutscene_play_made",
                false,
                format!("{made:?}, a name with dots {odd:?}"),
            );
        }
    }

    /// Host API 1.15 as the field goes on: the windows, the sphere that
    /// strikes Sora, the made scene asked for again and the room's own
    /// cutscene, when the tour's setting names one.
    fn later_1_15(&mut self, at: Vec3) {
        let tick = self.field;
        if tick == 62 && self.refused[1].is_none() && self.waiting("cutscene_play_made") {
            match cutscene::play_made("no_such_scene") {
                Ok(ask) => self.refused[1] = Some(ask),
                Err(kh2mod::Error::Unavailable) => self.note(
                    "cutscene_play_made",
                    Verdict::Seen,
                    "this run cannot leave the room for a cutscene".into(),
                ),
                Err(e) => self.judge("cutscene_play_made", false, format!("{e}")),
            }
        }
        // A window with two rows; a second one is refused while it is up.
        if tick == 120 {
            match talk::choice("API tour:\nis the talk window up?", &["Yes", "No"]) {
                Ok(window) => {
                    let second = talk::show("A second window");
                    self.choice = Some(window);
                    if second == Err(kh2mod::Error::Limit) {
                        self.note("talk_choice", Verdict::Seen, format!("window {window} up"));
                    } else {
                        self.judge("talk_choice", false, format!("a second window: {second:?}"));
                    }
                }
                Err(kh2mod::Error::Unavailable) => {
                    for name in ["talk_choice", "talk_show", "talk_close"] {
                        self.note(name, Verdict::Seen, "this room has no talk window".into());
                    }
                }
                Err(e) => self.judge("talk_choice", false, format!("{e}")),
            }
        }
        // The sphere on Sora for two seconds, until it has struck him.
        if (500..620).contains(&tick) && !self.struck {
            let r = attack::enemy_sphere(
                CLAW,
                attack::ENEMY_DEFAULT,
                [at[0], at[1] + 60., at[2]],
                60.,
                1,
            );
            match r {
                Ok(()) => {}
                Err(kh2mod::Error::Unavailable) => self.note(
                    "enemy_attack_sphere",
                    Verdict::Seen,
                    "this room has no battle".into(),
                ),
                Err(e) => self.judge("enemy_attack_sphere", false, format!("{e}")),
            }
        }
        if tick == 620 && !self.struck && self.waiting("enemy_attack_sphere") {
            self.judge(
                "enemy_attack_sphere",
                false,
                "two seconds on Sora and no hit of the mod's reached him".into(),
            );
        }
        // The prompt keeps a step ahead of Sora until it is taken (or the
        // tour's twelve seconds are over), so Triangle can take it.
        if self.prompt {
            if tick >= 700 {
                self.prompt = !prompt::clear(PROMPT);
            } else {
                let yaw = player::yaw();
                let ahead = [
                    at[0] + yaw.sin() * 60.,
                    at[1] + 80.,
                    at[2] + yaw.cos() * 60.,
                ];
                let _ = prompt::set(PROMPT, "API tour", ahead, 250.);
            }
        }
        // The room's own cutscene, once, when the setting names one.
        let event = settings::value("tour.scene").unwrap_or(0);
        if tick >= 720 && event > 0 && !self.scene_asked {
            self.scene_asked = true;
            if let Some((world, area)) = world::area() {
                let r = cutscene::play(world, area, &event.to_string());
                self.scene = r.ok();
                log::info(&format!(
                    "tour: cutscene {event} of this room asked for: {r:?}"
                ));
            }
        }
    }

    /// What 1.15's events say of the tour's own asks.
    fn hear_1_15(&mut self, e: &Event) {
        use kh2mod::events::{Answer, SceneState, Who};
        match *e {
            Event::TalkClosed { window, answer } => {
                self.note(
                    "event 26 talk closed",
                    Verdict::Seen,
                    format!("window {window}: {answer:?}"),
                );
                if self.choice == Some(window) {
                    self.choice = None;
                    self.judge(
                        "talk_choice",
                        matches!(answer, Answer::Row(0 | 1)),
                        format!("window {window}: {answer:?}"),
                    );
                    // Then a plain window, closed by the tour itself.
                    match talk::show("API tour: this window closes itself.") {
                        Ok(w) => {
                            self.window = Some(w);
                            self.later.push((self.field + 20, Later::CloseTalk));
                            self.judge("talk_show", true, format!("window {w} up"));
                        }
                        Err(e) => self.judge("talk_show", false, format!("{e}")),
                    }
                } else if self.window == Some(window) {
                    self.window = None;
                    self.judge(
                        "talk_close",
                        answer == Answer::Dropped,
                        format!("window {window}: {answer:?}"),
                    );
                }
            }
            Event::InfoClosed { line, replaced } => {
                self.note(
                    "event 27 info closed",
                    Verdict::Seen,
                    format!("line {line}, replaced {replaced}"),
                );
                if self.line == Some(line) {
                    self.judge("info_show", true, format!("line {line} shown and gone"));
                }
            }
            Event::PromptTaken { key } => {
                self.note("event 28 prompt taken", Verdict::Seen, format!("key {key}"));
                if key == PROMPT {
                    self.prompt = !prompt::clear(PROMPT);
                }
            }
            Event::SaveLoaded => self.note(
                "event 29 save loaded",
                Verdict::Seen,
                format!("{} bytes of the tour's in it", save_data::size()),
            ),
            Event::NewGame => self.note(
                "event 30 new game",
                Verdict::Seen,
                format!("{} bytes of the tour's", save_data::size()),
            ),
            Event::Cutscene { state, ask, scene } => {
                self.note(
                    "event 31 cutscene",
                    Verdict::Seen,
                    format!(
                        "{state:?}, ask {ask:?}, scene {:?}",
                        scene.map(|s| (s.world, s.area, s.event().to_owned()))
                    ),
                );
                let refused = state == SceneState::Refused;
                if ask.is_some() && ask == self.refused[0] {
                    self.judge(
                        "cutscene_play",
                        refused && scene.is_some_and(|s| s.event() == "none"),
                        format!(
                            "an event this room has not got: {state:?} {:?}",
                            scene.map(|s| (s.world, s.area, s.event().to_owned()))
                        ),
                    );
                } else if ask.is_some() && ask == self.refused[1] {
                    self.judge(
                        "cutscene_play_made",
                        refused && scene.is_none(),
                        format!("a scene the tour has not got: {state:?}"),
                    );
                } else if ask.is_some() && ask == self.scene {
                    log::info(&format!(
                        "tour: the room's cutscene: {state:?} {:?}",
                        scene.map(|s| s.event().to_owned())
                    ));
                }
            }
            Event::Hit {
                damage,
                target: Who::Sora,
                attacker: Who::Mod,
                guarded,
                ..
            } if (500..=620).contains(&self.field) => {
                self.struck = true;
                self.judge(
                    "enemy_attack_sphere",
                    true,
                    format!("struck Sora for {damage}, guarded {guarded}"),
                );
            }
            _ => {}
        }
    }

    /// Read on every screen: the pads and what was typed.
    fn every_tick(&mut self) {
        let pads = input::pad_count();
        self.note("pad_count", Verdict::Seen, format!("{pads}"));
        match input::pad(0) {
            Some(pad) => {
                let text = format!("pad 0: buttons {:#x}, axes {:.2?}", pad.buttons, pad.axes);
                // Only its first reading and a pressed button are worth a line.
                if self.waiting("pad_state") || pad.buttons != 0 {
                    self.note("pad_state", Verdict::Seen, text);
                }
            }
            None => self.note(
                "pad_state",
                if pads == 0 {
                    Verdict::Pass
                } else {
                    Verdict::Fail
                },
                format!("none, with {pads} pads"),
            ),
        }
        let touches = input::touches();
        if !touches.is_empty() || self.waiting("touches") {
            self.note("touches", Verdict::Seen, format!("{touches:?}"));
        }
        let typed = input::typed();
        if !typed.is_empty() {
            self.typed.push_str(&typed);
            let shown = self.typed.clone();
            self.note("text_typed", Verdict::Seen, format!("{shown:?}"));
        } else if self.waiting("text_typed") && kh2mod::tick() > 120 {
            self.note("text_typed", Verdict::Seen, "nothing typed yet".into());
        }
    }

    fn hear(&mut self) {
        for e in events::all() {
            self.hear_1_15(&e);
            match e {
                Event::Scene { began, talk, event } => self.note(
                    "event 15 scene",
                    Verdict::Seen,
                    format!("began {began}, talk {talk}, event {event}"),
                ),
                Event::DriveForm { form, before } => self.note(
                    "event 16 drive form",
                    Verdict::Seen,
                    format!("form {form}, before {before}"),
                ),
                Event::LevelUp { level, before } => self.note(
                    "event 17 level up",
                    Verdict::Seen,
                    format!("level {level}, before {before}"),
                ),
                Event::LockOn { target } => {
                    self.note("event 18 lock-on", Verdict::Seen, format!("{target:?}"))
                }
                Event::MagicCast { magic, level } => self.note(
                    "event 19 magic cast",
                    Verdict::Seen,
                    format!("magic {magic}, level {level}"),
                ),
                Event::ItemUsed { item, .. } => self.note(
                    "event 20 item used",
                    Verdict::Seen,
                    format!("item {item} ({:?})", names::item(item)),
                ),
                Event::ChestOpened { item, object } => self.note(
                    "event 21 chest opened",
                    Verdict::Seen,
                    format!("item {item:?}, object {object:#x}"),
                ),
                Event::ReactionUsed { command } => self.note(
                    "event 22 reaction used",
                    Verdict::Seen,
                    format!("command {command}"),
                ),
                Event::SaveMade { count } => self.note(
                    "event 23 save made",
                    Verdict::Seen,
                    format!("save {count} of this session"),
                ),
                Event::TalkStarted { talk, world, area } => self.note(
                    "event 24 talk started",
                    Verdict::Seen,
                    format!("talk {talk} in world {world}, area {area}"),
                ),
                Event::Menu { now, before } => self.note(
                    "event 25 menu",
                    Verdict::Seen,
                    format!("{now:?} (was {before:?})"),
                ),
                _ => {}
            }
        }
    }

    /// Once the field has run half a second: Sora's numbers, a sound and an
    /// effect at his place, the mod's own setting, the Drive gauge.
    fn in_field(&mut self, at: Vec3) {
        let tick = self.field;
        let stats = save::stats();
        self.judge(
            "player_stats",
            stats.is_some_and(|s| s.level >= 1 && s.max_hp > 0),
            format!("{stats:?}"),
        );
        let worn = [
            save::Worn::Weapon,
            save::Worn::Armor,
            save::Worn::Accessories,
            save::Worn::Items,
        ]
        .map(save::equipment);
        self.judge(
            "equipment",
            worn.iter().all(Option::is_some) && worn[0].as_ref().is_some_and(|w| w.len() == 1),
            format!("{worn:?}"),
        );
        let voice = self.beep.and_then(|beep| beep.play_at(1., 1., at));
        self.judge("sound_play_at", voice.is_some(), format!("{voice:?}"));
        let effect = model::effect(1, [at[0], at[1] + 60., at[2]]);
        self.judge("effect_play", effect.is_ok(), format!("{effect:?}"));
        let rumble = input::rumble(0, 0.6, 0.3, 20);
        let pads = input::pad_count();
        self.judge(
            "pad_rumble",
            rumble.is_ok() == (pads > 0),
            format!("{rumble:?} with {pads} pads"),
        );

        let before = settings::value("tour.number");
        self.judge(
            "settings_value",
            before.is_some() && settings::value("tour.none").is_none(),
            format!("{before:?}"),
        );
        if let Some(back) = before {
            let want = if back >= 5 { -5 } else { back + 1 };
            let set = settings::set("tour.number", want);
            if set {
                self.later.push((tick + 2, Later::Setting { want, back }));
            } else {
                self.judge("settings_set", false, "refused".into());
            }
        }

        match save::drive_gauge() {
            Some((part, full, bars)) if bars > 0 => {
                let want = if full >= bars {
                    (0, bars - 1)
                } else {
                    ((part + 7) % 100, full)
                };
                match save::fill_drive_gauge(want.0, want.1) {
                    Ok(()) => self.later.push((tick + 2, Later::Drive { want })),
                    Err(e) => self.judge("drive_gauge_fill", false, format!("{e}")),
                }
            }
            other => self.note(
                "drive_gauge_fill",
                Verdict::Seen,
                format!("no gauge here: {other:?}"),
            ),
        }
    }

    /// With an enemy in the room: its state, then its HP and place changed.
    fn with_enemy(&mut self, at: Vec3) {
        let all = enemies::all();
        let Some((index, enemy)) = all.iter().enumerate().find(|(_, e)| e.alive && e.hp > 1) else {
            return;
        };
        self.enemy_done = true;
        let tick = self.field;
        let state = enemies::state(index);
        self.judge(
            "enemy_state",
            state.is_some() && enemies::state(all.len()).is_none(),
            format!("{:?}: {state:?}", enemy.name),
        );
        let want = enemy.hp - 1;
        match spawn::set_hp(enemy.id, want) {
            Ok(()) => self
                .later
                .push((tick + 2, Later::EnemyHp { id: enemy.id, want })),
            Err(e) => self.judge("enemy_set_hp", false, format!("{e}")),
        }
        if !state.is_some_and(|s| s.brought) {
            let refused = spawn::remove(enemy.id);
            self.judge(
                "enemy_remove (area's own)",
                refused == Err(kh2mod::Error::Argument),
                format!("{refused:?}"),
            );
        }
        // A hum that follows the enemy for two seconds, and a beep moved
        // to Sora's place.
        if let Some(voice) = self
            .hum
            .and_then(|hum| hum.play_at(0.6, 1.5, enemy.position))
        {
            let followed = voice.follow(0.6, Follow::Enemy(enemy.id));
            let none = voice.follow(0.6, Follow::Enemy(0x7fff_fff0));
            self.judge(
                "sound_follow",
                followed.is_ok() && none == Err(kh2mod::Error::Missing),
                format!("{followed:?}, an enemy that is not there {none:?}"),
            );
            // (The second ask ended the following: ask again.)
            let _ = voice.follow(0.6, Follow::Enemy(enemy.id));
            self.later.push((tick + 120, Later::Stop { voice }));
        }
        if let Some(voice) = self
            .beep
            .and_then(|beep| beep.play_at(0.5, 1., enemy.position))
        {
            let moved = voice.move_to(0.5, at);
            self.judge("sound_move", moved.is_ok(), format!("{moved:?}"));
        }
        let want = [at[0] + 150., at[1], at[2]];
        match spawn::move_to(enemy.id, want) {
            Ok(()) => self
                .later
                .push((tick + 2, Later::EnemyAt { id: enemy.id, want })),
            Err(e) => self.judge("enemy_move", false, format!("{e}")),
        }
    }

    fn look_again(&mut self) {
        let tick = self.field;
        let (due, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.later)
            .into_iter()
            .partition(|(at, _)| *at <= tick);
        self.later = rest;
        for (_, what) in due {
            match what {
                Later::EnemyHp { id, want } => {
                    let now = enemies::all()
                        .into_iter()
                        .find(|e| e.id == id)
                        .map(|e| e.hp);
                    // A blow may land between the ask and the look.
                    self.judge(
                        "enemy_set_hp",
                        now.is_some_and(|hp| hp <= want),
                        format!("asked {want}, now {now:?}"),
                    );
                }
                Later::Magic { want, back } => {
                    let now = save::magic_level(Magic::Fire);
                    self.judge(
                        "magic_level_set",
                        now == Some(want),
                        format!("Fire asked {want}, now {now:?}; put back to {back}"),
                    );
                    let _ = save::set_magic_level(Magic::Fire, back);
                }
                Later::MemberHp { character, want } => {
                    let now = party::members()
                        .and_then(|all| all.into_iter().find(|m| m.character == character))
                        .map(|m| m.hp);
                    // (A blow or a heal may land between the ask and the look.)
                    self.judge(
                        "party_set_hp",
                        now.is_some_and(|hp| (hp - want).abs() <= 10),
                        format!("character {character} asked {want}, now {now:?}"),
                    );
                }
                Later::Prizes { before } => {
                    let now = world::prizes();
                    self.judge(
                        "prize_drop",
                        now.as_ref().is_some_and(|p| p.len() >= before + 2),
                        format!("{before} before, now {:?}", now.map(|p| p.len())),
                    );
                }
                Later::Stop { voice } => voice.stop(),
                Later::CloseTalk => {
                    let closed = talk::close();
                    if !closed {
                        self.judge(
                            "talk_close",
                            false,
                            "no window of the tour's to close".into(),
                        );
                    }
                }
                Later::EnemyAt { id, want } => {
                    let now = enemies::all()
                        .into_iter()
                        .find(|e| e.id == id)
                        .map(|e| e.position);
                    let near = now.is_some_and(|p| {
                        ((p[0] - want[0]).powi(2) + (p[2] - want[2]).powi(2)).sqrt() < 120.
                    });
                    self.judge(
                        "enemy_move",
                        near,
                        format!("asked {want:.0?}, now {now:.0?}"),
                    );
                }
                Later::Brought { since } => {
                    let all = enemies::all();
                    let found = (0..all.len())
                        .find(|i| enemies::state(*i).is_some_and(|s| s.brought))
                        .map(|i| all[i].id);
                    match found {
                        Some(id) => match spawn::remove(id) {
                            Ok(()) => self.later.push((tick + 3, Later::Gone { id })),
                            Err(e) => self.judge("enemy_remove (brought)", false, format!("{e}")),
                        },
                        None if tick - since > 600 => self.judge(
                            "enemy_remove (brought)",
                            false,
                            "the enemy asked for never came (a room of a world gives it its AI; \
                             the test room's arena does not, and then it is not listed)"
                                .into(),
                        ),
                        None => self.later.push((tick + 10, Later::Brought { since })),
                    }
                }
                Later::Gone { id } => {
                    let still = enemies::all().iter().any(|e| e.id == id);
                    self.judge(
                        "enemy_remove (brought)",
                        !still,
                        format!(
                            "enemy {id} {}",
                            if still { "is still there" } else { "is gone" }
                        ),
                    );
                }
                Later::Setting { want, back } => {
                    let now = settings::value("tour.number");
                    self.judge(
                        "settings_set",
                        now == Some(want),
                        format!("asked {want}, now {now:?}"),
                    );
                    settings::set("tour.number", back);
                }
                Later::Drive { want } => {
                    let now = save::drive_gauge();
                    self.judge(
                        "drive_gauge_fill",
                        now.is_some_and(|(part, full, _)| (part, full) == want),
                        format!("asked {want:?}, now {now:?}"),
                    );
                }
            }
        }
    }

    fn draw(&self) {
        let [left, top, ..] = hud::canvas();
        let (x, y, step) = (left + 16., top + 16., 15.);
        // Two columns of lines.
        let rows = self.lines.len().div_ceil(2);
        let h = step * (rows as f32 + 1.) + 14.;
        hud::rect(x - 8., y - 8., 1140., h, Color(0, 0, 0, 170));
        if let Some(font) = self.font {
            // Drawn in the tour's own font (`hud_text_font`).
            font.text(
                x + 1120.,
                y,
                14.,
                Color::rgb(255, 210, 90),
                1.,
                "DOTS.TTF 0123",
            );
        }
        if let Some((ring, [w, h])) = self.ring {
            hud::image(
                ring,
                x + 880.,
                y,
                w as f32 * 4.,
                h as f32 * 4.,
                Color::WHITE,
            );
        }
        let count = |v: Verdict| self.lines.iter().filter(|l| l.verdict == v).count();
        hud::text(
            x,
            y,
            14.,
            Color::WHITE,
            &format!(
                "API tour: {} pass, {} fail, {} seen, {} waiting",
                count(Verdict::Pass),
                count(Verdict::Fail),
                count(Verdict::Seen),
                count(Verdict::Wait)
            ),
        );
        for (i, line) in self.lines.iter().enumerate() {
            let (word, color) = match line.verdict {
                Verdict::Wait => ("....", Color::rgb(150, 150, 150)),
                Verdict::Seen => ("seen", Color::rgb(150, 200, 255)),
                Verdict::Pass => ("pass", Color::rgb(140, 230, 140)),
                Verdict::Fail => ("FAIL", Color::rgb(255, 110, 110)),
            };
            let mut text: String = format!("{word}  {}  {}", line.name, line.text);
            if text.len() > 84 {
                let cut = (0..=84)
                    .rev()
                    .find(|n| text.is_char_boundary(*n))
                    .unwrap_or(0);
                text.truncate(cut);
            }
            let column = (i / rows) as f32 * 570.;
            let row = (i % rows) as f32 + 1.;
            hud::text(x + column, y + step * row, 13., color, &text);
        }
    }
}

impl Mod for Tour {
    fn init() -> Result<Self, String> {
        let toggle = Binding::new("Show or hide the API tour", Some(Key::F8), None)
            .ok_or("no binding left")?;
        let mut tour = Tour {
            toggle,
            shown: true,
            lines: NAMES
                .iter()
                .map(|name| Line {
                    name,
                    verdict: Verdict::Wait,
                    text: String::new(),
                })
                .collect(),
            ring: None,
            beep: None,
            hum: None,
            font: None,
            gem: None,
            field: 0,
            later: Vec::new(),
            enemy_done: false,
            spawn_asked: false,
            typed: String::new(),
            summary_at: 0,
            choice: None,
            window: None,
            line: None,
            refused: [None; 2],
            scene: None,
            scene_asked: false,
            struck: false,
            prompt: false,
        };
        tour.at_start();
        Ok(tour)
    }

    fn tick(&mut self) {
        self.hear();
        self.every_tick();
        let now = Field::now();
        if now.event() {
            self.note(
                "field_state bit 4",
                Verdict::Seen,
                "set (a talk or an event)".into(),
            );
        } else if now.running() && self.waiting("field_state bit 4") && self.field > 60 {
            self.note("field_state bit 4", Verdict::Seen, "clear so far".into());
        }
        if now.running()
            && !now.menu()
            && !now.loading()
            && let Some(at) = player::try_position()
        {
            self.field += 1;
            if self.field == 30 {
                self.in_field(at);
            }
            if self.field >= 30 {
                self.field_1_14(at);
                self.game_hud();
            }
            if self.field == 45 {
                self.state_1_14(at);
            }
            if self.field == 60 {
                self.start_1_15(at);
            }
            if self.field > 60 {
                self.later_1_15(at);
            }
            if self.field > 40 && !self.enemy_done {
                self.with_enemy(at);
            }
            if self.field == 90 && !self.spawn_asked {
                self.spawn_asked = true;
                // A Shadow where the game has one, else its table's first kind.
                let kinds = spawn::kinds();
                let kind = kinds
                    .iter()
                    .find(|k| k.as_str() == "M_EX010")
                    .or(kinds.first())
                    .cloned();
                let asked = kind
                    .as_deref()
                    .map(|k| spawn::enemy(k, [at[0], at[1], at[2] + 200.], 0.));
                match asked {
                    Some(Ok(())) => {
                        let since = self.field;
                        self.later.push((since + 10, Later::Brought { since }));
                    }
                    other => self.note(
                        "enemy_remove (brought)",
                        Verdict::Seen,
                        format!("no enemy could be brought in: {kind:?} {other:?}"),
                    ),
                }
            }
            let lock = enemies::lock_target();
            if lock.is_some() || self.waiting("lock_target") {
                self.note("lock_target", Verdict::Seen, format!("{lock:?}"));
            }
            self.look_again();
        }
        let tick = kh2mod::tick();
        if tick >= self.summary_at {
            self.summary_at = tick + 600;
            let count = |v: Verdict| self.lines.iter().filter(|l| l.verdict == v).count();
            let failed: Vec<&str> = self
                .lines
                .iter()
                .filter(|l| l.verdict == Verdict::Fail)
                .map(|l| l.name)
                .collect();
            let waiting: Vec<&str> = self
                .lines
                .iter()
                .filter(|l| l.verdict == Verdict::Wait)
                .map(|l| l.name)
                .collect();
            log::info(&format!(
                "tour summary at tick {tick}: {} pass, {} fail {failed:?}, {} seen, {} waiting {waiting:?}",
                count(Verdict::Pass),
                count(Verdict::Fail),
                count(Verdict::Seen),
                count(Verdict::Wait),
            ));
        }
        if self.toggle.pressed() {
            self.shown = !self.shown;
        }
        // (Out of the way for two seconds, so its models can be seen.)
        if self.shown && !(280..400).contains(&self.field) {
            self.draw();
        }
    }
}

export_mod!(Tour);
