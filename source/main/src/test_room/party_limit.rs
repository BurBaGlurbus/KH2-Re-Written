//! The party limits (Donald's, Goofy's, Trinity and the world guests'):
//! each one's file (`limit/<lang>/<name>.bar`, the 00battle `limt` row's
//! file) runs its scene program on the object-script engine
//! (`enemy::limit_scene`). Sora and the friends play the file's own motions
//! while the scene drives them; their hits come from those motions' attack
//! windows, the scene's follow-ups go on the reaction button, its effects
//! come from the file's container.
//!
//! The start (FUN_1403d8b40 for a `limt` row): the limit's MP (all of it:
//! cost 0xff, FUN_1403a39b0) leaves Sora, the members not taking part fade
//! out (FUN_140400990), and the scene's trigger 22 runs. The end
//! (FUN_1403d8f40 / FUN_1403d83e0) brings them back.
//!
//! Limit Form's four limits run the same way: they have no `limt` row or
//! file; their program is the form's own (`limi` of the Limit Form model,
//! the `limitform` program), Sora plays his own Limit Form motions, its
//! effects come from the form's container and its tint from the limit's
//! filter light.
use super::second_deck::{self, LimitRow};
use data::{limit_file, motion, path_lookup::Library};
use enemy::motion::{FrameEvent, MotionEvents, RangeEvent};

/// Sora's (character 1) and the friends' motion keys (objentry +7).
const SORA: u8 = 1;
/// Rows of the special deck as decide records (above the override records).
pub const SPECIAL: usize = 100;

/// A participant's clip key: (character, weapon slot or None, clip id).
pub type ClipKey = (u8, Option<u8>, u16);

/// A limit file the room holds: its row, its file and its index (the clip
/// ids of its motions).
pub struct LoadedLimit {
    pub row: LimitRow,
    pub file: limit_file::LimitFile,
    pub index: u8,
    /// Each participant's clips: (character, weapon slot or None, clip id)
    /// with their engine trigger tables.
    pub events: Vec<(ClipKey, MotionEvents)>,
    /// The file's effect container.
    pub pax: Option<std::sync::Arc<data::object_effect::Pax>>,
    /// The gauge and combo counter sheets (`gage`, `comb`; FUN_1403d94d0)
    /// with their HD art.
    pub gauge_sheet: Option<visual::hud::Sheet>,
    pub counter_sheet: Option<visual::hud::Sheet>,
    /// The command menu's sequence and art while the special deck is up
    /// (`comd`, Trinity Limit only: FUN_1403d96d0 -> FUN_1403b2a90 ->
    /// FUN_1404065a0 -> FUN_14015de90 swaps both).
    pub menu_sheet: Option<visual::hud::Sheet>,
    /// Limit Form's: the program plays Sora's own motions (by their ids).
    pub own: bool,
    /// The file's own sound bank (its type-31 stub's `se/limit/se4NN`, or
    /// Beast's `se/obj/se401`: the remaster asset the file carries, loaded
    /// with the file, FUN_14039cc40) and the voice bank its type-34 record
    /// names (Mulan's `voice/battle/us/mushu`, the limit's YS::VOICE_EE of
    /// FUN_1403d96d0), until the room registers them (`take_banks`).
    pub bank: Option<Vec<u8>>,
    pub voice: Option<Vec<u8>>,
    /// That voice bank's number: the limit's YS::VOICE_EE (limit +0x58),
    /// which only a file with a voice record has.
    pub voice_bank: Option<u16>,
}

/// The Limit Form model whose archive holds the `limitform` program
/// (`limi`) and whose container holds its effects (objentry 0x95d).
const LIMIT_FORM_MODEL: &str = "P_EX100_KH1F";
const LIMIT_FORM_OBJECT: u32 = 0x95d;

#[derive(Default)]
pub struct LimitSource {
    pub limits: Vec<LoadedLimit>,
    /// Each participant character's motion keys: the objentry +7 bytes of
    /// its objects (FUN_1403b5c10). Sora's starts with his object's in this
    /// room (1), then his other bodies' (the lion's 20), so a file made for
    /// a body the room swaps in (Simba's, the lion's alone) finds its
    /// motions.
    pub keys: HashMap<u8, Vec<u8>>,
    /// The key of the room's own Sora object (`keys[SORA][0]`): base Sora's
    /// kit takes the limit motions of this key only.
    pub sora_key: u8,
    /// The PRTY records the limits' physics modes load (FUN_14040a480):
    /// 0x3c for mode 0x32 (Mulan's), 0x3f for mode 0x39 (Riku's).
    pub movement: HashMap<i32, [u32; 13]>,
}

/// The PRTY record (03system pref/prty) of `index` (FUN_1403e9590).
fn prty_words(library: &mut Library, index: i32) -> Option<[u32; 13]> {
    let system = library.read("03system.bin").ok()?;
    let pref = super::bar_entry(&system, b"pref").ok()?;
    let prty = data::party_records::read_prty(super::bar_entry(pref, b"prty").ok()?).ok()?;
    let offset = player::actor_physics::prty_offset(&prty.offsets, index)?;
    prty.records
        .iter()
        .find(|r| r.offset == offset && !r.overlaps_table)
        .map(|r| r.words)
}

/// A participant's motion `id` of a limit file: the first of its keys the
/// file holds (FUN_1403c64a0's `"%03d0"`), or that key's weapon motion.
/// FUN_1403c64a0 counts the last digit up once per weapon slot (+0xd60,
/// +0xd68), and a slot whose name the file lacks plays nothing
/// (FUN_1403c65e0). The member's weapon is slot 0, ending in 1. Mulan's
/// `0062` (133 bones, not her three-bone sword) is her slot 1 object's,
/// which the room does not carry.
fn member_anb(
    file: &limit_file::LimitFile,
    id: u16,
    keys: &[u8],
    weapon: Option<u8>,
) -> Option<limit_file::Anb> {
    keys.iter()
        .find_map(|&k| file.anb(id, limit_file::motion_key(k, weapon)))
}

/// A member's limit motion: its clip id, the body's motion, and weapon
/// slots 0's and 1's (FUN_1403c64a0's keys `...1` and `...2`).
pub type LimitMotion = (
    u16,
    motion::SelectedMotion,
    Option<motion::SelectedMotion>,
    Option<motion::SelectedMotion>,
);

/// The id a limit's motion `motion` takes among a character's clips: the
/// limit's index above the characters' own ids.
pub fn clip_id(index: u8, motion: u16) -> u16 {
    0x4000 | u16::from(index) << 9 | (motion & 0x1ff)
}

/// A motion's triggers as the engine reads them (ticks).
pub fn events_of(m: &motion::SelectedMotion) -> MotionEvents {
    MotionEvents {
        ranges: m
            .triggers
            .iter()
            .flat_map(|t| &t.records.ranges)
            .map(|r| RangeEvent {
                start: r.start_frame as u16,
                end: r.end_frame as u16,
                kind: r.trigger,
                params: r.parameters.iter().map(|&v| v as u16).collect(),
            })
            .collect(),
        frames: m
            .triggers
            .iter()
            .flat_map(|t| &t.records.frames)
            .map(|f| FrameEvent {
                frame: f.frame as u16,
                kind: f.trigger,
                params: f.parameters.iter().map(|&v| v as u16).collect(),
            })
            .collect(),
    }
}

/// The party limits of the `limt` table this room can run: the rows of any
/// world or of this one (`world`: Timeless River has its own files; the
/// first row of a command wins, as in the list, FUN_1403e7b30), whose
/// participants are Donald, Goofy or a guest who can stand in this room
/// (the room's party, or a guest whose home `world_code` is). A file that
/// holds a Sora's motions, but not under the key of this room's Sora
/// (`player_model`), is left out.
/// A limit's sheet to decode: the limit, which sheet (gauge, counter,
/// menu), the archives to try with the sheet's name, and the path to report
/// a failure for (None: the summon's, tried silently).
struct SheetJob {
    limit: usize,
    slot: u8,
    candidates: Vec<(data::path_lookup::Found, [u8; 4])>,
    report: Option<String>,
}

/// A limit file read for the characters that play it: the file, its
/// motions' events by (character, weapon slot, motion id: not yet the clip
/// id), its remaster sound and voice banks, and its effects with the
/// remaster pages.
struct PreparedLimit {
    file: limit_file::LimitFile,
    motion_events: Vec<(ClipKey, MotionEvents)>,
    bank: Option<Vec<u8>>,
    voice: Option<Vec<u8>>,
    pax: Option<std::sync::Arc<data::object_effect::Pax>>,
}

fn prepare_limit(
    library: &mut Library,
    language: &str,
    name: &str,
    summon: bool,
    characters: &[u8],
    keys: &HashMap<u8, Vec<u8>>,
) -> Result<PreparedLimit, String> {
    let path = format!("limit/{language}/{name}");
    let read = if summon {
        limit_file::read_summon
    } else {
        limit_file::read
    };
    let file = library
        .read(&path)
        .map_err(|e| e.to_string())
        .and_then(|b| read(&b).map_err(|e| e.to_string()))?;
    let mut motion_events = Vec::new();
    for id in file.motion_ids() {
        for &character in characters {
            let Some(list) = keys.get(&character) else {
                continue;
            };
            for weapon in [false, true] {
                let Some(anb) = member_anb(&file, id, list, weapon.then_some(0)) else {
                    continue;
                };
                if let Ok(m) = motion::read_anb(&anb, 0) {
                    motion_events.push(((character, weapon.then_some(0), id), events_of(&m)));
                }
            }
        }
    }
    // The file's remaster assets: its textures' pages and its sounds.
    let mut assets = library.read_replacements(&path).unwrap_or_default();
    let mut asset = |prefix: &[u8]| {
        let k = assets
            .iter()
            .position(|r| r.metadata.name_bytes.starts_with(prefix))?;
        Some(assets.swap_remove(k).bytes).filter(|b| data::scd::read(b).is_ok())
    };
    let (bank, voice) = (asset(b"se/"), asset(b"voice/"));
    // With the remaster pages of its textures, as the PC draws them.
    let pax = file
        .pax
        .as_ref()
        .and_then(|b| {
            let mut pax = data::object_effect::read_pax(b).ok()?;
            pax.attach_hd(
                file.pax_offset,
                &data::object_effect::hd_pages_within(&assets, file.pax_offset, b.len()),
            );
            Some(pax)
        })
        .map(std::sync::Arc::new);
    Ok(PreparedLimit {
        file,
        motion_events,
        bank,
        voice,
        pax,
    })
}

pub fn load(
    source: &data::probe_source::ProbeSource,
    library: &mut Library,
    battle: &[u8],
    language: &str,
    world: Option<u8>,
    world_code: &str,
    player_model: &str,
) -> LimitSource {
    let Ok(limt) = super::bar_entry(battle, b"limt") else {
        return LimitSource::default();
    };
    let mut out = LimitSource::default();
    let mut names: Vec<String> = Vec::new();
    let mut commands: Vec<u16> = Vec::new();
    let mut sheets: Vec<SheetJob> = Vec::new();
    let objects = library
        .read("00objentry.bin")
        .ok()
        .and_then(|b| data::objentry::read(&b).ok());
    // The motion keys (objentry +7, FUN_1403b5c10): Sora's is his object's
    // here; a friend's are its objects', its character id's first.
    let object_of = |model: &str| {
        objects
            .as_ref()?
            .iter()
            .find(|o| o.model_name == model.as_bytes())
    };
    let sora_key = object_of(player_model).map_or(SORA, |o| o.weapon_joint);
    // Every Sora object's key (the lion's 20 beside 1).
    let mut sora_keys: Vec<u8> = objects
        .iter()
        .flatten()
        .filter(|o| o.character == u16::from(SORA))
        .map(|o| o.weapon_joint)
        .collect();
    sora_keys.sort_unstable();
    sora_keys.dedup();
    let mut keys: HashMap<u8, Vec<u8>> = HashMap::new();
    let mut sora_list = vec![sora_key];
    sora_list.extend(sora_keys.iter().filter(|&&k| k != sora_key));
    keys.insert(SORA, sora_list);
    out.sora_key = sora_key;
    for o in objects.iter().flatten().filter(|o| o.character > 1) {
        let Ok(c) = u8::try_from(o.character) else {
            continue;
        };
        let list = keys.entry(c).or_insert_with(|| vec![c]);
        if !list.contains(&o.weapon_joint) {
            list.push(o.weapon_joint);
        }
    }
    // Who can stand in this room: its party and the world's own guests.
    let mut present: Vec<u8> = super::party_names()
        .iter()
        .filter_map(|n| object_of(n))
        .filter_map(|o| u8::try_from(o.character).ok())
        .collect();
    present.extend(
        player::party_roster::MEMBERS
            .iter()
            .filter(|m| !m.home.is_empty() && m.home == world_code)
            .map(|m| m.character),
    );
    present.extend([2, 3]);
    // The summons' models by character (the `sumn` rows' objects), whose
    // own archive may hold a limit deck's `comd` sheet (FUN_1403db140).
    let summon_models: HashMap<u8, String> = match (super::bar_entry(battle, b"sumn"), &objects) {
        (Ok(sumn), Some(objects)) => second_deck::read_summons(sumn)
            .iter()
            .filter_map(|r| objects.iter().find(|o| o.object_id == u32::from(r.object)))
            .map(|o| {
                (
                    o.character as u8,
                    String::from_utf8_lossy(&o.model_name).into_owned(),
                )
            })
            .collect(),
        _ => HashMap::new(),
    };
    // The rows this room can play, in table order; their files are read and
    // decoded on several threads (T1320), then taken in that order below.
    let mut wanted: Vec<(LimitRow, String, bool, Vec<u8>)> = Vec::new();
    for row in second_deck::read_limits(limt) {
        // A summon's row (second participant 200-204) has a file of sheets
        // only: its program is the summon's own script (FUN_1403d7fa0).
        let summon = row.members[1].wrapping_add(0x38) < 5;
        let party = row.members.iter().all(|&m| m <= 1 || present.contains(&m));
        if !(summon || party) || row.ability == 0 || !(row.world == 0 || Some(row.world) == world) {
            continue;
        }
        let name = row.file_name();
        let mut characters = vec![SORA];
        characters.extend(row.members.iter().filter(|&&m| m > 1));
        wanted.push((row, name, summon, characters));
    }
    // One read for each file and set of characters.
    let mut reads: Vec<(String, Vec<u8>, bool)> = Vec::new();
    for (_, name, summon, characters) in &wanted {
        if !reads.iter().any(|(n, c, _)| n == name && c == characters) {
            reads.push((name.clone(), characters.clone(), *summon));
        }
    }
    let prepared = visual::par::map_indexed(reads.len(), |r| {
        let (name, characters, summon) = &reads[r];
        Ok::<_, std::convert::Infallible>(
            Library::open(source)
                .map_err(|e| e.to_string())
                .and_then(|mut library| {
                    prepare_limit(&mut library, language, name, *summon, characters, &keys)
                }),
        )
    })
    .unwrap_or_else(|never| match never {});
    let mut prepared: Vec<Option<Result<PreparedLimit, String>>> =
        prepared.into_iter().map(Some).collect();
    for (row, name, _, characters) in wanted {
        if names.contains(&name) || commands.contains(&row.command) {
            continue;
        }
        let path = format!("limit/{language}/{name}");
        let r = reads
            .iter()
            .position(|(n, c, _)| *n == name && *c == characters)
            .expect("every wanted row read");
        let PreparedLimit {
            file,
            motion_events,
            bank,
            voice,
            pax,
        } = match prepared[r].take().expect("a read is taken once") {
            Ok(p) => p,
            Err(e) => {
                eprintln!("{path}: {e}");
                // A row of the same file tries again, as each row read its
                // own file.
                prepared[r] = Some(Err(e));
                continue;
            }
        };
        let summon = row.members[1].wrapping_add(0x38) < 5;
        // A file with Sora's motions is kept for whichever of his bodies
        // it holds: Simba's holds the lion's alone (key 20), whose kit the
        // room swaps in at the place (`drive_room::wear_place`) and takes
        // them then (`worn_motions`).
        let index = out.limits.len() as u8;
        let events = motion_events
            .into_iter()
            .map(|((character, weapon, id), e)| ((character, weapon, clip_id(index, id)), e))
            .collect();
        names.push(name);
        commands.push(row.command);
        // The sheets are decoded below, all at once on several threads.
        let at = out.limits.len();
        let own = library.find(&path);
        for (slot, name) in [(0, b"gage"), (1, b"comb")] {
            sheets.push(SheetJob {
                limit: at,
                slot,
                candidates: own.iter().map(|f| (f.clone(), *name)).collect(),
                report: Some(path.clone()),
            });
        }
        // Trinity Limit's `comd` (FUN_1403d96d0, mode 3), or the summon's
        // own (Chicken Little's FUN_1401cb6c0 -> FUN_1403db140, mode 5).
        if summon {
            if let Some(model) = summon_models.get(&row.members[1]) {
                // The object's archive (+0x928): its language one, else its
                // model's.
                let candidates = [
                    format!("obj/{model}.a.{language}"),
                    format!("obj/{model}.mdlx"),
                ]
                .iter()
                .filter_map(|path| library.find(path))
                .map(|f| (f, *b"comd"))
                .collect();
                sheets.push(SheetJob {
                    limit: at,
                    slot: 2,
                    candidates,
                    report: None,
                });
            }
        } else if row.command == 0x1e4 {
            sheets.push(SheetJob {
                limit: at,
                slot: 2,
                candidates: own.iter().map(|f| (f.clone(), *b"comd")).collect(),
                report: Some(path.clone()),
            });
        }
        out.limits.push(LoadedLimit {
            row,
            file,
            index,
            events,
            pax,
            gauge_sheet: None,
            counter_sheet: None,
            menu_sheet: None,
            own: false,
            bank,
            voice_bank: voice
                .as_ref()
                .and_then(|b| data::scd::read(b).ok())
                .map(|s| s.number),
            voice,
        });
    }
    // Each sheet is the first candidate that decodes (a reported one says
    // why it did not).
    let decoded = visual::par::map_indexed(sheets.len(), |j| {
        let job = &sheets[j];
        let mut sheet = None;
        for (found, name) in &job.candidates {
            match visual::hud::load(source, found.index, found.ordinal, found.name_hash, name) {
                Ok(s) => {
                    sheet = Some(s);
                    break;
                }
                Err(e) => {
                    if let Some(path) = &job.report {
                        eprintln!("{path} {}: {e}", String::from_utf8_lossy(name));
                    }
                }
            }
        }
        Ok::<_, ()>(sheet)
    })
    .unwrap_or_default();
    for (job, sheet) in sheets.iter().zip(decoded) {
        let limit = &mut out.limits[job.limit];
        match job.slot {
            0 => limit.gauge_sheet = sheet,
            1 => limit.counter_sheet = sheet,
            _ => limit.menu_sheet = sheet,
        }
    }
    out.keys = keys;
    // The movement records of the guests' own physics modes.
    for (character, index) in [(6u8, 0x3c), (13, 0x3f)] {
        if out
            .limits
            .iter()
            .any(|l| l.row.members.contains(&character))
            && let Some(words) = prty_words(library, index)
        {
            out.movement.insert(index, words);
        }
    }
    // Limit Form's limits: the form's `limitform` program, its effects.
    let program = library
        .read(&format!("obj/{LIMIT_FORM_MODEL}.mdlx"))
        .ok()
        .and_then(|bytes| {
            let bar = data::bar::read_bar(&bytes).ok()?;
            let e = bar
                .entries
                .iter()
                .find(|e| &e.name_bytes == b"limi" && e.size != 0)?;
            bytes
                .get(e.offset as usize..e.offset as usize + e.size as usize)
                .map(<[u8]>::to_vec)
        });
    match program {
        Some(program) => {
            let pax =
                super::drive_room::object_pax(library, LIMIT_FORM_MODEL).map(std::sync::Arc::new);
            for command in player::limit_form::LIMITS {
                let mut file = [0u8; 32];
                file[..9].copy_from_slice(b"limitform");
                let index = out.limits.len() as u8;
                out.limits.push(LoadedLimit {
                    row: LimitRow {
                        id: 0,
                        members: [SORA, 0, 0],
                        command,
                        ability: 0,
                        world: 0,
                        file,
                    },
                    file: limit_file::LimitFile {
                        program: program.clone(),
                        motions: Vec::new(),
                        pax: None,
                        pax_offset: 0,
                        cameras: Vec::new(),
                        sheets: Vec::new(),
                    },
                    index,
                    events: Vec::new(),
                    pax: pax.clone(),
                    gauge_sheet: None,
                    counter_sheet: None,
                    menu_sheet: None,
                    own: true,
                    bank: None,
                    voice: None,
                    voice_bank: None,
                });
            }
        }
        None => eprintln!("obj/{LIMIT_FORM_MODEL}.mdlx: no limitform program"),
    }
    out
}

impl LimitSource {
    /// The limit files' sound and voice banks, for the room's banks.
    pub fn take_banks(&mut self) -> Vec<(String, Vec<u8>)> {
        self.limits
            .iter_mut()
            .flat_map(|l| {
                let name = l.row.file_name();
                [l.bank.take(), l.voice.take()]
                    .into_iter()
                    .flatten()
                    .map(move |b| (name.clone(), b))
            })
            .collect()
    }

    /// The characters other than Sora who take part in a loaded limit.
    pub fn friends(&self) -> Vec<u8> {
        let mut out: Vec<u8> = self
            .limits
            .iter()
            .flat_map(|l| l.row.members)
            .filter(|&m| m > 1 && m < 200)
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// A character's limit motions: (clip id, body motion, weapon motion),
    /// the body's slot made unique so a kit keeps them apart. Sora's are
    /// his room object's (base Sora's kit).
    pub fn motions(&self, character: u8) -> Vec<LimitMotion> {
        let own = [character];
        let sora = [self.sora_key];
        let keys = if character == SORA {
            &sora[..]
        } else {
            self.keys.get(&character).map_or(&own[..], Vec::as_slice)
        };
        self.motions_of(character, keys)
    }

    /// Sora's limit motions for a body worn in base Sora's place whose
    /// objentry +7 key is `key` (the lion's 20 takes Simba's): none for his
    /// room object's own key, whose kit already has them.
    pub fn worn_motions(
        &self,
        key: u8,
    ) -> Vec<(u16, motion::SelectedMotion, Option<motion::SelectedMotion>)> {
        if key == self.sora_key {
            return Vec::new();
        }
        self.motions_of(SORA, &[key])
            .into_iter()
            .map(|(clip, body, weapon, _)| (clip, body, weapon))
            .collect()
    }

    fn motions_of(&self, character: u8, keys: &[u8]) -> Vec<LimitMotion> {
        let mut out = Vec::new();
        for l in &self.limits {
            // A friend plays only the limits it takes part in.
            if character != SORA && !l.row.members.contains(&character) && !l.own {
                continue;
            }
            for id in l.file.motion_ids() {
                let clip = clip_id(l.index, id);
                let slot = 0x1_0000 + clip as usize;
                let Some(body) = member_anb(&l.file, id, keys, None)
                    .and_then(|b| motion::read_anb(&b, slot).ok())
                else {
                    continue;
                };
                // A window the clip builders cannot sample is left out.
                let usable = body
                    .motion
                    .frame_window()
                    .is_ok_and(|(start, end, fps, _)| {
                        (1. ..=120.).contains(&fps) && end > start.max(0.)
                    });
                if !usable {
                    eprintln!(
                        "{}: motion {id} of character {character} left out",
                        l.row.file_name()
                    );
                    continue;
                }
                let weapon = member_anb(&l.file, id, keys, Some(0))
                    .and_then(|b| motion::read_anb(&b, slot).ok());
                let weapon2 = member_anb(&l.file, id, keys, Some(1))
                    .and_then(|b| motion::read_anb(&b, slot).ok());
                out.push((clip, body, weapon, weapon2));
            }
        }
        out
    }
}

// --- The running limit ---------------------------------------------------

use super::{Game, RoomWorld};
use enemy::{
    env::{Clips as EngineClips, Env},
    limit_scene::{Participant, Scene, Status},
    sysobj::{Attach, Sysobj},
    traps::flare::Shape as FlareShape,
    traps::limit::{LIMIT_EFFECTS, MOTIONS},
    world::{Event, ObjId, PLAYER_OBJECT},
};
use player::{Action, World as _, combat, magic::Anchor, party_members::Scripted};
use std::collections::HashMap;

/// Engine model ids: the character's own clips, its weapon's 100 above.
const WEAPON_MODEL: u32 = 100;
/// Engine object ids: the friends, the weapons (Sora's first), the enemy.
const FRIEND: ObjId = 10;
const WEAPONS: ObjId = 20;
const ENEMY: ObjId = 2;
/// Sora's side (+0x4dc): team 1 (the enemies' attacks carry it in their masks;
/// `attack_new` gives an attack its owner's team).
const SORA_TEAM: i32 = 1;
/// Effect keys of the scene's handles (above the spells' and the party's).
const FX_KEY: u64 = 1 << 59;
/// Frame trigger 0x1e: a line asked of the running limit's voice
/// (FUN_14040dd70 -> FUN_1403d8ae0).
const LIMIT_VOICE_EVENT: u8 = 0x1e;
/// The limit voice's key among `Game::enemy_voice_slots` (beside the battle
/// actors' ids and the minigames' `0x7007…`).
const LIMIT_VOICE: u64 = 0x7008_0000_0000;
/// Weapon slot 1's object (Mushu) as a battle actor (`Game::actor_poses`,
/// `actor_bones`, `actor_held`), plus its member's index, so the elements
/// its clip starts are bound to it.
const SECOND_ACTOR: u64 = 0x7009_0000_0000;
/// Effect keys of those elements (beside the scene's handles).
const SECOND_FX: u64 = FX_KEY | 1 << 58;
/// FUN_1403b50f0's 0x4002: the owner's object matrix (obj+0x808).
const OBJECT_MATRIX: usize = 0x4002;

/// FUN_1403d8ae0: line `line` of the limit's voice bank asked of its
/// YS::VOICE_EE (limit +0x58) at `priority` (FUN_1403ce580 keeps the
/// higher); a limit without one ignores it. The room's voice slots play it
/// (FUN_1403ce260). [I] Played centred, as the limit object has no place
/// here.
fn limit_voice(
    game: &mut Game,
    bank: Option<u16>,
    line: u16,
    priority: i32,
    from: serde_json::Value,
) {
    let taken = bank.is_some_and(|b| {
        game.sound_requests
            .enemy_voice_slots
            .entry(LIMIT_VOICE)
            .or_default()
            .request(u32::from(b) * 1000 + u32::from(line), priority)
    });
    let tick = game.tick;
    game.event(
        serde_json::json!({"event":"party_limit_voice","tick":tick,"from":from,
        "line":line,"priority":priority,"bank":bank,"taken":taken}),
    );
}
/// FUN_140400990's fade, in frames.
const PARTY_FADE: u64 = 16;
/// How far FUN_1403b9ac0 sweeps Sora out of the walls before a limit's
/// camera (DAT_1405b4fe8).
const CAMERA_SWEEP: f32 = 500.;

type V3 = [f32; 3];

/// One character's clips as the engine reads them during a limit: length,
/// loop start and root per tick, and the trigger tables.
#[derive(Default)]
struct ClipView {
    clips: HashMap<usize, (u32, u32, Vec<V3>)>,
    events: HashMap<usize, MotionEvents>,
}

impl EngineClips for ClipView {
    fn length(&self, slot: usize) -> u32 {
        self.clips.get(&slot).map_or(0, |c| c.0)
    }
    fn loop_start(&self, slot: usize) -> u32 {
        self.clips.get(&slot).map_or(0, |c| c.1)
    }
    fn root_delta(&self, slot: usize, tick: u32) -> V3 {
        let Some(c) = self.clips.get(&slot) else {
            return [0.; 3];
        };
        let at = |t: u32| c.2.get(t as usize).copied().unwrap_or([0.; 3]);
        let (a, b) = (at(tick), at(tick + 1));
        [b[0] - a[0], b[1] - a[1], b[2] - a[2]]
    }
    fn events(&self, slot: usize) -> Option<&MotionEvents> {
        self.events.get(&slot)
    }
}

struct RoomEnv<'a> {
    world: &'a RoomWorld,
    body: player::Body,
    views: &'a [(u32, ClipView)],
    empty: ClipView,
    stick: V3,
    enemy: Option<Foe>,
    /// Where Sora stands (the holder of his Keyblade and of what the scene
    /// attaches to him).
    player: V3,
    /// His heading (`obj_dir` of Sora, FUN_1403b56e0).
    player_yaw: f32,
    /// His hand and bones this tick (FUN_1403b50f0).
    pose: super::drive_fx::SoraPose,
    /// His TARGET shape's centre above his feet (FUN_1403d7520).
    target_lift: f32,
    /// The room's target holder (its port of FUN_1403dcd70 / FUN_1403dd650)
    /// holds an enemy, locked or not: Sora's +0xdc8 record.
    selected: bool,
    /// Sora may take a command now (FUN_1403ba070's lockout and free
    /// windows), as his motion stood at the start of the tick.
    can_command: bool,
    /// Commands' +0x22 (the motion window that also takes them), +0x1f
    /// (whose windows decide them) and flags (+0xc).
    chains: &'a HashMap<u16, (u16, u8, u32)>,
    /// Sora's push shapes, relative to his origin.
    pushers: &'a [FlareShape],
    /// The scene's effect handles: their effect keys and start ticks.
    effects: &'a HashMap<u32, (u64, u64)>,
    /// The room's running effects after the last effect update.
    fx_live: &'a HashMap<u64, player::magic::FxLive>,
    /// Sora's PTYA records (`obj_party_attack`).
    records: &'a [player::ptya::Record],
    /// The limits' PRTY records and the fall speed their defaults take.
    specs: &'a HashMap<i32, [u32; 13]>,
    fall_max: f32,
    tick: u64,
    /// Effect handles from here on were asked for during this tick; the
    /// effect update has not taken them yet.
    fresh_effects: u32,
}

impl Env for RoomEnv<'_> {
    fn movement_spec(&self, index: i32) -> Option<player::actor_physics::ObjParams> {
        let words = self.specs.get(&index)?;
        let mut p = player::actor_physics::ObjParams::defaults(self.fall_max);
        p.apply_prty(words);
        Some(p)
    }
    fn floor(&self, x: f32, z: f32, top: f32) -> Option<f32> {
        self.world.floor(x, z, top)
    }
    fn line_hit(&self, from: V3, to: V3) -> Option<V3> {
        self.world.line_hit(from, to)
    }
    fn movement(&self, from: V3, wished: V3) -> V3 {
        // Off the floor (a hop, a fall) the body is not held to it.
        let airborne = wished[1] > 0.
            || self
                .world
                .floor(from[0], from[2], from[1] + 1.)
                .is_some_and(|f| from[1] > f + 0.5);
        self.world
            .collide(from, wished, airborne, &self.body)
            .position
    }
    fn check_step(&self, _: V3, _: V3, _: f32, _: f32, _: f32) -> Option<u8> {
        Some(0)
    }
    fn clips(&self, model: u32) -> &dyn EngineClips {
        match self.views.iter().find(|(m, _)| *m == model) {
            Some((_, v)) => v,
            // A prop the program made plays its entry's own motions.
            None => super::enemy_battle::made_kind(enemy::sysobj::model_entry(model))
                .map_or(&self.empty, |k| &*k.clips),
        }
    }
    fn player_position(&self) -> V3 {
        self.player
    }
    fn player_yaw(&self) -> f32 {
        self.player_yaw
    }
    /// 2:56 FUN_140431ad0: &(obj+0xdc8)->+4, the target holder 6:67 reads
    /// too, locked or not.
    fn lockon_target(&self) -> Option<u32> {
        self.attack_target()
    }
    /// A carried object stands where its holder's hand is (FUN_1403b5b40).
    fn attach_point(&self, holder: u32, _bone: i32) -> Option<V3> {
        if holder == PLAYER_OBJECT {
            self.pose.hand_point()
        } else {
            None
        }
    }
    fn bone_point(&self, object: u32, bone: i32, local: V3, _: V3, _: f32) -> Option<V3> {
        (object == PLAYER_OBJECT).then(|| self.pose.point(bone as i16, local))
    }
    fn own_target_lift(&self, object: u32) -> f32 {
        if object == PLAYER_OBJECT {
            self.target_lift
        } else {
            0.
        }
    }
    fn attack_target(&self) -> Option<u32> {
        (self.selected && self.enemy.is_some())
            .then_some(enemy::traps::target::OBJECT_TARGET | ENEMY)
    }
    fn target_radius(&self, id: u32) -> Option<f32> {
        self.enemy.filter(|_| id == ENEMY).map(|f| f.radius)
    }
    fn target_position(&self, id: u32) -> Option<V3> {
        self.enemy
            .filter(|_| id & !enemy::traps::target::OBJECT_TARGET == ENEMY)
            .map(|f| f.centre)
    }
    fn pick_target(&self, _: i32, _: V3) -> Option<u32> {
        self.enemy.map(|_| ENEMY)
    }
    fn player_move_input(&self) -> V3 {
        self.stick
    }
    /// Sora's PTYA set (the current kit's records).
    fn party_attack(&self, object: u32, id: u8) -> Option<player::ptya::Record> {
        if object != PLAYER_OBJECT {
            return None;
        }
        self.records.iter().find(|r| r.id == id).copied()
    }
    fn target_reach(&self, id: u32) -> Option<f32> {
        self.enemy
            .filter(|_| id & !enemy::traps::target::OBJECT_TARGET == ENEMY)
            .map(|f| f.reach)
    }
    fn can_decide_command(&self, object: u32, _command: u16) -> bool {
        object == PLAYER_OBJECT && self.can_command
    }
    fn command_chain(&self, command: u16) -> u16 {
        self.chains.get(&command).map_or(0, |c| c.0)
    }
    fn command_decider(&self, command: u16) -> u8 {
        self.chains.get(&command).map_or(0, |c| c.1)
    }
    fn command_flags(&self, command: u16) -> u32 {
        self.chains.get(&command).map_or(0, |c| c.2)
    }
    fn player_push_shapes(&self) -> Vec<FlareShape> {
        self.pushers.to_vec()
    }
    /// `effect_is_active` on a handle of the scene: the room's effect while
    /// it runs; one asked for this tick or the last that the effect update
    /// has not taken yet counts as running.
    fn effect_active(&self, handle: u32) -> bool {
        let Some(&(key, started)) = self.effects.get(&handle) else {
            // Asked for during this tick (a script may test it before its
            // next halt): it runs.
            return handle >= self.fresh_effects;
        };
        match self.fx_live.get(&key) {
            Some(l) if l.tracked => l.alive,
            Some(_) => false,
            None => self.tick <= started + 1,
        }
    }
    fn effect_position(&self, handle: u32) -> Option<V3> {
        let &(key, _) = self.effects.get(&handle)?;
        self.fx_live.get(&key).filter(|l| l.tracked).map(|l| l.pos)
    }
}

/// FUN_1403c9c00 for Sora's kind-4 entries: a shape only when its bone
/// code carries 0x4000 (the other case needs player +0x9b8 bit 10), its
/// centre the entry's offset lifted by its height offset (+Y down). [I]
/// The bone matrix (FUN_1403b50f0) is taken as Sora's origin unrotated;
/// his only entry has no offset.
fn push_shapes(game: &Game) -> Vec<FlareShape> {
    game.target_state
        .player_push_shapes
        .iter()
        .filter(|e| e.bone as u16 & 0x4000 != 0)
        .map(|e| FlareShape {
            kind: u32::from(e.shape),
            radius: f32::from(e.radius),
            height: f32::from(e.height),
            center: [
                f32::from(e.position[0]),
                f32::from(e.position[1]) - f32::from(e.position_height),
                f32::from(e.position[2]),
                1.,
            ],
        })
        .collect()
}

/// A party limit in progress.
pub struct Running {
    scene: Scene,
    limit: usize,
    views: Vec<(u32, ClipView)>,
    /// The friends taking part (party index, engine object).
    members: Vec<(usize, ObjId)>,
    /// The members the limit faded out (FUN_140400990).
    faded: Vec<usize>,
    /// The commands the scene offers this tick (`command_override`'s
    /// records, FUN_1403b2850): 0 takes Attack's row, 1 is the reaction
    /// command, 2 Limit's row, 3 to 6 a whole deck.
    pub offers: [Option<u16>; 8],
    /// Each record's target (the friend it names).
    targets: [Option<ObjId>; 8],
    /// The scene's effect handles: (effect key, tick asked for).
    effects: HashMap<u32, (u64, u64)>,
    pub command: u16,
    chains: HashMap<u16, (u16, u8, u32)>,
    pushers: Vec<FlareShape>,
    /// Commands the scene has offered (each logged once).
    seen: Vec<u16>,
    /// The last tick a reaction command was offered.
    pub last_reaction: u64,
    /// 2:50's push (FUN_1403d8cf0 -> FUN_1403dba40): the enemies touching
    /// an upright cylinder of this radius (and height) on Sora's place are
    /// pushed out of it at their next move (`enemy_battle::tick`).
    pub camera_push: Option<([f32; 3], f32)>,
    /// The Shadow's landed-hit tally as last counted.
    hits_seen: u32,
    /// The program hid the lock-on reticle (`lockon_hide`, 6:18).
    reticle_hidden: bool,
    /// The serial of the motion Sora last started in the scene.
    motion_serial: u64,
    /// The thrown Keyblade's axes (room frame, columns) from the last
    /// `obj_set_xyzrot` on it.
    weapon_axes: Option<[[f32; 3]; 3]>,
    /// The tick the limit started (the party's fade).
    started: u64,
    /// The effects 1:149 bound to the Keyblade (keys).
    weapon_effects: Vec<u64>,
    /// This tick's attack objects, for the battle enemies (`hand_over`).
    volumes: Vec<super::party_room::OutVolume>,
    /// Which attack slot each of those keys is.
    volume_slots: HashMap<u64, usize>,
    /// The props the program made (`sysobj_appear`), as they are drawn, and
    /// the source their models are read from.
    pub props: super::summon::MadeModels,
    source: Option<std::sync::Arc<data::probe_source::ProbeSource>>,
    /// Each taking-part member's weapon slot 1 clip as last scanned (the
    /// clip's motion, frame and how many clips it has started), for its
    /// frame triggers.
    second_seen: HashMap<usize, (u32, f32, u64)>,
}

/// An object's axes from `obj_set_xyzrot`'s angles (the script frame, the
/// rows `euler_xyz` reads: row-vector Rx·Ry·Rz), turned into the room's
/// frame (C·R·C with C = diag(1, -1, -1)) as columns.
fn axes_of(angles: [f32; 3]) -> [[f32; 3]; 3] {
    let ([sa, sb, sc], [ca, cb, cc]) = (angles.map(f32::sin), angles.map(f32::cos));
    let rows = [
        [cb * cc, cb * sc, -sb],
        [sa * sb * cc - ca * sc, sa * sb * sc + ca * cc, sa * cb],
        [ca * sb * cc + sa * sc, ca * sb * sc - sa * cc, ca * cb],
    ];
    [
        [rows[0][0], -rows[0][1], -rows[0][2]],
        [-rows[1][0], rows[1][1], rows[1][2]],
        [-rows[2][0], rows[2][1], rows[2][2]],
    ]
}

/// The character's clip view for a limit: its idle and the limit's motions.
fn view_of(
    l: &LoadedLimit,
    character: u8,
    weapon: bool,
    idle: (u32, u32),
    clip: &dyn Fn(u16) -> Option<(u32, u32, Vec<V3>)>,
) -> ClipView {
    let mut v = ClipView::default();
    v.clips.insert(0, (idle.0, idle.1, Vec::new()));
    for id in l.file.motion_ids() {
        let c = clip_id(l.index, id);
        let slot = MOTIONS + id as usize;
        let w = weapon.then_some(0);
        let Some(events) = l
            .events
            .iter()
            .find(|((ch, wp, cid), _)| *ch == character && *wp == w && *cid == c)
            .map(|(_, e)| e.clone())
        else {
            continue;
        };
        if let Some((length, loop_start, roots)) = clip(c) {
            let roots = if weapon { Vec::new() } else { roots };
            v.clips.insert(slot, (length, loop_start, roots));
            v.events.insert(slot, events);
        }
    }
    v
}

/// Sora's clip view for a limit that plays his own motions (Limit Form's):
/// each scripted motion by its id, with its trigger tables.
fn own_view(
    events: &HashMap<u16, MotionEvents>,
    locomotion: &[(u32, u32); 6],
    clip: &dyn Fn(u16) -> Option<(u32, u32, Vec<V3>)>,
) -> ClipView {
    let mut v = ClipView::default();
    // Motions 0..=5 (idle, walk, run, jump, fall, land): the program queues
    // the fall (4) behind an air finisher. [I] Their trigger tables are not
    // given.
    for (id, &(length, loop_start)) in locomotion.iter().enumerate() {
        v.clips.insert(id, (length, loop_start, Vec::new()));
    }
    for (&id, e) in events {
        if let Some((length, loop_start, roots)) = clip(id) {
            v.clips.insert(usize::from(id), (length, loop_start, roots));
            v.events.insert(usize::from(id), e.clone());
        }
    }
    v
}

/// The objects a guest's limit makes for itself with `sysobj_appear`
/// (FUN_1403df930): Tron's 0x6db (P_TR010) and Riku's 0x861 (P_EH010), the
/// entries their `limt` rows name at +0x24 (Jack Sparrow's row names none,
/// and his program makes nothing). They are objects of type 9 with their own
/// model, motions and script ([`props_spawner`]); this bare stand-in serves
/// when the object table cannot be read.
struct Props;

/// The spawner of the limit's props: each gets its entry's script, and its
/// model and motions are read so the scene plays them and the room draws it
/// (`summon::MadeModels`).
fn props_spawner(
    source: &std::sync::Arc<data::probe_source::ProbeSource>,
) -> Option<super::summon::Spawner> {
    let objects = super::enemy_prepare::objects(source).ok()?;
    Some(super::summon::Spawner::new(source.clone(), &objects).drawing(&objects, 9))
}

/// The props the program made, as they are drawn.
fn made_props(scene: &Scene) -> Vec<super::enemy_script::MadeFighter> {
    (enemy::limit_scene::PROPS..enemy::limit_scene::PROPS + 16)
        .filter_map(|id| scene.object(id))
        .filter_map(super::enemy_script::made_fighter)
        .collect()
}

impl enemy::world::Spawner for Props {
    fn appear(&mut self, _: &enemy::world::AppearRequest) -> Option<enemy::world::Appeared> {
        Some(enemy::world::Appeared {
            payload: None,
            sys: Sysobj::bare(),
        })
    }
}

fn attached(owner: ObjId, model: u32) -> Sysobj {
    let mut s = Sysobj::bare();
    s.model = model;
    // A weapon of Sora's side is not of the enemy class.
    s.class_flags &= !enemy::sysobj::class_flag::ENEMY;
    s.team = SORA_TEAM;
    s.attached = Some(Attach {
        to: owner,
        bone: 0,
        flags: 0,
        callback: None,
    });
    s
}

fn room_body(game: &Game) -> player::Body {
    player::Body {
        radius: game.params.radius,
        height: game.params.height,
        step: game.params.step_height,
    }
}

pub fn room_enemy_radius(game: &Game) -> Option<f32> {
    game.enemy
        .as_ref()
        .and_then(|rt| rt.targets.first())
        .map(|t| t.2)
}

/// What the limit's attacks go for: the enemy in Sora's target holder, or the
/// nearest there is.
#[derive(Clone, Copy)]
struct Foe {
    /// The TARGET shape's centre (FUN_1403bdde0).
    centre: V3,
    /// Its radius, and with Sora's (FUN_1403d7520).
    radius: f32,
    reach: f32,
}

fn limit_target(game: &Game) -> Option<Foe> {
    let own = game.enemy.as_ref().map_or(0., |rt| rt.sora_target_radius);
    let shadow = game
        .enemy
        .as_ref()
        .filter(|rt| rt.enabled && rt.enemy.targetable())
        .map(|rt| Foe {
            centre: super::enemy_targets(rt)
                .first()
                .map_or(rt.enemy.position, |t| t.centre),
            radius: room_enemy_radius(game).unwrap_or(0.),
            reach: rt.target_reach,
        });
    let actors = game.party_state.gallery_targets.iter().map(|t| Foe {
        centre: t.centre.to_array(),
        radius: t.radius,
        reach: t.radius + own,
    });
    let mut all: Vec<Foe> = actors.chain(shadow).collect();
    let near = |to: V3| {
        move |f: &Foe| {
            let d = [
                f.centre[0] - to[0],
                f.centre[1] - to[1],
                f.centre[2] - to[2],
            ];
            d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
        }
    };
    let Some(held) = game.target_state.selected_target else {
        let at = near(game.sora.player.position);
        all.sort_by(|a, b| at(a).total_cmp(&at(b)));
        return all.first().copied();
    };
    let at = near(held);
    all.sort_by(|a, b| at(a).total_cmp(&at(b)));
    // The holder's point is this tick's, the list's the last tick's.
    Some(
        all.first()
            .copied()
            .filter(|f| at(f) < 150. * 150.)
            .unwrap_or(Foe {
                centre: held,
                radius: 40.,
                reach: 40. + own,
            }),
    )
}

/// His TARGET shape's centre above his feet.
fn sora_lift(game: &Game) -> f32 {
    super::enemy_target::player_targetcentre(game)
        .map_or(0., |c| c[1] - game.sora.player.position[1])
}

pub fn room_enemy(game: &Game) -> Option<V3> {
    game.enemy
        .as_ref()
        .filter(|rt| rt.enabled && rt.enemy.targetable())
        .map(|rt| rt.enemy.position)
}

impl Running {
    /// The special deck's rows while its window is up (Trinity Limit).
    pub fn special_deck(&self) -> Option<Vec<(u16, u16)>> {
        let l = self.scene.limit();
        l.special.then(|| l.combo.to_vec())
    }

    /// FUN_140400990: a member the limit faded out is gone from view after
    /// its 15 frames (the fade itself is not drawn, as the Drive's).
    pub fn hides(&self, member: usize, tick: u64) -> bool {
        self.faded.contains(&member) && tick >= self.started + PARTY_FADE
    }

    /// Where Sora's Keyblade flies while a Limit Form limit has let it go
    /// (its object detached from his hand).
    pub fn thrown_weapon(&self) -> Option<(V3, Option<[[f32; 3]; 3]>)> {
        if !player::limit_form::LIMITS.contains(&self.command) {
            return None;
        }
        let o = self.scene.object(WEAPONS)?;
        o.sys
            .attached
            .is_none()
            .then_some((o.sys.position, self.weapon_axes))
    }

    /// The thrown Keyblade's own motion and its tick, once the program
    /// started one on it.
    pub fn thrown_motion(&self) -> Option<(usize, u32)> {
        self.thrown_weapon()?;
        let o = self.scene.object(WEAPONS)?;
        (o.sys.motion.slot != 0).then_some((o.sys.motion.slot, o.sys.motion.tick))
    }

    /// The program hid the lock-on reticle (`lockon_hide`).
    pub fn hides_reticle(&self) -> bool {
        self.reticle_hidden
    }

    /// The shot pool's points to draw (Trinity Limit's shots).
    pub fn shot_points(&self) -> Vec<enemy::traps::trinity::Point> {
        self.scene.shot_points()
    }

    /// The frame the draw left in a shot's point.
    pub fn set_shot_frame(&mut self, base: u32, frame: u8) {
        self.scene.set_shot_frame(base, frame);
    }
}

/// FUN_1403d8b40 for a party limit's command.
pub fn start(game: &mut Game, command: u16, tick: u64) -> Result<(), String> {
    let source = game.limits.party_limits.clone();
    let (k, l) = source
        .limits
        .iter()
        .enumerate()
        .find(|(_, l)| l.row.command == command)
        .ok_or("no file for this limit")?;
    // FUN_1403e7800 finds no row with Donald or Goofy for the lion.
    if second_deck::lion_refuses(second_deck::sora_is_lion(game), &l.row.members) {
        return Err("the lion takes no limit with Donald or Goofy".into());
    }
    // The friends taking part, in the row's order (the leader first; Sora
    // is character 1).
    let mut members = Vec::new();
    for &c in l.row.members.iter().filter(|&&c| c > 1) {
        let i = game
            .party
            .iter()
            .position(|m| m.kind.character == c && !m.stored)
            .ok_or("a member of the limit is not in the field")?;
        members.push((i, FRIEND + members.len() as ObjId));
    }
    // Sora's clips (his kit's scripted ones) and each friend's.
    let sora_idle = (game.clips.idle.end, game.clips.idle.loop_start);
    let sora_clip = |c: u16| {
        let (_, clip, roots) = game.clips.scripted_clip(c)?;
        Some((clip.end, clip.loop_start, roots.clone()))
    };
    let mut views = if l.own {
        // Limit Form's: Sora's own scripted motions with their triggers.
        let events = game
            .drive
            .as_ref()
            .and_then(|d| d.script_events.get(&player::forms::LIMIT))
            .cloned()
            .unwrap_or_default();
        let c = &game.clips;
        let locomotion =
            [&c.idle, &c.walk, &c.run, &c.jump, &c.fall, &c.land].map(|k| (k.end, k.loop_start));
        // The Keyblade's own motion when `limitform` throws it (Strike
        // Raid's `motion_start(kb, 235, 0)`).
        let mut weapon = ClipView::default();
        if let Some(t) = game
            .drive
            .as_ref()
            .and_then(|d| d.thrown.get(&player::forms::LIMIT))
        {
            weapon.clips.insert(
                usize::from(super::character_kit::THROWN_MOTION),
                (t.end, t.loop_start, Vec::new()),
            );
        }
        vec![
            (1, own_view(&events, &locomotion, &sora_clip)),
            (WEAPON_MODEL + 1, weapon),
        ]
    } else {
        vec![
            (1, view_of(l, 1, false, sora_idle, &sora_clip)),
            (WEAPON_MODEL + 1, view_of(l, 1, true, sora_idle, &sora_clip)),
        ]
    };
    for &(i, _) in &members {
        let kind = game.party[i].kind.clone();
        let c = kind.character;
        let idle = kind
            .motions
            .get(&0)
            .map_or((60, 0), |d| (d.end(), d.loop_start));
        let member_clip = |id: u16| {
            let d = kind.motions.get(&id)?;
            Some((
                d.end(),
                d.loop_start,
                d.root.iter().map(|r| r.to_array()).collect(),
            ))
        };
        views.push((u32::from(c), view_of(l, c, false, idle, &member_clip)));
        views.push((
            WEAPON_MODEL + u32::from(c),
            view_of(l, c, true, idle, &member_clip),
        ));
    }
    // The bodies: Sora, his Keyblade, the friends and theirs, the enemy.
    let mut sora = Sysobj::bare();
    sora.model = 1;
    sora.team = SORA_TEAM;
    sora.entry_part = u16::from(SORA);
    // The `limitform` program acts only for the Limit Form Sora (L1604:
    // objentry 0x95d..0x961, P_EX100_KH1F and its world variants).
    if l.own {
        sora.entry_id = LIMIT_FORM_OBJECT;
    }
    sora.position = game.sora.player.position;
    sora.yaw = game.sora.player.yaw;
    // His heading turns toward `obj_wish_dir` (+0x7a8) at his PRTY turn
    // speed per tick (the sysobj steps twice its rate).
    sora.turn_rate = game.params.turn_speed * 0.5;
    sora.sstm.fall_max = game.params.fall_max;
    sora.weapons = vec![WEAPONS];
    let mut others = vec![Participant {
        id: WEAPONS,
        sys: attached(PLAYER_OBJECT, WEAPON_MODEL + 1),
    }];
    let mut friends = Vec::new();
    for (n, &(i, id)) in members.iter().enumerate() {
        let m = &game.party[i];
        let mut s = Sysobj::bare();
        s.model = u32::from(m.kind.character);
        s.team = SORA_TEAM;
        // Objentry +0x4c (FUN_1403b5b20): the character (`obj_search_by_part`).
        s.entry_part = u16::from(m.kind.character);
        s.position = m.follower.position;
        s.yaw = m.follower.yaw;
        let weapon = WEAPONS + 1 + n as ObjId;
        s.weapons = vec![weapon];
        others.push(Participant {
            id: weapon,
            sys: attached(id, WEAPON_MODEL + u32::from(m.kind.character)),
        });
        friends.push(Participant { id, sys: s });
    }
    let enemy = limit_target(game);
    {
        let mut s = Sysobj::bare();
        place_foe(&mut s, enemy, sora.position);
        // Enemies are team 2 (FUN_1403ab4a0, FUN_1403d0150 test +0x4dc).
        s.team = 2;
        others.push(Participant { id: ENEMY, sys: s });
        let target = enemy::sysobj::Target {
            id: enemy::traps::target::OBJECT_TARGET | ENEMY,
            kind: -1,
            group: 0,
        };
        sora.target = target;
        // The friends fight the same one (their battle target, obj+0xbf8).
        for f in &mut friends {
            f.sys.target = target;
        }
    }
    let row = game
        .limits
        .second_deck
        .as_ref()
        .and_then(|d| d.commands.get(&command));
    let (cost, time) = row.map_or((0xff, 180.), |c| (c.cost, f32::from(c.time)));
    // FUN_1403a39b0: a mission may name every party limit's MP cost.
    let cost = if l.own {
        cost
    } else {
        super::boss::limit_cost(game.mission.as_ref().and_then(|m| m.limit_cost), cost)
    };
    let chains: HashMap<u16, (u16, u8, u32)> = game
        .limits
        .second_deck
        .as_ref()
        .map(|d| {
            d.commands
                .iter()
                .map(|(&id, c)| (id, (c.chain, c.decider, c.flags)))
                .collect()
        })
        .unwrap_or_default();
    let pushers = push_shapes(game);
    let env = RoomEnv {
        world: &game.world,
        body: room_body(game),
        views: &views,
        empty: ClipView::default(),
        stick: [0.; 3],
        enemy,
        player: game.sora.player.position,
        player_yaw: game.sora.player.yaw,
        pose: super::drive_fx::sora_pose(game),
        target_lift: sora_lift(game),
        selected: game.target_state.selected_target.is_some(),
        can_command: true,
        chains: &chains,
        pushers: &pushers,
        effects: &HashMap::new(),
        fx_live: &game.fx_state.fx_live,
        records: &game.clips.records,
        specs: &source.movement,
        fall_max: game.params.fall_max,
        tick,
        fresh_effects: u32::MAX,
    };
    let mut scene = Scene::start(&env, &l.file.program, command, time, sora, friends, others)?;
    // Limit Form's program is his object's: his frame events 7 reach it
    // (motion 247's shots, trigger 0x11).
    scene.player_events = l.own;
    let props_source = game.drive.as_ref().map(|d| d.source());
    match props_source.as_ref().and_then(props_spawner) {
        Some(spawner) => scene.set_spawner(Box::new(spawner)),
        None => scene.set_spawner(Box::new(Props)),
    }
    // KH2_LIMIT_TRACE: the end event lists every trap the scene called.
    if visual::env::is_set("KH2_LIMIT_TRACE") {
        scene.trace();
    }
    // FUN_1403d8b40: a Limit Form limit (FUN_1403e8300) costs the form's
    // time (FUN_1403a9cf0 with the cost negated, ×12); a party limit all of
    // Sora's MP (MP Charge starts). The others fade.
    if l.own {
        let p = &mut game.sora.player;
        let (charging, boost, rate) = (p.mp_charging, p.abilities.drive_boost, p.drive.rate);
        p.drive.gain(
            player::limit_form::form_time_cost(cost),
            charging,
            boost,
            rate,
        );
    } else {
        game.sora
            .player
            .mp
            .change(-i32::from(cost), player::magic::CHARGE_LENGTH);
        game.sora.player.mp_charging = game.sora.player.mp.charging();
    }
    // FUN_1403d8b40: a limit whose first participant is not Sora has him
    // call that member by name (FUN_1403d7ec0).
    if l.row.members[0] != SORA {
        super::party_change::sora_calls(game, l.row.members[0]);
    }
    // The limit's first motion takes over from a damage motion whose
    // window let the command through, so only a hit taken during the limit
    // ends it (the `limitform` motion test, trigger 22). [I: the start's
    // motion replaces the current one, FUN_1403d8b40 -> the program's
    // first motion request.]
    if l.own && matches!(game.sora.player.action, Action::Hurt(_)) {
        game.sora.player.action = Action::Idle;
        game.sora.player.frame = 0;
    }
    let mut faded = Vec::new();
    for (i, m) in game.party.iter_mut().enumerate() {
        if !m.stored && !members.iter().any(|&(j, _)| j == i) {
            m.stored = true;
            faded.push(i);
        }
    }
    game.event(
        serde_json::json!({"event":"party_limit_start","tick":tick,"command":command,
        "command_name":crate::dev_names::command(command),
        "file":l.row.file_name(),"time":time,"cost":cost,
        "members":members.iter().map(|m| m.0).collect::<Vec<_>>(),"faded":faded}),
    );
    game.limits.party_limit = Some(Running {
        scene,
        limit: k,
        views,
        members,
        faded,
        offers: [None; 8],
        motion_serial: 0,
        weapon_axes: None,
        started: tick,
        weapon_effects: Vec::new(),
        volumes: Vec::new(),
        volume_slots: HashMap::new(),
        targets: [None; 8],
        effects: HashMap::new(),
        command,
        chains,
        pushers,
        seen: Vec::new(),
        last_reaction: tick,
        camera_push: None,
        hits_seen: game.enemy.as_ref().map_or(0, |rt| rt.hits_landed),
        reticle_hidden: false,
        props: Default::default(),
        source: props_source,
        second_seen: HashMap::new(),
    });
    Ok(())
}

/// One tick of the limit in place of Sora's own update: the command taken
/// (the reaction button on record 1's, the decide button on the Attack row
/// record 0 took), the scene, its events, then Sora and the friends stand
/// and play where the scene put them.
pub fn tick(
    game: &mut Game,
    tick: u64,
    rc: bool,
    decide: Option<usize>,
    stick: V3,
) -> player::Step {
    let Some(mut run) = game.limits.party_limit.take() else {
        return player::Step::default();
    };
    let source = game.limits.party_limits.clone();
    let l = &source.limits[run.limit];
    // Limit Form's: a hit outside the motions' invulnerable windows plays his
    // damage motion, which fails the limit's motion test (`limitform` trigger
    // 22) and the limit ends; he carries on with the reaction.
    if l.own && matches!(game.sora.player.action, Action::Hurt(_)) {
        game.event(serde_json::json!({"event":"party_limit_interrupted","tick":tick}));
        end(game, run, tick, true);
        return player::Step::default();
    }
    // The attack objects that landed on the battle enemies last tick.
    let landed: Vec<u64> = game
        .party_state
        .party_struck
        .iter()
        .filter(|s| s.1 & super::party_room::SCENE_VOLUME == super::party_room::SCENE_VOLUME)
        .map(|s| s.1)
        .collect();
    // A participant's own swing that landed (`obj_is_hit_attack`, +0x640):
    // a friend's by its volumes, Sora's by the hits the room counted.
    for &(member, _) in game
        .party_state
        .party_struck
        .iter()
        .filter(|s| s.1 & super::party_room::SCENE_VOLUME != super::party_room::SCENE_VOLUME)
    {
        if let Some(&(_, id)) = run.members.iter().find(|m| m.0 == member)
            && let Some(o) = run.scene.object_mut(id)
        {
            o.sys.attack_hit = true;
        }
    }
    if game
        .enemy
        .as_ref()
        .is_some_and(|rt| rt.hits_landed != run.hits_seen)
    {
        run.scene.player_mut().attack_hit = true;
    }
    game.party_state
        .party_struck
        .retain(|s| s.1 & super::party_room::SCENE_VOLUME != super::party_room::SCENE_VOLUME);
    for key in landed {
        if let Some(&slot) = run.volume_slots.get(&key) {
            run.scene.struck(slot);
        }
    }
    let enemy = limit_target(game);
    let can_command = game.sora.player.can_command(&game.clips);
    let status = {
        let env = RoomEnv {
            world: &game.world,
            body: room_body(game),
            views: &run.views,
            empty: ClipView::default(),
            stick,
            enemy,
            player: game.sora.player.position,
            player_yaw: game.sora.player.yaw,
            pose: super::drive_fx::sora_pose(game),
            target_lift: sora_lift(game),
            selected: game.target_state.selected_target.is_some(),
            can_command,
            chains: &run.chains,
            pushers: &run.pushers,
            effects: &run.effects,
            fx_live: &game.fx_state.fx_live,
            records: &game.clips.records,
            specs: &source.movement,
            fall_max: game.params.fall_max,
            tick,
            fresh_effects: run.scene.effect_watermark(),
        };
        let at = game.sora.player.position;
        if let Some(e) = run.scene.object_mut(ENEMY) {
            place_foe(&mut e.sys, enemy, at);
        }
        let record = if rc && run.offers[1].is_some() {
            Some(1)
        } else {
            decide
        };
        // FUN_1403b6950 -> FUN_1403ba070: the command is taken only inside
        // the windows of the motions that decide it.
        let special = run.special_deck();
        let taken = record
            .and_then(|r| match r.checked_sub(SPECIAL) {
                Some(k) => Some((special?.get(k)?.0, None)),
                None => Some((run.offers.get(r).copied().flatten()?, run.targets[r])),
            })
            .filter(|&(cmd, target)| run.scene.can_decide(&env, cmd, target))
            .map(|(cmd, _)| cmd);
        let followed = taken.inspect(|&cmd| run.scene.follow_up(&env, cmd));
        (run.scene.tick(&env), followed)
    };
    let (status, followed) = status;
    let made = made_props(&run.scene);
    if let Some(source) = run.source.clone() {
        for (id, entry, loaded) in run.props.pose(&source, &made) {
            game.event(serde_json::json!({"event":"party_limit_prop","tick":tick,
                "id":id,"entry":entry,"loaded":loaded}));
        }
    }
    if let Some(cmd) = followed {
        game.event(serde_json::json!({"event":"party_limit_follow_up","tick":tick,"command":cmd}));
        // Limit Form's finishers give the form EXP (limit_exec's branch for
        // them, limitform-01 §1.6).
        if l.own
            && player::forms::LIMIT_EXP_COMMANDS.contains(&cmd)
            && let Some(d) = game.drive.as_mut()
        {
            d.pending_exp += 1;
        }
    }
    // The scene re-offers its commands every tick a window is open.
    run.offers = [None; 8];
    run.targets = [None; 8];
    let pax = l.pax.clone();
    let members = run.members.clone();
    let anchor = |o: Option<ObjId>| match o {
        Some(PLAYER_OBJECT) => Some(Anchor::Caster),
        Some(id) => members
            .iter()
            .find(|m| m.1 == id)
            .map(|m| Anchor::Party(m.0 + 1)),
        None => None,
    };
    let mut strikes = Vec::new();
    for e in run.scene.take_events() {
        match e {
            Event::Service {
                name: "command_override",
                words,
                other,
                ..
            } => {
                let r = words[0] as usize;
                if r < run.offers.len() {
                    let cmd = words[1] as u16;
                    if !run.seen.contains(&cmd) {
                        run.seen.push(cmd);
                        let c = run.chains.get(&cmd).copied().unwrap_or_default();
                        game.event(serde_json::json!({"event":"party_limit_offer","tick":tick,
                            "record":r,"command":cmd,"target":other,"chain":c.0,
                            "decider":c.1,"flags":c.2}));
                    }
                    run.offers[r] = Some(cmd);
                    run.targets[r] = other;
                    if r == 1 {
                        run.last_reaction = tick;
                    }
                }
            }
            // Limit Form's: what its program starts on Sora or his Keyblade
            // comes from the form's container (FUN_1403cc650 with Sora's
            // object). [I] One on the Keyblade is placed where it is; 1:149's
            // (`other`, FUN_1403b6670 on the Keyblade) goes with it.
            Event::EffectStart {
                object,
                effect,
                handle,
                position,
                other,
                ..
            } if l.own && (object == PLAYER_OBJECT || object == WEAPONS) => {
                let key = FX_KEY | u64::from(handle);
                run.effects.insert(handle, (key, tick));
                let on_blade = other == Some(WEAPONS);
                if on_blade {
                    run.weapon_effects.push(key);
                }
                let (bound, at) = if object == PLAYER_OBJECT && !on_blade {
                    (position.is_none().then_some(Anchor::Caster), position)
                } else {
                    (
                        None,
                        position.or_else(|| run.scene.object(WEAPONS).map(|o| o.sys.position)),
                    )
                };
                game.fx_state.fx_calls.push(super::spell_fx::Call {
                    pax: pax.clone(),
                    fx: player::magic::Fx::Start {
                        key,
                        id: effect as u16,
                        bound,
                        at,
                    },
                });
            }
            Event::EffectStart {
                object: LIMIT_EFFECTS,
                effect,
                handle,
                position,
                other,
                ..
            } => {
                let key = FX_KEY | u64::from(handle);
                run.effects.insert(handle, (key, tick));
                game.fx_state.fx_calls.push(super::spell_fx::Call {
                    pax: pax.clone(),
                    fx: player::magic::Fx::Start {
                        key,
                        id: effect as u16,
                        bound: anchor(other),
                        at: position,
                    },
                });
            }
            Event::EffectCommand {
                trap,
                handle,
                words,
                vector,
            } => {
                let Some(&(key, _)) = run.effects.get(&handle) else {
                    continue;
                };
                // The script's (engine) frame to the room's: (x, -y, -z).
                let v = vector.map(|v| [v[0], -v[1], -v[2]]);
                let fx = match (trap, v) {
                    (38, Some(v)) => player::magic::Fx::Pos(key, v),
                    (39, _) => match vector {
                        Some(s) => player::magic::Fx::Scale(key, s),
                        None => continue,
                    },
                    (40, _) => match vector {
                        Some(e) => player::magic::Fx::Rot(key, e),
                        None => continue,
                    },
                    (41, Some(v)) => player::magic::Fx::Dir(key, v),
                    // 0:85 (FUN_14041e1c0 -> FUN_1402be8f0) ends the loop as 44 does
                    // (+0x91) and sets the element's +0xc bit 0; 51 kills it at once.
                    (44 | 85, _) => player::magic::Fx::LoopEnd(key),
                    (51, _) => player::magic::Fx::Kill(key),
                    (66, _) => player::magic::Fx::Pause(key, words[0] != 0),
                    (67, _) => match vector {
                        Some([r, g, b]) => player::magic::Fx::Colour(
                            key,
                            [r, g, b, f32::from_bits(words[1])]
                                .map(|c| if c.is_nan() { 0. } else { c }),
                        ),
                        None => continue,
                    },
                    (52, _) => player::magic::Fx::Fade(key, f32::from_bits(words[0])),
                    _ => continue,
                };
                game.fx_state.fx_calls.push(super::spell_fx::Call {
                    pax: pax.clone(),
                    fx,
                });
            }
            Event::AttackStrike {
                slot,
                target: Some(ENEMY),
                param,
                serial,
                owner,
                ..
            } => strikes.push(Strike {
                slot,
                param,
                serial,
                owner,
            }),
            // The thrown Keyblade's turn (8:2 after 6:68's angles): the
            // vector came through the position conversion; its raw angles
            // are taken back.
            Event::Service {
                name: "obj_set_xyzrot",
                object: Some(WEAPONS),
                vector: Some(v),
                ..
            } => run.weapon_axes = Some(axes_of([v[0], -v[1], -v[2]])),
            // 2:50's camera (FUN_1403d8cf0): the limit file's event, based
            // on Sora's +0x808 as it is now (current_event.rs): his place
            // less his motion's root (FUN_1403cca30; no root while the
            // motion blends in, FUN_1403c7b20), turned as he faces. [I] The
            // root's own turn is taken as none.
            Event::Service {
                name: "limit_camera_start",
                words,
                ..
            } => {
                let name = words[0].to_le_bytes();
                // FUN_1403b9ac0 first, when the event is there: Sora is
                // swept out of the walls within 500 (DAT_1405b4fe8), the
                // 2:50 flag choosing an airborne sweep.
                let at = run.scene.player().position;
                if l.file.cameras.iter().any(|(n, _)| *n == name) {
                    let to = game.world.sweep_out(at, CAMERA_SWEEP, words[2] != 0);
                    game.event(serde_json::json!({"event":"limit_camera_sweep","tick":tick,
                        "from":at,"to":to,"airborne":words[2] != 0,
                        "floor":game.world.floor(at[0], at[2], at[1] + 1.)}));
                    if let Some(to) = to {
                        run.scene.player_mut().position = to;
                        game.sora.player.position = to;
                    }
                }
                let p = run.scene.player();
                let root = run
                    .views
                    .iter()
                    .find(|(m, _)| *m == 1)
                    .filter(|_| p.motion.blend <= 0.)
                    .and_then(|(_, v)| v.clips.get(&p.motion.slot))
                    .and_then(|c| c.2.get(p.motion.tick as usize))
                    .copied()
                    .unwrap_or([0.; 3]);
                let (sin, cos) = p.yaw.sin_cos();
                let place = [
                    p.position[0] - (root[0] * cos + root[2] * sin),
                    p.position[1] - root[1],
                    p.position[2] - (-root[0] * sin + root[2] * cos),
                ];
                let (yaw, radius) = (p.yaw, f32::from_bits(words[1]));
                let started = super::current_event::start_limit_camera(
                    game,
                    &l.file.cameras,
                    name,
                    yaw,
                    place.into(),
                );
                game.event(serde_json::json!({"event":"limit_camera_event","tick":tick,
                    "name":String::from_utf8_lossy(&name).trim_end_matches(char::from(0)),
                    "started":started,"place":place,"yaw":yaw,"root":root,
                    "radius":radius,"flag":words[2]}));
                if started && radius > 0. {
                    run.camera_push = Some((game.sora.player.position, radius));
                }
            }
            // 6:17 / 6:18: the lock-on reticle shown or hidden.
            Event::Service {
                name: "lockon_shown",
                words,
                ..
            } => run.reticle_hidden = words[0] == 0,
            // 6:31: every prize in the field flies to Sora (prize_room.rs).
            Event::Service {
                name: "prize_drain",
                ..
            } => {
                game.party_state.prize_drain = true;
                game.event(serde_json::json!({"event":"party_limit_prize_drain","tick":tick}));
            }
            // FUN_14040dd70 case 0x1e: a line of the limit's voice bank asked
            // of its YS::VOICE_EE (FUN_1403d8ae0), at the priority a second
            // parameter gives (0 without one). The params lead with the slot.
            Event::MotionEvent {
                object,
                range: false,
                kind: LIMIT_VOICE_EVENT,
                params,
            } => {
                let priority = params.get(2).map_or(0, |&p| i32::from(p as i16));
                if let Some(&line) = params.get(1) {
                    limit_voice(game, l.voice_bank, line, priority, object.into());
                }
            }
            Event::Service { name, words, .. } if name != "player_set_exec_rc" => {
                game.event(
                    serde_json::json!({"event":"party_limit_service","tick":tick,
                    "name":name,"words":&words[..4]}),
                );
            }
            _ => {}
        }
    }
    // Weapon slot 1's object (Mulan's Mushu) runs its own clip's frame
    // triggers (FUN_14040dd70): its 0x1e lines go to the limit's voice, and
    // a trigger 1 starts an element of the limit's container bound to it
    // (case 1, FUN_1402c6b30).
    for &(index, _) in &run.members {
        let Some(m) = game.party.get(index) else {
            continue;
        };
        let Some((data, frame)) = m.shown().filter(|(d, _)| !d.weapon2_events.is_empty()) else {
            continue;
        };
        // The scene plays the limit's clips on the member's state, not its
        // controller: the clip is the state's motion, at its frame.
        let (clip, now) = (u32::from(m.follower.motion()), frame as f32);
        let passed = |at: f32| match run.second_seen.get(&index) {
            Some(&(seen, last, _)) if seen == clip => {
                if now >= last {
                    at > last && at <= now
                } else {
                    at > last || (at >= data.loop_start as f32 && at <= now)
                }
            }
            _ => at <= now,
        };
        let lines: Vec<(u16, i32)> = data
            .weapon2_events
            .iter()
            .filter(|e| e.kind == LIMIT_VOICE_EVENT && passed(e.frame as i16 as f32))
            .filter_map(|e| {
                let priority = e.params.get(1).map_or(0, |&p| i32::from(p as i16));
                Some((*e.params.first()?, priority))
            })
            .collect();
        let elements: Vec<u16> = data
            .weapon2_events
            .iter()
            .filter(|e| e.kind == 1 && passed(e.frame as i16 as f32))
            .filter_map(|e| e.params.first().copied())
            .collect();
        let starts = match run.second_seen.get(&index) {
            Some(&(seen, _, n)) if seen == clip => n,
            Some(&(_, _, n)) => n + 1,
            None => 0,
        };
        // Its bones of this frame in the member's space: [I] only a slot
        // carried by the owner's object matrix (Mushu's) is placed.
        let bones = m
            .kind
            .weapon2
            .as_ref()
            .zip(data.weapon2_motion.as_ref())
            .filter(|_| m.kind.hand2_bone == OBJECT_MATRIX)
            .and_then(|(model, motion)| {
                let key = (data.key_start as usize + frame) as f32;
                let (matrices, _) = model.skinning.evaluated_matrices(motion, key).ok()?;
                Some(
                    matrices
                        .iter()
                        .map(bevy::math::Mat4::from_cols_array_2d)
                        .collect::<Vec<_>>(),
                )
            });
        let pose = (
            bevy::math::Vec3::from_array(m.follower.position),
            m.follower.yaw,
        );
        let name = m.kind.name;
        run.second_seen.insert(index, (clip, now, starts));
        for (line, priority) in lines {
            limit_voice(game, l.voice_bank, line, priority, name.into());
        }
        let Some(bones) = bones else {
            continue;
        };
        let actor = SECOND_ACTOR | index as u64;
        game.actor_state.actor_poses.insert(actor, pose);
        game.actor_state.actor_bones.insert(
            actor,
            super::enemy_combat::ActorBones {
                matrices: std::sync::Arc::new(bones),
                removed_root: bevy::math::Vec3::ZERO,
            },
        );
        game.actor_held.insert(
            actor,
            super::bound_object::Held::plain(super::bound_object::MotionKey::Serial(starts)),
        );
        for id in elements {
            game.fx_state.fx_calls.push(super::spell_fx::Call {
                pax: pax.clone(),
                fx: player::magic::Fx::Start {
                    key: SECOND_FX | (index as u64) << 52 | tick << 8 | u64::from(id & 0xff),
                    id,
                    bound: Some(Anchor::Actor(actor)),
                    at: None,
                },
            });
            game.event(
                serde_json::json!({"event":"party_limit_second_effect","tick":tick,
                "member":name,"clip":clip,"frame":now,"id":id}),
            );
        }
    }
    // What 1:149 bound to the Keyblade follows it.
    if let Some(at) = run.scene.object(WEAPONS).map(|o| o.sys.position) {
        for &key in &run.weapon_effects {
            game.fx_state.fx_calls.push(super::spell_fx::Call {
                pax: pax.clone(),
                fx: player::magic::Fx::Pos(key, at),
            });
        }
    }
    // Limit Form's follow-ups: a range 20 of the motion Sora plays offers
    // its command as the reaction command (FUN_14040d810 case 0x14), and
    // the press reaches the program's trigger 23.
    if l.own
        && let Some((_, v)) = run.views.iter().find(|(m, _)| *m == 1)
    {
        let p = run.scene.player();
        let slot = p.motion.slot;
        let clock = enemy::motion::native_clock(p.motion.tick, v.length(slot), v.loop_start(slot));
        let offer = v.events(slot).and_then(|e| {
            e.ranges
                .iter()
                .find(|r| {
                    r.kind == 20
                        && u32::from(r.start) <= clock
                        && (r.end == u16::MAX || clock < u32::from(r.end))
                })
                .and_then(|r| r.params.first().copied())
        });
        if let Some(cmd) = offer {
            if !run.seen.contains(&cmd) {
                run.seen.push(cmd);
                game.event(serde_json::json!({"event":"party_limit_offer","tick":tick,
                    "record":1,"command":cmd,"range":20}));
            }
            run.offers[1] = Some(cmd);
            run.last_reaction = tick;
        }
    }
    // Sora stands and plays where the scene has him.
    let proxy = run.scene.player();
    let slot = proxy.motion.slot;
    game.sora.player.position = proxy.position;
    game.sora.player.yaw = proxy.yaw;
    game.sora.player.action = if l.own && slot != 0 {
        // Limit Form's: his own motion by its id.
        match slot {
            1 => Action::Walk,
            2 => Action::Run,
            3 => Action::Jump,
            4 => Action::Fall,
            5 => Action::Land,
            _ => u16::try_from(slot)
                .ok()
                .filter(|&m| game.clips.scripted_clip(m).is_some())
                .map_or(Action::Idle, Action::Scripted),
        }
    } else if slot >= MOTIONS {
        Action::Scripted(clip_id(l.index, (slot - MOTIONS) as u16))
    } else {
        Action::Idle
    };
    // Limit Form's tint: the limit's filter light (2:55) as its program set
    // it (`light_set_color`, L4909), its fade the strength.
    if l.own {
        let world = run.scene.world();
        let light = world
            .light_slot(run.scene.limit().filter)
            .and_then(|k| world.lights.get(k)?.as_ref());
        if let (Some(light), Some(d)) = (light, game.drive.as_mut()) {
            d.tint = [light.color[0], light.color[1], light.color[2]];
            d.tint_k = light.fade.value.clamp(0., 1.);
            d.tint_step = 0.;
        }
    }
    game.sora.player.frame = proxy.motion.tick;
    game.sora.player.armed = true;
    // Each motion the scene starts is a new attack for his swing volumes
    // (their hit records are the motion's, FUN_1403c88c0).
    if proxy.motion.serial != run.motion_serial {
        run.motion_serial = proxy.motion.serial;
        game.hit_state.action_started = tick;
    }
    for &(i, id) in &run.members {
        let Some(o) = run.scene.object(id) else {
            continue;
        };
        let s = &o.sys;
        let motion = if s.motion.slot >= MOTIONS {
            clip_id(l.index, (s.motion.slot - MOTIONS) as u16)
        } else {
            0
        };
        game.party[i].limit = Some(Scripted {
            motion,
            tick: s.motion.tick,
            serial: s.motion.serial,
            blend: s.motion.blend,
            // The scene's queue is not followed by the member.
            queue: [None; 2],
            position: s.position,
            yaw: s.yaw,
            done: false,
        });
    }
    land_attacks(game, &mut run, &strikes, tick);
    // The combo counter counts every hit on the Shadow while the limit runs.
    if let Some(rt) = game.enemy.as_ref() {
        let landed = rt.hits_landed;
        run.scene
            .count_hits(landed.wrapping_sub(run.hits_seen) as i32);
        run.hits_seen = landed;
    }
    if tick.is_multiple_of(10) {
        let live: Vec<_> = super::enemy_script::script_attacks(run.scene.world())
            .iter()
            .map(|a| serde_json::json!([a.id, a.extra, a.position, a.radius, a.hits_sora]))
            .collect();
        if !live.is_empty() {
            game.event(
                serde_json::json!({"event":"party_limit_attacks","tick":tick,
                "attacks":live,"enemy":room_enemy(game)}),
            );
        }
    }
    if tick.is_multiple_of(30) || status == Status::Over {
        let limit = run.scene.limit();
        let o = run.scene.player();
        let sora_state = (
            o.motion.slot,
            o.motion.tick,
            o.motion.flags.pulses,
            o.motion.flags.ranges,
            o.motion_queue.clone(),
            o.motion.flags.word3,
        );
        game.event(
            serde_json::json!({"event":"party_limit_tick","tick":tick,"time":limit.time,
            "pending":limit.pending,"sora_motion":slot,"offers":run.offers,
            "position":game.sora.player.position,"missing":run.scene.missing().len(),
            "friends":run.members.iter().filter_map(|m| run.scene.object(m.1)
                .map(|o| (o.sys.motion.slot, o.sys.motion.tick, o.sys.event_parameter,
                    o.sys.motion.flags.word, o.sys.motion.flags.word3))).collect::<Vec<_>>(),
            "shots":run.scene.shot_points().len(),
            "props":made.iter().map(|f| (f.id, f.position, f.slot, f.tick, f.hidden))
                .collect::<Vec<_>>(),
            "sora":sora_state,
            "faults":run.scene.faults().len()}),
        );
    }
    if status == Status::Over {
        end(game, run, tick, false);
    } else {
        game.limits.party_limit = Some(run);
    }
    player::Step::default()
}

/// A direct strike (`attack_strike`) as its event carried it.
struct Strike {
    slot: usize,
    param: [i32; 2],
    serial: u64,
    owner: Option<ObjId>,
}

/// The scene's attack objects (`attack_new`, 2:10) that can reach the
/// enemies land on the Shadow like a member's: the swept volume against its
/// bodies, the ATKP rows' damage and reaction with the owner's stats (Sora's
/// or the friend's), and the attack's hit flag for `attack_is_hit`. A
/// direct strike (`attack_strike`, 2:17) lands where the Shadow stands.
/// The program sets no hit callbacks. A hit on the Shadow does what
/// FUN_1403d1730 and FUN_1403d1b40 do for Sora's: spark, victim sound, drive,
/// HP drain, and the attack connects; the same attacks reach the battle
/// enemies through `enemy_battle_hits` (`hand_over`).
fn land_attacks(game: &mut Game, run: &mut Running, strikes: &[Strike], tick: u64) {
    // FUN_1403d8a40: the container of the limit's own attacks (ATKP flags
    // bit 1) is the limit file's, unless its `limt` row needs no ability
    // (+0x2a = 0, FUN_1403e82b0), which leaves Sora's (+0x80).
    let container = {
        let l = &game.limits.party_limits.limits[run.limit];
        if l.row.ability == 0 {
            None
        } else {
            l.pax.clone()
        }
    };
    let world = run.scene.world();
    let mut volumes: Vec<_> = super::enemy_script::script_attacks(world)
        .into_iter()
        .filter(|a| !a.hits_sora)
        .map(|a| {
            let owner = world
                .attacks
                .get(a.slot)
                .and_then(|x| x.as_ref())
                .and_then(|x| x.owner);
            let at = (a.position, a.previous, a.radius);
            (a.slot, a.serial, [a.id, a.extra], owner, at)
        })
        .collect();
    if let Some(at) = limit_target(game).map(|f| f.centre) {
        for s in strikes {
            game.event(serde_json::json!({"event":"party_limit_strike","tick":tick,
                "atkp":s.param[0],"serial":s.serial}));
            volumes.push((s.slot, s.serial, s.param, s.owner, (at, None, 1.)));
        }
    }
    for (slot, serial, [id, extra], owner, (centre, previous, radius)) in volumes {
        let member = run.members.iter().find(|m| Some(m.1) == owner).map(|m| m.0);
        // A key `enemy_battle_hits` shows as one of Sora's own volumes.
        let key = super::party_room::SCENE_VOLUME | serial << 7 | 2 << 5;
        run.volume_slots.insert(key, slot);
        // A 500xxx hit sound plays at the owner's weapon (FUN_1403dadf0):
        // the friend's, or Sora's Keyblade.
        let weapon = match member {
            Some(i) => game.party[i].sound_weapon(),
            None => super::keyblade_sound_weapon(game, 0),
        };
        let Some(rt) = game.enemy.as_mut() else {
            return;
        };
        let (index, name, stats) = match member {
            Some(i) => (
                i,
                game.party[i].kind.name,
                combat::AttackerStats {
                    strength: game.party[i].numbers()[0] + i32::from(game.party[i].gear.strength),
                    magic: game.party[i].numbers()[1] + i32::from(game.party[i].gear.magic),
                    max: 99999,
                    min: 1,
                    mods: combat::AttackerMods {
                        player_type: true,
                        ..combat::AttackerMods::default()
                    },
                },
            ),
            None => (usize::MAX, "sora", game.sora.vitals.attacker),
        };
        run.volumes.push(super::party_room::OutVolume {
            member: member.unwrap_or(super::party_room::SCENE_MEMBER),
            key,
            atkp: id as u16,
            sub: extra as u8,
            spheres: vec![(
                bevy::math::Vec3::from_array(centre),
                radius,
                radius,
                previous.map(bevy::math::Vec3::from_array),
            )],
            moving: None,
            stats,
            origin: bevy::math::Vec3::from_array(centre),
            spell: true,
            pax: None,
            container: container.clone(),
        });
        let v = player::magic::Volume {
            key,
            atkp: id as u16,
            sub: extra as u8,
            centre,
            radius,
            height: radius,
            previous,
            moving: None,
            role: player::magic::Role::Damage,
        };
        let facing =
            bevy::math::Vec3::new(game.sora.player.yaw.sin(), 0., game.sora.player.yaw.cos());
        let landed = super::party_room::land_volume(
            rt,
            index,
            name,
            &stats,
            &v,
            key,
            facing,
            tick,
            (&mut game.sound_requests.sound_at, weapon),
            &mut game.log,
        );
        if let Some((at, direction, effect)) = landed {
            run.scene.struck(slot);
            if member.is_some() {
                continue;
            }
            rt.last_attacker = super::party_room::Attacker::Sora;
            let row = rt.steps.get(&(v.atkp, v.sub)).map(|r| r[0]);
            let Some(row) = row else { continue };
            game.fx_state
                .effect_queue
                .push(super::EffectRequest::VictimSound {
                    object: 0,
                    reaction: row.reaction,
                    key: 0,
                });
            if effect != 0 {
                game.fx_state.effect_queue.push(super::EffectRequest::Hit {
                    effect,
                    random: row.hit_effect_random,
                    contact: at,
                    direction,
                    container: match &container {
                        Some(p) if row.flags & 2 != 0 => super::HitContainer::Pax(p.clone()),
                        _ => super::HitContainer::Own,
                    },
                    // [I] The legacy Shadow has no "cannot be damaged"
                    // state or zero resist.
                    context: 1,
                    zero: false,
                });
            }
            let p = &mut game.sora.player;
            p.connected = true;
            let (charging, boost) = (p.mp_charging, p.abilities.drive_boost);
            p.drive.hit(row.drive_drain, true, charging, boost);
            let v = &mut game.sora.vitals;
            v.hp = (v.hp + i32::from(row.hp_drain)).min(v.target.max_hp);
        }
    }
}

/// The attacks of this tick go to the battle enemies with the party's
/// volumes (after `party_room::tick` empties those).
pub fn hand_over(game: &mut Game) {
    if let Some(run) = game.limits.party_limit.as_mut() {
        let volumes = std::mem::take(&mut run.volumes);
        game.party_state.party_volumes.extend(volumes);
    }
}

/// The scene's enemy object: on what the limit goes for, or out of its
/// searches when there is nothing.
fn place_foe(s: &mut Sysobj, foe: Option<Foe>, fallback: V3) {
    match foe {
        Some(f) => {
            s.position = f.centre;
            s.flags &= !enemy::world::SEARCH_SKIP_FLAGS;
        }
        None => {
            s.position = fallback;
            s.flags |= enemy::world::SEARCH_SKIP_FLAGS;
        }
    }
}

/// FUN_1403d8f40 / FUN_1403d83e0: the friends go back to their own control,
/// the faded members return, Sora stands, or falls when the limit left him in
/// the air (the motion it queued behind an air finisher keeps physics mode 1),
/// or carries on with the damage that `interrupted` it.
fn end(game: &mut Game, run: Running, tick: u64, interrupted: bool) {
    for &(i, _) in &run.members {
        game.party[i].limit = None;
        // Weapon slot 1's object is put away with the limit: what is bound
        // to it ends.
        let actor = SECOND_ACTOR | i as u64;
        game.actor_state.actor_poses.remove(&actor);
        game.actor_state.actor_bones.remove(&actor);
        game.actor_held.remove(&actor);
    }
    for &i in &run.faded {
        game.party[i].stored = false;
    }
    if !interrupted {
        let [x, y, z] = game.sora.player.position;
        let airborne = game
            .world
            .floor(x, z, y + 1.)
            .is_none_or(|floor| y > floor + 0.5);
        if airborne {
            let g = &mut *game;
            g.sora.player.arrive(0, true, &g.clips);
        } else {
            game.sora.player.action = Action::Idle;
            game.sora.player.frame = 0;
        }
    }
    // A limit cut short leaves no thread to end the effects it started.
    if player::limit_form::LIMITS.contains(&run.command) {
        for &(key, _) in run.effects.values() {
            game.fx_state.fx_calls.push(super::spell_fx::Call {
                pax: None,
                fx: player::magic::Fx::LoopEnd(key),
            });
        }
    }
    // FUN_1403d83e0: Limit Form's tint ramps out over 30 frames.
    if player::limit_form::LIMITS.contains(&run.command)
        && let Some(d) = game.drive.as_mut()
    {
        d.tint_step = -1. / player::limit_form::TINT_OUT;
        d.limit_running = false;
    }
    game.event(serde_json::json!({"event":"party_limit_end","tick":tick,"command":run.command,
        "missing":run.scene.missing(),"faults":run.scene.faults().len(),
        "first_faults":run.scene.faults().iter().take(4).map(|f| format!("{f:?}")).collect::<Vec<_>>(),
        "traps":run.scene.trace_counts()}));
}

// --- The limit's HUD -----------------------------------------------------

use visual::limit_hud::{self, ComboCounter, LimitGauge};

/// The limit's gauge (YS::MISSION_GAUGE at +0xe0: right side, kind 0xc) and
/// combo counter (YS::COMBOCOUNTER at +0x88: left side, kind 0xc, range 0 to
/// 999), shown while the limit runs (FUN_1403d96d0). Trinity Limit (0x1e4)
/// and 0x26c show no counter. Each draws from its limit file's sheet.
pub struct LimitHud {
    source: std::sync::Arc<LimitSource>,
    limit: usize,
    gauge: Option<LimitGauge>,
    counter: Option<ComboCounter>,
}

impl LimitHud {
    pub fn start(
        source: std::sync::Arc<LimitSource>,
        limit: usize,
        command: u16,
        time: f32,
        slots: &mut visual::hud_slots::HudSlots,
    ) -> Self {
        let l = &source.limits[limit];
        let gauge = l.gauge_sheet.as_ref().and_then(|s| {
            LimitGauge::new(
                &s.sequence,
                limit_hud::Side::Right,
                limit_hud::LIMIT_KIND,
                time,
                time,
                slots,
            )
        });
        let counter = (command != 0x1e4 && command != 0x26c)
            .then_some(l.counter_sheet.as_ref())
            .flatten()
            .and_then(|s| {
                ComboCounter::new(
                    &s.sequence,
                    limit_hud::Side::Left,
                    limit_hud::LIMIT_KIND,
                    limit_hud::digits_of(999),
                    slots,
                )
            });
        LimitHud {
            source,
            limit,
            gauge,
            counter,
        }
    }

    /// The gauge follows the limit's time (+0x118), the counter its hits.
    pub fn update(&mut self, time: f32, hits: i32, slots: &visual::hud_slots::HudSlots) {
        let l = &self.source.limits[self.limit];
        if let (Some(g), Some(s)) = (self.gauge.as_mut(), l.gauge_sheet.as_ref()) {
            g.set(time.max(0.));
            g.update(&s.sequence, slots);
        }
        if let (Some(c), Some(s)) = (self.counter.as_mut(), l.counter_sheet.as_ref()) {
            c.set(hits);
            c.update(&s.sequence, slots);
        }
    }

    /// The limit file whose sheets the widgets draw from.
    pub fn sheets(&self) -> (std::sync::Arc<LimitSource>, usize) {
        (self.source.clone(), self.limit)
    }

    /// The widgets' draws, the gauge's and the counter's sheets at the
    /// texture indices given.
    pub fn draw(&mut self, gauge_at: usize, counter_at: usize) -> Vec<visual::gauge::Draw> {
        let l = &self.source.limits[self.limit];
        let mut out = Vec::new();
        if let (Some(g), Some(s)) = (self.gauge.as_mut(), l.gauge_sheet.as_ref()) {
            out.extend(g.draw(&s.sequence, gauge_at));
        }
        if let (Some(c), Some(s)) = (self.counter.as_mut(), l.counter_sheet.as_ref()) {
            out.extend(c.draw(&s.sequence, counter_at));
        }
        out
    }

    /// The widgets go and their slots empty (FUN_1403d8f40).
    pub fn end(self, slots: &mut visual::hud_slots::HudSlots) {
        if let Some(g) = &self.gauge {
            g.release(slots);
        }
        if let Some(c) = &self.counter {
            c.release(slots);
        }
    }
}

impl Running {
    /// What the limit's HUD shows: its command, the gauge's time and the
    /// combo counter's hits.
    pub fn hud_values(&self) -> (usize, u16, f32, i32) {
        let l = self.scene.limit();
        (self.limit, self.command, l.time, l.hits)
    }
}
