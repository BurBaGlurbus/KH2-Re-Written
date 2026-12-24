//! API tour: calls every function host API 1.13 to 1.16 added and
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
//! plays that event of the room once. With 1.16 it strikes Sora twice
//! more (once at no damage, once while no hit reaches him), holds his
//! speed and an ability for two seconds, slows and stops the field for a
//! moment, wears an accessory and takes it off, puts its own rows in the
//! command menu for three seconds, and has Sora cast Fire, use an item,
//! swing an attack and change into Valor Form and back. F8 hides it.
//!
//! With 1.19 it plays one of the game's spell effects beside Sora and on
//! him, shakes the camera, flashes and dims the screen, puts two marks on
//! the map, plays a two-second video of its own in a corner and its own
//! music from an Ogg file, and stands a swaying strip (a `.glb` with an
//! animation) beside him.
//!
//! Its picture, sounds, text, models, font, music and video are its own,
//! in `assets/`, made by `make_assets.py`.
//!
//! Example code mod for Kingdom Hearts II Re:Written (Apache-2.0). Terms for every
//! code mod: docs/modding/MOD-TERMS.md (open source, always free).

use kh2mod::hud::{Button, Face, Font, PadKind, Texture};
use kh2mod::online::Steam;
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
    /// Host API 1.16: Sora wears the tour's accessory; then it is on him
    /// and one left the stock; then what he wore and the stock are put
    /// back.
    Wear {
        item: u16,
        before: u16,
        stock: u8,
    },
    Wearing {
        item: u16,
        before: u16,
        stock: u8,
        had: u8,
    },
    Unworn {
        item: u16,
        stock: u8,
    },
}

/// Host API 1.17: what the tour changed of the game's progress, to put it
/// back.
#[derive(Default)]
struct Progress {
    world: Option<(u8, u8)>,
    flag: Option<bool>,
    chest: Option<bool>,
    piece: Option<bool>,
    material: Option<(u16, u16)>,
    shop: Option<(i16, u16)>,
    slot: Option<(u8, u16)>,
    exp: Option<i32>,
    munny: Option<u32>,
    /// A mission the tour started, and when.
    mission: Option<u64>,
}

/// Host API 1.18: what the tour keeps of its changes to the room.
#[derive(Default)]
struct Room {
    /// The room's own light table as first read.
    lights: Option<[[u8; 4]; 16]>,
    /// Where Sora stood before the tour stood him at an exit, the exit
    /// and the place it leads to.
    exit: Option<(Vec3, usize, (u8, u8))>,
    /// The exit told of itself (event 45).
    shut_heard: bool,
    /// Where the box's top is, and where Sora stood before it.
    box_top: Option<(f32, Vec3)>,
    /// The enemy the tour holds, where it stood and how far into its
    /// motion it was.
    held: Option<(u32, Vec3, u32)>,
    /// The act and the motion asked of it.
    act: Option<usize>,
}

/// Host API 1.19: what the tour keeps of its asks.
#[derive(Default)]
struct Shows {
    flag: Option<model::Asset>,
    clips_read: bool,
    file: Option<effect::File>,
    elements: Option<Vec<u16>>,
    /// The effects started (at a place, on Sora) and the tick they were.
    effects: Option<(effect::Effect, effect::Effect, u64)>,
    video: Option<video::Video>,
    played: bool,
    game_video: Option<video::Video>,
    beep: Option<sound::Voice>,
    layers: bool,
    /// Host API 1.20: how many ticks the tour's camp page has been open,
    /// and whether the game said it opened.
    page_ticks: u32,
    page_heard: bool,
}

/// When the 1.19 checks begin, in field ticks.
const SHOW_AT: u64 = 360;
/// One of the game's spell files and one of its movies, by the names the
/// game gives them.
const GAME_EFFECTS: &str = "magic/FIRE_1.mag";
const GAME_MOVIE: &str = "opn";

/// When the 1.18 checks begin, in field ticks, and the box's key.
const ROOM_AT: u64 = 150;
const BOX: u32 = 7;

/// A menu flag, a chest bit and a puzzle piece the tour turns over and
/// back.
const FLAG: u32 = 200;
const CHEST: u16 = 500;
const PIECE: (u8, u8) = (9, 40);

/// Host API 1.16: what the tour keeps of its own asks.
#[derive(Default)]
struct Acts {
    /// An attack record Sora was seen to swing.
    swing: Option<i32>,
    /// The tour's sphere struck Sora at no damage; while no hit reaches
    /// him; and once that time was over.
    zero: Option<i32>,
    shielded: bool,
    after: bool,
    /// The ability held, Sora's place as the field stopped, and the ticks
    /// the tour's asks were made on.
    held: Option<u16>,
    stopped: Option<Vec3>,
    cast: Option<u64>,
    item: Option<(u64, u16)>,
    attack: Option<(u64, i32)>,
    drive: Option<u64>,
    /// The Drive gauge before the tour lent it bars.
    gauge: Option<(u8, u8, u8)>,
    /// The enemy kept from harm, and hits on it while and after.
    enemy: Option<u32>,
    enemy_hits: [u32; 2],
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
    acts: Acts,
    progress: Progress,
    room: Room,
    shows: Shows,
}

/// The tour's prompt's key and its enemy-side sphere's.
const PROMPT: u32 = 7;
const CLAW: u32 = 9;
/// Host API 1.16: the prompt `reaction_take` takes, and the sphere the
/// tour puts on an enemy it keeps from harm.
const PROMPT_TAKEN: u32 = 8;
const STRIKE: u32 = 11;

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
    "damage_scale",
    "player_invulnerable",
    "enemy_invulnerable",
    "player_tune",
    "ability_grant",
    "equip",
    "field_speed",
    "deck_rows",
    "deck_attack",
    "event 32 deck list row",
    "player_cast",
    "player_use_item",
    "player_attack",
    "deck_command_count",
    "deck_command_get",
    "deck_command",
    "reaction_take",
    "drive_change",
    "world_state",
    "world_state_set",
    "menu_flag",
    "menu_flag_set",
    "chest_bit",
    "chest_opened",
    "chest_opened_set",
    "puzzle_piece",
    "puzzle_piece_set",
    "synthesis_state",
    "synthesis_stock",
    "synthesis_stock_set",
    "shop_count",
    "shop_signal",
    "shop_goods",
    "shop_stock",
    "shop_open",
    "mission_state",
    "mission_name",
    "mission_start",
    "mission_stop",
    "player_exp_add",
    "form_level_set",
    "summon_level_set",
    "event 33 enemy appeared",
    "event 34 prize taken",
    "event 35 exp gained",
    "event 36 munny changed",
    "event 37 party down",
    "event 38 game over",
    "event 39 door",
    "event 40 summon",
    "event 41 limit",
    "event 42 ability learned",
    "event 43 item obtained",
    "event 44 mission",
    "exit_count",
    "exit_state",
    "exit_block",
    "room_fog_get",
    "room_fog_set",
    "room_fog_reset",
    "room_light_get",
    "room_light_set",
    "room_tint",
    "npc_hide",
    "chest_hide",
    "language",
    "text files",
    "volume_get",
    "sound_playing",
    "sound_voice_of",
    "music_stream",
    "screen_fade",
    "screen_flash",
    "camera_shake",
    "hud_clip_push",
    "hud_clip_pop",
    "hud_layer",
    "hud_screens",
    "hud_part_rect",
    "map_marker",
    "map_marker_clear",
    "video_open",
    "video_open_game",
    "video_texture",
    "video_state",
    "video_close",
    "model_shadows",
    "model_asset_clip_count",
    "model_asset_clip_ticks",
    "model_asset_clip",
    "effect_file",
    "effect_asset",
    "effect_file_state",
    "effect_element",
    "effect_start",
    "effect_start_on",
    "effect_move",
    "effect_face",
    "effect_scale",
    "effect_colour",
    "effect_stop",
    "effect_alive",
    "solid_box",
    "solid_clear",
    "enemy_act_count",
    "enemy_act_name",
    "enemy_freeze",
    "enemy_target",
    "enemy_act",
    "enemy_motion",
    "event 45 exit shut",
    // Host API 1.20.
    "action_state",
    "action_sticks",
    "binding_inputs",
    "clock_now",
    "camp_entry",
    "camp_page_state",
    "camp_page_close",
    "event 46 camp page",
    "other_body",
    // Host API 1.21.
    "players_fall_waits",
    "net_vpn_ip",
    "area_programs",
    "travel_program",
    "travel_cancel",
    "story_on",
    // Host API 1.22.
    "steam_state",
    "steam_name",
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

    /// The line has its verdict (a pass or a failure).
    fn done(&self, name: &str) -> bool {
        self.lines
            .iter()
            .any(|l| l.name == name && matches!(l.verdict, Verdict::Pass | Verdict::Fail))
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
        self.judge("asset_count", count == 11, format!("{count} (11 packed)"));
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

    /// The tour's enemy-side sphere on Sora, as 1.15's check places it.
    fn claw(&self, at: Vec3) -> Result<(), kh2mod::Error> {
        attack::enemy_sphere(
            CLAW,
            attack::ENEMY_DEFAULT,
            [at[0], at[1] + 60., at[2]],
            60.,
            1,
        )
    }

    /// Host API 1.16, from the field's tick 560 on: damage rates, hits
    /// kept off, Sora's speed and abilities, what he wears, the field's
    /// speed, the tour's rows in the command menu, and Sora's own commands
    /// asked from code.
    fn acts_1_16(&mut self, at: Vec3) {
        use kh2mod::Error::{Argument, Limit, Missing, Unavailable};
        use kh2mod::act::{self, Tune};
        use kh2mod::attack::Side;
        use kh2mod::save::{Slot, Worn};
        let tick = self.field;
        // Sora struck at no damage, then at the game's own again.
        if tick == 760 {
            let none = attack::damage_scale(Side::Sora, 0);
            let over = attack::damage_scale(Side::Sora, 1001);
            if none.is_ok() && over == Err(Argument) {
                self.note("damage_scale", Verdict::Seen, "Sora's at 0 %".into());
            } else {
                self.judge(
                    "damage_scale",
                    false,
                    format!("0 % {none:?}, 1001 % {over:?}"),
                );
            }
        }
        if (765..870).contains(&tick)
            && self.acts.zero.is_none()
            && self.claw(at) == Err(Unavailable)
        {
            self.note(
                "damage_scale",
                Verdict::Seen,
                "set and let go; this room has no battle to strike Sora in".into(),
            );
        }
        if tick == 870 {
            let back = attack::damage_scale(Side::Sora, 100);
            match self.acts.zero {
                Some(damage) => self.judge(
                    "damage_scale",
                    damage == 0 && back.is_ok(),
                    format!("at 0 % the tour's hit on Sora did {damage}"),
                ),
                None if self.waiting("damage_scale") => {
                    self.judge("damage_scale", false, "no hit reached Sora".into())
                }
                None => {}
            }
        }
        // No hit reaches Sora for two seconds; then one does again.
        if tick == 900 {
            let asked = attack::player_invulnerable(120);
            let none = attack::player_invulnerable(0);
            if asked.is_ok() && none == Err(Argument) {
                self.note(
                    "player_invulnerable",
                    Verdict::Seen,
                    "120 ticks asked".into(),
                );
            } else {
                self.judge(
                    "player_invulnerable",
                    false,
                    format!("120 ticks {asked:?}, 0 ticks {none:?}"),
                );
            }
        }
        if ((905..1000).contains(&tick) || (1040..1160).contains(&tick) && !self.acts.after)
            && self.claw(at) == Err(Unavailable)
        {
            self.note(
                "player_invulnerable",
                Verdict::Seen,
                "asked; this room has no battle to strike Sora in".into(),
            );
        }
        if tick == 1160
            && !matches!(
                self.acts,
                Acts {
                    shielded: false,
                    after: true,
                    ..
                }
            )
        {
            let (shielded, after) = (self.acts.shielded, self.acts.after);
            if self.waiting("player_invulnerable") || shielded {
                self.judge(
                    "player_invulnerable",
                    false,
                    format!("struck while kept from harm: {shielded}; struck after: {after}"),
                );
            }
        }
        // His speed held, and an ability; both let go two seconds later.
        if tick == 760 {
            let speed = act::tune(Tune::Speed, 150);
            let low = act::tune(Tune::Jump, 9);
            let high = act::tune(Tune::Fall, 501);
            self.judge(
                "player_tune",
                speed.is_ok() && low == Err(Argument) && high == Err(Argument),
                format!("speed 150 % {speed:?}, jump 9 % {low:?}, fall 501 % {high:?}"),
            );
            let ability = ["High Jump LV1", "High Jump", "Scan", "Guard"]
                .into_iter()
                .find_map(names::find);
            let none = act::grant_ability(0);
            match ability.map(|a| (a, act::grant_ability(a), act::grant_ability(a))) {
                Some((a, Ok(()), Ok(()))) if none == Err(Argument) => {
                    self.acts.held = Some(a);
                    self.note(
                        "ability_grant",
                        Verdict::Seen,
                        format!("ability {a} ({:?}) held", names::item(a)),
                    );
                }
                r => self.judge("ability_grant", false, format!("{r:?}, ability 0 {none:?}")),
            }
        }
        if tick == 900 {
            let _ = act::tune(Tune::Speed, 100);
            if let Some(a) = self.acts.held.take() {
                let (gone, again) = (act::drop_ability(a), act::drop_ability(a));
                self.judge(
                    "ability_grant",
                    gone && !again,
                    format!("ability {a} held two seconds; let go {gone}, twice {again}"),
                );
            }
        }
        // An accessory worn and taken off again, the stock as it was.
        if tick == 780 {
            let worn = save::equipment(Worn::Accessories).unwrap_or_default();
            let weapon = save::equipment(Worn::Weapon).and_then(|w| w.first().copied());
            let same = weapon.map(|w| save::equip(Slot::Keyblade, w));
            let far = save::equip(Slot::Accessory(15), 0);
            let wrong = names::find("Potion").map(|p| save::equip(Slot::Keyblade, p));
            let ring = (1..700u16).find(|&id| names::kind(id) == Some(15));
            let codes = same != Some(Err(Argument))
                && far == Err(Argument)
                && wrong.is_none_or(|w| w == Err(Argument) || w == Err(Missing));
            match (worn.first().copied(), ring) {
                (Some(before), Some(item)) if codes && before != item => {
                    let stock = save::item_count(item).unwrap_or(0);
                    let absent = if stock == 0 {
                        save::equip(Slot::Accessory(0), item)
                    } else {
                        Err(Missing)
                    };
                    let _ = save::set_item(item, stock.max(1));
                    if stock != 0 || absent == Err(Missing) {
                        self.later.push((tick + 3, Later::Wear { item, before, stock }));
                    } else {
                        self.judge("equip", false, format!("none in stock: {absent:?}"));
                    }
                }
                _ => self.note(
                    "equip",
                    if codes { Verdict::Seen } else { Verdict::Fail },
                    format!(
                        "the Keyblade he holds {same:?}, slot 15 {far:?}, a Potion as Keyblade {wrong:?}; no accessory slot to try"
                    ),
                ),
            }
        }
        // The field at half speed for a second, then still for 40 ticks.
        if tick == 1290 {
            let half = act::slow_motion(50, 60);
            let slow = act::slow_motion(5, 10);
            let long = act::slow_motion(50, 601);
            let stop = act::hit_stop(61);
            if half.is_ok() && [slow, long, stop].iter().all(|r| *r == Err(Argument)) {
                self.note(
                    "field_speed",
                    Verdict::Seen,
                    "half speed for 60 ticks".into(),
                );
            } else {
                self.judge(
                    "field_speed",
                    false,
                    format!("50 % {half:?}, 5 % {slow:?}, 601 ticks {long:?}, stop 61 {stop:?}"),
                );
            }
        }
        if tick == 1360 && act::hit_stop(40).is_err() {
            self.judge("field_speed", false, "a stop of 40 ticks refused".into());
        }
        if tick == 1363 {
            self.acts.stopped = Some(at);
        }
        if tick == 1396
            && let Some(was) = self.acts.stopped.take()
        {
            let moved = (0..3).map(|k| (at[k] - was[k]).abs()).fold(0., f32::max);
            self.judge(
                "field_speed",
                moved == 0.,
                format!("half speed, then a stop: over 33 of its ticks Sora moved {moved}"),
            );
        }
        // The tour's rows in the command menu for five seconds.
        if tick == 565 {
            let magic = deck::magic_rows(&["Tour spell"]);
            let items = deck::item_rows(&["Tour item"]);
            let many = deck::magic_rows(&["1", "2", "3", "4", "5"]);
            let label = deck::attack_label(Some("Tour"));
            let ok = magic.is_ok() && items.is_ok() && many == Err(Limit);
            self.note(
                "deck_rows",
                if ok { Verdict::Seen } else { Verdict::Fail },
                format!("a row in Magic {magic:?} and in Items {items:?}, five rows {many:?}"),
            );
            self.note(
                "deck_attack",
                if label.is_ok() {
                    Verdict::Seen
                } else {
                    Verdict::Fail
                },
                format!("the Attack row is the tour's: {label:?}"),
            );
        }
        if tick == 860 {
            let _ = deck::magic_rows(&[]);
            let _ = deck::item_rows(&[]);
            let _ = deck::attack_label(None);
        }
        // Sora's own commands from code. Fire first.
        // (Asked each tick for a second and a half: Sora is busy now and
        // then, as he is for the player's own press.)
        if (1120..1210).contains(&tick) && !self.done("player_cast") {
            match act::cast(act::Magic::Fire) {
                Ok(()) => {
                    self.acts.cast.get_or_insert(tick);
                    self.note("player_cast", Verdict::Seen, "Fire asked for".into());
                }
                Err(Missing) => {
                    self.note("player_cast", Verdict::Seen, "Fire is not learnt".into())
                }
                Err(Unavailable) => self.note(
                    "player_cast",
                    Verdict::Seen,
                    "Sora takes no command now".into(),
                ),
                Err(e) => self.judge("player_cast", false, format!("{e}")),
            }
        }
        if tick == 1410 {
            let slots = save::equipment(Worn::Items).unwrap_or_default();
            match slots.iter().copied().find(|&i| i != 0) {
                Some(item) => match act::use_item(item) {
                    Ok(()) => {
                        self.acts.item = Some((tick, item));
                        self.note(
                            "player_use_item",
                            Verdict::Seen,
                            format!("item {item} asked for"),
                        );
                    }
                    Err(Unavailable) => self.note(
                        "player_use_item",
                        Verdict::Seen,
                        "Sora takes no command now".into(),
                    ),
                    Err(e) => self.judge("player_use_item", false, format!("{e}")),
                },
                None => {
                    let none = act::use_item(1);
                    self.note(
                        "player_use_item",
                        if none == Err(Missing) {
                            Verdict::Seen
                        } else {
                            Verdict::Fail
                        },
                        format!("no item in his slots: {none:?}"),
                    );
                }
            }
        }
        // An attack he was seen to swing, with the Attack button held off
        // so the swing is the tour's.
        if tick == 1220 {
            control::block(control::ATTACK);
        }
        if (1235..1285).contains(&tick) && self.waiting("player_attack") {
            let record = self.acts.swing.unwrap_or(0);
            match (player::action(), self.acts.attack) {
                (player::Action::Attack(n) | player::Action::AirAttack(n), Some((since, r)))
                    if n == r =>
                {
                    self.judge(
                        "player_attack",
                        true,
                        format!(
                            "record {r}: he swings it {} ticks after the ask",
                            tick - since
                        ),
                    );
                }
                (player::Action::Attack(_) | player::Action::AirAttack(_), None) => {}
                (_, None) => match act::attack(record as u16) {
                    Ok(()) => self.acts.attack = Some((tick, record)),
                    Err(Unavailable) => {}
                    Err(e) => self.judge("player_attack", false, format!("{e}")),
                },
                _ => {}
            }
        }
        if tick == 1285 {
            control::block(0);
            if self.waiting("player_attack") {
                self.note(
                    "player_attack",
                    Verdict::Seen,
                    format!(
                        "record {:?} asked at {:?}; he did not swing it",
                        self.acts.swing, self.acts.attack
                    ),
                );
            }
        }
        // The second deck's commands as the game lists them.
        if tick == 880 {
            let count = kh2mod::sys::deck_command_count();
            let list = act::deck_commands();
            self.judge("deck_command_count", count >= 0, format!("{count}"));
            self.judge(
                "deck_command_get",
                list.len() == count as usize,
                format!("{list:?}"),
            );
            let none = act::deck_command(0xffff);
            self.note(
                "deck_command",
                if none == Err(Missing) {
                    Verdict::Seen
                } else {
                    Verdict::Fail
                },
                format!("a command the deck has not got: {none:?} (none of its own is decided)"),
            );
        }
        // A prompt of the tour's, taken by the tour as Triangle would.
        if (1470..1600).contains(&tick) && !self.done("reaction_take") {
            let yaw = player::yaw();
            let ahead = [
                at[0] + yaw.sin() * 60.,
                at[1] + 80.,
                at[2] + yaw.cos() * 60.,
            ];
            let _ = prompt::set(PROMPT_TAKEN, "API tour 1.16", ahead, 250.);
            if tick > 1480
                && let Some(command) = act::reaction()
            {
                self.note(
                    "reaction_take",
                    Verdict::Seen,
                    format!("command {command} taken"),
                );
            }
        }
        if tick == 1600 {
            prompt::clear(PROMPT_TAKEN);
            if self.waiting("reaction_take") {
                self.note(
                    "reaction_take",
                    Verdict::Seen,
                    "no command was offered".into(),
                );
            }
        }
        // Valor Form and back, with three bars lent to the gauge for it.
        if tick == 1604 {
            self.acts.gauge = save::drive_gauge();
            if self.acts.gauge.is_some_and(|g| g.1 < 3 && g.2 >= 3) {
                let _ = save::fill_drive_gauge(0, 3);
            }
        }
        if tick == 1610 {
            let none = act::drive(6);
            match act::drive(1) {
                Ok(()) if none == Err(Argument) => {
                    self.acts.drive = Some(tick);
                    self.note("drive_change", Verdict::Seen, "Valor Form asked for".into());
                }
                Err(Unavailable) if none == Err(Argument) => self.note(
                    "drive_change",
                    Verdict::Seen,
                    "Sora takes no command now".into(),
                ),
                r => self.judge("drive_change", false, format!("{r:?}, form 6 {none:?}")),
            }
        }
        if self.acts.drive.is_some_and(|since| tick == since + 180) {
            let _ = act::revert();
            if self.waiting("drive_change") | !self.done("drive_change") {
                self.note(
                    "drive_change",
                    Verdict::Seen,
                    "Valor Form asked for; the game left it, as it would the list's dimmed row"
                        .into(),
                );
            }
        }
        if self.acts.drive.is_some_and(|since| tick == since + 186)
            && let Some((part, level, _)) = self.acts.gauge.take()
            && save::drive_gauge().is_some_and(|g| g.1 > level)
        {
            let _ = save::fill_drive_gauge(part.min(99), level);
        }
        // A practice dummy kept from harm for two seconds under the tour's
        // own attack, then struck, then taken out again.
        if tick == 600 {
            let kinds = spawn::kinds();
            if let Some(kind) = kinds
                .iter()
                .find(|k| k.as_str() == "M_EX010")
                .or(kinds.first())
            {
                let _ = spawn::dummy(kind, [at[0], at[1], at[2] + 300.], 0.);
            }
        }
        if tick == 640 {
            let far = attack::enemy_invulnerable(0x7fff_fff0, 10);
            let all = enemies::all();
            let dummy = (0..all.len())
                .find(|i| enemies::state(*i).is_some_and(|s| s.brought))
                .map(|i| &all[i]);
            match dummy {
                Some(e) => {
                    let asked = attack::enemy_invulnerable(e.id, 120);
                    if asked.is_ok() && far == Err(Missing) {
                        self.acts.enemy = Some(e.id);
                    } else {
                        self.judge(
                            "enemy_invulnerable",
                            false,
                            format!("{asked:?}, an enemy that is not there {far:?}"),
                        );
                    }
                }
                None => self.note(
                    "enemy_invulnerable",
                    if far == Err(Missing) {
                        Verdict::Seen
                    } else {
                        Verdict::Fail
                    },
                    format!(
                        "no dummy could be brought in here; an enemy that is not there {far:?}"
                    ),
                ),
            }
        }
        if let Some(id) = self.acts.enemy
            && ((645..750).contains(&tick) || (780..880).contains(&tick))
            && let Some(e) = enemies::all().iter().find(|e| e.id == id)
        {
            let _ = attack::sphere(
                STRIKE + (tick >= 780) as u32,
                attack::DEFAULT,
                e.position,
                90.,
            );
        }
        if tick == 885
            && let Some(id) = self.acts.enemy.take()
        {
            let [during, after] = self.acts.enemy_hits;
            self.judge(
                "enemy_invulnerable",
                during == 0 && after > 0,
                format!("dummy {id}: {during} hits in its two seconds, {after} after"),
            );
            let _ = spawn::remove(id);
        }
    }

    /// Host API 1.17: the game's progress read, changed and put back.
    fn progress_1_17(&mut self) {
        use kh2mod::Error::{Argument, Limit, Missing, Unavailable};
        let tick = self.field;
        let world = world::area().map_or(0, |a| a.0);
        if tick == 430 {
            // The world map's record of this world: shown closed, then back.
            let before = save::world_state(world);
            let none = save::world_state(200);
            self.judge(
                "world_state",
                before.is_some() && none.is_none(),
                format!("world {world}: {before:?}; world 200 {none:?}"),
            );
            if let Some(b) = before {
                let to = if b == 1 { 2 } else { 1 };
                let set = save::set_world_state(world, to);
                let bad = save::set_world_state(world, 3);
                if set.is_ok() && bad == Err(Argument) {
                    self.progress.world = Some((b, to));
                } else {
                    self.judge(
                        "world_state_set",
                        false,
                        format!("{set:?}, state 3 {bad:?}"),
                    );
                }
            }
            // A menu flag, a chest's bit and a puzzle piece turned over.
            let flag = save::menu_flag(FLAG);
            self.judge(
                "menu_flag",
                flag.is_some() && save::menu_flag(100_000).is_none(),
                format!("flag {FLAG}: {flag:?}"),
            );
            if let Some(on) = flag
                && save::set_menu_flag(FLAG, !on).is_ok()
            {
                self.progress.flag = Some(on);
            }
            let bits = world::chest_bits();
            self.judge(
                "chest_bit",
                world::chests().is_some_and(|c| c.len() == bits.len()),
                format!("the room's chests: {bits:?}"),
            );
            let chest = save::chest_opened(CHEST);
            self.judge(
                "chest_opened",
                chest.is_some() && save::chest_opened(0).is_none(),
                format!("bit {CHEST}: {chest:?}; bit 0 is no chest"),
            );
            if let Some(on) = chest
                && save::set_chest_opened(CHEST, !on).is_ok()
            {
                self.progress.chest = Some(on);
            }
            let piece = save::puzzle_piece(PIECE.0, PIECE.1);
            match piece {
                Some(on) => {
                    self.note("puzzle_piece", Verdict::Seen, format!("{PIECE:?}: {on}"));
                    if save::set_puzzle_piece(PIECE.0, PIECE.1, !on).is_ok() {
                        self.progress.piece = Some(on);
                    }
                }
                None => {
                    let text = "this room has no camp menu to keep pieces".to_string();
                    self.note("puzzle_piece", Verdict::Seen, text.clone());
                    self.note("puzzle_piece_set", Verdict::Seen, text);
                }
            }
            // The workshop: its numbers, and three more of one material.
            let state = save::synthesis();
            self.judge("synthesis_state", state.is_some(), format!("{state:?}"));
            let material = (1..700u16).find(|&i| names::kind(i) == Some(0x10));
            let held = material.and_then(save::synthesis_stock);
            self.judge(
                "synthesis_stock",
                held.is_some() && save::synthesis_stock(1).is_none(),
                format!("material {material:?}: the Moogle holds {held:?}; item 1 is no material"),
            );
            if let (Some(m), Some(n)) = (material, held) {
                let set = save::set_synthesis_stock(m, n + 3);
                let over = save::set_synthesis_stock(m, 1000);
                let not = save::set_synthesis_stock(1, 1);
                if set.is_ok() && over == Err(Argument) && not == Err(Missing) {
                    self.progress.material = Some((m, n));
                } else {
                    self.judge(
                        "synthesis_stock_set",
                        false,
                        format!("{set:?}, 1000 {over:?}, no material {not:?}"),
                    );
                }
            }
            // The shops: what the first sells, and one item more.
            let shops = world::shops();
            self.judge("shop_count", true, format!("{} shops", shops.len()));
            match shops.first().copied() {
                Some(shop) => {
                    self.judge(
                        "shop_signal",
                        true,
                        format!("the first opens on signal {shop}"),
                    );
                    let goods = world::shop_goods(shop).unwrap_or_default();
                    let extra =
                        (1..700u16).find(|i| names::kind(*i) == Some(0) && !goods.contains(i));
                    self.note(
                        "shop_goods",
                        Verdict::Seen,
                        format!("shop {shop} sells {} items", goods.len()),
                    );
                    if let Some(item) = extra {
                        let add = save::shop_add(shop, item);
                        let not = save::shop_add(shop, 60_000);
                        if add.is_ok() && not == Err(Missing) {
                            self.progress.shop = Some((shop, item));
                        } else {
                            self.judge("shop_stock", false, format!("{add:?}, no item {not:?}"));
                        }
                    }
                }
                None => {
                    let text = "the room has no shop table (no camp menu)".to_string();
                    for name in ["shop_signal", "shop_goods", "shop_stock", "shop_open"] {
                        self.note(name, Verdict::Seen, text.clone());
                    }
                }
            }
            // An ability Sora has not, in an empty slot; one EXP; one munny.
            if let Some(slots) = save::ability_slots() {
                let free = slots.iter().position(|&s| s == 0);
                let new = (1..700u16).find(|&i| {
                    names::kind(i) == Some(names::ABILITY) && !slots.iter().any(|s| s & 0x7fff == i)
                });
                if let (Some(k), Some(a)) = (free, new)
                    && save::set_ability_slot(k as u8, a).is_ok()
                {
                    self.progress.slot = Some((k as u8, a));
                }
            }
            let exp = save::stats().map(|s| s.exp);
            let add = save::add_exp(1);
            let none = save::add_exp(0);
            match (add, exp) {
                (Ok(()), Some(e)) if none == Err(Argument) => self.progress.exp = Some(e),
                (Err(Unavailable), _) => self.note(
                    "player_exp_add",
                    Verdict::Seen,
                    "this room keeps no EXP".into(),
                ),
                _ => self.judge("player_exp_add", false, format!("{add:?}, 0 EXP {none:?}")),
            }
            if let Some(m) = save::munny()
                && save::set_munny(m + 1).is_ok()
            {
                self.progress.munny = Some(m);
            }
            // The mission: none here, and one the game has not got.
            let mission = world::mission();
            self.judge(
                "mission_state",
                true,
                match &mission {
                    Some(m) => format!("{:?}, timer {:?}, counts {:?}", m.state, m.timer, m.counts),
                    None => "the room runs no mission".into(),
                },
            );
            self.judge(
                "mission_name",
                mission.as_ref().is_none_or(|m| !m.name.is_empty()),
                format!("{:?}", mission.as_ref().map(|m| m.name.as_str())),
            );
            let bad = session::mission_start("no mission!");
            let ask = session::mission_start("NO_SUCH_MISSION");
            let twice = session::mission_start("NO_SUCH_MISSION");
            match (mission.is_some(), ask) {
                (true, Err(Unavailable)) => self.note(
                    "mission_start",
                    Verdict::Seen,
                    "refused while the room's own mission runs".into(),
                ),
                (false, Ok(())) if bad == Err(Argument) && twice == Err(Limit) => self.note(
                    "mission_start",
                    Verdict::Seen,
                    "a mission the game has not got asked for".into(),
                ),
                _ => self.judge(
                    "mission_start",
                    false,
                    format!("{ask:?}, a bad name {bad:?}, twice {twice:?}"),
                ),
            }
            self.judge(
                "mission_stop",
                !session::mission_stop(),
                "no mod's mission to drop".into(),
            );
            // Levels only go up: the level a form has is taken, one below
            // it and one past the top are not.
            let form = save::form(1);
            let (same, top) = (
                form.map(|f| save::set_form_level(1, f.level)),
                save::set_form_level(1, 8),
            );
            let fair = match (form, same) {
                (Some(f), Some(r)) if f.owned => r.is_ok(),
                (Some(_), Some(r)) => r == Err(Missing),
                _ => true,
            };
            let raise = settings::value("tour.levels").unwrap_or(0) > 0;
            let raised = form
                .filter(|f| raise && f.owned)
                .map(|f| save::set_form_level(1, f.level + 1));
            self.judge(
                "form_level_set",
                fair && top == Err(Argument),
                format!(
                    "Valor {form:?}: its own level {same:?}, level 8 {top:?}, one more {raised:?}"
                ),
            );
            let summon = save::summon_level();
            let (same, top) = (
                summon.map(|s| save::set_summon_level(s.0)),
                save::set_summon_level(0),
            );
            let raised = summon
                .filter(|_| raise)
                .map(|s| save::set_summon_level(s.0 + 1));
            self.judge(
                "summon_level_set",
                same.is_none_or(|r| r.is_ok()) && top == Err(Argument),
                format!("the summons {summon:?}: their own level {same:?}, level 0 {top:?}, one more {raised:?}"),
            );
        }
        // With the option, one of the game's missions started here.
        if tick == 432 {
            let number = settings::value("tour.mission").unwrap_or(0);
            if number > 0 && world::mission().is_none() {
                let prefix: String = world::area_name().chars().take(2).collect();
                let name = format!(
                    "{}{:02}_MS{}",
                    prefix.to_uppercase(),
                    number / 1000,
                    number % 1000
                );
                let r = session::mission_start(&name);
                if r.is_ok() {
                    self.progress.mission = Some(tick);
                }
                self.note(
                    "mission_start",
                    Verdict::Seen,
                    format!("{name} asked for: {r:?}"),
                );
            }
        }
        if tick == 434 {
            let p = std::mem::take(&mut self.progress);
            if let Some((before, to)) = p.world {
                let now = save::world_state(world);
                let back = save::set_world_state(world, before);
                self.judge(
                    "world_state_set",
                    now == Some(to) && back.is_ok(),
                    format!("world {world} from {before} to {to}: now {now:?}; put back"),
                );
            }
            if let Some(was) = p.flag {
                let now = save::menu_flag(FLAG);
                let back = save::set_menu_flag(FLAG, was);
                self.judge(
                    "menu_flag_set",
                    now == Some(!was) && back.is_ok(),
                    format!("flag {FLAG} from {was} to {now:?}; put back"),
                );
            }
            if let Some(was) = p.chest {
                let now = save::chest_opened(CHEST);
                let back = save::set_chest_opened(CHEST, was);
                self.judge(
                    "chest_opened_set",
                    now == Some(!was) && back.is_ok(),
                    format!("bit {CHEST} from {was} to {now:?}; put back"),
                );
            }
            if let Some(was) = p.piece {
                let now = save::puzzle_piece(PIECE.0, PIECE.1);
                let back = save::set_puzzle_piece(PIECE.0, PIECE.1, was);
                self.judge(
                    "puzzle_piece",
                    now == Some(!was),
                    format!("{PIECE:?} was {was}, now {now:?}"),
                );
                self.judge(
                    "puzzle_piece_set",
                    now == Some(!was) && back.is_ok(),
                    "turned over and put back".into(),
                );
            }
            if let Some((m, n)) = p.material {
                let now = save::synthesis_stock(m);
                let back = save::set_synthesis_stock(m, n);
                self.judge(
                    "synthesis_stock_set",
                    now == Some(n + 3) && back.is_ok(),
                    format!("material {m} from {n} to {now:?}; put back"),
                );
            }
            if let Some((shop, item)) = p.shop {
                let goods = world::shop_goods(shop).unwrap_or_default();
                let last = goods.last().copied();
                let out = save::shop_remove(shop, item);
                self.note(
                    "shop_goods",
                    if last == Some(item) {
                        Verdict::Pass
                    } else {
                        Verdict::Fail
                    },
                    format!(
                        "shop {shop} sells {} items, the tour's item {item} last: {last:?}",
                        goods.len()
                    ),
                );
                self.progress.shop = Some((shop, item));
                if out.is_err() {
                    self.judge("shop_stock", false, format!("taking it out {out:?}"));
                }
            }
            if let Some((k, _)) = p.slot {
                let _ = save::set_ability_slot(k, 0);
            }
            if let Some(before) = p.exp {
                let now = save::stats().map(|s| s.exp);
                self.judge(
                    "player_exp_add",
                    now == Some(before + 1),
                    format!("EXP {before}, one added: {now:?}"),
                );
            }
            if let Some(m) = p.munny {
                let _ = save::set_munny(m);
            }
            self.progress.mission = p.mission;
        }
        if tick == 500 && settings::value("tour.levels").unwrap_or(0) > 0 {
            log::info(&format!(
                "tour: levels after the raise: Valor {:?}, the summons {:?}",
                save::form(1),
                save::summon_level()
            ));
        }
        if tick == 436
            && let Some((shop, item)) = self.progress.shop.take()
        {
            let gone = world::shop_goods(shop).is_some_and(|g| !g.contains(&item));
            let back = save::shop_reset(shop, item);
            self.judge(
                "shop_stock",
                gone && back.is_ok(),
                format!(
                    "item {item} added to shop {shop}, then taken out: gone {gone}; let go {back:?}"
                ),
            );
            // With the option, the shop's screen (it holds the field: the
            // tour's later checks wait until it is closed).
            if settings::value("tour.shop").unwrap_or(0) > 0 {
                let r = control::shop_open(shop);
                self.judge("shop_open", r.is_ok(), format!("shop {shop}: {r:?}"));
            } else {
                let none = control::shop_open(-5);
                self.note(
                    "shop_open",
                    if none == Err(Missing) {
                        Verdict::Seen
                    } else {
                        Verdict::Fail
                    },
                    format!(
                        "a shop that is none {none:?}; set the tour's Shop option to see one open"
                    ),
                );
            }
        }
        // A mission the tour started: read for three seconds, then dropped.
        if let Some(since) = self.progress.mission {
            if tick == since + 60 {
                let m = world::mission();
                log::info(&format!("tour: the mission the tour started: {m:?}"));
                self.note(
                    "mission_state",
                    if m.is_some() {
                        Verdict::Pass
                    } else {
                        Verdict::Fail
                    },
                    format!("{m:?}"),
                );
            }
            if tick == since + 180 {
                let stopped = session::mission_stop();
                log::info(&format!("tour: the tour's mission dropped: {stopped}"));
                self.judge(
                    "mission_stop",
                    stopped,
                    format!("the tour's mission dropped: {stopped}"),
                );
            }
            if tick >= since + 184 {
                let gone = world::mission().is_none();
                self.judge(
                    "mission_start",
                    gone,
                    format!("started, read and dropped; gone {gone}"),
                );
                self.progress.mission = None;
            }
        }
    }

    /// Host API 1.19, on any screen: the mod's text in two languages, the
    /// clip stack, the layers, the other screens, and what each function
    /// says of a file the mod has not or cannot use.
    fn start_1_19(&mut self) {
        use kh2mod::Error::{Argument, Io, Limit, Missing, Unavailable};
        use kh2mod::sys;
        let french = text::Text::load_from("text", "fr");
        let english = text::Text::load_from("text", "us");
        let round = french.with("round", &[("n", "2"), ("total", "5")]);
        self.judge(
            "text files",
            round == "Manche 2 sur 5"
                && french.get("only_english") == "English only"
                && english.get("title") == "API Tour"
                && english.get("nothing") == "nothing",
            format!(
                "fr: {round:?}, {:?}; us: {:?}",
                french.get("only_english"),
                english.get("title")
            ),
        );
        // Sixteen deep, and no deeper.
        let pushed: Vec<_> = (0..17)
            .map(|i| hud::clip_push(i as f32, i as f32, 600., 400.))
            .collect();
        self.judge(
            "hud_clip_push",
            pushed[..16].iter().all(Result::is_ok) && pushed[16] == Err(Limit),
            format!("16 deep, the 17th {:?}", pushed[16]),
        );
        let popped: Vec<_> = (0..17).map(|_| hud::clip_pop()).collect();
        self.judge(
            "hud_clip_pop",
            popped[..16].iter().all(Result::is_ok) && popped[16] == Err(Unavailable),
            format!("16 popped, one more {:?}", popped[16]),
        );
        let layers = [
            hud::layer(hud::Layer::Under),
            hud::layer(hud::Layer::Top),
            hud::layer(hud::Layer::Over),
        ];
        let far = sys::hud_layer(3);
        self.judge(
            "hud_layer",
            layers.iter().all(Result::is_ok) && far == -1,
            format!("{layers:?}, layer 3 {far}"),
        );
        let screens = hud::screens(hud::ON_CUTSCENE | hud::ON_ENDING | hud::ON_GUMMI_SHIP);
        let far = sys::hud_screens(8);
        self.judge(
            "hud_screens",
            screens.is_ok() && far == -1,
            format!("{screens:?}, screen 8 {far}"),
        );
        let none = music::stream("sounds/none.ogg", 1., 0, false);
        let other = music::stream("data/hello.txt", 1., 0, false);
        if none != Err(Missing) || other != Err(Io) {
            self.judge(
                "music_stream",
                false,
                format!("no file {none:?}, a text file {other:?}"),
            );
        }
        let none = video::Video::open("videos/none.mp4", 1.).err();
        let other = video::Video::open("data/hello.txt", 1.).err();
        if none != Some(Missing) || other != Some(Io) {
            self.judge(
                "video_open",
                false,
                format!("no file {none:?}, a text file {other:?}"),
            );
        }
        let bad = video::Video::open_game("a/b", 1.).err();
        if bad != Some(Argument) {
            self.judge("video_open_game", false, format!("the name a/b {bad:?}"));
        }
        let flag = model::Asset::load("models/flag.glb");
        if flag.is_err() {
            self.judge("model_asset_clip", false, format!("flag.glb {flag:?}"));
        }
        self.shows.flag = flag.ok();
        model::shadows(true);
        self.note(
            "model_shadows",
            Verdict::Seen,
            "asked: the game's model beside Sora casts its shadow where it has one".into(),
        );
    }

    /// Host API 1.20, on any screen: the clock, the tour's own binding as
    /// the player has it, and its entry in the camp menu.
    fn start_1_20(&mut self) {
        use kh2mod::Error::{Argument, Unavailable};
        use kh2mod::input::Bound;
        let now = clock::now();
        let utc = now.utc();
        // (2023-11-14 22:13:20 UTC was a Tuesday.)
        let known = clock::date_time(1_700_000_000);
        let known_ok = (known.year, known.month, known.day) == (2023, 11, 14)
            && (known.hour, known.minute, known.second, known.weekday) == (22, 13, 20, 2);
        self.judge(
            "clock_now",
            utc.year >= 2025 && known_ok && now.offset_minutes.is_none_or(|m| m.abs() <= 16 * 60),
            format!(
                "{:04}-{:02}-{:02} {:02}:{:02} UTC, local {:?} min ahead",
                utc.year, utc.month, utc.day, utc.hour, utc.minute, now.offset_minutes
            ),
        );
        let inputs = self.toggle.inputs();
        let mut far = [7i32; 2];
        // SAFETY: two writable numbers.
        let none = unsafe { kh2mod::sys::binding_inputs(99, far.as_mut_ptr()) };
        self.judge(
            "binding_inputs",
            matches!(inputs[0], Bound::Key(_) | Bound::Pad(_)) && none == -1,
            format!("{inputs:?} (F8 unless the player changed it), binding 99 {none}"),
        );
        let long = hud::camp::entry("A long label!", "");
        let made = hud::camp::entry("API Tour", "The tour's own page, from host API 1.20.");
        self.judge(
            "camp_entry",
            long == Err(Argument) && made.is_ok(),
            format!("made {made:?}, 13 characters {long:?}"),
        );
        // No other player is in the tour's game: the answers alone.
        let body = [players::body(1, false), players::body(1, true)];
        let far = players::body(0, false);
        self.judge(
            "other_body",
            body.iter().all(Result::is_ok) && far == Err(Argument),
            format!("slot 1 {body:?}, slot 0 (this game's own Sora) {far:?}"),
        );
        let waits = [
            players::set_fall_waits(true),
            players::set_fall_waits(false),
        ];
        self.judge(
            "players_fall_waits",
            waits.iter().all(Result::is_ok),
            format!("on and off {waits:?}"),
        );
        // This PC on a VPN or not: both are right.
        let vpn = kh2mod::net::vpn_ip();
        self.note("net_vpn_ip", Verdict::Seen, format!("{vpn:?}"));
        let programs = session::programs();
        self.judge(
            "area_programs",
            programs.is_some(),
            format!("map, battle and event {programs:?}"),
        );
        // (Only a refusal: a travel would end the tour's room.)
        let bad = session::travel_program(2, 20, 0, [-2, 0, 0]);
        self.judge(
            "travel_program",
            bad == Err(Argument),
            format!("a program of -2 {bad:?}"),
        );
        session::travel_cancel();
        self.note("travel_cancel", Verdict::Seen, "nothing was asked".into());
        let story = session::story_on();
        self.note("story_on", Verdict::Seen, format!("{story}"));
        // Steam in this build or not, open or closed: all are right. (The
        // name is the player's: the log says only how long it is.)
        let (state, name) = match kh2mod::online::steam() {
            Steam::NotBuilt => ("not in this build", 0),
            Steam::Off => ("off", 0),
            Steam::On(name) => ("on", name.chars().count()),
        };
        self.note("steam_state", Verdict::Seen, state.into());
        self.note("steam_name", Verdict::Seen, format!("{name} letters"));
        let closed = hud::camp::close();
        self.judge(
            "camp_page_state",
            !hud::camp::page_open() && closed == Err(Unavailable),
            format!("shut at the start, closing it {closed:?}"),
        );
    }

    /// Host API 1.20's event: the tour's camp page opened, then closed.
    fn hear_1_20(&mut self, e: &Event) {
        let Event::CampPage { open } = *e else { return };
        if open {
            self.shows.page_heard = true;
            self.note("event 46 camp page", Verdict::Seen, "opened".into());
        } else {
            self.judge(
                "event 46 camp page",
                self.shows.page_heard && !hud::camp::page_open(),
                format!("opened {}, then closed", self.shows.page_heard),
            );
        }
    }

    /// Host API 1.20, every tick: the game's actions, and the tour's camp
    /// page while the player has it open (Cancel, or a second and a half
    /// in a run nobody plays, closes it).
    fn every_tick_1_20(&mut self) {
        let a = input::actions();
        let (walk, look) = input::action_sticks();
        if !self.done("action_state") {
            self.judge(
                "action_state",
                a.pressed & !a.held == 0 && a.released & a.held == 0 && a.held >> 16 == 0,
                format!(
                    "held {:#x} pressed {:#x} released {:#x}",
                    a.held, a.pressed, a.released
                ),
            );
            let in_range = walk.iter().chain(&look).all(|v| (-1. ..=1.).contains(v));
            self.judge(
                "action_sticks",
                in_range,
                format!("move {walk:?} camera {look:?}"),
            );
        }
        if a.pressed != 0 {
            self.note(
                "action_state",
                Verdict::Seen,
                format!("pressed {:#x} (held {:#x})", a.pressed, a.held),
            );
        }
        if !hud::camp::page_open() {
            self.shows.page_ticks = 0;
            return;
        }
        self.shows.page_ticks += 1;
        if self.shows.page_ticks == 1 {
            self.judge(
                "camp_page_state",
                true,
                "open: the player chose the entry".into(),
            );
        }
        let _ = hud::layer(hud::Layer::Top);
        hud::rect(340., 180., 600., 360., Color(12, 20, 60, 235));
        hud::rect(340., 180., 600., 4., Color(120, 170, 255, 255));
        hud::text(372., 204., 30., Color::WHITE, "API Tour");
        hud::text(
            372.,
            260.,
            18.,
            Color::WHITE,
            "A page of the mod's own, behind its entry in the camp menu.",
        );
        hud::text(
            372.,
            292.,
            18.,
            Color::WHITE,
            &format!("Open for {} ticks. Move {walk:?}.", self.shows.page_ticks),
        );
        hud::text(372., 492., 18., Color::WHITE, "Cancel: back to the menu");
        let _ = hud::layer(hud::Layer::Over);
        if a.pressed(action::CANCEL) || self.shows.page_ticks >= 90 {
            let closed = hud::camp::close();
            self.judge(
                "camp_page_close",
                closed.is_ok(),
                format!("{closed:?} after {} ticks", self.shows.page_ticks),
            );
        }
    }

    /// Host API 1.19, every tick: the player's language and volumes once
    /// the game has them, the video in its corner, and a box under the
    /// game's gauge with a word over everything.
    fn every_tick_1_19(&mut self) {
        if !self.done("language")
            && let Some(code) = text::language()
        {
            let known = ["us", "fr", "gr", "it", "sp", "jp"].contains(&code.as_str());
            self.judge("language", known, code);
        }
        if !self.done("volume_get")
            && let Some(v) = sound::volumes()
        {
            let far = kh2mod::sys::volume_get(4);
            self.judge("volume_get", far == -1, format!("{v:?}, volume 4 {far}"));
        }
        let [left, _, right, bottom] = hud::canvas();
        for (video, corner) in [(self.shows.video, 0.), (self.shows.game_video, 200.)] {
            let Some(video) = video else { continue };
            if matches!(
                video.state(),
                video::State::Playing { .. } | video::State::Ended { .. }
            ) {
                hud::image(
                    video.texture(),
                    right - 208. - corner,
                    bottom - 124.,
                    192.,
                    108.,
                    Color::WHITE,
                );
            }
        }
        if self.shown
            && let Ok(Some([x, y, w, h])) = hud::part_rect(hud::Part::Gauge)
        {
            let under = hud::layer(hud::Layer::Under);
            hud::rect(x - 6., y - 6., w + 12., h + 12., Color(40, 90, 200, 110));
            let top = hud::layer(hud::Layer::Top);
            hud::text(
                left + 16.,
                bottom - 22.,
                13.,
                Color::WHITE,
                "API tour: top layer",
            );
            let over = hud::layer(hud::Layer::Over);
            if !self.shows.layers {
                self.shows.layers = true;
                log::info(&format!("tour: layers drawn: {under:?} {top:?} {over:?}"));
            }
        }
    }

    /// Host API 1.19 in the field: one of the game's spell effects beside
    /// Sora and on him, moved, tinted and stopped; the camera shaken, the
    /// screen flashed and dimmed; marks on the map; a video and a music
    /// file of the tour's own; where the game's HUD parts are; whether a
    /// sound still plays; the strip's animation.
    fn shows_1_19(&mut self, at: Vec3) {
        use kh2mod::Error::{Argument, Io, Limit, Missing, Unavailable};
        use kh2mod::sys;
        if let Some(flag) = self.shows.flag {
            // (Turning, so its sway is seen from any side.)
            let turn = self.field as f32 * 0.02;
            let place = model::place([at[0] + 150., at[1], at[2] + 150.], turn, 1.);
            let drawn = flag.animate(&place, 0, self.field as f32, model::LOOP);
            if self.waiting("model_asset_clip") || drawn.is_err() {
                let far = flag.animate(&place, 999, 0., 0);
                self.judge(
                    "model_asset_clip",
                    drawn.is_ok() && far == Err(Argument),
                    format!("{drawn:?}, clip 999 {far:?}"),
                );
            }
            if !self.shows.clips_read {
                match (flag.clips(), self.gem.map(model::Asset::clips)) {
                    (Ok(Some(clips)), Some(Ok(Some(gem)))) => {
                        self.shows.clips_read = true;
                        self.judge(
                            "model_asset_clip_count",
                            clips.len() == 1 && gem.is_empty(),
                            format!("flag.glb {}, gem.glb {}", clips.len(), gem.len()),
                        );
                        self.judge(
                            "model_asset_clip_ticks",
                            clips.first() == Some(&60),
                            format!("{clips:?} (a second: 60)"),
                        );
                    }
                    (Err(e), _) | (_, Some(Err(e))) => {
                        self.shows.clips_read = true;
                        self.judge("model_asset_clip_count", false, format!("{e}"));
                    }
                    _ => {}
                }
            }
        }
        let Some(tick) = self.field.checked_sub(SHOW_AT) else {
            return;
        };
        if tick == 0 {
            // Where the game's HUD parts are.
            let parts = [
                hud::Part::Gauge,
                hud::Part::CommandMenu,
                hud::Part::Map,
                hud::Part::Info,
                hud::Part::Target,
                hud::Part::Member1,
                hud::Part::Member2,
            ]
            .map(hud::part_rect);
            let [l, t, r, b] = hud::canvas();
            // (A part sliding in or out may stick out of the canvas.)
            let inside = |p: &Result<Option<[f32; 4]>, kh2mod::Error>| match p {
                Ok(Some([x, y, w, h])) => {
                    *w > 0. && *h > 0. && x + w > l && *x < r && y + h > t && *y < b
                }
                Ok(None) => true,
                Err(_) => false,
            };
            let far = {
                let mut o = [0f32; 4];
                // SAFETY: four writable floats.
                unsafe { sys::hud_part_rect(7, o.as_mut_ptr()) }
            };
            self.judge(
                "hud_part_rect",
                matches!(parts[0], Ok(Some(_))) && parts.iter().all(inside) && far == -1,
                format!(
                    "gauge {:.0?}, menu {:.0?}, map {:.0?}, info {:.0?}, target {:.0?}, members {:.0?} {:.0?}; part 7 {far}",
                    parts[0], parts[1], parts[2], parts[3], parts[4], parts[5], parts[6]
                ),
            );
            // Two marks on the map, and no more than 32.
            let here = hud::map_marker(1, at, Color::rgb(255, 220, 60));
            let north = hud::map_marker(2, [at[0], at[1], at[2] + 400.], Color::rgb(255, 60, 60));
            let more: Vec<_> = (100..131)
                .map(|k| hud::map_marker(k, at, Color::WHITE))
                .collect();
            let cleared = (100..130).all(|k| hud::map_marker_clear(k).is_ok());
            self.judge(
                "map_marker",
                here.is_ok()
                    && north.is_ok()
                    && more[..30].iter().all(Result::is_ok)
                    && more[30] == Err(Limit)
                    && cleared,
                format!("{here:?} {north:?}, the 33rd {:?}", more[30]),
            );
            let shaken = camera::shake(12., 40);
            let far = camera::shake(1000., 40);
            self.judge(
                "camera_shake",
                shaken.is_ok() && far == Err(Argument),
                format!("{shaken:?}, strength 1000 {far:?}"),
            );
            let flashed = hud::flash(Color::WHITE.with_alpha(170), 24);
            let far = hud::flash(Color::WHITE, 601);
            self.judge(
                "screen_flash",
                flashed.is_ok() && far == Err(Argument),
                format!("{flashed:?}, 601 ticks {far:?}"),
            );
            // The game's effect file, and files that are none.
            let file = effect::File::game(GAME_EFFECTS);
            let again = effect::File::game(GAME_EFFECTS);
            let bad = effect::File::game("magic/../x");
            self.note(
                "effect_file",
                if file.is_ok() && file == again && bad == Err(Argument) {
                    Verdict::Wait
                } else {
                    Verdict::Fail
                },
                format!("{file:?}, again {again:?}, a path with .. {bad:?}"),
            );
            self.shows.file = file.ok();
            let none = effect::File::asset("effects/none.pax");
            let other = effect::File::asset("data/hello.txt");
            self.judge(
                "effect_asset",
                none == Err(Missing) && other == Err(Io),
                format!("no file {none:?}, a text file {other:?}"),
            );
            // The tour's video and one of the game's movies; no third.
            let video = video::Video::open("videos/bars.mp4", 0.4);
            let game = video::Video::open_game(GAME_MOVIE, 0.);
            let third = video::Video::open("videos/bars.mp4", 0.4).err();
            match video {
                Ok(v) => {
                    self.shows.video = Some(v);
                    let texture = v.texture();
                    self.judge("video_texture", texture.0 > 0, format!("{texture:?}"));
                    if !self.done("video_open") {
                        self.note(
                            "video_open",
                            if game.is_err() || third == Some(Limit) {
                                Verdict::Wait
                            } else {
                                Verdict::Fail
                            },
                            format!("{v:?}, a third {third:?}"),
                        );
                    }
                }
                Err(e) => self.judge("video_open", false, format!("{e}")),
            }
            match game {
                Ok(v) => self.shows.game_video = Some(v),
                Err(e) => self.judge("video_open_game", false, format!("{GAME_MOVIE}: {e}")),
            }
            // A short sound: it plays now and is over in two seconds.
            self.shows.beep = self.beep.map(|b| b.play(0.3, 1., 0.));
            let voices = [
                sound::voice_of(sound::Speaker::Sora, 8, 0, 0.4, 1., 0.),
                sound::voice_of(sound::Speaker::Member(0), 8, 0, 0.4, 1., 0.),
                sound::voice_of(sound::Speaker::Member(1), 8, 0, 0.4, 1., 0.),
            ];
            let far = sound::voice_of(sound::Speaker::Member(7), 8, 0, 0.4, 1., 0.);
            self.note(
                "sound_voice_of",
                if far.is_none() {
                    Verdict::Seen
                } else {
                    Verdict::Fail
                },
                format!(
                    "Sora {:?}, members {:?} {:?}, member 8 {far:?}",
                    voices[0], voices[1], voices[2]
                ),
            );
        }
        if tick == 1 {
            let now = self.shows.beep.map(sound::Voice::playing);
            if now != Some(true) {
                self.judge(
                    "sound_playing",
                    false,
                    format!("a tick after it was played: {now:?}"),
                );
            }
        }
        if tick == 120 && !self.done("sound_playing") {
            let now = self.shows.beep.map(sound::Voice::playing);
            self.judge(
                "sound_playing",
                now == Some(false),
                format!("true as it played, two seconds on {now:?}"),
            );
        }
        // The effect file once it is read: its elements, and two effects.
        if let (Some(file), None) = (self.shows.file, &self.shows.elements) {
            match file.elements() {
                Ok(Some(elements)) => {
                    self.judge("effect_file", true, format!("{GAME_EFFECTS} is {file:?}"));
                    self.judge(
                        "effect_file_state",
                        !elements.is_empty(),
                        format!("{} elements", elements.len()),
                    );
                    // (The tour's first effect file: number 1.)
                    let first = sys::effect_element(1, 0);
                    let far = sys::effect_element(1, elements.len() as i32);
                    self.judge(
                        "effect_element",
                        elements.first().map(|e| i32::from(*e)) == Some(first) && far == -1,
                        format!(
                            "{:?}; past the last {far}",
                            &elements[..elements.len().min(8)]
                        ),
                    );
                    if let Some(&element) = elements.first() {
                        let here = file.start(element, [at[0], at[1] + 100., at[2] + 150.], 0.);
                        let none = (0..=u16::MAX).find(|e| !elements.contains(e));
                        let missing = none.map(|e| file.start(e, at, 0.));
                        self.judge(
                            "effect_start",
                            here.is_ok() && missing.is_none_or(|m| m == Err(Missing)),
                            format!("element {element}: {here:?}; one it has not {missing:?}"),
                        );
                        let on = file.start_on(element, effect::On::Sora, None);
                        let nobody = file.start_on(element, effect::On::Enemy(0x0fff_ffff), None);
                        self.judge(
                            "effect_start_on",
                            on.is_ok() && nobody == Err(Missing),
                            format!("on Sora {on:?}, on no enemy {nobody:?}"),
                        );
                        if let (Ok(here), Ok(on)) = (here, on) {
                            self.shows.effects = Some((here, on, self.field));
                        }
                    }
                    self.shows.elements = Some(elements);
                }
                Ok(None) if tick > 300 => {
                    self.shows.elements = Some(Vec::new());
                    self.judge(
                        "effect_file_state",
                        false,
                        "still being read after 5 s".into(),
                    );
                }
                Ok(None) => {}
                Err(e) => {
                    self.shows.elements = Some(Vec::new());
                    for name in [
                        "effect_file",
                        "effect_file_state",
                        "effect_element",
                        "effect_start",
                        "effect_start_on",
                        "effect_move",
                        "effect_face",
                        "effect_scale",
                        "effect_colour",
                        "effect_stop",
                        "effect_alive",
                    ] {
                        self.note(
                            name,
                            Verdict::Seen,
                            format!("this game has no {GAME_EFFECTS}: {e}"),
                        );
                    }
                }
            }
        }
        if let Some((here, on, since)) = self.shows.effects {
            match self.field - since {
                2 => {
                    let alive = (here.alive(), on.alive());
                    if alive != (true, true) {
                        self.judge("effect_alive", false, format!("two ticks in: {alive:?}"));
                    }
                    let moved = here.move_to([at[0] + 100., at[1] + 100., at[2] + 150.]);
                    let faced = here.face([1., 0., 0.]);
                    let scaled = here.scale([1.5; 3]);
                    let tinted = here.color(Color(120, 160, 255, 255));
                    let none = [
                        sys::effect_move(0, 0., 0., 0.),
                        sys::effect_face(0, 1., 0., 0.),
                        sys::effect_scale(0, 1., 1., 1.),
                        sys::effect_colour(0, -1),
                    ];
                    self.judge(
                        "effect_move",
                        moved.is_ok() && none[0] == -4,
                        format!("{moved:?}, no effect {}", none[0]),
                    );
                    let flat = here.face([0.; 3]);
                    self.judge(
                        "effect_face",
                        faced.is_ok() && none[1] == -4 && flat == Err(Argument),
                        format!("{faced:?}, no effect {}, no direction {flat:?}", none[1]),
                    );
                    let huge = here.scale([1000.; 3]);
                    self.judge(
                        "effect_scale",
                        scaled.is_ok() && none[2] == -4 && huge == Err(Argument),
                        format!("{scaled:?}, no effect {}, 1000 times {huge:?}", none[2]),
                    );
                    self.judge(
                        "effect_colour",
                        tinted.is_ok() && none[3] == -4,
                        format!("{tinted:?}, no effect {}", none[3]),
                    );
                }
                // (One on Sora ends with his next motion, as the game's own
                // do: it is stopped while it surely runs.)
                10 => {
                    let stopped = on.stop();
                    let none = sys::effect_stop(0, 0);
                    self.note(
                        "effect_stop",
                        if stopped.is_ok() && none == -4 {
                            Verdict::Wait
                        } else {
                            Verdict::Fail
                        },
                        format!("on Sora {stopped:?}, no effect {none}"),
                    );
                }
                50 => {
                    let faded = here.fade_out(20);
                    let far = sys::effect_stop(1, 601);
                    self.judge(
                        "effect_stop",
                        faded.is_ok() && far == -1,
                        format!("stopped on Sora, faded out {faded:?}, over 601 ticks {far}"),
                    );
                }
                110 if !self.done("effect_alive") => {
                    let alive = (here.alive(), on.alive());
                    self.judge(
                        "effect_alive",
                        alive == (false, false),
                        format!("true as they ran; a second after their end {alive:?}"),
                    );
                }
                _ => {}
            }
        }
        // The video: it plays at its size and comes to its end.
        if let Some(v) = self.shows.video {
            let state = v.state();
            match state {
                video::State::Playing { width, height, .. } if !self.shows.played => {
                    self.shows.played = true;
                    self.judge("video_open", true, format!("{v:?} plays"));
                    self.note(
                        "video_state",
                        if (width, height) == (128, 72) {
                            Verdict::Wait
                        } else {
                            Verdict::Fail
                        },
                        format!("{state:?}"),
                    );
                }
                video::State::Ended { .. } | video::State::Failed => {
                    let ended = matches!(state, video::State::Ended { .. });
                    self.judge("video_open", ended, format!("{state:?}"));
                    self.judge(
                        "video_state",
                        ended && self.shows.played,
                        format!("128 x 72 as it played, then {state:?}"),
                    );
                    v.close();
                    let after = v.state();
                    let texture = v.texture();
                    self.judge(
                        "video_close",
                        after == video::State::Failed && texture.0 < 0,
                        format!("after it: {after:?}, {texture:?}"),
                    );
                    self.shows.video = None;
                }
                _ if tick > 600 => {
                    self.judge("video_state", false, format!("ten seconds on: {state:?}"));
                    v.close();
                    self.shows.video = None;
                }
                _ => {}
            }
        }
        if let Some(v) = self.shows.game_video {
            let state = v.state();
            if state != video::State::Opening && self.waiting("video_open_game") {
                self.note(
                    "video_open_game",
                    Verdict::Seen,
                    format!("{GAME_MOVIE}: {state:?}"),
                );
            }
            // (Two seconds of it in its corner.)
            if state == video::State::Failed || tick > 240 {
                v.close();
                self.shows.game_video = None;
            }
        }
        match tick {
            // (After the tour's other music has stopped, at 480.)
            140 if !self.done("music_stream") => {
                let played = music::stream("sounds/tune.ogg", 0.6, 10, false);
                self.judge(
                    "music_stream",
                    played.is_ok(),
                    format!("tune.ogg {played:?}"),
                );
            }
            200 => {
                let dimmed = hud::fade(Color::BLACK.with_alpha(150), 20);
                let far = hud::fade(Color::BLACK, 601);
                self.judge(
                    "screen_fade",
                    dimmed.is_ok() && far == Err(Argument),
                    format!("{dimmed:?}, 601 ticks {far:?}"),
                );
            }
            250 => {
                let _ = hud::fade(Color::BLACK.with_alpha(0), 20);
            }
            300 => {
                let cleared = [hud::map_marker_clear(1), hud::map_marker_clear(2)];
                let none = hud::map_marker_clear(1);
                self.judge(
                    "map_marker_clear",
                    cleared.iter().all(Result::is_ok) && none == Err(Unavailable),
                    format!("{cleared:?}, again {none:?}"),
                );
            }
            _ => {}
        }
    }

    /// The events host API 1.17 added.
    /// Host API 1.18: the room's exits read and one shut, its fog, tint
    /// and lights changed and put back, a person and a chest hidden, a
    /// solid box Sora is stood on, and an enemy frozen, turned on a party
    /// member and made to start an act and a motion.
    fn room_1_18(&mut self, at: Vec3) {
        use kh2mod::Error::{Argument, Missing, Unavailable};
        let tick = self.field - ROOM_AT;
        if tick == 0 {
            // The exits, and the first one shut.
            let exits = world::exits();
            self.judge(
                "exit_count",
                exits.is_some(),
                format!("{:?} exits", exits.as_ref().map(Vec::len)),
            );
            // The first exit with a zone to stand in.
            let with_zone = exits
                .as_ref()
                .and_then(|e| e.iter().position(|e| e.open && e.half != [0.; 3]));
            match with_zone.map(|i| (i, exits.as_ref().unwrap()[i])) {
                Some((i, e)) => {
                    self.note("exit_state", Verdict::Seen, format!("exit {i}: {e:?}"));
                    let shut = room::block_exit(i, true);
                    let none = room::block_exit(9999, true);
                    if shut.is_ok() && none == Err(Argument) {
                        self.room.exit = Some((at, i, (e.world, e.area)));
                    } else {
                        self.judge("exit_block", false, format!("{shut:?}, exit 9999 {none:?}"));
                    }
                }
                None => {
                    for name in ["exit_state", "exit_block"] {
                        self.note(
                            name,
                            Verdict::Seen,
                            "this room has no exit with a zone".into(),
                        );
                    }
                }
            }
            // The fog made red, the tint cold, one light row changed.
            let fog = world::room_fog();
            self.judge("room_fog_get", fog.is_ok(), format!("{fog:?}"));
            let neutral = room::set_fog(world::Fog {
                colour: [128; 3],
                near: 100.,
                far: 5000.,
                min: 0.,
                max: 255.,
            });
            match fog {
                Ok(Some(own)) => {
                    let set = room::set_fog(world::Fog {
                        colour: [220, 40, 40],
                        max: own.max.max(160.),
                        ..own
                    });
                    self.judge(
                        "room_fog_set",
                        set.is_ok() && neutral == Err(Argument),
                        format!("red {set:?}; the game's \"no fog\" setting {neutral:?}"),
                    );
                }
                _ => self.note(
                    "room_fog_set",
                    Verdict::Seen,
                    format!("this room has no fog of its own ({neutral:?})"),
                ),
            }
            let tint = room::tint([96, 96, 176]);
            self.judge("room_tint", tint.is_ok(), format!("a cold tint {tint:?}"));
            self.room.lights = world::room_lights();
            self.judge(
                "room_light_get",
                self.room.lights.is_some(),
                format!("row 0 {:?}", self.room.lights.map(|l| l[0])),
            );
            let lit = room::set_light(0, [255, 64, 64, 128]);
            let past = room::set_light(16, [0; 4]);
            if lit.is_err() || past != Err(Argument) {
                self.judge("room_light_set", false, format!("{lit:?}, row 16 {past:?}"));
            }
            // The room's first person and first chest hidden.
            let people = world::npcs().map_or(0, |n| n.len());
            let hid = room::hide_npc(0, true);
            if people == 0 {
                self.judge(
                    "npc_hide",
                    hid == Err(Argument),
                    format!("no people here: {hid:?}"),
                );
            } else if hid.is_err() {
                self.judge("npc_hide", false, format!("{hid:?}"));
            }
            let chests = world::chests().map_or(0, |c| c.len());
            let hid = room::hide_chest(0, true);
            let past = room::hide_chest(chests, true);
            self.judge(
                "chest_hide",
                (chests == 0 && hid == Err(Argument) || chests > 0 && hid.is_ok())
                    && past == Err(Argument),
                format!("{chests} chests: the first {hid:?}, one past the last {past:?}"),
            );
        }
        if tick == 3 {
            // What the game shows of them a tick later.
            if let Some((_, i, _)) = self.room.exit {
                let shut = world::exits().and_then(|e| e.get(i).map(|e| e.mod_shut));
                if shut != Some(true) {
                    self.judge("exit_block", false, format!("shut, but read back {shut:?}"));
                    self.room.exit = None;
                }
            }
            if self.waiting("room_light_set") {
                let own = world::room_lights();
                self.judge(
                    "room_light_set",
                    own == self.room.lights,
                    "row 0 set; the room's own table still reads as its own".into(),
                );
            }
            if self.waiting("npc_hide") {
                let hidden = world::npcs().and_then(|n| n.first().map(|n| n.hidden));
                self.judge(
                    "npc_hide",
                    hidden == Some(true),
                    format!("the first person reads hidden: {hidden:?}"),
                );
            }
        }
        // Sora stood in the shut exit for a few ticks, then back.
        if tick == 5
            && let Some((_, i, _)) = self.room.exit
            && let Some(e) = world::exits().and_then(|e| e.get(i).copied())
        {
            control::set_position(e.centre);
        }
        if tick == 12
            && let Some((back, _, to)) = self.room.exit
        {
            let here = world::area();
            control::set_position(back);
            self.judge(
                "exit_block",
                self.room.shut_heard,
                format!(
                    "Sora stood in the exit to {to:?} and is still in {here:?}; event 45 {}",
                    if self.room.shut_heard {
                        "came"
                    } else {
                        "did not come (the exit's zone may ask for a facing)"
                    }
                ),
            );
        }
        if tick == 16
            && let Some((_, i, _)) = self.room.exit.take()
        {
            let _ = room::block_exit(i, false);
        }
        // A box above Sora, and Sora dropped on it.
        if tick == 20 {
            let centre = [at[0], at[1] + 300., at[2]];
            let put = room::solid_box(BOX, centre, [120., 20., 120.], 0.);
            let thin = room::solid_box(BOX + 1, centre, [0.5, 20., 20.], 0.);
            match put {
                Ok(()) if thin == Err(Argument) => {
                    self.room.box_top = Some((centre[1] + 20., at));
                }
                Err(Unavailable) => {
                    for name in ["solid_box", "solid_clear"] {
                        self.note(
                            name,
                            Verdict::Seen,
                            "this room's collision takes no shapes".into(),
                        );
                    }
                }
                _ => self.judge(
                    "solid_box",
                    false,
                    format!("{put:?}, a half size of 0.5 {thin:?}"),
                ),
            }
        }
        if tick == 22
            && let Some((top, back)) = self.room.box_top
        {
            control::set_position([back[0], top + 60., back[2]]);
        }
        if tick == 70
            && let Some((top, _)) = self.room.box_top
        {
            self.judge(
                "solid_box",
                (at[1] - top).abs() < 15.,
                format!("the box's top is at {top:.0}; Sora stands at {:.0}", at[1]),
            );
            let cleared = room::solid_clear(BOX);
            let again = room::solid_clear(BOX);
            if !cleared || again {
                self.judge(
                    "solid_clear",
                    false,
                    format!("the first {cleared}, the second {again}"),
                );
            }
        }
        if tick == 130
            && let Some((top, back)) = self.room.box_top.take()
            && self.waiting("solid_clear")
        {
            self.judge(
                "solid_clear",
                at[1] < top - 100.,
                format!(
                    "the box gone, Sora fell from {top:.0} to {:.0} (he stood at {:.0} before)",
                    at[1], back[1]
                ),
            );
        }
        // An enemy with a script, brought in for this: its acts read, then
        // held still.
        if tick == 24 {
            let kinds = spawn::kinds();
            if let Some(kind) = kinds
                .iter()
                .find(|k| k.as_str() == "M_EX010")
                .or(kinds.first())
            {
                let _ = spawn::enemy(kind, [at[0], at[1], at[2] + 250.], 0.);
            }
        }
        if tick == 40 {
            let found = enemies::all()
                .into_iter()
                .filter(|e| e.alive)
                .find_map(|e| {
                    let acts = enemies::acts(e.id);
                    (!acts.is_empty()).then_some((e, acts))
                });
            match found {
                Some((e, acts)) => {
                    self.judge(
                        "enemy_act_count",
                        enemies::acts(0x7fff_fff0).is_empty(),
                        format!("{:?} has {} acts", e.name, acts.len()),
                    );
                    self.note("enemy_act_name", Verdict::Seen, format!("{acts:?}"));
                    log::info(&format!("api-tour: the acts of {:?}: {acts:?}", e.name));
                    let hold = spawn::freeze(e.id, 60);
                    let long = spawn::freeze(e.id, 601);
                    let none = spawn::freeze(0x7fff_fff0, 10);
                    if hold.is_ok() && long == Err(Argument) && none == Err(Missing) {
                        // (Held from harm too: a blow would change its act.)
                        let _ = attack::enemy_invulnerable(e.id, 80);
                        self.room.held = Some((e.id, e.position, 0));
                    } else {
                        self.judge(
                            "enemy_freeze",
                            false,
                            format!("{hold:?}, 601 ticks {long:?}, no such enemy {none:?}"),
                        );
                    }
                    // Turned on the first party member, where there is one.
                    let party = party::members().map_or(0, |m| m.len());
                    let aimed = spawn::target(e.id, Some(0));
                    let past = spawn::target(e.id, Some(3));
                    self.judge(
                        "enemy_target",
                        (aimed.is_ok() || aimed == Err(Missing)) && past == Err(Argument),
                        format!("{party} members: the first {aimed:?}, a fourth {past:?}"),
                    );
                }
                None => {
                    for name in [
                        "enemy_act_count",
                        "enemy_act_name",
                        "enemy_freeze",
                        "enemy_target",
                        "enemy_act",
                        "enemy_motion",
                    ] {
                        self.note(
                            name,
                            Verdict::Seen,
                            "no enemy with a script is in the room".into(),
                        );
                    }
                }
            }
        }
        let state_of = |id: u32| {
            let all = enemies::all();
            let i = all.iter().position(|e| e.id == id)?;
            Some((all[i].position, enemies::state(i)?))
        };
        if tick == 44
            && let Some((id, _, _)) = self.room.held
            && let Some((place, state)) = state_of(id)
        {
            self.room.held = Some((id, place, state.elapsed));
            if !state.frozen {
                self.judge("enemy_freeze", false, format!("held, but reads {state:?}"));
            }
        }
        if tick == 90
            && let Some((id, place, elapsed)) = self.room.held
        {
            match state_of(id) {
                Some((now, state)) if self.waiting("enemy_freeze") => {
                    let moved = (0..3).map(|k| (now[k] - place[k]).abs()).fold(0., f32::max);
                    self.judge(
                        "enemy_freeze",
                        moved < 0.5 && state.elapsed == elapsed,
                        format!(
                            "46 ticks held (and kept from harm): moved {moved:.1}, its motion at {} then {}",
                            elapsed, state.elapsed
                        ),
                    );
                }
                _ => {}
            }
        }
        // Let go (the hold ran out at 100): one of its acts, then a motion.
        if tick == 110
            && let Some((id, _, _)) = self.room.held
        {
            let _ = spawn::target(id, None);
            let acts = enemies::acts(id);
            let now = state_of(id).and_then(|s| s.1.act);
            // Not an act that ends it or waits on the room's events.
            let unsafe_name = |n: &str| {
                let n = n.to_ascii_lowercase();
                [
                    "dead", "die", "leave", "freeze", "event", "appear", "end", "kill",
                ]
                .iter()
                .any(|w| n.contains(w))
            };
            let pick = (0..acts.len()).find(|&i| Some(i as u32) != now && !unsafe_name(&acts[i]));
            match pick {
                Some(i) => match spawn::act(id, i) {
                    Ok(()) if spawn::act(id, acts.len()) == Err(Argument) => {
                        self.room.act = Some(i);
                    }
                    other => self.judge("enemy_act", false, format!("act {i}: {other:?}")),
                },
                None => self.note(
                    "enemy_act",
                    Verdict::Seen,
                    format!("no other act to start among {acts:?}"),
                ),
            }
        }
        if tick == 112
            && let Some((id, _, _)) = self.room.held
            && let Some(i) = self.room.act
        {
            let now = state_of(id).and_then(|s| s.1.act);
            let name = enemies::acts(id).get(i).cloned().unwrap_or_default();
            if now == Some(i as u32) {
                self.judge("enemy_act", true, format!("act {i} {name:?} runs"));
            } else {
                self.note(
                    "enemy_act",
                    Verdict::Seen,
                    format!("act {i} {name:?} asked; two ticks on its script is in {now:?}"),
                );
            }
        }
        if tick == 150
            && let Some((id, _, _)) = self.room.held
        {
            let before = state_of(id).map(|s| s.1.motion);
            let slot = if before == Some(0) { 1 } else { 0 };
            let played = spawn::motion(id, slot);
            self.note(
                "enemy_motion",
                if played.is_ok() {
                    Verdict::Seen
                } else {
                    Verdict::Fail
                },
                format!("slot {slot} asked ({played:?}); it played {before:?}"),
            );
        }
        if tick == 151
            && let Some((id, _, _)) = self.room.held.take()
        {
            let now = state_of(id).map(|s| s.1.motion);
            log::info(&format!(
                "api-tour: after enemy_motion the enemy plays {now:?}"
            ));
            // (The tour's own enemy leaves.)
            if state_of(id).is_some_and(|s| s.1.brought) {
                let _ = spawn::remove(id);
            }
        }
        // Everything put back.
        if tick == 180 {
            room::reset_fog();
            self.note(
                "room_fog_reset",
                Verdict::Seen,
                "the room's own fog asked back".into(),
            );
            let _ = room::tint([128; 3]);
            let _ = room::reset_light(0);
            let _ = room::hide_npc(0, false);
            let _ = room::hide_chest(0, false);
        }
    }

    fn hear_1_17(&mut self, e: &Event) {
        use kh2mod::events::MissionEvent;
        match *e {
            Event::EnemyAppeared { enemy, at } => self.note(
                "event 33 enemy appeared",
                Verdict::Seen,
                format!("enemy {enemy} at {:.0?}", at),
            ),
            Event::PrizeTaken { kind, by } => self.note(
                "event 34 prize taken",
                Verdict::Seen,
                format!("kind {kind} by {by}"),
            ),
            Event::ExpGained { gained, total } => self.note(
                "event 35 exp gained",
                Verdict::Seen,
                format!("{gained} more, {total} in all"),
            ),
            Event::MunnyChanged { change, now } => self.note(
                "event 36 munny changed",
                Verdict::Seen,
                format!("{change:+}, now {now}"),
            ),
            Event::PartyDown { character, down } => self.note(
                "event 37 party down",
                Verdict::Seen,
                format!("character {character} down {down}"),
            ),
            Event::GameOver { retry } => self.note(
                "event 38 game over",
                Verdict::Seen,
                format!("retry {retry}"),
            ),
            Event::Door {
                world,
                area,
                entrance,
            } => self.note(
                "event 39 door",
                Verdict::Seen,
                format!("to world {world} area {area} entrance {entrance}"),
            ),
            Event::Summon { began, command } => self.note(
                "event 40 summon",
                Verdict::Seen,
                format!("command {command} began {began}"),
            ),
            Event::Limit { began, command } => self.note(
                "event 41 limit",
                Verdict::Seen,
                format!("command {command} began {began}"),
            ),
            Event::AbilityLearned { ability } => self.note(
                "event 42 ability learned",
                Verdict::Seen,
                format!("{ability} ({:?})", names::item(ability)),
            ),
            Event::ItemObtained { item, from } => self.note(
                "event 43 item obtained",
                Verdict::Seen,
                format!("{item} ({:?}) from {from:?}", names::item(item)),
            ),
            Event::Mission { state, id, code } => {
                self.note(
                    "event 44 mission",
                    Verdict::Seen,
                    format!("{state:?}, id {id}, code {code}"),
                );
                if state == MissionEvent::NotFound {
                    self.judge(
                        "mission_start",
                        true,
                        "the game has no such mission: told so".into(),
                    );
                }
            }
            _ => {}
        }
    }

    /// What the game's events say of the tour's 1.16 asks.
    fn hear_1_16(&mut self, e: &Event) {
        use kh2mod::events::Who;
        let tick = self.field;
        match *e {
            Event::Hit {
                damage,
                target: Who::Sora,
                attacker: Who::Mod,
                ..
            } => {
                if (765..=875).contains(&tick) {
                    self.acts.zero.get_or_insert(damage);
                } else if (905..=1018).contains(&tick) {
                    self.acts.shielded = true;
                } else if (1040..=1165).contains(&tick) && !self.acts.after {
                    self.acts.after = true;
                    let shielded = self.acts.shielded;
                    self.judge(
                        "player_invulnerable",
                        !shielded,
                        format!(
                            "no hit in its two seconds: {}; struck again after",
                            !shielded
                        ),
                    );
                }
            }
            Event::Hit {
                target: Who::Enemy(id),
                attacker: Who::Mod,
                ..
            } if self.acts.enemy == Some(id) => {
                self.acts.enemy_hits[(tick >= 775) as usize] += 1;
            }
            Event::DeckListRow { list, row } => {
                self.note(
                    "event 32 deck list row",
                    Verdict::Seen,
                    format!("{list:?} row {row}"),
                );
                match list {
                    deck::List::Attack => self.judge(
                        "deck_attack",
                        row == 0,
                        "the tour's Attack row decided".into(),
                    ),
                    _ => self.judge(
                        "deck_rows",
                        row == 0,
                        format!("{list:?}: the tour's row decided"),
                    ),
                }
            }
            Event::MagicCast { magic: 0, level } if self.acts.cast.is_some() => {
                let since = tick - self.acts.cast.take().unwrap_or(tick);
                self.judge(
                    "player_cast",
                    true,
                    format!("Fire (level {level}) cast {since} ticks after the first ask"),
                );
            }
            Event::ItemUsed { item } if self.acts.item.is_some_and(|i| i.1 == item) => {
                let since = tick - self.acts.item.take().map_or(tick, |i| i.0);
                self.judge(
                    "player_use_item",
                    true,
                    format!("item {item} used {since} ticks after the ask"),
                );
            }
            Event::PromptTaken { key } if key == PROMPT_TAKEN => {
                prompt::clear(PROMPT_TAKEN);
                self.judge("reaction_take", true, "the tour took its own prompt".into());
            }
            Event::DriveForm { form: 1, before } if self.acts.drive.is_some() => {
                let since = tick - self.acts.drive.unwrap_or(tick);
                self.judge(
                    "drive_change",
                    true,
                    format!("Valor Form from {before}, {since} ticks after the ask"),
                );
            }
            _ => {}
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
            self.hear_1_16(&e);
            self.hear_1_17(&e);
            self.hear_1_20(&e);
            if let Event::ExitShut { world, area } = e {
                self.room.shut_heard = true;
                self.note(
                    "event 45 exit shut",
                    Verdict::Seen,
                    format!("the exit to world {world} area {area}"),
                );
            }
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
                Later::Wear {
                    item,
                    before,
                    stock,
                } => {
                    let had = save::item_count(item).unwrap_or(0);
                    match save::equip(save::Slot::Accessory(0), item) {
                        Ok(()) => self.later.push((
                            self.field + 3,
                            Later::Wearing {
                                item,
                                before,
                                stock,
                                had,
                            },
                        )),
                        Err(e) => {
                            let _ = save::set_item(item, stock);
                            self.judge("equip", false, format!("accessory {item}: {e}"));
                        }
                    }
                }
                Later::Wearing {
                    item,
                    before,
                    stock,
                    had,
                } => {
                    let now =
                        save::equipment(save::Worn::Accessories).and_then(|a| a.first().copied());
                    let left = save::item_count(item).unwrap_or(0);
                    self.judge(
                        "equip",
                        now == Some(item) && left + 1 == had,
                        format!("accessory {item}: he wears {now:?}; stock {had} then {left}"),
                    );
                    let _ = save::equip(save::Slot::Accessory(0), before);
                    self.later
                        .push((self.field + 3, Later::Unworn { item, stock }));
                }
                Later::Unworn { item, stock } => {
                    let _ = save::set_item(item, stock);
                }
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
        let toggle = Binding::new("Hide the tour", Some(Key::F8), None).ok_or("no binding left")?;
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
            acts: Acts::default(),
            progress: Progress::default(),
            room: Room::default(),
            shows: Shows::default(),
        };
        tour.at_start();
        tour.start_1_19();
        tour.start_1_20();
        Ok(tour)
    }

    fn tick(&mut self) {
        self.hear();
        self.every_tick();
        self.every_tick_1_19();
        self.every_tick_1_20();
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
            if self.acts.swing.is_none()
                && let player::Action::Attack(n) = player::action()
            {
                self.acts.swing = Some(n);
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
            if self.field >= 560 {
                self.acts_1_16(at);
            }
            if (430..=520).contains(&self.field) || self.progress.mission.is_some() {
                self.progress_1_17();
            }
            if (ROOM_AT..=ROOM_AT + 200).contains(&self.field) {
                self.room_1_18(at);
            }
            if self.field >= 30 {
                self.shows_1_19(at);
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
        // (Out of the way for four seconds, so its models, effects, marks
        // and video can be seen.)
        if self.shown && !(280..520).contains(&self.field) {
            self.draw();
        }
    }
}

export_mod!(Tour);
