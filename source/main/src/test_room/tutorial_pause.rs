//! Start while a field tutorial is up (field-tutorial research §3).
//!
//! WINDOW_SYSTEM_TUTORIAL's constructor (FUN_1403bb600) pushes pause
//! definition 0xc (FUN_1403ad610(0xc)) and its destructor pops it. The field's
//! Start handler (FUN_1401572b0) asks for the top pushed definition
//! (FUN_1403ad540) and, while one is pushed, opens that mode-8 list
//! (FUN_1402e4c20) instead of the camp (FUN_1402e4950(0)). Row 0xc of
//! 14mission.bar's `slct` has no items and `pause.2ld` backdrop group 0, and
//! is not exclusive, so it is a bare pause screen that Start or Cancel
//! closes. The field stands still while it is up.
use super::camp_menu::CampRes;
use super::room_sound::Audio;
use super::room_state::Game;
use super::{enemy_gallery, field_tutorial};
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

/// The definition the system tutorial pushes.
pub const DEFINITION: u16 = 0xc;

/// `pause.2ld`, row 0xc and the system font.
pub struct Source {
    pause: Menu2ld,
    definition: Definition,
    font: SystemFont,
}

impl Source {
    fn load(source: &ProbeSource) -> Result<Self, Box<dyn std::error::Error>> {
        let mut library = data::path_lookup::Library::open(source)?;
        let locate = |name: &str| {
            library
                .find(name)
                .ok_or_else(|| format!("{name} absent"))
                .map(|f| (f.index, f.ordinal, f.name_hash))
        };
        let (pi, po, ph) = locate("menu/us/pause.2ld")?;
        let image = locate("msg/us/fontimage.bar")?;
        let info = locate("msg/us/fontinfo.bar")?;
        let pause = menu_screen::load(source, pi, po, ph)?;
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
        let definition = pause_definition::find(&definitions, DEFINITION)
            .ok_or("pause definition 0xc absent")?
            .clone();
        let font = hud::load_system_font(source, image, info)?;
        Ok(Self {
            pause,
            definition,
            font,
        })
    }
}

/// The open list and how long it has been up.
pub struct Open {
    menu: List,
    ticks: u32,
}

#[derive(Resource, Default)]
pub struct TutorialPause {
    src: Option<Source>,
    failed: bool,
    art: usize,
    font: usize,
    pub open: Option<Open>,
}

impl TutorialPause {
    /// The bare pause holds the field.
    pub fn up(&self) -> bool {
        self.open.is_some()
    }
}

/// `KH2RW_TUTORIAL_PAUSE=<open>,<close>`: an unattended run presses Start at
/// these ticks (the field's tick keeps counting while the screen is up).
fn autoplay_presses() -> Option<(u64, u64)> {
    let v = visual::env::var("KH2RW_TUTORIAL_PAUSE").map(str::to_owned)?;
    let (a, b) = v.split_once(',')?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

/// After the camp's pad read: Start opens the bare pause while a system
/// tutorial is up; Start or Cancel closes it.
#[allow(clippy::too_many_arguments)]
pub fn tick(
    pause: Option<ResMut<TutorialPause>>,
    tutorial: Option<Res<field_tutorial::FieldTutorial>>,
    camp: Option<Res<CampRes>>,
    mut game: ResMut<Game>,
    gallery: Res<enemy_gallery::EnemyGallery>,
    mut audio: ResMut<Audio>,
    mut frame: ResMut<Ui2dFrame>,
    mut images: ResMut<Assets<Image>>,
    mut commands: Commands,
) {
    let Some(mut pause) = pause else {
        commands.insert_resource(TutorialPause::default());
        return;
    };
    let pause = &mut *pause;
    let tick = game.tick;
    let mut pressed = camp.as_ref().map_or(0, |c| c.pad.pressed);
    if game.unattended.autoplay.is_some()
        && let Some((at, close)) = autoplay_presses()
    {
        pressed = if tick == at || tick == close { 0x2 } else { 0 };
    }
    let window_up = tutorial.as_ref().is_some_and(|t| t.open());
    if pause.open.is_none() {
        if !window_up || pressed & 0x2 == 0 || game.talking {
            return;
        }
        if pause.src.is_none() && !pause.failed {
            match Source::load(&gallery.source) {
                Ok(src) => {
                    if let Some((t, scale)) = src.pause.texture_for(0, 0) {
                        let (rgba, size) = (t.rgba.clone(), t.size);
                        pause.art = frame.add_sheet(&mut images, rgba, size, scale);
                    }
                    pause.font = frame.add_sheet(
                        &mut images,
                        src.font.rgba.clone(),
                        src.font.size,
                        src.font.texel_scale as f32,
                    );
                    pause.src = Some(src);
                }
                Err(e) => {
                    eprintln!("Tutorial pause unavailable: {e}");
                    pause.failed = true;
                }
            }
        }
        let Some(src) = pause.src.as_ref() else {
            return;
        };
        pause.open = Some(Open {
            menu: List::new(&src.definition, Vec::new(), 0, false, None),
            ticks: 0,
        });
        game.event(
            serde_json::json!({"event":"tutorial_pause_open","tick":tick,
            "definition":DEFINITION}),
        );
    }
    let (Some(open), Some(src)) = (pause.open.as_mut(), pause.src.as_ref()) else {
        return;
    };
    let seq = &src.pause.layout.sequences[0];
    open.menu.update_sprites(seq);
    let out = open.menu.frame(seq, pressed, 0);
    open.ticks += 1;
    // The field stands still; the frame counter goes on, the play clock
    // stays held by the tutorial (DAT_140abb854 bit 3).
    super::other_players::count_held_tick(&mut game);
    game.save.clock_held += 1;
    for n in out.sounds {
        game.event(serde_json::json!({"event":"sound","tick":tick,"id":n,
            "cause":"tutorial_pause"}));
        let Audio { output, banks, .. } = &mut *audio;
        if let (Some(output), Ok(Some(r))) = (output.as_ref(), banks.request(n))
            && let Ok(mut mixer) = output.mixer.lock()
        {
            for layer in r.layers {
                mixer.play(layer, n, r.volume, 1.);
            }
        }
    }
    // Start and Cancel close a list that is not exclusive.
    if pressed & (0x2 | 0x8) != 0 && !open.menu.exclusive() && open.ticks > 1 {
        pause.open = None;
        game.event(serde_json::json!({"event":"tutorial_pause_close","tick":tick}));
    }
}

/// The list's backdrop over the field.
pub fn present(pause: Option<Res<TutorialPause>>, mut frame: ResMut<Ui2dFrame>) {
    let Some(pause) = pause else { return };
    let (Some(open), Some(src)) = (pause.open.as_ref(), pause.src.as_ref()) else {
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
            SpriteSheet::Art(_) => pause.art,
            SpriteSheet::Font => pause.font,
            SpriteSheet::Icon => continue,
        };
        frame.draws.push((slot, quads));
    }
}
