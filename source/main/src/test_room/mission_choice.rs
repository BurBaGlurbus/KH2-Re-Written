//! The list a mission's end opens (FUN_1403a3540 → FUN_1403ad480 /
//! FUN_1402e4c20): a mode-8 pause definition of 14mission.bar's `slct`. A
//! cup cleared again ends with 0x9c, which opens definition 0x1a: result 4
//! (sys.bar 0x0ab2) and result 3 (0x0ab1). The result handler
//! (FUN_14031dd70 → FUN_1403a3dd0) tears the mission down and jumps by the
//! area's entry for 0x8b (result 3; a Coliseum mission's world work starts
//! again, FUN_1403e68f0) or 0x8d (result 4, after reset kind 9). The list is
//! exclusive: only a choice closes it.
use super::camp_menu::CampRes;
use super::room_state::Game;
use super::{area_reset, enemy_gallery, enemy_script};
use bevy::prelude::*;
use data::bar;
use data::pause_definition::{self, Definition};
use data::probe_source::ProbeSource;
use visual::hud::SystemFont;
use visual::menu_screen::Menu2ld;
use visual::overlay::Ui2dFrame;
use visual::pause_definition::Menu as List;
use visual::sprite_player::Sheet as SpriteSheet;
use visual::{field_command_menu, hud, menu_screen};

/// The definition a repeat clear opens.
pub const REPEAT_CLEAR_MENU: u16 = 0x1a;
/// The definition a failed mission of the kinds 2, 0x1e and 0x23 opens
/// (FUN_1403fc7a0 mode 3), with the same two rows.
pub const FAILED_MENU: u16 = 0x21;

/// `pause.2ld`, the definitions, sys.bar's texts for one, the font.
pub struct Source {
    pause: Menu2ld,
    definitions: Vec<Definition>,
    font: SystemFont,
    sys: data::path_lookup::Found,
}

impl Source {
    fn load(source: &ProbeSource) -> Result<Self, Box<dyn std::error::Error>> {
        let mut library = data::path_lookup::Library::open(source)?;
        let locate = |name: &str| library.find(name).ok_or_else(|| format!("{name} absent"));
        let pause = locate("menu/us/pause.2ld")?;
        let image = locate("msg/us/fontimage.bar")?;
        let info = locate("msg/us/fontinfo.bar")?;
        let sys = locate("msg/us/sys.bar")?;
        let pause = menu_screen::load(source, pause.index, pause.ordinal, pause.name_hash)?;
        let missions = library.read("14mission.bar")?;
        let slct = bar::read_bar(&missions)?
            .entries
            .into_iter()
            .find(|e| e.entry_type == 2)
            .ok_or("pause definition table absent")?;
        let definitions = pause_definition::read(
            missions
                .get(slct.offset as usize..slct.offset as usize + slct.size as usize)
                .ok_or("pause definition table exceeds its file")?,
        )?;
        let font = hud::load_system_font(
            source,
            (image.index, image.ordinal, image.name_hash),
            (info.index, info.ordinal, info.name_hash),
        )?;
        Ok(Self {
            pause,
            definitions,
            font,
            sys,
        })
    }
}

/// The open list: its definition id and the mission kind it closed.
pub struct Open {
    id: u16,
    menu: List,
    coliseum: bool,
}

#[derive(Resource, Default)]
pub struct MissionChoice {
    src: Option<Source>,
    failed: bool,
    art: usize,
    font: usize,
    pub open: Option<Open>,
}

impl MissionChoice {
    /// The list holds the field.
    pub fn up(&self) -> bool {
        self.open.is_some()
    }
}

/// FUN_1403a3dd0: the signal of the area entry a result jumps by.
pub fn result_signal(result: u16) -> Option<i32> {
    match result {
        3 => Some(0x8b),
        4 => Some(0x8d),
        _ => None,
    }
}

/// `KH2RW_MISSION_CHOICE=<tick>:<down presses>`: an unattended run moves
/// down that many rows and decides at the tick.
fn autoplay_choice(tick: u64) -> Option<u64> {
    let v = visual::env::var("KH2RW_MISSION_CHOICE").map(str::to_owned)?;
    let (at, downs) = v.split_once(':')?;
    let at: u64 = at.trim().parse().ok()?;
    let downs: u64 = downs.trim().parse().ok()?;
    if tick + 1 < at || tick > at + 4 * downs + 4 {
        return None;
    }
    let step = tick.checked_sub(at)?;
    // A press every fourth tick: the downs, then decide.
    Some(match (step % 4, step / 4) {
        (0, k) if k < downs => 0x20,
        (0, k) if k == downs => 0x4,
        _ => 0,
    })
}

#[allow(clippy::too_many_arguments)]
pub fn tick(
    choice: Option<ResMut<MissionChoice>>,
    camp: Option<Res<CampRes>>,
    mut game: ResMut<Game>,
    gallery: Res<enemy_gallery::EnemyGallery>,
    mut frame: ResMut<Ui2dFrame>,
    mut images: ResMut<Assets<Image>>,
    mut commands: Commands,
) {
    let Some(mut choice) = choice else {
        commands.insert_resource(MissionChoice::default());
        return;
    };
    let choice = &mut *choice;
    let tick = game.tick;
    if choice.open.is_none() {
        let Some((id, coliseum)) = game.mission_state.choice_wanted.take() else {
            return;
        };
        if choice.src.is_none() && !choice.failed {
            match Source::load(&gallery.source) {
                Ok(src) => {
                    if let Some((t, scale)) = src.pause.texture_for(0, 0) {
                        let (rgba, size) = (t.rgba.clone(), t.size);
                        choice.art = frame.add_sheet(&mut images, rgba, size, scale);
                    }
                    choice.font = frame.add_sheet(
                        &mut images,
                        src.font.rgba.clone(),
                        src.font.size,
                        src.font.texel_scale as f32,
                    );
                    choice.src = Some(src);
                }
                Err(e) => {
                    eprintln!("Mission choice unavailable: {e}");
                    choice.failed = true;
                }
            }
        }
        let Some(src) = choice.src.as_ref() else {
            return;
        };
        let Some(definition) = pause_definition::find(&src.definitions, id).cloned() else {
            game.event(serde_json::json!({"event":"mission_choice_missing","tick":tick,"id":id}));
            return;
        };
        let ids: Vec<u32> = definition
            .items
            .iter()
            .map(|i| u32::from(i.message))
            .collect();
        let texts = hud::load_messages(
            &gallery.source,
            src.sys.index,
            src.sys.ordinal,
            src.sys.name_hash,
            &ids,
        )
        .unwrap_or_else(|_| vec![Vec::new(); ids.len()]);
        choice.open = Some(Open {
            id,
            menu: List::new(&definition, texts, 0, false, None),
            coliseum,
        });
        game.event(serde_json::json!({"event":"mission_choice_open","tick":tick,"id":id}));
    }
    let (Some(open), Some(src)) = (choice.open.as_mut(), choice.src.as_ref()) else {
        return;
    };
    // The list moves on the repeat mask and decides on the press, so an
    // unattended press is both.
    let (pressed, repeat) = match (game.unattended.autoplay.is_some(), autoplay_choice(tick)) {
        (true, Some(p)) => (p, p),
        // [Test aid] The story drive takes the row whose signal its step
        // waits for (a Struggle match's "again" is a step of the walk, its
        // leaving the next), and the leaving row when no row is waited for.
        // Without it the list stayed up until the room's run ended.
        (true, None) if super::story_drive::enabled() && tick.is_multiple_of(10) => {
            let results = open.menu.results();
            let wanted = super::story_drive::waits_for();
            let row = results
                .iter()
                .position(|&r| wanted.is_some() && result_signal(r) == wanted)
                .or_else(|| results.iter().position(|&r| r == 4))
                .unwrap_or(0);
            let p = open.menu.press_toward(row);
            game.event(serde_json::json!({"event":"story_drive_choice","tick":tick,
                "wanted":wanted,"row":row,"results":results,"press":p}));
            (p, p)
        }
        _ => camp
            .as_ref()
            .map_or((0, 0), |c| (c.pad.pressed, c.pad.repeat)),
    };
    let seq = &src.pause.layout.sequences[0];
    open.menu.update_sprites(seq);
    let out = open.menu.frame(seq, pressed, repeat);
    // The field stands still under it.
    super::other_players::count_held_tick(&mut game);
    for n in out.sounds {
        game.sound_requests.sound_queue.push((n, "mission_choice"));
    }
    let Some(result) = out.picked else {
        return;
    };
    let (id, coliseum) = (open.id, open.coliseum);
    choice.open = None;
    let signal = result_signal(result);
    game.event(
        serde_json::json!({"event":"mission_choice_picked","tick":tick,"id":id,
        "result":result,"signal":signal}),
    );
    match result {
        // FUN_1403e68f0 for a Coliseum mission: the cup starts again.
        3 if coliseum => {
            if let Ok(mut t) = enemy_script::fighters_teamwork().lock() {
                for word in [1, 3, 5, 6] {
                    t.world_work[word] = 0;
                }
            }
            area_reset::apply(&mut game, 0xc);
        }
        4 => area_reset::apply(&mut game, 9),
        _ => {}
    }
    if let Some(signal) = signal {
        game.world_signals.story_signals.push((signal, -1));
    }
}

/// The list over the field.
pub fn present(choice: Option<Res<MissionChoice>>, mut frame: ResMut<Ui2dFrame>) {
    let Some(choice) = choice else { return };
    let (Some(open), Some(src)) = (choice.open.as_ref(), choice.src.as_ref()) else {
        return;
    };
    let seq = &src.pause.layout.sequences[0];
    let font = field_command_menu::Font {
        widths: &src.font.widths,
        pad: 1,
    };
    let draws = open.menu.draw(seq, &font);
    for (sheet, quads) in draws.below.into_iter().chain(draws.above) {
        let slot = match sheet {
            SpriteSheet::Art(_) => choice.art,
            SpriteSheet::Font => choice.font,
            SpriteSheet::Icon => continue,
        };
        frame.draws.push((slot, quads));
    }
}
