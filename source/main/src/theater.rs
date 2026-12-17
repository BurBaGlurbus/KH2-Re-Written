//! The Theater's scenes as events: a row's program is placed by
//! `07localset.bin` (FUN_14039fbc0) and the area's event program plays its
//! signal-0 entry's event at load (mode 0x42), so each scene is one event
//! of that area. "Play all" plays the chapter's scenes in turn (their
//! kind-2 jumps chain them; the last one's kind-6 jump goes back to the
//! title, FUN_1403acde0). After a scene the title opens the Theater again
//! on the same rows (DAT_140900640).
use data::{ard, bar, event_viewer, path_lookup::Library, probe_source::ProbeSource};

/// The progress flag the clear writes (save +0x1ed8 bit 8; the ending
/// task sets it): a file with it unlocks the Theater (FUN_140302720).
pub const CLEAR_FLAG: u32 = 0x4848;

/// FUN_14039a980: whether `flag` is set in a 0x260-byte flag block
/// (save +0x1c90).
pub fn flag_in(flags: &[u8], flag: u32) -> bool {
    if flag == 0xffff {
        return false;
    }
    let word = ((flag >> 10) * 8 + ((flag & 0x3ff) >> 5)) as usize;
    flags
        .get(4 * word..4 * word + 4)
        .is_some_and(|w| u32::from_le_bytes(w.try_into().unwrap()) & (1 << (flag & 31)) != 0)
}

/// The union of every saved file's story flags: the system record keeps
/// the OR of every progress flag ever saved and the Theater tests its rows
/// against it (FUN_140302740, FUN_1402b7020) [D: here the files on disk
/// stand for that record].
pub fn union_flags(images: &[save::data::SaveData]) -> Vec<u8> {
    let len = save::state::FLAG_WORDS * 4;
    let mut out = vec![0u8; len];
    for image in images {
        for (o, b) in out.iter_mut().zip(image.slice(save::state::FLAGS, len)) {
            *o |= b;
        }
    }
    out
}

struct Flags<'a>(&'a [u8]);

impl area::script::Game for Flags<'_> {
    fn flag_set(&self, flag: u32) -> bool {
        flag_in(self.0, flag)
    }
}

/// The event one scene row plays: `<world>:<area>:<name>` for the event
/// player's `--event`.
pub fn scene_event(
    library: &mut Library,
    areas: &[Vec<(u16, u16)>],
    row: &event_viewer::Row,
    flags: &[u8],
) -> Option<String> {
    let world = u8::try_from(row.world).ok()?;
    let target = area::world_state::resolve_program(areas, world, row.program)?;
    let code = *area::progress::WORLDS.get(world as usize)?;
    let bytes = library
        .read(&format!("ard/us/{code}{:02}.ard", target.area))
        .ok()?;
    let table = bar::read_bar(&bytes).ok()?;
    let script = |tag: &str| {
        let tag = ard::tag(tag);
        table
            .entries
            .iter()
            .find(|e| {
                e.entry_type == 13 && e.offset >= 0 && u32::from_le_bytes(e.name_bytes) == tag
            })
            .and_then(|e| bytes.get(e.offset as usize..e.offset as usize + e.size as usize))
    };
    let program = row.program as i16;
    let location = area::script::Location {
        world,
        area: target.area,
        entrance: 0,
        programs: [program; 3],
    };
    let setup = area::script::run(
        &location,
        [script("map"), script("btl"), script("evt")],
        &mut area::script::ScriptRandom::default(),
        &mut Flags(flags),
    )
    .ok()?;
    let entry = area::script::find_entry(&setup.events, 0, -1)
        .and_then(|i| setup.events.get(i))
        .or_else(|| setup.events.iter().find(|e| e.signal == 0))?;
    let (name, _mode) = entry.event?;
    let name: String = name
        .to_le_bytes()
        .iter()
        .take_while(|&&b| b != 0)
        .map(|&b| b as char)
        .collect();
    // The area's field track as the program sets it (map script 0x10), which
    // plays as the scene starts [I: without one, the arif row's is not
    // looked up here].
    Some(match setup.bgm.map(|p| p[0]).filter(|&b| b != 0) {
        Some(bgm) => format!("{code}:{}:{name}@{bgm}", target.area),
        None => format!("{code}:{}:{name}", target.area),
    })
}

/// The Theater's chapters, read from the installed `eventviewer.bar`.
pub fn chapters(
    source: &ProbeSource,
) -> Result<Vec<event_viewer::Chapter>, Box<dyn std::error::Error>> {
    let mut library = Library::open(source)?;
    Ok(event_viewer::read(&library.read("eventviewer.bar")?)?)
}

/// `07localset.bin`: per world, (program, area) sorted by program.
pub type ProgramAreas = Vec<Vec<(u16, u16)>>;

/// The world map's program table (`07localset.bin`).
pub fn program_areas(library: &mut Library) -> Result<ProgramAreas, Box<dyn std::error::Error>> {
    Ok(data::world_map::read_program_areas(
        &library.read("07localset.bin")?,
    )?)
}

/// A mod chapter's (or scene's) own picture as read: its chapter, its scene
/// (none: the chapter's) and its RGBA and size (none: no picture).
pub type OwnPicture = (usize, Option<usize>, Option<(Vec<u8>, [u32; 2])>);

/// What the title needs to show the Theater and start its scenes.
pub struct Screen {
    pub chapters: Vec<event_viewer::Chapter>,
    pub views: Vec<visual::theater::ChapterView>,
    pub texts: visual::theater::Texts,
    pub menu: visual::menu_screen::Menu2ld,
    pub flags: Vec<u8>,
    pub areas: Vec<Vec<(u16, u16)>>,
    /// The title row shows (DAT_140b0d54d).
    pub unlocked: bool,
    /// Rows to open on, after a scene (`--theater-resume`).
    pub resume: Option<visual::theater::Cursors>,
    /// The list while it is open.
    pub ui: Option<visual::theater::Theater>,
    /// Sheet slot per layout image (None: the picture could not be read).
    pub sheets: Vec<Option<usize>>,
    /// The main layout (the THEATER logo and lines): scene 0 then 1, or 1
    /// at once when coming back from a scene (FUN_1402bbc00).
    pub task: Option<data::menu_layout::LayoutTask>,
    /// The mods' made scenes (`mods::scenes`), a chapter per mod after the
    /// game's own: each one's scenes' keys. [rewrite design]
    pub made: Vec<Vec<String>>,
    /// Their own pictures (`creator::scene::picture`): by chapter, the
    /// scene (none: the chapter's, its first scene's that has one) and the
    /// picture (none: no picture behind the list), until they are sheets.
    pub pictures: Vec<OwnPicture>,
    /// The same as the list takes them, once they are sheets (`title`).
    pub own: Vec<visual::theater::OwnPicture>,
}

fn locate(library: &Library, name: &str) -> Result<(&'static str, usize, [u8; 16]), String> {
    let f = library
        .find(name)
        .ok_or_else(|| format!("{name} is not installed"))?;
    Ok((f.index, f.ordinal, f.name_hash))
}

/// sys.bar texts: help lines and "Play all" (0xcf13, 0xcf14, 0xcf2e with
/// the message bank bit cleared).
const HELP_CHAPTER: u32 = 0x4f13;
const HELP_SCENE: u32 = 0x4f14;
const PLAY_ALL: u32 = 0x4f2e;

impl Screen {
    /// FUN_1402b4c60 / FUN_1402b3d90's loads, and the union of the files'
    /// flags (FUN_1402b6e90). With `all` (the sandbox title's Cutscenes
    /// screen) every flag counts as set, as on a file that has seen every
    /// scene, so every chapter and scene is there [rewrite design]; the
    /// title row stays as the files make it.
    pub fn load(
        source: &ProbeSource,
        images: &[save::data::SaveData],
        resume: Option<visual::theater::Cursors>,
        all: bool,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let mut library = Library::open(source)?;
        let chapters = event_viewer::read(&library.read("eventviewer.bar")?)?;
        let areas = program_areas(&mut library)?;
        let saved = union_flags(images);
        let flags = if all {
            vec![0xff; saved.len()]
        } else {
            saved.clone()
        };
        let ids: Vec<u32> = chapters
            .iter()
            .flat_map(|c| std::iter::once(&c.header).chain(&c.scenes))
            .map(|r| u32::from(r.message & 0x7fff))
            .collect();
        let (ti, to, th) = locate(&library, "msg/us/title.bar")?;
        let names = visual::hud::load_messages_optional(source, ti, to, th, &ids)?;
        let (si, so, sh) = locate(&library, "msg/us/sys.bar")?;
        let sys = visual::hud::load_messages_optional(
            source,
            si,
            so,
            sh,
            &[HELP_CHAPTER, HELP_SCENE, PLAY_ALL],
        )?;
        let mut sys = sys.into_iter().map(Option::unwrap_or_default);
        let texts = visual::theater::Texts {
            help: [
                sys.next().unwrap_or_default(),
                sys.next().unwrap_or_default(),
            ],
            play_all: sys.next().unwrap_or_default(),
        };
        let mut names = names.into_iter().map(Option::unwrap_or_default);
        let mut views: Vec<visual::theater::ChapterView> = chapters
            .iter()
            .map(|c| {
                let name = names.next().unwrap_or_default();
                visual::theater::ChapterView {
                    name,
                    available: c.header.flag == 0 || flag_in(&flags, c.header.flag as u16 as u32),
                    scenes: c
                        .scenes
                        .iter()
                        .map(|_| names.next().unwrap_or_default())
                        .collect(),
                }
            })
            .collect();
        // Every made scene of the mods, under its mod's name, always there
        // [rewrite design: the original Theater lists only the game's].
        let mut made: Vec<(String, Vec<&crate::mods::scenes::Scene>)> = Vec::new();
        for scene in crate::mods::scenes::all() {
            match made.iter_mut().find(|(m, _)| *m == scene.mod_name) {
                Some((_, list)) => list.push(scene),
                None => made.push((scene.mod_name.clone(), vec![scene])),
            }
        }
        let text = |t: &str| ::creator::scene::game_text(t).0;
        let mut pictures = Vec::new();
        for (i, (_, list)) in made.iter().enumerate() {
            let chapter = views.len() + i;
            let mut first = None;
            for (j, scene) in list.iter().enumerate() {
                if let Some(p) = scene.picture() {
                    if first.is_none() {
                        first = Some(p.clone());
                    }
                    pictures.push((chapter, Some(j), Some(p)));
                }
            }
            pictures.push((chapter, None, first));
        }
        views.extend(
            made.iter()
                .map(|(name, list)| visual::theater::ChapterView {
                    name: text(name),
                    available: true,
                    scenes: list.iter().map(|s| text(&s.name)).collect(),
                }),
        );
        let made: Vec<Vec<String>> = made
            .into_iter()
            .map(|(_, list)| list.into_iter().map(|s| s.key.clone()).collect())
            .collect();
        let layout = ["menu/eventviewer.2ld", "menu/us/eventviewer.2ld"]
            .into_iter()
            .find_map(|n| locate(&library, n).ok())
            .ok_or("eventviewer.2ld is not installed")?;
        let menu = visual::menu_screen::load_with_originals(source, layout.0, layout.1, layout.2)?;
        // Unlocked by a cleared file; KH2RW_THEATER=1 opens it for tests
        // [rewrite test aid].
        // A mod's made scenes open it too.
        let unlocked = flag_in(&saved, CLEAR_FLAG)
            || resume.is_some()
            || visual::env::is_set("KH2RW_THEATER")
            || !made.is_empty();
        Ok(Self {
            chapters,
            views,
            texts,
            menu,
            flags,
            areas,
            unlocked,
            resume,
            ui: None,
            sheets: Vec::new(),
            task: None,
            made,
            pictures,
            own: Vec::new(),
        })
    }

    /// The events a pick plays: one scene, or (scene 0, "Play all") every
    /// scene of the chapter in order.
    pub fn queue(
        &self,
        source: &ProbeSource,
        chapter: usize,
        scene: usize,
    ) -> Result<Vec<String>, Box<dyn std::error::Error>> {
        // A mod's chapter: its made scenes, by key (`--event made:<key>`).
        if let Some(keys) = chapter
            .checked_sub(self.chapters.len())
            .and_then(|k| self.made.get(k))
        {
            let picked: Vec<String> = if scene == 0 {
                keys.iter().map(|k| format!("made:{k}")).collect()
            } else {
                keys.get(scene - 1)
                    .map(|k| format!("made:{k}"))
                    .into_iter()
                    .collect()
            };
            if picked.is_empty() {
                return Err("no such made scene".into());
            }
            return Ok(picked);
        }
        let mut library = Library::open(source)?;
        let c = self.chapters.get(chapter).ok_or("no such chapter")?;
        let rows: Vec<&event_viewer::Row> = if scene == 0 {
            c.scenes.iter().collect()
        } else {
            c.scenes.get(scene - 1).into_iter().collect()
        };
        let events: Vec<String> = rows
            .into_iter()
            .filter_map(|r| scene_event(&mut library, &self.areas, r, &self.flags))
            .collect();
        if events.is_empty() {
            return Err("the scene's event could not be found".into());
        }
        Ok(events)
    }
}

/// `--theater-resume` text: chapter cursor, top, scene cursor, top, list.
pub fn cursors_arg(c: visual::theater::Cursors) -> String {
    format!(
        "{},{},{},{},{}",
        c.chapter.0,
        c.chapter.1,
        c.scene.0,
        c.scene.1,
        u8::from(c.in_scenes)
    )
}

pub fn parse_cursors(v: &str) -> Option<visual::theater::Cursors> {
    let n: Vec<usize> = v
        .split(',')
        .map(|t| t.parse().ok())
        .collect::<Option<_>>()?;
    let [a, b, c, d, e] = n[..] else {
        return None;
    };
    Some(visual::theater::Cursors {
        chapter: (a, b),
        scene: (c, d),
        in_scenes: e != 0,
    })
}
