//! `kh2fm ending`: the screen after the staff roll (menu mode 0x0F,
//! FUN_14031b960 / FUN_14031be80 / FUN_14031c410). The ending writes the
//! clear: progress flags 0x4848 and 0x4849, and the place "before the last
//! battle" (eh18, entrance 99) (FUN_14039ac40). `ending.2ld` plays the
//! "The End" picture the difficulty and Jiminy's Journal pick, with the
//! BATTLE REPORT over it and `vagstream/End_Piano.win32.scd` playing.
//! Decide saves (the save menu over the title), back ends the game without
//! saving.
//!
//! Not 1:1 yet: the report's texts are placed by hand rather than by
//! `ending.2ld`'s seq 1 groups; the OK / No-Yes dialogs are not drawn (the
//! choice is taken at once); Jiminy's Journal completion reads 0.
use bevy::{app::AppExit, prelude::*};
use data::{path_lookup::Library, probe_source::ProbeSource, sprite_sequence::Quad};
use std::path::PathBuf;
use visual::{
    field_command_menu::{self, Font},
    menu_screen::{self, Menu2ld},
    overlay::Ui2dFrame,
};

const MUSIC_KEY: u32 = 8_400_000;
const MENU_KEY: u32 = 8_400_001;
/// The ending's own progress flags (FUN_14039ac40).
pub const CLEAR_FLAGS: [u32; 2] = [0x4848, 0x4849];
/// Where a clear save starts: eh18 (0x12, 0x12), entrance 99.
pub const CLEAR_PLACE: (u8, u8, u8) = (0x12, 0x12, 99);
/// Save +0x2498: difficulty, 0 Beginner .. 3 Critical.
pub const DIFFICULTY: usize = 0x2498;

/// FUN_1403e6940 and the scene triples at 0x1405bbae0: (in, hold) of the
/// picture for difficulty `diff` and a complete Journal.
pub fn picture_scenes(diff: u8, journal_complete: bool) -> (usize, usize) {
    let picture = match diff {
        0 => 0,
        1 => 1,
        2 => 2 + usize::from(journal_complete),
        _ => 4 + usize::from(journal_complete),
    };
    (3 * picture, 3 * picture + 1)
}

/// FUN_14039afc0's bit for a flag in the 0x260-byte block at save +0x1c90.
fn set_flag(image: &mut save::data::SaveData, flag: u32) {
    let word = ((flag >> 10) * 8 + ((flag & 0x3ff) >> 5)) as usize;
    let at = save::state::FLAGS + 4 * word;
    let v = image.u32_at(at) | 1 << (flag & 31);
    image.set_u32(at, v);
}

/// FUN_14039ac40: the clear written into the live image.
pub fn write_clear(image: &mut save::data::SaveData) {
    for f in CLEAR_FLAGS {
        set_flag(image, f);
    }
    let (w, a, e) = CLEAR_PLACE;
    image.set_u8(save::slots::field::WORLD, w);
    image.set_u8(save::slots::field::AREA, a);
    image.set_u8(save::slots::field::ENTRANCE, e);
    image.seal();
}

/// The jump the last fight's entry makes: world 1 (es), program 51.
pub const CHAIN_START: (u8, i16) = (1, 51);

/// `progress_is_secret_movie` (trap 0:101, FUN_14041dbb0 →
/// FUN_1403e6b00): flags 0x1077, 0x2449 and 0x2c3d all set.
pub fn secret_movie(flags: &[u8]) -> bool {
    [0x1077, 0x2449, 0x2c3d]
        .into_iter()
        .all(|f| crate::theater::flag_in(flags, f))
}

/// `progress_is_fm_secret_movie` (trap 0:103, FUN_1403e6a60) by
/// difficulty: Beginner never; Standard a complete Journal and Gummi
/// table; Proud a complete Journal; Critical the three items 0x251..0x253.
/// [Not built: the Journal completion and the item counts are not read
/// here, so it is false.]
pub fn fm_secret_movie(_image: &save::data::SaveData) -> bool {
    false
}

/// The events of es00 the chain plays (es programs 51, 58, 60, 61 and the
/// world scripts es_staffroll / es_ura_movie that pick signal 7 or 8): the
/// beach, the staff roll (`ena`), then `sec` and `sec2` when earned.
pub fn chain(image: &save::data::SaveData) -> Vec<&'static str> {
    let flags = image.slice(save::state::FLAGS, save::state::FLAG_WORDS * 4);
    let mut out = vec!["es:0:995", "es:0:998"];
    if secret_movie(flags) {
        out.push("es:0:999");
        if fm_secret_movie(image) {
            out.push("es:0:993");
        }
    }
    out
}

/// The event part's arguments for the chain after `first` (eh_event_140).
pub fn chain_args(
    root: &std::path::Path,
    manifest: &std::path::Path,
    first: &str,
    image: &save::data::SaveData,
) -> Vec<String> {
    vec![
        "event".to_owned(),
        root.to_string_lossy().into_owned(),
        manifest.to_string_lossy().into_owned(),
        "--event".to_owned(),
        first.to_owned(),
        "--ending".to_owned(),
        "--ending-queue".to_owned(),
        chain(image).join("|"),
    ]
}

/// The report's sys.bar ids (| 0x8000 in the exe; FUN_1403ad9a0 masks it).
const TITLE: u32 = 0x4c24;
const HINT: u32 = 0x4ebf;
const LABELS: [u32; 8] = [
    0x4c18, 0x4c19, 0x4c1a, 0x4c1b, 0x4c1c, 0x4c1d, 0x4c1e, 0x4c1f,
];
const TIMES: u32 = 0x4c20;
const DIFFICULTY_NAMES: [u32; 4] = [0x4331, 0x4332, 0x4333, 0x4e33];
const FORM_NAMES: [u32; 6] = [0x01e5, 0x01e6, 0x4e7f, 0x01e7, 0x01e8, 0x01e9];
const SUMMON_NAMES: [u32; 4] = [0x4594, 0x4592, 0x4591, 0x4593];

/// The BATTLE REPORT values (FUN_14031c410).
fn report(image: &save::data::SaveData, text: &dyn Fn(u32) -> Vec<u8>) -> Vec<Vec<u8>> {
    let diff = image.u8_at(DIFFICULTY).min(3) as usize;
    let count = |n: u16| {
        let mut v = visual::pause_menu::encode_number(&n.to_string());
        v.extend(text(TIMES));
        v
    };
    // Gummi routes: 9 routes x 3 levels of the record's +0x20 per cent
    // (FUN_1402c7690) [I: the first 27 of the 0x40-byte records].
    let gummi: f32 = (0..27)
        .map(|k| f32::from_bits(image.u32_at(gummi::record::RECORDS + 0x40 * k + 0x20)))
        .filter(|v| v.is_finite())
        .sum();
    let forms: Vec<i16> = (0..6)
        .map(|k| image.u16_at(0x3fd6 + 2 * k) as i16)
        .collect();
    let mut best = (0usize, -1i16);
    for (k, &n) in forms.iter().enumerate() {
        if n > best.1 {
            best = (k, n);
        }
    }
    let summons: Vec<u16> = (0..4).map(|k| image.u16_at(0x3fe2 + 2 * k)).collect();
    let mut summon = (0usize, 0u16);
    for (k, &n) in summons.iter().enumerate() {
        if n > summon.1 {
            summon = (k, n);
        }
    }
    let named = |name: Vec<u8>, n: u16| {
        let mut v = name;
        v.push(0x01);
        v.extend(count(n));
        v
    };
    vec![
        text(DIFFICULTY_NAMES[diff]),
        visual::pause_menu::encode_number("0%"),
        visual::pause_menu::encode_number(&format!("{}%", (gummi / 2700. * 100.) as i32)),
        count(image.u16_at(0x3fd0)),
        count(image.u16_at(0x3db2)),
        named(text(FORM_NAMES[best.0]), best.1.max(0) as u16),
        count(image.u16_at(0x3fe0)),
        named(text(SUMMON_NAMES[summon.0]), summon.1),
    ]
}

#[derive(Resource)]
struct Ending {
    menu: Menu2ld,
    sheets: Vec<usize>,
    task: data::menu_layout::LayoutTask,
    font: visual::hud::SystemFont,
    font_sheet: usize,
    title: Vec<u8>,
    hint: Vec<u8>,
    labels: Vec<Vec<u8>>,
    values: Vec<Vec<u8>>,
    image: save::data::SaveData,
    output: Option<audio::Output>,
    music: Option<visual::sound::MusicSlot>,
    banks: visual::sound::Banks,
    ticks: u32,
    left: Option<bool>,
    autoplay: Option<u32>,
    /// `--capture <new png>`: one picture at tick 300 (unattended checks).
    capture: Option<PathBuf>,
}

fn capture_once(mut commands: Commands, mut ending: ResMut<Ending>) {
    if ending.ticks < 300 {
        return;
    }
    let Some(path) = ending.capture.take() else {
        return;
    };
    commands
        .spawn(bevy::render::view::screenshot::Screenshot::primary_window())
        .observe(
            move |captured: On<bevy::render::view::screenshot::ScreenshotCaptured>| {
                if let Ok(image) = captured.image.clone().try_into_dynamic()
                    && let Err(e) = image.save(&path)
                {
                    eprintln!("Ending capture failed: {e}");
                }
            },
        );
}

fn setup(
    mut ending: ResMut<Ending>,
    mut frame: ResMut<Ui2dFrame>,
    mut images: ResMut<Assets<Image>>,
) {
    let e = &mut *ending;
    for k in 0..e.menu.image_sizes.len() {
        if let Some(t) = e.menu.replacements[k].take() {
            e.sheets
                .push(frame.add_sheet(&mut images, t.rgba, t.size, t.texel_scale));
        } else {
            e.sheets
                .push(frame.add_sheet(&mut images, vec![0; 4], [1, 1], 1.));
        }
    }
    e.font_sheet = frame.add_sheet(
        &mut images,
        std::mem::take(&mut e.font.rgba),
        e.font.size,
        e.font.texel_scale as f32,
    );
}

fn play(e: &mut Ending, id: u32) {
    if let Ok(Some(request)) = e.banks.request(id)
        && let Some(out) = e.output.as_ref()
        && let Ok(mut mixer) = out.mixer.lock()
    {
        for clip in request.layers {
            mixer.play(clip, MENU_KEY, request.volume, 1.);
        }
    }
}

fn tick(
    mut ending: ResMut<Ending>,
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&bevy::input::gamepad::Gamepad>,
    mut exit: MessageWriter<AppExit>,
) {
    use bevy::input::gamepad::GamepadButton;
    let e = &mut *ending;
    e.ticks += 1;
    // The stream starts once (FUN_140537420(.., 0x3fff, ..)).
    if let Some(slot) = &e.music
        && let Some(Ok(m)) = slot.lock().ok().and_then(|mut r| r.take())
    {
        e.music = None;
        if let Some(out) = e.output.as_ref()
            && let Ok(mut mixer) = out.mixer.lock()
        {
            mixer.play(m.clip, MUSIC_KEY, m.volume, 1.);
        }
    }
    let layout = &e.menu.layout;
    e.task.update(layout, 1.);
    if e.left.is_some() {
        return;
    }
    let decide = keys.any_just_pressed([KeyCode::Enter, KeyCode::Space])
        || pads.iter().any(|p| p.just_pressed(GamepadButton::South));
    let back = keys.any_just_pressed([KeyCode::Backspace, KeyCode::Escape])
        || pads.iter().any(|p| p.just_pressed(GamepadButton::East));
    let scripted = e.autoplay.is_some_and(|t| e.ticks >= t);
    // Input waits for the hint's hold (sprite[1] state 8) [I: the picture's
    // fade-in, 240 frames].
    if e.ticks < 240 && !scripted {
        return;
    }
    if decide || back || scripted {
        // se000 #2 for both (FUN_1402eb740(8, 1)).
        play(e, 2);
        let save = decide || scripted;
        e.left = Some(save);
        if let Some(out) = e.output.as_ref()
            && let Ok(mut mixer) = out.mixer.lock()
        {
            // End Game fades the stream over 0x3c; Save keeps it playing in
            // the exe (here the title's save menu has its own music).
            mixer.fade(MUSIC_KEY, 0., 1., audio::FadeEnd::Stop);
        }
        if save {
            write_clear(&mut e.image);
            if let Err(err) = crate::save_files::write_handoff(&e.image) {
                eprintln!("Clear data could not be kept: {err}");
            }
            crate::host::handoff_with("Title", &["--save-clear".to_owned()]);
        } else {
            // Game request 3: to the title, nothing saved.
            crate::host::handoff("Title");
        }
        exit.write(AppExit::Success);
    }
}

fn draw(ending: Res<Ending>, mut frame: ResMut<Ui2dFrame>) {
    let e = &*ending;
    for b in menu_screen::draw(&e.menu, &e.task, [0, 0]) {
        if let Some(&sheet) = e.sheets.get(b.image) {
            frame.draws.push((sheet, b.quads));
        }
    }
    if e.ticks < 60 {
        return;
    }
    let font = Font {
        widths: &e.font.widths,
        pad: 1,
    };
    let white = [1., 1., 1., 1.];
    let mut quads: Vec<Quad> = Vec::new();
    quads.extend(field_command_menu::text_quads_sized(
        &e.title,
        [64., 64.],
        white,
        &font,
        20.,
    ));
    for (k, (label, value)) in e.labels.iter().zip(&e.values).enumerate() {
        let y = 112. + 30. * k as f32;
        quads.extend(field_command_menu::text_quads(
            label,
            [64., y],
            white,
            &font,
        ));
        quads.extend(field_command_menu::text_quads(
            value,
            [320., y],
            white,
            &font,
        ));
    }
    quads.extend(field_command_menu::text_quads(
        &e.hint,
        [64., 376.],
        white,
        &font,
    ));
    frame.draws.push((e.font_sheet, quads));
}

fn locate(library: &Library, name: &str) -> Result<(&'static str, usize, [u8; 16]), String> {
    let f = library
        .find(name)
        .ok_or_else(|| format!("{name} is not installed"))?;
    Ok((f.index, f.ordinal, f.name_hash))
}

/// Builds the ending for the host: `ending <Steam-root> <manifest>
/// [--load-image <save>] [--autoplay <ticks>]`.
pub fn prepare(args: Vec<PathBuf>) -> Result<crate::host::Part, Box<dyn std::error::Error>> {
    if args.len() < 2 {
        return Err("usage: kh2fm ending <Steam-root> <manifest> [--load-image <save>] [--autoplay <ticks>]".into());
    }
    let mut image_path = None;
    let mut autoplay = None;
    let mut capture = None;
    let mut options = args[2..].iter();
    while let Some(o) = options.next() {
        match o.to_str() {
            Some("--load-image") => image_path = options.next().cloned(),
            Some("--capture") => capture = options.next().cloned(),
            Some("--autoplay") => {
                autoplay = options
                    .next()
                    .and_then(|v| v.to_str())
                    .and_then(|v| v.parse().ok())
            }
            _ => return Err("unknown ending option".into()),
        }
    }
    let source = ProbeSource::bind_session(&args[0], &args[1])?;
    source.verify_session()?;
    let image = match image_path {
        Some(p) => save::data::SaveData::from_bytes(&std::fs::read(p)?)
            .map_err(|e| format!("save image rejected: {e:?}"))?,
        None => save::data::SaveData::blank(),
    };
    let mut library = Library::open(&source)?;
    let layout = ["menu/us/ending.2ld", "menu/ending.2ld"]
        .into_iter()
        .find_map(|n| locate(&library, n).ok())
        .ok_or("ending.2ld is not installed")?;
    let menu = menu_screen::load_with_originals(&source, layout.0, layout.1, layout.2)?;
    let diff = image.u8_at(DIFFICULTY);
    let (start, hold) = picture_scenes(diff, false);
    let mut task = data::menu_layout::LayoutTask::new(&menu.layout, start);
    task.next = Some(hold);
    let (si, so, sh) = locate(&library, "msg/us/sys.bar")?;
    let mut ids = vec![TITLE, HINT, TIMES];
    ids.extend(LABELS);
    ids.extend(DIFFICULTY_NAMES);
    ids.extend(FORM_NAMES);
    ids.extend(SUMMON_NAMES);
    let texts = visual::hud::load_messages_optional(&source, si, so, sh, &ids)?;
    let text = |id: u32| {
        ids.iter()
            .position(|&i| i == id)
            .and_then(|k| texts[k].clone())
            .unwrap_or_default()
    };
    let values = report(&image, &text);
    let font = visual::hud::load_system_font(
        &source,
        locate(&library, "msg/us/fontimage.bar")?,
        locate(&library, "msg/us/fontinfo.bar")?,
    )?;
    let music = library
        .read("vagstream/End_Piano.win32.scd")
        .map(visual::sound::decode_music_in_background)
        .map_err(|e| eprintln!("End_Piano unavailable: {e}"))
        .ok();
    let mut banks = visual::sound::Banks::default();
    if let Ok(bytes) = library.read("se/se000.win32.scd") {
        banks.insert(bytes)?;
    }
    let output = audio::Output::open().ok();
    let ending = Ending {
        menu,
        sheets: Vec::new(),
        task,
        font,
        font_sheet: 0,
        title: text(TITLE),
        hint: text(HINT),
        labels: LABELS.iter().map(|&i| text(i)).collect(),
        values,
        image,
        output,
        music,
        banks,
        ticks: 0,
        left: None,
        autoplay,
        capture,
    };
    Ok(crate::host::Part::new(
        "Kingdom Hearts II Re:Written (ending; rewrite)",
        move |app| {
            app.insert_resource(ending)
                .insert_resource(Time::<Fixed>::from_hz(60.))
                .add_systems(Startup, setup)
                .add_systems(FixedUpdate, tick)
                .add_systems(Update, (draw, capture_once));
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_follows_difficulty_and_journal() {
        assert_eq!(picture_scenes(0, true), (0, 1));
        assert_eq!(picture_scenes(1, false), (3, 4));
        assert_eq!(picture_scenes(2, true), (9, 10));
        assert_eq!(picture_scenes(3, false), (12, 13));
        assert_eq!(picture_scenes(3, true), (15, 16));
    }

    #[test]
    fn the_clear_sets_its_flags_and_place() {
        let mut image = save::data::SaveData::blank();
        write_clear(&mut image);
        // 0x4848: word 146, bit 8; 0x4849 bit 9.
        assert_eq!(image.u32_at(save::state::FLAGS + 146 * 4), 0x300);
        assert_eq!(image.u8_at(save::slots::field::ENTRANCE), 99);
        assert!(crate::theater::flag_in(
            image.slice(save::state::FLAGS, 0x260),
            crate::theater::CLEAR_FLAG
        ));
    }
}
