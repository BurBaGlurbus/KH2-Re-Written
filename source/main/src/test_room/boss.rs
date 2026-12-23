//! The host side of the boss framework: what a boss's object script asks of
//! the engine beyond an ordinary enemy. Sora played by the boss's own motions
//! (`obj_motion_capture`, FUN_1403c6cc0: a slot of the captor's set holds the
//! victim's body and Keyblade clips), the motions it queues behind them, and
//! the bosses whose sets hold such slots.
use super::field_npcs::SORA_OBJ;
use super::room_area::AreaRes;
use super::room_state::{Game, SoraPart, WeaponPart};
use super::shared_commands::{self, Ask, On};
use super::{
    enemy_battle, enemy_gallery, enemy_script, level_growth, mickey, mission_choice, story_events,
    summon,
};
use bevy::prelude::*;
use data::objentry;
use player::World;
use std::collections::HashMap;
use std::sync::Arc;
use visual::area_fog::FogMaterial;

/// The first slot of a motion set that can hold a captured motion.
const CAPTURE_SLOT: usize = 240;
/// The name a captured motion's first entry has when it is for Sora's skeleton.
/// A capture plays the slot whose first entry names the victim's rig:
/// `"%03d0"` of his class, objentry +7 (FUN_1403c64a0 with FUN_1403b5c10):
/// 1 base Sora and his forms, 14 Roxas (0140, B_EX100's set), 20 lion Sora
/// (0200, B_LK120's).
const CAPTURE_NAME: [u8; 4] = *b"0010";

/// The rig name of a victim of class `class` (FUN_1403c64a0's `"%03d0"`).
pub fn capture_rig(class: u8) -> [u8; 4] {
    let s = format!("{:03}0", class.min(99));
    let b = s.as_bytes();
    [b[0], b[1], b[2], b[3]]
}
/// The slots after [`CAPTURE_SLOT`] each object keeps ids for: the
/// installed sets' capture slots of Sora's rig run 252..=276.
const CAPTURE_SPAN: usize = 64;
/// The objects whose captured motions fit Sora's kit's ids (0x7000..0x7800).
const CAPTURE_OBJECTS: usize = 0x800 / CAPTURE_SPAN;

/// The objects whose motion sets capture Sora, in the order their ids were
/// given, and the slots that hold him (Sephiroth: N_HB630.mset 252 AQ90 the
/// Block pose, 253 AQ90 the Block counter, 254 AQ91 the grab). The room's
/// load fills it for his kit; an area reached later adds its own
/// ([`area_captures`]), so an object keeps its ids.
static CAPTURES: std::sync::Mutex<Vec<(u32, Vec<usize>)>> = std::sync::Mutex::new(Vec::new());
/// Every registered object's captured motions by the rig they are for
/// (base Sora's are his kit's external motions), and the objects whose sets
/// were read already.
static CAPTURE_MOTIONS: std::sync::Mutex<Vec<([u8; 4], KitMotion)>> =
    std::sync::Mutex::new(Vec::new());
static CAPTURES_READ: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());
/// The objects of the area Sora is in (and those summoned into it): only
/// their captures hold the search while the kit is rebuilt
/// ([`captures_loading`]).
static CAPTURES_HERE: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());
/// The objects of the areas next door, read on a thread of their own for
/// the area given ([`area_captures`]).
static NEXT_DOOR: std::sync::Mutex<Option<((u8, u8), Vec<u32>)>> = std::sync::Mutex::new(None);
/// Frame trigger 7 of a motion: frame, p0, p1.
pub type ScriptEvents = Vec<(u16, u16, u16)>;
/// The script events (frame trigger 7: frame, p0, p1) of each captured
/// motion by its clip id: they run on the captor (FUN_1403c6cc0 makes it the
/// clip's owner), [`capture_script_events`].
static CAPTURE_SCRIPT_EVENTS: std::sync::Mutex<Vec<(u16, ScriptEvents)>> =
    std::sync::Mutex::new(Vec::new());

fn captures() -> std::sync::MutexGuard<'static, Vec<(u32, Vec<usize>)>> {
    CAPTURES.lock().unwrap_or_else(|e| e.into_inner())
}

static CHEST_OBJECTS: std::sync::OnceLock<Vec<(bool, u32)>> = std::sync::OnceLock::new();

/// A motion in Sora's kit: clip id, body motion, Keyblade motion.
use super::character_kit::KitMotion;

/// save+0x3fc4: the Struggle counts, `u8[3][3]` (FUN_140406bf0).
const STRUGGLE: usize = 0x3fc4;
/// The chests' captures: clip id and the slot's archive.
static CHEST_CLIPS: std::sync::OnceLock<Vec<(u16, Vec<u8>)>> = std::sync::OnceLock::new();

/// The generic chest object whose capture motion Sora's kit holds.
pub fn chest_capture(big: bool) -> Option<u32> {
    CHEST_OBJECTS
        .get()?
        .iter()
        .find(|(b, _)| *b == big)
        .map(|(_, id)| *id)
}

/// The generic small and big chests (`F_EX030`, `F_EX040`), by big: their
/// capture motions stand for every world's copy, whose slot 252 holds the same
/// clip for Sora. Then the Pride Lands' own (`F_EX050`, `F_EX060`), whose
/// slot 252 holds lion Sora's ("0200") and none for base Sora's rig.
pub fn chest_objects(objects: &[objentry::ObjectEntry]) -> Vec<(bool, u32)> {
    [
        (false, &b"F_EX030"[..]),
        (true, &b"F_EX040"[..]),
        (false, &b"F_EX050"[..]),
        (true, &b"F_EX060"[..]),
    ]
    .into_iter()
    .filter_map(|(big, name)| {
        let id = objects
            .iter()
            .find(|o| o.object_type == 10 && o.model_name == name)?
            .object_id;
        Some((big, id))
    })
    .collect()
}

/// The id Sora's kit keeps a boss's captured motion under: below the
/// summons' (0x7800..) and above the limits' (0x4000..).
pub fn capture_clip(object: u32, slot: i32) -> Option<u16> {
    let captures = captures();
    let (index, (_, slots)) = captures
        .iter()
        .enumerate()
        .find(|(_, (o, _))| *o == object)?;
    let slot = usize::try_from(slot).ok().filter(|s| slots.contains(s))?;
    Some(clip_id(index, slot))
}

/// [Rewrite] A captured motion registered for this area is not in Sora's kit
/// yet: [`area_captures`] rebuilds the kit in the background and swaps it in
/// once loaded, a few seconds after the room. The installed game plays the
/// captor's own slot at once (FUN_1403c65e0), so it never waits. A command
/// taken before the swap left the capture unplayed (BB08's servant: Sora
/// stood while her script went on, and her Push was not offered again).
pub fn captures_loading(game: &Game) -> bool {
    if game.drive.as_ref().is_none_or(|d| !d.kit_rebuilding()) {
        return false;
    }
    let here = CAPTURES_HERE.lock().unwrap_or_else(|e| e.into_inner());
    captures()
        .iter()
        .enumerate()
        .filter(|(_, (o, _))| here.contains(o))
        .any(|(i, (_, slots))| {
            slots
                .iter()
                .any(|&s| game.clips.scripted_clip(clip_id(i, s)).is_none())
        })
}

/// The captor's slot a capture clip id stands for: FUN_1403c6cc0 writes
/// that slot to the victim's +0x180, so his motion id reads as it.
pub fn capture_slot(clip: u16) -> Option<usize> {
    is_capture_clip(clip).then(|| CAPTURE_SLOT + usize::from(clip - 0x7000) % CAPTURE_SPAN)
}

/// The object whose captured motion a capture clip id is.
pub fn capture_object(clip: u16) -> Option<u32> {
    let index = is_capture_clip(clip).then(|| usize::from(clip - 0x7000) / CAPTURE_SPAN)?;
    captures().get(index).map(|(o, _)| *o)
}

/// How many objects' captured motions are registered (a kit made before the
/// last of them lacks its).
pub fn captures_registered() -> usize {
    captures().len()
}

/// Whether a kit motion id is one of these captures (the base kit's
/// external motions hold the limits' and summons' too).
pub fn is_capture_clip(id: u16) -> bool {
    (0x7000..0x7800).contains(&id)
}

fn clip_id(index: usize, slot: usize) -> u16 {
    0x7000 | (index * CAPTURE_SPAN + slot - CAPTURE_SLOT) as u16
}

/// Sora's captured motions for his kit, from Sephiroth's motion set and those
/// of `objects`, added to the ones registered before: (clip id, body motion,
/// Keyblade motion) of every registered object.
pub fn capture_motions(
    source: &data::probe_source::ProbeSource,
    objects: impl Iterator<Item = u32>,
) -> Vec<KitMotion> {
    let mut out = Vec::new();
    let mut read = CAPTURES_READ.lock().unwrap_or_else(|e| e.into_inner());
    let mut captures = captures();
    // Tinker Bell's revive of Sora captures him too.
    let mut wanted = vec![enemy_battle::SEPHIROTH, u32::from(summon::TINKER_BELL)];
    for object in objects {
        if !wanted.contains(&object) {
            wanted.push(object);
        }
    }
    let first = read.is_empty();
    wanted.retain(|o| !read.contains(o));
    let all = |out: Vec<([u8; 4], KitMotion)>| {
        let mut motions = CAPTURE_MOTIONS.lock().unwrap_or_else(|e| e.into_inner());
        motions.extend(out);
        motions
            .iter()
            .filter(|(rig, _)| *rig == CAPTURE_NAME)
            .map(|(_, m)| m.clone())
            .collect::<Vec<_>>()
    };
    if wanted.is_empty() && !first {
        return all(out);
    }
    let Ok(mut library) = data::path_lookup::Library::open(source) else {
        return all(out);
    };
    let Some(objects) = library
        .read("00objentry.bin")
        .ok()
        .and_then(|b| objentry::read(&b).ok())
    else {
        return all(out);
    };
    // The chests' capture motions: any area's chest may be opened later.
    let chests = chest_objects(&objects);
    let _ = CHEST_OBJECTS.set(chests.clone());
    let mut chest_clips = Vec::new();
    for &(_, id) in &chests {
        if !wanted.contains(&id) && !read.contains(&id) {
            wanted.insert(1.min(wanted.len()), id);
        }
    }
    for object in wanted {
        read.push(object);
        if captures.len() == CAPTURE_OBJECTS {
            eprintln!(
                "Sora's kit holds the captures of {CAPTURE_OBJECTS} objects; the rest left out"
            );
            break;
        }
        // Objentry types 0 and 1: the party, whose sets hold no captures,
        // but for King Mickey's (character 4): his slot 0xfd is Sora's
        // stand-up at the revive (FUN_140416100).
        let Some(entry) = objects.iter().find(|o| {
            o.object_id == object && (o.object_type > 1 || o.character == super::mickey::CHARACTER)
        }) else {
            continue;
        };
        let name: Vec<u8> = entry
            .animation_name
            .iter()
            .copied()
            .take_while(|&b| b != 0)
            .collect();
        let name = String::from_utf8_lossy(&name);
        let path = if name.ends_with(".mset") {
            format!("obj/{name}")
        } else {
            format!("obj/{name}.mset")
        };
        let Ok(bytes) = library.read(&path) else {
            continue;
        };
        let Ok(table) = data::bar::read_bar(&bytes) else {
            continue;
        };
        let mut slots = Vec::new();
        let is_chest = chests.iter().any(|&(_, id)| id == object);
        // FUN_1403c7c50: a set with variants (header +0xc bit 0) keeps four
        // entries a motion id (Mickey's P_EX200 does); others one.
        let variants = bytes.get(0xc).is_some_and(|b| b & 1 != 0);
        let present = |k: usize| {
            table
                .entries
                .get(k)
                .is_some_and(|e| e.offset > 0 && e.size > 0)
        };
        for slot in CAPTURE_SLOT..CAPTURE_SLOT + CAPTURE_SPAN {
            let clip = clip_id(captures.len(), slot);
            let index = if variants {
                data::motion::motion_set_index(present, slot as u16, true, true)
            } else {
                Some(slot)
            };
            let Some((anb, rig)) = index
                .and_then(|k| table.entries.get(k))
                .filter(|e| e.offset > 0 && e.size > 0)
                .and_then(|e| bytes.get(e.offset as usize..e.offset as usize + e.size as usize))
                .and_then(|anb| {
                    let first = data::bar::read_bar(anb).ok()?.entries.first()?.name_bytes;
                    first.iter().all(u8::is_ascii_digit).then_some((anb, first))
                })
            else {
                continue;
            };
            if let Some((body, weapon)) = summon::capture_parts(anb, clip) {
                let events: Vec<_> = body
                    .triggers
                    .iter()
                    .flat_map(|t| &t.records.frames)
                    .filter(|f| f.trigger == 7)
                    .map(|f| {
                        let p = |k: usize| f.parameters.get(k).copied().unwrap_or(0) as u16;
                        (f.frame as u16, p(0), p(1))
                    })
                    .collect();
                if !events.is_empty() {
                    CAPTURE_SCRIPT_EVENTS
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .push((clip, events));
                }
                if is_chest && rig == CAPTURE_NAME {
                    chest_clips.push((clip, anb.to_vec()));
                }
                out.push((rig, (clip, body, weapon)));
                slots.push(slot);
                // A slot may hold other rigs' motions after the first's
                // (M_EX990's 241 and 242: Sora's "0010" then Roxas's
                // "0140"); each victim plays its own, under the same id.
                for other in other_rigs(anb, rig) {
                    if let Some((body, weapon)) = summon::capture_parts_named(anb, clip, other) {
                        out.push((other, (clip, body, weapon)));
                    }
                }
            }
        }
        if !slots.is_empty() {
            captures.push((object, slots));
        }
    }
    if !chest_clips.is_empty() {
        let _ = CHEST_CLIPS.set(chest_clips);
    }
    drop(captures);
    all(out)
}

/// The rigs (`"%03d0"` names) a captured slot's motion set holds besides
/// `first`.
fn other_rigs(anb: &[u8], first: [u8; 4]) -> Vec<[u8; 4]> {
    let Ok(table) = data::bar::read_bar(anb) else {
        return Vec::new();
    };
    let mut rigs: Vec<[u8; 4]> = Vec::new();
    for e in &table.entries {
        let n = e.name_bytes;
        if n != first && n.iter().all(u8::is_ascii_digit) && n[3] == b'0' && !rigs.contains(&n) {
            rigs.push(n);
        }
    }
    rigs
}

/// An area reached after the room loads, or an enemy summoned into it (the
/// debug gallery, the roster): the objects whose sets capture Sora and are
/// not in his kit yet are registered, and base Sora's kit is rebuilt with
/// them in the background and swapped in when ready (as a Keyblade change
/// rebuilds it). In the installed game a capture plays the captor's own
/// motion slot (FUN_1403c65e0), so any enemy can move Sora; the room's kit
/// holds the clips ahead.
pub fn area_captures(
    mut game: ResMut<Game>,
    area: Option<Res<AreaRes>>,
    gallery: Option<Res<enemy_gallery::EnemyGallery>>,
    mut done: Local<Option<((u8, u8), usize)>>,
) {
    let Some(gallery) = gallery else {
        return;
    };
    if game.drive.is_none() {
        return;
    }
    let here = area
        .as_ref()
        .map_or((0, 0), |a| (a.current.world, a.current.area));
    // [Rewrite] The areas next door, read ahead: their captors join the kit
    // while Sora is still here, so a capture there is in the kit on arrival
    // and its prompt is not held back (#208). The door still adds what the
    // programs it chooses place. A rebuild for this area's own captures
    // finishes first.
    let rebuilding = game.drive.as_ref().is_some_and(|d| d.kit_rebuilding());
    let next_door = NEXT_DOOR
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take_if(|(at, _)| *at == here && !rebuilding)
        .map(|(_, objects)| objects);
    if let Some(objects) = next_door {
        register(&mut game, &gallery.source, objects, here, "next_door");
    }
    let key = (here, gallery.actors.len());
    if *done == Some(key) {
        return;
    }
    let moved = done.is_none_or(|(at, _)| at != here);
    *done = Some(key);
    if moved
        && let Some(area) = area.as_ref()
        && std::env::var_os("KH2RW_NO_CAPTURE_AHEAD").is_none()
    {
        let mut exits: Vec<u8> = area
            .current
            .state
            .objects
            .iter()
            .filter(|o| o.point.kind == 1)
            .map(|o| o.point.exit_area())
            .filter(|&a| a != here.1)
            .collect();
        exits.sort_unstable();
        exits.dedup();
        if !exits.is_empty() {
            // (The fork's indexes open on this thread, not the door's frame.)
            let fork = area.source.fork();
            std::thread::spawn(move || {
                let Ok(mut fork) = fork.open() else { return };
                let objects: Vec<u32> = exits
                    .iter()
                    .filter_map(|&a| fork.area_objects(here.0, a).ok())
                    .flatten()
                    .collect();
                *NEXT_DOOR.lock().unwrap_or_else(|e| e.into_inner()) = Some((here, objects));
            });
        }
    }
    let summoned = gallery
        .actors
        .iter()
        .filter_map(|a| gallery.catalog.entries.get(a.entry).map(|e| e.object_id));
    let objects: Vec<u32> = match area.as_ref() {
        Some(area) => {
            let a = &area.current;
            a.spawns
                .iter()
                .map(|s| s.entity.object)
                .chain(
                    a.state
                        .objects
                        .iter()
                        .flat_map(|o| o.point.entities.iter().map(|e| e.object)),
                )
                .chain(summoned)
                // King Mickey's object for the place (memt slot 10): his
                // set holds Sora's stand-up.
                .chain(super::mickey::mickey_object(Some(&**area)).map(u32::from))
                .collect()
        }
        None => summoned.collect(),
    };
    CAPTURES_HERE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone_from(&objects);
    register(&mut game, &gallery.source, objects, here, "here");
}

/// Registers the captures of `objects` not read yet and rebuilds base
/// Sora's kit with them (`area_captures`).
fn register(
    game: &mut Game,
    source: &data::probe_source::ProbeSource,
    objects: Vec<u32>,
    here: (u8, u8),
    why: &str,
) {
    {
        let read = CAPTURES_READ.lock().unwrap_or_else(|e| e.into_inner());
        if read.is_empty() || objects.iter().all(|o| read.contains(o)) {
            return;
        }
    }
    let before = captures().len();
    let motions = capture_motions(source, objects.into_iter());
    let added: Vec<u32> = captures()[before..].iter().map(|(o, _)| *o).collect();
    if added.is_empty() {
        return;
    }
    if let Some(d) = game.drive.as_mut() {
        if let Ok(mut external) = d.src.base_external.write() {
            external.retain(|m| !is_capture_clip(m.0));
            external.extend(motions);
        }
        d.base_kit_changed();
    }
    let tick = game.tick;
    let motions = captures().len();
    game.event(
        serde_json::json!({"event":"capture_kit","tick":tick,"why":why,
        "world":here.0,"area":here.1,"objects":added,"registered":motions}),
    );
}

/// The registered captures for a body of another rig (a worn Roxas or lion
/// Sora, [`capture_rig`]), under the same clip ids as base Sora's.
pub fn rig_captures(rig: [u8; 4]) -> Vec<KitMotion> {
    CAPTURE_MOTIONS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .filter(|(r, _)| *r == rig)
        .map(|(_, m)| m.clone())
        .collect()
}

/// The chests' capture motions for a kit worn later (an outfit or a place's
/// body, drive_room.rs), under the same clip ids.
pub fn chest_clips() -> Vec<KitMotion> {
    CHEST_CLIPS
        .get()
        .into_iter()
        .flatten()
        .filter_map(|(clip, anb)| {
            let (body, weapon) = summon::capture_parts(anb, *clip)?;
            Some((*clip, body, weapon))
        })
        .collect()
}

/// The script events (frame trigger 7: frame, p0, p1) of an object's
/// captured motions by slot.
pub fn capture_script_events(object: u32) -> HashMap<usize, ScriptEvents> {
    let slots: Vec<usize> = captures()
        .iter()
        .filter(|(o, _)| *o == object)
        .flat_map(|(_, slots)| slots.iter().copied())
        .collect();
    let events = CAPTURE_SCRIPT_EVENTS
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    slots
        .into_iter()
        .filter_map(|slot| {
            let clip = capture_clip(object, slot as i32)?;
            let (_, e) = events.iter().find(|(c, _)| *c == clip)?;
            Some((slot, e.clone()))
        })
        .collect()
}

/// The lengths of a boss's captured motions in Sora's kit, which its script
/// reads through `obj_motion_capture` (how long the capture lasts).
pub fn capture_lengths(clips: &player::Clips, object: u32) -> HashMap<usize, u32> {
    let slots: Vec<usize> = captures()
        .iter()
        .filter(|(o, _)| *o == object)
        .flat_map(|(_, slots)| slots.iter().copied())
        .collect();
    slots
        .into_iter()
        .filter_map(|slot| {
            let clip = capture_clip(object, slot as i32)?;
            Some((slot, clips.scripted_clip(clip)?.1.end))
        })
        .collect()
}

/// The captured motions that keep Sora from harm from their first frame.
pub fn capture_star(clips: &player::Clips, object: u32) -> std::collections::HashSet<usize> {
    let slots = capture_lengths(clips, object).into_keys();
    let star = |&slot: &usize| {
        capture_clip(object, slot as i32)
            .and_then(|c| clips.scripted_clip(c))
            .is_some_and(|g| player::Clip::within(&g.1.invulnerable, 0))
    };
    slots.filter(star).collect()
}

/// What a boss's script did to Sora this tick: the captures start his
/// motion (the queue behind it is cleared), then the motions it pushed
/// behind them (`sysobj_motion_push`, FUN_1403c8310) queue up.
pub fn play_on_sora(
    game: &mut Game,
    object: u32,
    captures: &[(i32, f32)],
    pushed: &[(usize, f32)],
) {
    for &(slot, blend) in captures {
        let clip = capture_clip(object, slot);
        let started =
            clip.is_some_and(|clip| game.sora.player.capture_motion(clip, blend, &game.clips));
        let tick = game.tick;
        let span = clip.and_then(|c| game.clips.scripted_clip(c)).map(|g| {
            (
                g.1.end,
                g.1.loop_start,
                g.2.iter().step_by(4).copied().collect::<Vec<_>>(),
                &g.1.no_gravity,
            )
        });
        game.event(serde_json::json!({"event":"boss_capture","tick":tick,
            "object":object,"slot":slot,"blend":blend,"played":started,"clip":clip,
            "in_kit":span.is_some(),"end":span.as_ref().map(|s| s.0),"loop_start":span.as_ref().map(|s| s.1),
            "no_gravity":span.as_ref().map(|s| s.3),"root":span.map(|s| s.2)}));
    }
    for &(motion, blend) in pushed {
        if let Ok(m) = u16::try_from(motion) {
            game.sora.player.queue_motion(m, blend);
        }
    }
}

/// What `camera_watch` watches (FUN_140430b80 builds a group-0 reference
/// of the object): a battle actor, or Sora.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Watch {
    Actor(u64),
    Sora,
}

/// The partner's object entry, its clips registered as a member part
/// (`enemy_battle::load_member_part`): read once per entry; `None` until they
/// load or when they cannot.
fn partner_entry(game: &Game) -> Option<u32> {
    static TRIED: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());
    let m = game.party.first().filter(|m| !m.stored)?;
    let source = game.drive.as_ref()?.source();
    let objects = super::enemy_prepare::objects(&source).ok()?;
    let trim = |b: &[u8]| b.split(|&c| c == 0).next().unwrap_or_default().to_vec();
    let name = trim(m.kind.name.as_bytes());
    let o = objects.iter().find(|o| trim(&o.model_name) == name)?;
    let entry = o.object_id;
    if enemy_battle::made_part(entry).is_none() {
        let mut tried = TRIED.lock().ok()?;
        if tried.contains(&entry) {
            return None;
        }
        tried.push(entry);
        enemy_battle::load_member_part(&source, o);
    }
    enemy_battle::made_part(entry).map(|_| entry)
}

/// FUN_1403d7280: a script's thread hooked on the party member's stand-in
/// drives it (B_EX170_LAST walks, jumps and swings Riku by the pad while
/// Sora is held, L1670), and the member's own think waits (P_EH000_LAST
/// reads `obj_is_hook`): the member stands, faces and plays as the stand-in
/// does, as a party limit's scene drives it (`follow_script`). When the
/// hook ends the member's controller takes over again.
fn lead_partner(
    game: &mut Game,
    actor: u64,
    object: u32,
    held: Option<super::enemy_script::HeldMember>,
) {
    let tick = game.tick;
    match held {
        Some(h) => {
            let Some(m) = game.party.first_mut().filter(|m| !m.stored) else {
                return;
            };
            let motion = h
                .motion
                .and_then(|s| u16::try_from(s).ok())
                .filter(|s| m.kind.motions.contains_key(s))
                .unwrap_or(0);
            m.limit = Some(player::party_members::Scripted {
                motion,
                tick: h.tick,
                serial: h.serial,
                blend: h.blend,
                queue: [None; 2],
                position: h.position,
                yaw: h.yaw,
                done: false,
            });
            // The stand-in's slot as last logged (-1: a capture holds it).
            static LOGGED: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(-2);
            let slot = h.motion.map_or(-1, |s| s as i64);
            let changed = LOGGED.swap(slot, std::sync::atomic::Ordering::Relaxed) != slot;
            if game.partner_lead != Some(actor) || tick.is_multiple_of(30) || changed {
                game.event(serde_json::json!({"event":"boss_partner_led","tick":tick,
                    "object":object,"position":h.position,"yaw":h.yaw,"slot":h.motion,
                    "played":motion,"motion_tick":h.tick,"air":h.air}));
            }
            game.partner_lead = Some(actor);
        }
        None if game.partner_lead == Some(actor) => {
            if let Some(m) = game.party.first_mut() {
                m.limit = None;
            }
            game.partner_lead = None;
            game.event(
                serde_json::json!({"event":"boss_partner_let_go","tick":tick,
                "object":object}),
            );
        }
        None => {}
    }
}

/// One thing a script asks of Sora, done: `actor`'s script (its `object`),
/// which another player's game may run (`shared_enemies::follow`; `actor` is
/// then the copy drawn here).
pub fn answer(game: &mut Game, actor: u64, object: u32, ask: Ask, requested: &mut [f32; 3]) {
    let tick = game.tick;
    match ask {
        Ask::Image(true) => game.menu_object_skin = Some(object),
        Ask::Image(false) => {
            if game.menu_object_skin == Some(object) {
                game.menu_object_skin = None;
            }
        }
        Ask::Deck(mode) => super::object_deck::set(game, actor, object, mode),
        Ask::Menu(n) => {
            let name = shared_commands::MENU[usize::from(n)];
            game.reaction.switch_menu(name);
            let off = game.reaction.input_off;
            game.event(serde_json::json!({"event":"command_input","tick":tick,
                "call":name,"input_off":off,"layers_off":game.reaction.layers_off}));
        }
        Ask::Group(lock, group) => {
            game.reaction.lock_group(lock, group);
            let mask = game.reaction.group_lock;
            game.event(serde_json::json!({"event":"command_group","tick":tick,
                "lock":lock,"group":group,"mask":mask}));
        }
        // FUN_1403b89a0: heading × speed × the frame time (1 at 60 fps).
        Ask::Move(v) => {
            for (r, v) in requested.iter_mut().zip(v) {
                *r += v;
            }
        }
        // `obj_idle` on Sora: FUN_1403a7330 clears the held command
        // (+0xdd8), so the shape's command is offered again (BB08's push).
        Ask::LetGo => {
            game.reaction.hold = None;
            game.sora.player.on_ground_mode = true;
        }
        Ask::Capture {
            object,
            slots,
            then,
        } => {
            if !slots.is_empty() {
                // The partner (+0x2b0) the search offers range 25's command
                // for is the object holding Sora's capture: FUN_1403c6cc0 →
                // FUN_1403c65e0 writes it from the captor. Its trigger 11
                // takes the command (M_EX770's handles 27 and 28).
                game.reaction.captor = Some(actor as u32);
            }
            let then: Vec<_> = then
                .iter()
                .map(|&(m, blend)| (usize::from(m), blend))
                .collect();
            play_on_sora(game, object, &slots, &then);
        }
        // `sysobj_motion_start` on Sora (1:11): his own set's slot
        // (FUN_1403c8cd0 takes it from Sora's sets and clears the captor's),
        // which ends a captured motion; BB08's servant lets go of a push
        // (capture 253, looping) with motion 0.
        Ask::Motion(slot, blend) => {
            let played = game.sora.player.capture_motion(slot, blend, &game.clips);
            game.event(serde_json::json!({"event":"boss_sora_motion","tick":tick,
                "object":object,"slot":slot,"blend":blend,"played":played}));
        }
        // `obj_set_dir` / `obj_reset_pos` on Sora (FUN_1403b6420,
        // FUN_1403b6100): he faces and stands where the script says, as a
        // capture after them expects (its root motion starts there).
        Ask::Face(yaw) => game.sora.player.yaw = yaw,
        Ask::Place(p) => {
            game.sora.player.position = p;
            let yaw = game.sora.player.yaw;
            game.event(serde_json::json!({"event":"boss_sora_placed","tick":tick,
                "object":object,"position":p,"yaw":yaw}));
        }
        Ask::Jump(direction, height, speed) => {
            game.sora.player.script_jump(direction, height, speed);
            game.event(serde_json::json!({"event":"boss_sora_jump","tick":tick,
                "direction":direction,"height":height,"speed":speed}));
        }
        // `obj_set_movement` on Sora while a script's jump carries him: the
        // flight takes the heading and speed (F_TT110's RcJumpOn homes on
        // the animal).
        Ask::Steer(direction, speed) => {
            if game.sora.player.steer_script_jump(direction, speed) {
                game.event(serde_json::json!({"event":"boss_sora_steer","tick":tick,
                    "direction":direction,"speed":speed}));
            }
        }
        // `obj_sysjump` on Sora (1:128 -> his action's jump slot): a fall
        // from where he is that starts going up (M_EX770's Snag: 10).
        Ask::Rise(up) => {
            game.sora.player.script_fall(up);
            game.event(serde_json::json!({"event":"boss_sora_sysjump","tick":tick,"up":up}));
        }
        Ask::Hp(delta) => sora_hp_change(game, delta),
        // `obj_fly_to_jump` on Sora (FUN_1403b8150): he leaves the held
        // flight into a fall from where he is (the flight's velocity is
        // zero), with the fall / land motions the thread set. His own fall
        // and land are motions 4 and 5; other pairs are not his.
        Ask::Fall(fall, land) => {
            let played = (fall, land) == (4, 5) && {
                let Game { sora, clips, .. } = game;
                sora.player.play_motion(4, 0., clips)
            };
            if played {
                game.hit_state.action_started = tick;
            }
            // A land motion from this captor's set (sora_capture.rs).
            super::sora_capture::set_land(object, land);
            game.event(serde_json::json!({"event":"boss_sora_fall","tick":tick,
                "fall":fall,"land":land,"played":played}));
        }
        Ask::Charge(f) => {
            // FUN_1403d4a20: `f` times Sora's PRTY +0x1c.
            game.sora
                .player
                .mp
                .start_charge(f * player::magic::CHARGE_LENGTH);
            game.event(serde_json::json!({"event":"boss_mpdrive","tick":tick,"factor":f}));
        }
        Ask::Show(name, on, words) => {
            let name = shared_commands::SHOW[usize::from(name)];
            let ticks = ((f32::from_bits(words[0]) / 2.0) as i32).max(0) as u32;
            let fade = &mut game.screen_state.screen_fade;
            match name {
                "camera_watch" => {
                    game.target_state.camera_watch = match on {
                        On::Sora => Some(Watch::Sora),
                        On::Object => Some(Watch::Actor(actor)),
                        On::None => None,
                    };
                }
                "func_screen_whiteout" => fade.fade_out(ticks, true),
                "func_screen_whitein" => fade.fade_in(ticks, true),
                "screen_fadeout" => fade.fade_out(ticks, false),
                "screen_fadein" => fade.fade_in(ticks, false),
                // 1:193 FUN_140430b40 -> FUN_140165bc0: the main camera's
                // +0x40, its warp on the next update.
                "camera_warp" => game.screen_state.camera_warp = true,
                // 1:91 FUN_14042f9c0 -> FUN_1403d7e40: the object's +0xd70,
                // which on Sora is his invulnerability frames (FUN_1403d65a0
                // reads it, FUN_1403d4cc0 counts it down). [U] Another
                // class's +0xd70 is not this; only Sora's is kept.
                "obj_star" => {
                    game.sora.vitals.invulnerable = f32::from_bits(words[1]).max(0.);
                }
                _ => {}
            }
            let on = format!("{on:?}");
            game.event(serde_json::json!({"event":"boss_presentation","tick":tick,
                "name":name,"object":object,"target":on,"word":words[0]}));
        }
    }
}

/// Ticks a captured motion blends out over when its captor is gone.
const LET_GO_BLEND: f32 = 4.;

/// [Rewrite design] The enemy whose script asked things of this Sora can take
/// them back no more (`LeftOn`): his menu, his screen and he himself are his
/// own again.
pub fn release(game: &mut Game, actor: u64, object: u32, left: shared_commands::LeftOn) {
    use visual::fade::State;
    let mut none = [0.; 3];
    for ask in left.undo() {
        // (A fade in begins opaque: only over a screen that is out.)
        let out = matches!(
            game.screen_state.screen_fade.state,
            State::Out | State::Held
        );
        if out || !matches!(ask, Ask::Show(2 | 4, ..)) {
            answer(game, actor, object, ask, &mut none);
        }
    }
    let Some(captor) = left.caught else { return };
    let motion = game.sora.player.motion_id(&game.clips);
    if capture_object(motion) == Some(captor) {
        super::sora_capture::set_land(captor, 5);
        answer(game, actor, object, Ask::Motion(0, LET_GO_BLEND), &mut none);
    }
    game.reaction.captor = None;
}

/// Each script actor's requests of this tick, in the order the engine
/// carries them out after the objects: Sora's captures and queued motions,
/// then the presentation calls (`camera_watch` is camera mode 3,
/// `func_screen_whiteout` / `func_screen_whitein` the global screen fade
/// FUN_140156ce0 / FUN_140156c90 with `(int)(x / 2.0)` and white 1,
/// `screen_fadeout` / `screen_fadein` (0:87 / 0:88, FUN_14041de30 /
/// FUN_14041de70) the same with white 0).
pub fn requests(game: &mut Game, actors: &mut [enemy_gallery::GalleryActor]) {
    super::object_deck::keep(game, |id| {
        actors.iter().any(|a| {
            a.id == id
                && (a.battle.as_ref().is_some_and(|b| b.error.is_none())
                    || super::shared_enemies::is_drawn(a))
        })
    });
    // The scripts' move requests on Sora this tick (`obj_move_request`).
    // (Those another player's game asked of him are among them.)
    let mut requested = shared_commands::take_move();
    for actor in actors.iter_mut() {
        let Some(battle) = actor.battle.as_mut() else {
            continue;
        };
        let object = battle.assets.object_id;
        let enemy_battle::Brain::Script(a) = &mut battle.brain else {
            continue;
        };
        game.world_signals.map_groups.append(&mut a.bg_groups);
        // The belts (FUN_140431930) and the map's UV scrolls (FUN_140431980).
        if let super::RoomWorld::Map(w) = &mut game.world {
            let belt = a.bg_belt.take();
            let uv = a.bg_uv_speed.take();
            if let Some(v) = belt {
                w.belt = v;
            }
            if let Some(s) = uv {
                w.uv_speed = s;
            }
            if belt.is_some() || uv.is_some() {
                let floors = w.collision().conveyor_polygons();
                let tick = game.tick;
                game.event(
                    serde_json::json!({"event":"bg_belt","tick":tick,"object":object,
                    "belt":belt,"uv_speed":uv,"conveyor_floors":floors}),
                );
            }
        }
        // An area's boss can spawn before its captures reach Sora's kit
        // (`area_captures` rebuilds the kit): it learns their lengths and
        // script events once the kit holds them.
        if a.captured_unknown() {
            let lengths = capture_lengths(&game.clips, object);
            if !lengths.is_empty() {
                a.set_captured(lengths);
                a.set_captured_star(capture_star(&game.clips, object));
                a.set_capture_events(capture_script_events(object));
            }
        }
        let captures = a.take_sora_captures();
        let made_captures = a.take_made_captures();
        let pushed = std::mem::take(&mut a.sora_pushed);
        let presentations = std::mem::take(&mut a.presentations);
        // What it asks of Sora, in the order it is carried out.
        let mut asks = Vec::new();
        asks.extend(a.command_image.take().map(Ask::Image));
        asks.extend(a.special_command.take().map(Ask::Deck));
        let hp = std::mem::take(&mut a.sora_hp);
        game.treasure.jigsaw_got.append(&mut a.jigsaw);
        for name in std::mem::take(&mut a.menu_switches) {
            let n = shared_commands::MENU.iter().position(|m| *m == name);
            asks.extend(n.map(|n| Ask::Menu(n as u8)));
        }
        let groups = std::mem::take(&mut a.command_groups);
        asks.extend(groups.into_iter().map(|(lock, g)| Ask::Group(lock, g)));
        let mpdrive = std::mem::take(&mut a.sora_mpdrive);
        let falls = std::mem::take(&mut a.sora_falls);
        let jumps = std::mem::take(&mut a.sora_jumps);
        let steer = a.sora_steer.take();
        if let Some((direction, speed)) = a.sora_request.take() {
            asks.push(Ask::Move(direction.map(|d| d * speed)));
        }
        let mut placed = a.sora_placed.take();
        let mut carried = None;
        // Carried, he stands where his motion's root is in the holder's
        // frame, turned with it (FUN_1403ccb90). Let go, he gets there from
        // the holder's place, as far as the walls let him (FUN_1403da250,
        // FUN_14016fec0).
        if let Some(frame) = a.sora_carried.take() {
            let first = captures.last().and_then(|&(slot, _)| {
                let (_, _, roots) = game.clips.scripted_clip(capture_clip(object, slot)?)?;
                roots.first().copied()
            });
            let root = first.unwrap_or_else(|| game.sora.player.root_offset(&game.clips));
            a.sora_carried_from = placed.or(Some(game.sora.player.position));
            placed = Some(frame.transform_point3(root.into()).into());
            let ahead = frame.transform_vector3(glam::Vec3::Z);
            carried = Some(ahead.x.atan2(ahead.z));
            game.sora.player.carried = true;
        } else if let Some(from) = a.sora_carried_from.take()
            && placed.is_none()
        {
            let to = game.sora.player.position;
            let way = std::array::from_fn(|k| to[k] - from[k]);
            let body = player::Body {
                radius: game.params.radius,
                height: game.params.height,
                step: game.params.step_height,
            };
            placed = Some(player::World::collide(&game.world, from, way, true, &body).position);
        }
        let members_placed = std::mem::take(&mut a.members_placed);
        let members_faced = std::mem::take(&mut a.members_faced);
        let members_motions = std::mem::take(&mut a.members_motions);
        // The partner's stand-in wears the member's own clips once a
        // script's thread is hooked on it, so that thread's motions on it
        // are the member's. [I] Before that it moves with the member and
        // plays nothing of its own.
        if a.partner_held.is_some()
            && a.partner_model() == Some(0)
            && let Some(entry) = partner_entry(game)
        {
            a.set_partner_model(entry);
            let clips = enemy_battle::made_part(entry).map(|k| &k.clips);
            let hooks: Vec<_> = clips.map_or_else(Vec::new, |c| {
                c.hooks()
                    .into_iter()
                    .map(|h| (h, c.hook(h).map_or(0, |t| t.slots().len())))
                    .collect()
            });
            game.event(
                serde_json::json!({"event":"boss_partner_model","tick":game.tick,
                "object":object,"entry":entry,"slots":clips.map(|c| c.slots()),"hooks":hooks}),
            );
        }
        let held = a.partner_held;
        let faced = carried.or(a.sora_faced.take());
        let sysjumps = std::mem::take(&mut a.sora_sysjumps);
        let starts = std::mem::take(&mut a.sora_motion_starts);
        if std::mem::take(&mut a.sora_idle) {
            asks.push(Ask::LetGo);
        }
        // FUN_1403aabe0's signals go to the mission's trigger 10.
        for &(code, arg) in &a.signals {
            super::shared_enemies::note_signal(game.tick, 0, code, arg);
        }
        game.world_signals.mission_signals.append(&mut a.signals);
        // A made object's capture plays a slot of its own set (FUN_1403c65e0
        // reads the captor's).
        asks.extend(
            made_captures
                .into_iter()
                .map(|(entry, slot, blend)| Ask::Capture {
                    object: entry,
                    slots: vec![(slot, blend)],
                    then: Vec::new(),
                }),
        );
        if !captures.is_empty() || !pushed.is_empty() {
            let own = |(m, blend): (usize, f32)| Some((u16::try_from(m).ok()?, blend));
            asks.push(Ask::Capture {
                object,
                slots: captures,
                then: pushed.into_iter().filter_map(own).collect(),
            });
        }
        asks.extend(
            starts
                .into_iter()
                .map(|(slot, blend)| Ask::Motion(u16::try_from(slot).unwrap_or(u16::MAX), blend)),
        );
        asks.extend(faced.map(Ask::Face));
        lead_partner(game, actor.id, object, held);
        // `obj_set_pos` on a member's stand-in: the member stands there.
        for (n, p) in members_placed {
            if let Some(m) = game.party.get_mut(n as usize).filter(|m| !m.stored) {
                m.follower.position = p;
                let tick = game.tick;
                game.event(serde_json::json!({"event":"boss_member_placed","tick":tick,
                    "object":object,"member":n,"position":p}));
            }
        }
        // `obj_set_dir` and motion starts on a member's stand-in: the member
        // turns and plays the motion (its own set's slot).
        for (n, yaw) in members_faced {
            if let Some(m) = game.party.get_mut(n as usize).filter(|m| !m.stored) {
                m.follower.yaw = yaw;
            }
        }
        for (n, slot, blend) in members_motions {
            if let Some(m) = game.party.get_mut(n as usize).filter(|m| !m.stored)
                && let Ok(slot) = u16::try_from(slot)
            {
                let played = m.kind.motions.contains_key(&slot);
                if played {
                    m.follower.play_motion(slot, blend);
                }
                let tick = game.tick;
                game.event(serde_json::json!({"event":"boss_member_motion","tick":tick,
                    "object":object,"member":n,"slot":slot,"played":played}));
            }
        }
        asks.extend(placed.map(Ask::Place));
        // After the capture, which starts on the ground: the jump puts him in
        // the air under it.
        asks.extend(jumps.into_iter().map(|(d, h, s)| Ask::Jump(d, h, s)));
        asks.extend(steer.map(|(d, s)| Ask::Steer(d, s)));
        asks.extend(sysjumps.into_iter().map(Ask::Rise));
        asks.extend(hp.into_iter().map(Ask::Hp));
        asks.extend(falls.into_iter().map(|(fall, land)| Ask::Fall(fall, land)));
        asks.extend(mpdrive.into_iter().map(Ask::Charge));
        let mut room = Vec::new();
        for (name, target, words) in presentations {
            let on = match target {
                Some(enemy::world::PLAYER_OBJECT) => On::Sora,
                Some(_) => On::Object,
                None => On::None,
            };
            match shared_commands::SHOW.iter().position(|n| *n == name) {
                Some(n) if name != "obj_star" || on == On::Sora => {
                    asks.push(Ask::Show(n as u8, on, [words[0], words[1]]));
                }
                _ => room.push((name, target, words)),
            }
        }
        // [Rewrite design] An actor after another player asks it of him: his
        // own game does it (`shared_commands`).
        let (id, after, tick) = (actor.id, actor.chase_slot, game.tick);
        if asks.iter().any(|a| matches!(a, Ask::Capture { .. }))
            && (after.is_some() || super::other_players::here(game))
        {
            shared_commands::pin(actor, after, tick);
        }
        // It turned to another player: what it left on for the one before is
        // taken back, for his script never will.
        if let Some((who, left)) = actor.asked.take_if(|(who, _)| *who != after) {
            // (Not while it holds him: `shared_commands::engaged`.)
            match who {
                Some(seat) => {
                    for ask in left.undo() {
                        shared_commands::send(tick, seat, (id, object), ask);
                    }
                }
                None => release(game, id, object, left),
            }
        }
        if !asks.is_empty() {
            let (_, left) = actor
                .asked
                .get_or_insert_with(|| (after, Default::default()));
            asks.iter().for_each(|a| left.note(a));
        }
        for ask in asks {
            match after {
                Some(seat) => shared_commands::send(tick, seat, (id, object), ask),
                None => answer(game, id, object, ask, &mut requested),
            }
        }
        for (name, target, words) in room {
            match name {
                // 1:32 / 1:33: a message balloon by its handle
                // (field_tutorial.rs draws it).
                "message_open" => {
                    game.world_signals.balloons.push((words[2], Some(words[0])));
                    // Up (opening) from now, so the script's next poll waits.
                    game.world_signals.balloon_states.push((words[2], 0));
                }
                "message_close" => game.world_signals.balloons.push((words[0], None)),
                // 10:14 FUN_1401b8070 on a party member (its stand-in, word
                // 4 its list entry + 1; an object that is no stand-in is
                // taken as the first): mode 1 holds its battle target at a
                // place (engine frame: the room's is x, -y, -z), mode 3 frees
                // it. [U] Mode 2 is not read.
                "friend_set_target" if target != Some(enemy::world::PLAYER_OBJECT) => {
                    let n = (words[4] as usize).saturating_sub(1);
                    if let Some(slot) = game.target_state.party_forced.get_mut(n) {
                        match words[0] {
                            1 => {
                                let f = |k: usize| f32::from_bits(words[k]);
                                *slot = Some([f(1), -f(2), -f(3)]);
                            }
                            3 => *slot = None,
                            _ => {}
                        }
                    }
                }
                // 10:56 / 10:57 / 6:13: the party's warp trail
                // (party_warp.rs); the place is the engine's (x, -y, -z
                // for the room's).
                "friend_add_warp_point" | "friend_invalidate_warp_point" => {
                    let f = |k: usize| f32::from_bits(words[k]);
                    let radius = (name == "friend_invalidate_warp_point")
                        .then_some(f32::from_bits(words[0]));
                    game.world_signals
                        .warp_calls
                        .push(super::room_state::WarpCall::Point(
                            [f(1), -f(2), -f(3)],
                            radius,
                        ));
                }
                "friend_force_warp" if words[4] > 0 => game
                    .world_signals
                    .warp_calls
                    .push(super::room_state::WarpCall::Force(words[4] as usize - 1)),
                _ => {}
            }
            game.event(serde_json::json!({"event":"boss_presentation","tick":tick,
                "name":name,"object":object,"target":target,"word":words[0]}));
        }
    }
    // The vacuums pull Sora (type 0, the leader) and the party members (by
    // their objentry type and weight) on their next move.
    let mut pull = [0f32; 3];
    let mut party = vec![[0f32; 3]; game.party.len()];
    for actor in actors.iter() {
        if let Some(enemy_battle::Brain::Script(a)) = actor.battle.as_ref().map(|b| &b.brain) {
            let p = enemy::world::vacuum_pull(
                a.vacuums(),
                game.sora.player.position,
                0,
                game.sora_record.sora_weight,
                1.,
            );
            for k in 0..3 {
                pull[k] += p[k];
            }
            for (m, out) in game.party.iter().zip(party.iter_mut()) {
                let p = enemy::world::vacuum_pull(
                    a.vacuums(),
                    m.follower.position,
                    u32::from(m.kind.object_type),
                    m.kind.weight,
                    1.,
                );
                for k in 0..3 {
                    out[k] += p[k];
                }
            }
        }
    }
    // A belt conveyor's floor moves whoever stands on it (FUN_1403b81d0, in
    // FUN_1403b89a0 with the rest of the move). [I] Its other tests (the
    // object's flags, FUN_1403da520) are not modelled.
    let mut belt = None;
    if let super::RoomWorld::Map(w) = &game.world {
        if !game.sora.player.in_air()
            && let Some(p) = w.belt_push(game.sora.player.position)
        {
            for k in 0..3 {
                pull[k] += p[k];
            }
            belt = Some(p);
        }
        for (m, out) in game.party.iter().zip(party.iter_mut()) {
            if let Some(p) = w.belt_push(m.follower.position) {
                for k in 0..3 {
                    out[k] += p[k];
                }
            }
        }
    }
    if let Some(p) = belt.filter(|_| game.tick.is_multiple_of(60)) {
        let (tick, at) = (game.tick, game.sora.player.position);
        game.event(serde_json::json!({"event":"belt_push","tick":tick,"push":p,"position":at}));
    }
    // FUN_1403b89a0 sums the move request and the pull into one move.
    game.sora.player.push = [0, 1, 2].map(|k| pull[k] + requested[k]);
    game.party_state.party_push = party;
    // The lights' scene tint (FUN_1403f7040), over every actor's pool.
    let mut tint = [0x80u32; 3];
    for actor in actors.iter() {
        if let Some(enemy_battle::Brain::Script(a)) = actor.battle.as_ref().map(|b| &b.brain) {
            let t = enemy::world::scene_tint(a.lights());
            for k in 0..3 {
                tint[k] = (tint[k] * u32::from(t[k])) >> 7;
            }
        }
    }
    // Those of the enemies another player's game runs.
    for (c, t) in tint.iter_mut().zip(super::shared_enemies::room_tint()) {
        *c = (*c * u32::from(t)) >> 7;
    }
    // The summon's lights are of the same pool.
    if let Some(t) = summon::scene_tint(game) {
        for k in 0..3 {
            tint[k] = (tint[k] * u32::from(t[k])) >> 7;
        }
    }
    // The Drive change's grey and the Limit Form limit's colour are filters of
    // the same list.
    if let Some(d) = game.drive.as_ref() {
        for filter in d.scene_filters() {
            for k in 0..3 {
                tint[k] = (tint[k] * filter[k]) >> 7;
            }
        }
    }
    // [rewrite design] A code mod's tint of the room is one more filter
    // (host API 1.18 `room_tint`).
    if let Some(t) = game.mod_ui.room.tint() {
        for k in 0..3 {
            tint[k] = (tint[k] * u32::from(t[k])) >> 7;
        }
    }
    game.screen_state.scene_tint = tint.map(|v| v.min(255) as u8);
    game.screen_state.screen_fade.update(1.0);
}

/// FUN_1401626f0: the map chunks' and the actors' colour is the scene tint
/// (0x80 = 1.0; its light table and FUN_14016f2b0's list) and the fog colour
/// is the area record's times the tint (bytes, `>> 7`). It reaches only the
/// map's effects, never an object's: their instance colour is set in
/// `drive_fx` (its loop over the effect groups). [U] FUN_1401714d0, a tinted
/// neutral fog turning fog on, and FUN_1403f7040's stop (FUN_1401625f0) and
/// restart (FUN_140162460) of the map effects at a black tint are not
/// carried out.
/// The tint `map_tint` last applied, and whether Sora and the summon were
/// kept out of it.
type TintApplied = Option<([u8; 3], (bool, bool))>;
/// Sora's body and Keyblade parts.
type SoraParts = Or<(With<SoraPart>, With<WeaponPart>)>;

pub fn map_tint(
    game: Res<Game>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut last: Local<TintApplied>,
    sora: Query<&MeshMaterial3d<FogMaterial>, SoraParts>,
    summoned: Query<&MeshMaterial3d<FogMaterial>, With<summon::SummonPart>>,
) {
    // A summon's script keeps Sora and the summon out of its own dark
    // light (`summon::keeps_colour`).
    let keeps = summon::keeps_colour(&game);
    if *last == Some((game.screen_state.scene_tint, keeps)) {
        return;
    }
    *last = Some((game.screen_state.scene_tint, keeps));
    let mut kept = std::collections::HashSet::new();
    if keeps.0 {
        kept.extend(sora.iter().map(|m| m.0.id()));
    }
    if keeps.1 {
        kept.extend(summoned.iter().map(|m| m.0.id()));
    }
    let [r, g, b] = game.screen_state.scene_tint.map(|c| f32::from(c) / 128.);
    let textured: Vec<_> = materials
        .iter()
        .filter(|(_, m)| m.base.base_color_texture.is_some())
        .map(|(id, _)| id)
        .collect();
    for id in textured {
        if let Some(mut m) = materials.get_mut(id) {
            let alpha = m.base.base_color.alpha();
            m.base.base_color = if kept.contains(&id) {
                Color::srgba(1., 1., 1., alpha)
            } else {
                Color::srgba(r, g, b, alpha)
            };
        }
    }
    if let Some(fog) = visual::area_fog::tinted_colour(game.screen_state.scene_tint) {
        let ids: Vec<_> = materials
            .iter()
            .filter(|(_, m)| m.extension.colour.w > 0. && m.extension.colour != fog)
            .map(|(id, _)| id)
            .collect();
        for id in ids {
            if let Some(mut m) = materials.get_mut(id) {
                m.extension.colour = fog;
            }
        }
    }
}

/// Camera mode 3's anchor (FUN_1403bdbe0): the watched actor's kind-7
/// shape of group 0, else its first TARGET shape; Sora's target point.
/// None ends the watch: mode 3's update (FUN_140176380) cancels it
/// (FUN_1401656f0) when its object is gone, or when the camera's followed
/// object, Sora, is in a command range 0..2 again (FUN_1403bfb30; his
/// class's vt+0x78 is a bare `ret`, [I] taken as true). The lock button also
/// changes mode here.
/// Camera mode 7, the scope a fighter looks through (Xigbar's sniping):
/// FUN_1401778d0 starts it, FUN_1401779c0 updates it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScopeCamera {
    /// The object the eye rides and the eye's height above it (the start's
    /// first and second arguments, DAT_140abe5d0 / DAT_140abe5d8), while
    /// mode 7 runs.
    pub on: Option<(u64, f32)>,
    /// DAT_140abe5dc: where the eye sits between the object's eye point (0)
    /// and the close-up point (1); the start sets 0.5 (DAT_140623a4c).
    pub zoom: f32,
    /// DAT_140abe5e0: the close-up point's distance from the target; the
    /// start sets 10 (DAT_140623bb4).
    pub closeup: f32,
    /// DAT_14071a668: the look point, room frame.
    pub target: [f32; 3],
}

impl Default for ScopeCamera {
    fn default() -> Self {
        Self {
            on: None,
            zoom: 0.5,
            closeup: 10.,
            target: [0.; 3],
        }
    }
}

impl ScopeCamera {
    pub fn call(&mut self, actor: u64, call: enemy_script::ScopeCall) {
        use enemy_script::ScopeCall;
        match call {
            // FUN_1401778d0 also clears the target's x and y and sets its w
            // to 1; its z stays (engine frame: z turns to -z here).
            ScopeCall::Begin { height } => {
                self.on = Some((actor, height));
                self.zoom = 0.5;
                self.closeup = 10.;
                self.target[0] = 0.;
                self.target[1] = 0.;
            }
            ScopeCall::End => self.on = None,
            ScopeCall::Zoom(z) => self.zoom = z,
            ScopeCall::Closeup(d) => self.closeup = d,
            ScopeCall::Target(t) => self.target = t,
        }
    }
}

/// FUN_1401779c0, room frame: the eye point E is the object's position
/// raised by the height; the close-up point C is the target moved the
/// close-up distance toward E; the eye's goal is E * (1 - zoom) + C * zoom
/// (FUN_140141ae0), and the look point is the target. Returns (eye goal,
/// look point). The mode ends when its object is gone [I]
/// (`fighter_camera`).
pub fn scope_view(gallery: &enemy_gallery::EnemyGallery) -> Option<([f32; 3], [f32; 3])> {
    let (actor, height) = gallery.scope.on?;
    let p = scope_object(gallery, actor)?;
    let s = gallery.scope;
    let e = Vec3::new(p[0], p[1] + height, p[2]);
    let t = Vec3::from_array(s.target);
    let c = t + (e - t).normalize_or_zero() * s.closeup;
    let eye = e * (1. - s.zoom) + c * s.zoom;
    Some((eye.to_array(), s.target))
}

fn scope_object(gallery: &enemy_gallery::EnemyGallery, actor: u64) -> Option<[f32; 3]> {
    gallery
        .actors
        .iter()
        .find(|a| a.id == actor)
        .and_then(|a| a.battle.as_ref())
        .filter(|b| !b.brain.gone())
        .map(|b| b.brain.position())
}

pub fn watch_anchor(game: &Game, gallery: &enemy_gallery::EnemyGallery) -> Option<[f32; 3]> {
    let watch = game.target_state.camera_watch?;
    if game.sora.player.in_command_range(&game.clips) {
        return None;
    }
    match watch {
        Watch::Sora => {
            let p = game.sora.player.position;
            Some([p[0], p[1] + SORA_OBJ[2], p[2]])
        }
        Watch::Actor(id) => {
            let actor = gallery.actors.iter().find(|a| a.id == id)?;
            // (Another player's game runs it: the shape he may lock onto.)
            if let (None, Some(lock)) = (&actor.battle, &actor.drawn_lock) {
                return Some(lock.shapes.first()?.1.centre);
            }
            let battle = actor.battle.as_ref()?;
            let shape = battle
                .pose
                .camera
                .iter()
                .find(|s| s.group == 0)
                .or_else(|| battle.pose.targets.first())?;
            Some(shape.centre.to_array())
        }
    }
}

/// Sora's HP change (vt+0xe8, FUN_1403a85f0 -> FUN_1403d5e50 ->
/// FUN_1403d2eb0) a script asked for: a loss feeds the Drive gauge (Damage
/// Drive) and, without an MP charge, MP Rage; then HP moves within
/// [0, max] and 0 is his death.
pub fn sora_hp_change(game: &mut Game, delta: i32) {
    let tick = game.tick;
    if game.enemy.is_none() {
        return;
    }
    let max = game.sora.vitals.target.max_hp;
    if delta < 0 {
        let loss = -delta;
        let p = &mut game.sora.player;
        p.drive.damaged(
            loss,
            max,
            p.abilities.damage_drive,
            p.mp.charging(),
            p.abilities.drive_boost,
        );
        if !game.sora.player.mp.charging() && game.sora.player.abilities.mp_rage > 0. {
            let gain = (loss as f32 / max as f32 * game.sora.player.abilities.mp_rage) as i32;
            if gain > 0 {
                game.sora.player.mp.add(gain);
            }
        }
    }
    let vitals = &mut game.sora.vitals;
    vitals.hp = (vitals.hp + delta).clamp(0, max);
    let hp = vitals.hp;
    if hp == 0 && game.sora.player.die(&game.clips).is_some() {
        game.hit_state.action_started = tick;
    }
    game.event(serde_json::json!({"event":"boss_sora_hp","tick":tick,"delta":delta,"hp":hp}));
}

/// The spawner a battle actor's script makes objects with
/// (`sysobj_appear`; Sephiroth's carrier, objentry 2322 B_EX360).
pub fn spawner(source: &Arc<data::probe_source::ProbeSource>) -> Option<summon::Spawner> {
    let objects = super::enemy_prepare::objects(source).ok()?;
    Some(summon::Spawner::new(source.clone(), &objects))
}

/// A mission an area's battle program registered (op 0x15, FUN_1403a3fa0 ->
/// FUN_1403a2c30 loads `msn/<language>/<name>.bar`): its 48-byte record
/// (BAR type 2), its script (type 3: `ms_boss` for most, with its own rule for
/// others, AL03_MS103 counting two Lords) and the overlay events it names, run
/// by the mission manager's per-frame task FUN_1403a35c0.
pub struct Mission {
    /// [Rewrite design] Its share in the party's (`shared_mission`).
    pub share: super::shared_mission::Share,
    script: Option<Box<enemy_script::ScriptBrain>>,
    /// +0x04: flag bits (bit 0 forces battle style 2, FUN_1403ab690).
    pub flags: u16,
    /// +0x06: the objective's message, which the information bar shows
    /// as the mission starts (FUN_1403a3fd0).
    pub message: u16,
    /// +0x0d: the bonus the clear grants; +0x14 the clear sound; +0x18 the
    /// sound `trap_mission_failed` plays (FUN_1403a3800).
    pub bonus: u8,
    pub clear_sound: u32,
    pub fail_sound: u32,
    /// The kind-1 sub-record's start event (FUN_1403a31a0 case 0 ->
    /// FUN_1403faf60 into mission +0x68), which the area's mission load
    /// plays at once (FUN_1403a3fd0 -> FUN_1403fb000(+0x68)): the record's
    /// +4 byte is the event's BAR entry ("re_lightcycle-0a" for tr02's
    /// Light Cycle missions).
    start_event: Option<Overlay>,
    /// The kind-2 sub-record's overlay ("re_deadboss-0a") and 00battle.bin's
    /// third event ("re_deadboss2-0a", FUN_1403f4b10(2)).
    boss_event: Option<Overlay>,
    clear_event: Option<Overlay>,
    /// The clear overlay of a completed mission (FUN_1403f4b10(1): the
    /// second type-22 entry of 00battle.bin [I], unless a kind-13 record
    /// names the mission's own, mission +0xc8).
    complete_event: Option<Overlay>,
    /// The kind-3 sub-record's failure overlay (FUN_1403a31a0 case 2 ->
    /// mission +0xf8), which `trap_mission_failed` plays (FUN_1403a3800 ->
    /// FUN_1403fb000(+0xf8, +0x10, 0)): a current event like the others.
    fail_event: Option<Overlay>,
    /// The failure overlay's fade-out. The fade object steps with the
    /// unscaled frame (DAT_140717484), so it fills while the overlay is slow.
    fail_fade: visual::fade::Fade,
    /// The failure has been handed on ([`fail_over`]).
    fail_done: bool,
    /// +0x08: the mission's kind (0x1e for the Coliseum's).
    pub kind: u8,
    /// The kind-5 records' counts (FUN_1403fc210: number, first value,
    /// maximum, warning level) and the kind-7 record's combo counter (first
    /// value, maximum, warning level).
    pub counts: Vec<(u8, i32, u32, i32)>,
    pub combo: Option<(i32, u32, i32)>,
    /// The kind-4 record's timer: first value, maximum, warning (seconds).
    pub timer: Option<(i32, u32, i32)>,
    /// The kind-9 record's stopwatch: its first value (frames).
    pub watch: Option<i32>,
    /// The start overlay's banner, shown from its op 0x50 on.
    pub banner: Option<Banner>,
    /// FUN_1403a35c0's state after the clear started: 3 the boss overlay
    /// runs, 4 the clear overlay runs, 5 done (the end's signal raised).
    pub state: u8,
    /// The end's signal and argument (mission +0x434 / +0x438): 0x10 for
    /// a dead boss, 7 for a completed mission, 0x9c for a completed one
    /// whose entry already ran (FUN_1404334c0).
    pub end: Option<(i32, i32)>,
    /// Kind 11 (FUN_1403a31a0 case 10): the Drive rate at mission +0x6a8
    /// that FUN_1403a3990 hands every Drive gain and the party rule
    /// (FUN_140400740); kind 12 (case 0xb): Drive points added at the
    /// mission's load while the gauge is in Drive mode (FUN_1403c0ad0).
    pub drive_rate: Option<f32>,
    pub drive_add: Option<i32>,
    /// Kind 10 (case 9): mission +0x6a4, the MP cost FUN_1403a39b0 gives
    /// every party limit in place of its command's when not 0.
    pub limit_cost: Option<i32>,
    /// The kind-6 sub-records' gauges (FUN_1403a31a0 case 5, FUN_1403fc230):
    /// +4 the first value, +8 the maximum, +0xc the warning level, +0x13
    /// the gauge's number.
    pub gauges: Vec<enemy::world::Gauge>,
    /// The gauges that have a layout, drawn while the mission runs.
    pub widgets: Vec<GaugeWidget>,
    /// The counts' and the combo counter's widgets (dk::COUNTER through
    /// FUN_1403f9da0 -> FUN_14017b500).
    pub count_widgets: Vec<CountWidget>,
    /// The Light Cycle's turn prompt sheet (`file/us/tr_cy.2ld` `tr_c`),
    /// which FUN_1403fc530 makes for missions 0x32..=0x34 (FUN_14040c4e0).
    pub cycle_sheet: Option<Arc<visual::hud::Sheet>>,
}

/// A mission gauge's HUD widget (FUN_1403fc150): the record's +0x10 names
/// the BAR entry pair (IMGD at +0x10 - 1, its SEQD after it) of the
/// mission's own BAR (mission +0x60, FUN_1403f9d00); +0x12 is its side and
/// its slot is 3 plus the widget records before it (+0x418), every kind 4,
/// 5, 6, 7 and 9 record counting (FUN_1403fa400). It shows when the mission
/// starts (FUN_1403a35c0 state 0 -> FUN_1403fc080, vtable +0x10 =
/// FUN_1403f9e40, which makes a dk::MISSION_GAUGE with FUN_14017b750).
pub struct GaugeWidget {
    pub index: u8,
    pub side: u8,
    pub slot: usize,
    pub sheet: Arc<visual::hud::Sheet>,
}

/// The start overlay's banner (sa::COUNTDOWN and sa::ROUND_NUMBER).
pub struct Banner {
    pub sheet: Arc<visual::hud::Sheet>,
    pub mode: usize,
    pub round: Option<u32>,
}

/// A count's or the combo counter's widget: as a gauge's, from the
/// record's layout, side and slot.
pub struct CountWidget {
    pub combo: bool,
    /// The timer's (kind 4): dk::TIMER (FUN_14017b8a0).
    pub timer: bool,
    /// The stopwatch's (kind 9): a dk::TIMER of its own (FUN_14017b660).
    pub watch: bool,
    pub index: u8,
    pub side: u8,
    pub slot: usize,
    pub sheet: Arc<visual::hud::Sheet>,
}

/// An overlay event (camera type 2) as the clear runs it: its timeline
/// (end frame, camera cuts, fades), game-speed commands (opcode 0x20:
/// frame, speed) and `SeqBlur` switches; the event frame it is at and the
/// base its camera is placed on.
pub struct Overlay {
    timeline: ::event::timeline::Timeline,
    /// Op 0x50's frame: the start banner comes up then (FUN_1402db9f0).
    countdown: Option<f32>,
    speeds: Vec<(f32, f32)>,
    blur: Vec<(i32, u8)>,
    /// `SeqCameraCollision` (opcode 0x46, FUN_1402d34a0): the camera is
    /// kept out of the map.
    collision: bool,
    /// Its mode is 1 (the last record of mode 0 or 1, as FUN_1402d34a0
    /// loads each in turn).
    collision_spheres: bool,
    /// `SeqObjCamera` (opcode 0x31) mode 0's frame (FUN_1402d26f0): once the
    /// event reaches it, DAT_140b64fa0 is set and the event's end
    /// (FUN_1402cc0b0 -> FUN_140177f20(1)) keeps its last view for the
    /// field camera (FUN_140166100 takes it as its current view and eases
    /// on from there).
    object_camera: Option<f32>,
    /// The last view it showed.
    last_view: Option<OverlayView>,
    frame: Option<f32>,
    /// FUN_140406a90's base: the anchor's scene yaw, taken once as the
    /// overlay starts (states 3 / 4 copy the object's matrix), and its
    /// position, followed every frame (states 7 / 8).
    anchor: Option<(f32, Vec3)>,
    /// Its Tag records below 100 (opcode 0x51, FUN_1402dbd40): calls of the
    /// event's callback, which every camera event start (FUN_1403ad2d0,
    /// FUN_1403ac350 -> FUN_1402cc4b0) sets to FUN_1403ac630. (frame, tag).
    tags: Vec<(f32, i32)>,
    /// How many of `tags` its frame has passed.
    tags_passed: usize,
    /// FUN_1403ac630's choice of base: tag 1 Sora (FUN_140406bc0 state 3 for
    /// camera type 2), tag 2 the dead boss (state 4).
    tag_base: Option<Anchor>,
    /// The camera event record's word bit 3 (DAT_142a11478 +0): tag 0 then
    /// fades the screen out to black over n = 15 (FUN_140156dc0 ->
    /// FUN_140156ce0(fade, 0xf, 0)). Only FUN_1403a41e0's dead-boss overlay
    /// sets it (FUN_1403fb000's third argument).
    pub screen_request: bool,
}

/// What FUN_1403ac630 asks of the field for one tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagCall {
    /// Tag 0 with the record's bit 3: the screen fades out to black.
    FadeOut,
    /// Tag 1 / 2: the base becomes Sora / the dead boss.
    Base,
    /// Anything else (tag 0 without bit 3, tags 3..99): nothing.
    Nothing,
}

/// FUN_1403ac630, the one callback every camera event start installs.
pub fn tag_call(tag: i32, screen_request: bool) -> TagCall {
    match tag {
        0 if screen_request => TagCall::FadeOut,
        1 | 2 => TagCall::Base,
        _ => TagCall::Nothing,
    }
}

/// A running overlay's camera in the scene frame, for `camera_control`.
#[derive(Clone, Copy, Debug)]
pub struct OverlayView {
    pub eye: Vec3,
    pub target: Vec3,
    pub roll: f32,
    pub fov: f32,
    /// Opcode 0x46: kept out of the map's camera collision.
    pub collision: bool,
    /// Opcode 0x46's mode 1 (DAT_140b64fa3): FUN_1401780d0 hands it to
    /// FUN_140164940 as its fourth argument, which then first cuts the eye's
    /// segment at the actors' camera-collision spheres (FUN_140167c20 /
    /// FUN_140167a50); mode 0 clips at the map alone.
    pub spheres: bool,
}

/// What an overlay's base follows (FUN_140406bc0's state).
#[derive(Clone, Copy)]
enum Anchor {
    /// States 3 then 7: the object FUN_1403a35c0 named (0x236, Sora): its
    /// matrix, then its position (FUN_1403b5b40).
    Sora,
    /// States 4 then 8: the dead boss (DAT_142ae7d30) matrix, then the
    /// position of his death effect (DAT_142ae7d38, FUN_1402be970).
    DeadBoss,
}

impl Overlay {
    /// An overlay based on a fixed place (a big chest's event, FUN_1403db2f0).
    pub fn at(bytes: &[u8], yaw: f32, place: Vec3) -> Option<Self> {
        let mut o = Self::read(bytes)?;
        o.anchor = Some((yaw, place));
        o.frame = Some(0.);
        Some(o)
    }

    /// The view at event frame `frame`, None once it has ended.
    pub fn view_at(&mut self, frame: f32) -> Option<OverlayView> {
        self.frame = Some(frame);
        self.camera()
    }

    /// One frame of an object's event (FUN_1403db2f0 with an object:
    /// FUN_1403ad270 -> FUN_140406bc0 state 3 for camera type 2, then 7):
    /// `step` event frames on, the base's yaw kept from the start and its
    /// place following the object at `at`. Its Tags go through the same
    /// callback (FUN_1403ac630): tag 1 re-bases it on Sora (`sora`, his yaw
    /// taken then and his place followed), tag 2 on the dead boss (`boss`;
    /// with none, FUN_140406a90 states 4 -> 8 -> 0 leave the base where it
    /// is). The view, None once it has ended, and the tags passed.
    pub fn follow(
        &mut self,
        step: f32,
        at: Vec3,
        sora: (f32, Vec3),
        boss: Option<(f32, Vec3)>,
    ) -> (Option<OverlayView>, Vec<i32>) {
        if let Some(f) = self.frame.as_mut() {
            *f += step;
        }
        let before = self.anchor;
        let tags = self.pass_tags();
        let place = match self.tag_base {
            None => Some((None, at)),
            Some(Anchor::Sora) => Some((Some(sora.0), sora.1)),
            Some(Anchor::DeadBoss) => boss.map(|(y, p)| (Some(y), p)),
        };
        self.anchor = match (self.anchor, place) {
            (Some((yaw, _)), Some((_, p))) => Some((yaw, p)),
            (None, Some((Some(yaw), p))) => Some((yaw, p)),
            // Nothing to copy (no dead boss): the base keeps its matrix.
            (None, _) => before,
            (old, None) => old,
        };
        (self.camera(), tags)
    }

    /// One frame of an event on a base that stays where it was taken
    /// (FUN_140406a90 state 2, camera types other than 2): `step` event
    /// frames on; the view, None once it has ended.
    pub fn step(&mut self, step: f32) -> Option<OverlayView> {
        if let Some(f) = self.frame.as_mut() {
            *f += step;
        }
        let view = self.camera();
        if view.is_some() {
            self.last_view = view;
        }
        view
    }

    /// The view the field camera comes back from as the event ends: its
    /// last one, when it has a camera and its frame passed an op 0x31 of
    /// mode 0 ([I] DAT_140728440, which keeps the flag off, taken as
    /// clear). None: the field camera takes over where it is.
    pub fn hand_over(&self) -> Option<OverlayView> {
        let at = self.object_camera?;
        self.frame.filter(|f| *f >= at)?;
        self.last_view
    }

    /// Whether it still runs (its frame short of its EndFrame).
    pub fn is_running(&self) -> bool {
        self.running()
    }

    /// SeqFocus (0x18, FUN_1402da870) at its frame: the GS depth the blur
    /// starts at, from the last record its frame has passed (byte +2 off
    /// turns it off), as an event's camera has it (`cutscene::focus_switch`).
    pub fn focus_depth(&self) -> Option<f32> {
        let f = self.frame?;
        let mut depth = None;
        let mut last = i32::MIN;
        for command in &self.timeline.other {
            if let data::event_script::Command::Focus {
                frame,
                off,
                distance,
                ..
            } = *command
            {
                let at = i32::from(frame);
                if at as f32 <= f && at >= last {
                    last = at;
                    depth = (!off).then(|| distance.max(visual::focus::NEAREST_DEPTH) as f32);
                }
            }
        }
        depth
    }

    /// The screen fade its `SeqFade`s draw at its frame (the last layer
    /// with one wins), as [r, g, b, alpha].
    pub fn fade(&self) -> Option<[f32; 4]> {
        let f = self.frame?;
        let mut out = None;
        for layer in 0..3 {
            if let Some(c) =
                crate::cutscene::screen::layer_colour(&self.timeline.fades, layer, 0, f)
            {
                let v = if c.white { 1. } else { 0. };
                out = Some([v, v, v, c.alpha]);
            }
        }
        out
    }

    /// The first fade-out it has reached at `frame`: its length and whether
    /// it is white.
    fn fade_out_by(&self, frame: f32) -> Option<(u32, bool)> {
        self.timeline.fades.iter().find_map(|f| {
            let (fade_in, white) = crate::cutscene::screen::kind(f.kind)?;
            (!fade_in && f.frame as f32 <= frame).then_some((f.duration as u32, white))
        })
    }

    fn read(bytes: &[u8]) -> Option<Self> {
        let commands = data::event_script::read(bytes).ok()?;
        let mut tags: Vec<(f32, i32)> = commands
            .iter()
            .filter_map(|c| match *c {
                data::event_script::Command::Tag { frame, tag, .. } if tag < 100 => {
                    Some((f32::from(frame), tag))
                }
                _ => None,
            })
            .collect();
        tags.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut speeds = Vec::new();
        let collision = commands
            .iter()
            .any(|c| matches!(c, data::event_script::Command::CameraCollision { .. }));
        for c in &commands {
            // GameSpeed: u16 frame, u16, f32 speed (DAT_140717424).
            if let data::event_script::Command::GameSpeed { frame, speed, .. } = *c {
                speeds.push((f32::from(frame), speed));
            }
        }
        let collision_spheres = commands
            .iter()
            .filter_map(|c| match *c {
                data::event_script::Command::CameraCollision { mode, .. }
                    if (0..=1).contains(&mode) =>
                {
                    Some(mode == 1)
                }
                _ => None,
            })
            .next_back()
            .unwrap_or(false);
        let object_camera = commands.iter().find_map(|c| match *c {
            data::event_script::Command::ObjectCamera { frame, mode: 0 } => Some(f32::from(frame)),
            _ => None,
        });
        let countdown = commands.iter().find_map(|c| match *c {
            data::event_script::Command::Countdown { frame } => Some(f32::from(frame)),
            _ => None,
        });
        Some(Overlay {
            timeline: ::event::timeline::Timeline::new(&commands),
            countdown,
            speeds,
            blur: crate::cutscene::blur::Blur::switches(&commands),
            collision,
            collision_spheres,
            object_camera,
            last_view: None,
            frame: None,
            anchor: None,
            tags,
            tags_passed: 0,
            tag_base: None,
            screen_request: false,
        })
    }

    /// The callback tags (FUN_1403ac630) its frame has now passed, each once:
    /// 1 bases it on Sora, 2 on the dead boss (the base's matrix is taken
    /// again); 0 is the caller's ([`tag_call`]).
    fn pass_tags(&mut self) -> Vec<i32> {
        let Some(f) = self.frame else {
            return Vec::new();
        };
        let mut passed = Vec::new();
        while let Some(&(at, tag)) = self.tags.get(self.tags_passed)
            && at <= f
        {
            self.tags_passed += 1;
            // FUN_140406bc0 states 3 / 4: the base's matrix is taken again
            // (FUN_140406a90), then its place follows (states 7 / 8).
            match tag {
                1 => (self.tag_base, self.anchor) = (Some(Anchor::Sora), None),
                2 => (self.tag_base, self.anchor) = (Some(Anchor::DeadBoss), None),
                _ => {}
            }
            passed.push(tag);
        }
        passed
    }

    fn end(&self) -> f32 {
        self.timeline.end_frame as f32
    }

    fn running(&self) -> bool {
        self.frame.is_some_and(|f| f < self.end())
    }

    /// The speed the latest passed command set, if any.
    fn speed(&self) -> Option<f32> {
        let f = self.frame?;
        self.speeds
            .iter()
            .filter(|(at, _)| *at <= f)
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|s| s.1)
    }

    /// The `SeqBlur` weight (previous picture over the scene) at its frame.
    fn blur(&self) -> Option<f32> {
        let f = self.frame.filter(|_| self.running())?;
        let a = self
            .blur
            .iter()
            .rev()
            .find(|(at, _)| *at as f32 <= f)
            .map_or(0, |s| s.1);
        (a != 0).then_some(f32::from(a) / 128.)
    }

    /// The overlay's camera in the scene (FUN_1402d37b0): the event camera
    /// at its frame (FUN_1402d3d40, which negates y and z: in the room's
    /// scene frame the channels read as they are) times the base matrix
    /// (FUN_14013f900 with DAT_140b64f90): the anchor's engine yaw (pi -
    /// scene yaw) turns it and its position moves it. [I] The roll is
    /// negated for the room's right-handed view.
    fn camera(&self) -> Option<OverlayView> {
        let f = self.frame.filter(|_| self.running())?;
        let (yaw, at) = self.anchor?;
        let cut = self.timeline.cut_at(f)?;
        let data = self.timeline.camera(cut.camera)?;
        let seconds =
            (f - cut.start as f32).min((cut.end - cut.start) as f32) / crate::cutscene::EVENT_FPS;
        let v = ::event::event_camera::view(data, seconds);
        let turn = Quat::from_rotation_y(yaw - std::f32::consts::PI);
        Some(OverlayView {
            eye: at + turn * Vec3::from_array(v.eye),
            target: at + turn * Vec3::from_array(v.target),
            roll: -v.roll.to_radians(),
            fov: v.fov.to_radians(),
            collision: self.collision,
            spheres: self.collision && self.collision_spheres,
        })
    }
}

/// FUN_1403a39b0: a party limit's MP cost, the mission's (+0x6a4) when it
/// names one, else the command's own (+0x1c).
pub fn limit_cost(mission: Option<i32>, own: u8) -> u8 {
    mission.map_or(own, |c| c.clamp(0, 0xff) as u8)
}

impl Mission {
    /// DAT_142a11400 bit 3 as the mission's script left it
    /// (`status_prize_drain_start`, 1:187): the field's prizes and item
    /// boxes go to Sora wherever they lie (FUN_1403abd40).
    pub fn prize_drain(&self) -> bool {
        self.script
            .as_ref()
            .is_some_and(|s| s.status() & enemy::world::status::PRIZE_DRAIN != 0)
    }

    /// Reads the area's mission BAR. `None` when it is absent.
    pub fn load(source: &data::probe_source::ProbeSource, name: &str) -> Option<Mission> {
        let mut library = data::path_lookup::Library::open(source).ok()?;
        let bar_bytes = library.read(&format!("msn/us/{name}.bar")).ok()?;
        let table = data::bar::read_bar(&bar_bytes).ok()?;
        let entry = |k: usize| {
            let e = table.entries.get(k)?;
            bar_bytes.get(e.offset as usize..e.offset as usize + e.size as usize)
        };
        let record_index = table.entries.iter().position(|e| e.entry_type == 2)?;
        let rec = entry(record_index)?;
        let script = table
            .entries
            .iter()
            .position(|e| e.entry_type == 3)
            .and_then(entry)
            .map(|payload| enemy_script::ScriptBrain::mission(payload.to_vec()))
            .transpose()
            .map_err(|e| eprintln!("{name}: {e}"))
            .ok()?
            .map(Box::new);
        let u16_at = |o: usize| Some(u16::from_le_bytes(rec.get(o..o + 2)?.try_into().ok()?));
        let u32_at = |o: usize| Some(u32::from_le_bytes(rec.get(o..o + 4)?.try_into().ok()?));
        // Sub-records from +0x1c: {u16 kind, u16 count, count * 4 bytes}
        // up to kind 0; kind 2 names the boss overlay's entry (FUN_1403a31a0).
        let mut boss_entry = None;
        let mut start_entry = None;
        let mut clear_entry = None;
        let mut fail_entry = None;
        let mut start_layout = None;
        let mut counts = Vec::new();
        let mut combo = None;
        // (record kind, number, side, slot, layout entry).
        let mut count_layouts = Vec::new();
        let mut timer = None;
        let mut watch = None;
        let mut gauges = Vec::new();
        // (gauge number, side, slot, layout entry) of the gauges with one.
        let mut layouts = Vec::new();
        let mut widget_records = 0;
        let (mut drive_rate, mut drive_add, mut limit_cost) = (None, None, None);
        let mut at = 0x1c;
        let i32_at = |o: usize| u32_at(o).map(|v| v as i32);
        while let (Some(kind), Some(count)) = (u16_at(at), u16_at(at + 2)) {
            if kind == 0 {
                break;
            }
            if kind == 1 {
                start_entry = rec.get(at + 4).map(|&b| b as usize);
                // +5: the overlay's own layout (FUN_1403faf60 ->
                // FUN_1403f9d00(.., +5 - 1)), whose groups its banner plays.
                start_layout = rec.get(at + 5).copied().filter(|&b| b != 0);
            }
            if kind == 2 {
                boss_entry = rec.get(at + 4).map(|&b| b as usize);
            }
            if kind == 3 {
                fail_entry = rec.get(at + 4).map(|&b| b as usize);
            }
            if kind == 10 {
                limit_cost = i32_at(at + 4).filter(|&c| c != 0);
            }
            if kind == 11 {
                drive_rate = u32_at(at + 4).map(f32::from_bits);
            }
            if kind == 12 {
                drive_add = i32_at(at + 4);
            }
            // Kind 13 (FUN_1403a31a0 case 0xc): the mission's own clear
            // overlay (+0xc8), which FUN_1403a35c0 state 3 plays in place
            // of 00battle.bin's.
            if kind == 13 {
                clear_entry = rec.get(at + 4).map(|&b| b as usize);
            }
            // Kinds 5 and 7 (FUN_1403fc210 / FUN_1403fc1f0 -> FUN_1403fc150):
            // vtable +0x30 with the first value, the maximum and the
            // warning level, on count +0x13 or the combo counter. Kind 9
            // (FUN_1403fc2b0) is the stopwatch (mission +0x328 + 0x48 n):
            // its +0x30 (FUN_1403fb190) also takes the first value as the
            // time it shows.
            if let (4 | 5 | 7 | 9, Some(first), Some(max), Some(warning), Some(&index)) = (
                kind,
                i32_at(at + 4),
                u32_at(at + 8),
                i32_at(at + 0xc),
                rec.get(at + 0x13),
            ) {
                if kind == 4 {
                    if index == 0 {
                        timer = Some((first, max, warning));
                    }
                } else if kind == 5 {
                    counts.push((index, first, max, warning));
                } else if kind == 7 {
                    if index == 0 {
                        combo = Some((first, max, warning));
                    }
                } else if index == 0 {
                    watch = Some(first);
                }
                // Its widget (FUN_1403fc150): the layout +0x10, side +0x12,
                // slot 3 + the widget records before it.
                if let (Some(layout), Some(&side)) = (u16_at(at + 0x10), rec.get(at + 0x12))
                    && layout != 0
                {
                    count_layouts.push((kind, index, side, 3 + widget_records, layout));
                }
            }
            if kind == 6
                && let (Some(value), Some(max), Some(warning), Some(&index)) = (
                    i32_at(at + 4),
                    i32_at(at + 8),
                    i32_at(at + 0xc),
                    rec.get(at + 0x13),
                )
            {
                gauges.push(enemy::world::Gauge {
                    index,
                    value: value as f32,
                    max,
                    warning,
                    first: value,
                    warned: false,
                    shown: false,
                });
                if let (Some(layout), Some(&side)) = (u16_at(at + 0x10), rec.get(at + 0x12))
                    && layout != 0
                {
                    layouts.push((index, side, 3 + widget_records, layout as usize));
                }
            }
            if matches!(kind, 4 | 5 | 6 | 7 | 9) {
                widget_records += 1;
            }
            at += 4 + 4 * count as usize;
        }
        let found = library.find(&format!("msn/us/{name}.bar"));
        let widgets = layouts
            .into_iter()
            .filter_map(|(index, side, slot, layout)| {
                let found = found.as_ref()?;
                let image = table.entries.get(layout - 1)?;
                let nth = table.entries[..layout - 1]
                    .iter()
                    .filter(|e| {
                        e.entry_type == image.entry_type && e.name_bytes == image.name_bytes
                    })
                    .count();
                let sheet = visual::hud::load_nth(
                    source,
                    found.index,
                    found.ordinal,
                    found.name_hash,
                    &image.name_bytes,
                    Some(nth),
                )
                .map_err(|e| eprintln!("{name} gauge {index}: {e}"))
                .ok()?;
                Some(GaugeWidget {
                    index,
                    side,
                    slot,
                    sheet: Arc::new(sheet),
                })
            })
            .collect();
        let count_widgets = count_layouts
            .into_iter()
            .filter_map(|(kind, index, side, slot, layout)| {
                let found = found.as_ref()?;
                let image = table.entries.get(layout as usize - 1)?;
                let nth = table.entries[..layout as usize - 1]
                    .iter()
                    .filter(|e| {
                        e.entry_type == image.entry_type && e.name_bytes == image.name_bytes
                    })
                    .count();
                let sheet = visual::hud::load_nth(
                    source,
                    found.index,
                    found.ordinal,
                    found.name_hash,
                    &image.name_bytes,
                    Some(nth),
                )
                .map_err(|e| eprintln!("{name} count {index}: {e}"))
                .ok()?;
                Some(CountWidget {
                    combo: kind == 7,
                    timer: kind == 4,
                    watch: kind == 9,
                    index,
                    side,
                    slot,
                    sheet: Arc::new(sheet),
                })
            })
            .collect();
        // The start banner (FUN_1403a3fd0 for a mission of kind 0x1e: the
        // last round shows banner 3, the one before it 4, any other its
        // number on banner 2; other missions banner 1).
        let banner = start_layout.and_then(|layout| {
            let found = found.as_ref()?;
            let image = table.entries.get(layout as usize - 1)?;
            let nth = table.entries[..layout as usize - 1]
                .iter()
                .filter(|e| e.entry_type == image.entry_type && e.name_bytes == image.name_bytes)
                .count();
            let sheet = visual::hud::load_nth(
                source,
                found.index,
                found.ordinal,
                found.name_hash,
                &image.name_bytes,
                Some(nth),
            )
            .map_err(|e| eprintln!("{name} start banner: {e}"))
            .ok()?;
            let (mode, round) = if rec.get(8) == Some(&0x1e) {
                let place = enemy::world::place();
                let rounds = if place.programs[1] == 0xc4 { 50 } else { 10 };
                match place.entrance {
                    e if e == rounds => (3, None),
                    e if e + 1 == rounds => (4, None),
                    e => (2, Some(u32::from(e))),
                }
            } else {
                (1, None)
            };
            Some(Banner {
                sheet: Arc::new(sheet),
                mode,
                round,
            })
        });
        let boss_event = boss_entry.and_then(entry).and_then(Overlay::read);
        let fail_event = fail_entry
            .filter(|&e| e != 0)
            .and_then(entry)
            .and_then(Overlay::read);
        let start_event = start_entry
            .filter(|&e| e != 0)
            .and_then(entry)
            .and_then(Overlay::read)
            .map(|mut o| {
                o.frame = Some(0.);
                o
            });
        let battle = library.read("00battle.bin").ok();
        let battle_event = |n: usize| {
            let b = battle.as_ref()?;
            let t = data::bar::read_bar(b).ok()?;
            let e = t.entries.iter().filter(|e| e.entry_type == 22).nth(n)?;
            Overlay::read(b.get(e.offset as usize..e.offset as usize + e.size as usize)?)
        };
        let own_clear = || clear_entry.and_then(entry).and_then(Overlay::read);
        let clear_event = own_clear().or_else(|| battle_event(2));
        let complete_event = own_clear().or_else(|| battle_event(1));
        Some(Mission {
            share: super::shared_mission::Share::of(name),
            script,
            flags: u16_at(4)?,
            message: u16_at(6).unwrap_or(0),
            bonus: *rec.get(0xd)?,
            clear_sound: u32_at(0x14)?,
            fail_sound: u32_at(0x18).unwrap_or(0),
            start_event,
            boss_event,
            clear_event,
            complete_event,
            fail_event,
            fail_fade: Default::default(),
            fail_done: false,
            kind: *rec.get(8)?,
            counts,
            combo,
            timer,
            watch,
            banner,
            end: None,
            state: 0,
            gauges,
            widgets,
            count_widgets,
            cycle_sheet: None,
            drive_rate,
            drive_add,
            limit_cost,
        })
    }

    /// The start banner's sheet and quads while the start overlay runs past
    /// its op 0x50 (an event frame is two display frames).
    pub fn banner_quads(
        &self,
    ) -> Option<(Arc<visual::hud::Sheet>, Vec<data::sprite_sequence::Quad>)> {
        let b = self.banner.as_ref()?;
        let o = self.start_event.as_ref()?;
        let (frame, at) = (o.frame?, o.countdown?);
        if frame < at || frame >= o.end() {
            return None;
        }
        let age = ((frame - at) * 2.) as u32;
        let quads = visual::mission_banner::quads(&b.sheet.sequence, b.mode, b.round, age);
        Some((b.sheet.clone(), quads))
    }

    /// The mission script's own object camera is the current event.
    pub fn script_camera(&self) -> bool {
        self.script
            .as_ref()
            .is_some_and(|s| s.camera_event_running())
    }

    /// One of its overlays plays (FUN_1403fb000 made it the current event,
    /// current_event.rs).
    pub fn overlay_running(&self) -> bool {
        [
            &self.start_event,
            &self.boss_event,
            &self.clear_event,
            &self.complete_event,
            &self.fail_event,
        ]
        .into_iter()
        .flatten()
        .any(Overlay::running)
    }

    /// The failure overlay's fade as it stands.
    pub fn fail_fade(&self) -> visual::fade::Fade {
        self.fail_fade
    }

    /// The fade the running overlays draw (at their own event frames).
    pub fn fade(&self) -> Option<[f32; 4]> {
        let mut out = None;
        for o in [&self.start_event, &self.boss_event, &self.clear_event]
            .into_iter()
            .flatten()
        {
            if let Some(c) = o.fade() {
                out = Some(c);
            }
        }
        if self.fail_fade.state != visual::fade::State::Idle {
            let v = if self.fail_fade.white { 1. } else { 0. };
            out = Some([v, v, v, f32::from(self.fail_fade.alpha) / 128.]);
        }
        out
    }
}

/// The message every slot misses gives way to (FUN_1403ad9a0's last
/// search, in slot 1).
pub const MESSAGE_FALLBACK: u32 = 0xadc;

/// FUN_1403ad9a0's slots in the field, in its search order (DAT_142a11668,
/// 0x10 apart): slot 0 is jm.bar only while the journal has loaded it
/// (FUN_1403adbc0(0x65, 0), not in the room); slot 1 sys.bar, loaded at
/// boot (FUN_1403ade10, "msg/%s/sys.bar"); slot 2 the world's file
/// (FUN_14039ca10 -> FUN_1403adbc0(world, 2); gumi or title in their modes).
pub fn message_files(world: u8) -> Vec<String> {
    let mut files = vec!["msg/us/sys.bar".to_owned()];
    if let Some(code) = crate::area::world_code(world) {
        files.push(format!("msg/us/{code}.bar"));
    }
    files
}

/// FUN_1403ad9a0 for a field message: `id & 0x7fff` in sys.bar, then the
/// world's file; found in neither, sys.bar's [`MESSAGE_FALLBACK`].
pub fn mission_text(
    source: &data::probe_source::ProbeSource,
    world: u8,
    id: u16,
) -> Option<Vec<u8>> {
    let library = data::path_lookup::Library::open(source).ok()?;
    let lookup = |f: &str, ids: &[u32]| {
        let found = library.find(f)?;
        visual::hud::load_messages_optional(
            source,
            found.index,
            found.ordinal,
            found.name_hash,
            ids,
        )
        .ok()
    };
    let files = message_files(world);
    files
        .iter()
        .find_map(|f| lookup(f, &[u32::from(id & 0x7fff)])?.into_iter().next()?)
        .or_else(|| lookup(&files[0], &[MESSAGE_FALLBACK])?.into_iter().next()?)
}

/// The mission's per-frame task (FUN_1403a35c0), run every fixed step even
/// while the field is slowed: it loads the area's mission once, applies its
/// record (battle style 2), takes a boss's death signal, runs the clear's
/// overlays and sets the game speed they ask for (DAT_140717424), which
/// gates the field's steps.
/// The mission file being read for the current area (`mission_read`), by
/// name. Reading and building it on the tick the mission starts took 20 to
/// 25 ms (45 ms with the trace on): with area enemies on, a frame of its own
/// over 50 ms (#203).
type MissionRead = (String, std::thread::JoinHandle<Option<Mission>>);
static MISSION_READ: std::sync::Mutex<Option<MissionRead>> = std::sync::Mutex::new(None);

/// Starts reading mission `name` on a worker unless it is being read; true
/// once it is read (or when no worker starts, so it is read on the spot).
fn mission_read(source: &Arc<data::probe_source::ProbeSource>, name: &str) -> bool {
    let mut slot = MISSION_READ.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((reading, handle)) = slot.as_ref()
        && reading == name
    {
        return handle.is_finished();
    }
    let (source, owned) = (Arc::clone(source), name.to_owned());
    let waited_for = audio::test_pace::Worker::start();
    match std::thread::Builder::new()
        .name("mission read".into())
        .spawn(move || {
            let _waited_for = waited_for;
            Mission::load(&source, &owned)
        }) {
        Ok(handle) => {
            *slot = Some((name.to_owned(), handle));
            false
        }
        Err(_) => true,
    }
}

/// Mission `name`: the worker's read, else one on the spot.
fn mission_take(source: &data::probe_source::ProbeSource, name: &str) -> Option<Mission> {
    let pending = MISSION_READ
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    match pending {
        Some((reading, handle)) if reading == name => handle.join().ok().flatten(),
        _ => Mission::load(source, name),
    }
}

pub fn mission_tick(
    mut game: ResMut<Game>,
    mut area: Option<ResMut<AreaRes>>,
    mut gallery: ResMut<enemy_gallery::EnemyGallery>,
    enemies: Option<Res<super::area_enemies::AreaEnemies>>,
    world_scripts: Option<ResMut<super::field_tutorial::FieldTutorial>>,
) {
    // The mission starts once the area's spawns are made (T638).
    let spawns_ready = !super::area_enemies::enabled()
        || area
            .as_deref()
            .zip(enemies.as_deref())
            .is_none_or(|(a, s)| {
                super::area_enemies::spawns_ready(
                    s,
                    &gallery,
                    (a.current.world, a.current.area, a.loads),
                )
            });
    // [Host] And once its file is read (#203): the read starts on the area's
    // first tick, on a worker of its own, while the spawns are made.
    let waiting = game.mission.is_none() && !game.mission_state.mission_tried;
    let read = !waiting
        || area
            .as_ref()
            .and_then(|a| a.current.state.setup.missions.first())
            .is_none_or(|(_, name)| mission_read(&gallery.source, name));
    // [rewrite design] A mission a code mod asked for (`mission_start`),
    // once the room's own has had its turn.
    let room_pending = waiting
        && area
            .as_ref()
            .is_some_and(|a| !a.current.state.setup.missions.is_empty());
    let asked = super::mod_progress::mission_ask(&mut game, room_pending);
    if (waiting && spawns_ready && read) || asked.is_some() {
        let wanted = match &asked {
            Some((_, name)) => Some((0, name.clone())),
            None => {
                game.mission_state.mission_tried = true;
                area.as_ref()
                    .and_then(|a| a.current.state.setup.missions.first().cloned())
            }
        };
        if let Some((id, name)) = wanted {
            match mission_take(&gallery.source, &name) {
                Some(m) => {
                    if let Some((slot, _)) = asked {
                        game.mod_ui.progress.mission_by = Some(slot);
                        game.mission_state.mission_cleared = false;
                        game.mission_state.mission_failed = false;
                    }
                    if m.flags & 1 != 0 {
                        game.battle_rules.battle_style = 2;
                    }
                    let widgets: Vec<_> = m
                        .widgets
                        .iter()
                        .map(|w| serde_json::json!([w.index, w.side, w.slot]))
                        .collect();
                    game.event(serde_json::json!({"event":"mission_start","id":id,"name":name,
                        "flags":m.flags,"bonus":m.bonus,"clear_sound":m.clear_sound,
                        "boss_overlay":m.boss_event.is_some(),"clear_overlay":m.clear_event.is_some(),"fail_overlay":m.fail_event.is_some(),
                        "gauge_widgets":widgets}));
                    if let Ok(mut t) = enemy_script::fighters_teamwork().lock() {
                        t.life = enemy::world::MissionLife {
                            exists: true,
                            ..Default::default()
                        };
                        t.sounds.clear();
                        t.mission_name.clone_from(&name);
                        t.gauges.clone_from(&m.gauges);
                        t.gauge_signals.clear();
                        // A new mission's counts and combo counter
                        // (FUN_1403a2c30), then its records' (vtable +8
                        // marks each defined, +0x30 its levels,
                        // FUN_1403fc150).
                        t.counts = Default::default();
                        t.combo = Default::default();
                        for &(index, first, max, warning) in &m.counts {
                            if let Some(c) = t.counts.get_mut(usize::from(index)) {
                                c.defined = true;
                            }
                            t.define_count(i32::from(index), first, max, warning);
                        }
                        if let Some((first, max, warning)) = m.combo {
                            t.combo.defined = true;
                            t.define_combo(first, max, warning);
                        }
                        t.timer = Default::default();
                        if let Some((first, max, warning)) = m.timer {
                            t.timer.defined = true;
                            t.timer.first = first;
                            t.timer.max = (max & 0xbfff_ffff) as i32;
                            t.timer.warning = warning;
                        }
                        // The stopwatch (FUN_1403fb170, FUN_1403fb190); the
                        // HUD takes its value when it first draws it, after
                        // the script's first step (FUN_1403fb100 copies it).
                        t.watch = Default::default();
                        if let Some(first) = m.watch {
                            t.watch.defined = true;
                            t.watch.value = first;
                        }
                        // FUN_1403a35c0 state 0 -> FUN_1403fc080: the widgets
                        // go up unless the script held them down (4:15); the
                        // timer's show starts the clock (FUN_1403f9ec0).
                        // [I] Here as the mission loads, before its script's
                        // first step; the executable's state 0 also waits on
                        // FUN_1403ac220 and the player's object.
                        if !t.life.widgets_held {
                            t.show_widgets();
                        }
                    }
                    // FUN_1403a3fd0: the objective in the information bar.
                    let world = area.as_ref().map_or(0, |a| a.current.world);
                    if m.message != 0
                        && let Some(text) = mission_text(&gallery.source, world, m.message)
                    {
                        game.unattended.info_texts.push(text);
                    }
                    // Kind 12 (FUN_1403a31a0 case 0xb): Drive points in
                    // Drive mode, as the mission loads.
                    if let Some(add) = m.drive_add
                        && game.sora.player.drive.mode == player::drive::mode::DRIVE
                    {
                        game.sora.player.drive.add(add);
                    }
                    let mut m = m;
                    if player::light_cycle::MISSIONS.contains(&id) {
                        m.cycle_sheet =
                            super::light_cycle_race::sheet(&gallery.source).map(Arc::new);
                    }
                    super::mission_readout::tour_record(&mut game);
                    game.mission = Some(m);
                }
                None => {
                    game.event(serde_json::json!({"event":"mission_missing","id":id,"name":name}));
                    if let Some((slot, _)) = asked {
                        crate::mods::code::tell(slot, code_mods::frame::event::MISSION, 3, 0, 0);
                    }
                }
            }
        }
    }
    medal_tick(&mut game, &mut gallery);
    reserved_signals(&mut game, &mut gallery);
    // [Rewrite design] In a party: the mission of the game that runs the
    // room's enemies.
    let place = area.as_ref().map(|a| (a.current.world, a.current.area));
    let theirs = super::shared_mission::theirs(place);
    // The gauges' and counts' ends (FUN_1403fa310, FUN_1403fa230) are
    // signals like any other. The combo counter's hold runs down first
    // (FUN_1403a35c0 -> FUN_1403fa820).
    if let Ok(mut t) = enemy_script::fighters_teamwork().lock() {
        // DAT_142a0ff68: the natives see no mission once it is dropped.
        if game.mission.is_none() && t.life.exists {
            t.life = Default::default();
            t.player_floor = None;
        }
        // The widgets' warning sounds (FUN_1401de0c0, bank 0) and the
        // scripts' system sounds (0:65).
        for sound in std::mem::take(&mut t.sounds) {
            game.sound_requests
                .sound_queue
                .push((sound as u32, "mission_warning"));
        }
        // The sheet's munny (save +0x2440): a script's new total (1:280)
        // is kept, then the scripts see the save's.
        let tick = game.tick;
        let mut changed = None;
        if let Some(rt) = game.enemy.as_mut() {
            if let Some(m) = t.munny_set.take() {
                changed = Some((rt.munny, m));
                rt.munny = m;
            }
            t.munny = rt.munny;
        }
        if let Some((before, after)) = changed {
            game.event(serde_json::json!({"event":"script_munny","tick":tick,
                "before":before,"after":after}));
        }
        if game.mission.is_some() {
            t.combo_tick(game.battle_rules.game_speed);
            // FUN_1401571b0 on the field's clock: a step of the field is a
            // frame of it.
            if game.battle_rules.field_step && t.timer.tick() {
                t.gauge_signals.push((enemy::world::TIME_UP, 0));
            }
        }
        let fired = std::mem::take(&mut t.gauge_signals);
        if game.tick.is_multiple_of(300) && game.mission.is_some() && !t.gauges.is_empty() {
            let values: Vec<_> = t.gauges.iter().map(|g| (g.index, g.value)).collect();
            let tick = game.tick;
            game.event(serde_json::json!({"event":"mission_gauges","tick":tick,"gauges":values}));
        }
        if game.tick.is_multiple_of(300)
            && game.mission.as_ref().is_some_and(|m| !m.counts.is_empty())
        {
            let counts: Vec<_> = t.counts.iter().map(|c| c.value).collect();
            let (combo, best, work) = (t.combo.value, t.combo.best, t.world_work);
            let tick = game.tick;
            game.event(serde_json::json!({"event":"mission_counts","tick":tick,
                "counts":counts,"combo":combo,"best_combo":best,"world_work":work}));
        }
        // [Rewrite design] In a party they go off for the whole room, in the
        // game that runs it (`shared_mission`).
        let (tick, key) = (game.tick, game.mission.as_ref().map_or(0, |m| m.share.key));
        let fired = match game.mission.as_mut() {
            Some(m) => m.share.signals(fired, theirs.as_ref()),
            None => fired,
        };
        for &(code, arg) in &fired {
            super::shared_enemies::note_signal(tick, key, code, arg);
        }
        game.world_signals.mission_signals.extend(fired);
    }
    let tick = game.tick;
    // `KH2RW_TOUR_SIGNAL=<tick>:<code>[:<arg>],...`: FUN_1403aabe0 is called
    // then (several separated by commas).
    if let Some(v) = visual::env::var("KH2RW_TOUR_SIGNAL") {
        for one in v.split(',') {
            let n: Vec<i32> = one
                .split(':')
                .filter_map(|p| p.trim().parse().ok())
                .collect();
            if n.first() == Some(&(tick as i32)) && n.len() >= 2 {
                game.world_signals
                    .mission_signals
                    .push((n[1], n.get(2).copied().unwrap_or(0)));
            }
        }
    }
    let signals = std::mem::take(&mut game.world_signals.mission_signals);
    for &(code, arg) in &signals {
        game.event(
            serde_json::json!({"event":"mission_signal","tick":tick,"code":code,"arg":arg,
            "name":crate::dev_names::signal(code)}),
        );
    }
    // FUN_1403f4980: the area's world scripts get them on their trigger 10
    // too (field_tutorial.rs runs them).
    if let Some(mut w) = world_scripts {
        w.signals.extend(&signals);
    }
    // FUN_1403aabe0: the mission's trigger 10 first, then the area's entries.
    if story_events::enabled() {
        game.world_signals.story_signals.extend(&signals);
    } else if let Some(a) = area.as_mut() {
        // Without the story the entries still switch their spawn points
        // (FUN_1403f60d0 → FUN_1403f61a0): a cleared unit's 3 opens the
        // next wave's point.
        for &(code, arg) in &signals {
            if story_events::OTHER_HANDLERS.contains(&code) {
                continue;
            }
            // A mod's door into another world (`creator::area`): its
            // entry is its jump alone, taken without the story too (and
            // not used up: the door stays a door).
            if i64::from(code) >= creator::area::JUMP_SIGNAL {
                game.world_signals.answer_signal = Some(code);
                continue;
            }
            if let Some(index) = a.current.state.raise_points(code, arg) {
                game.event(serde_json::json!({"event":"area_entry_points","tick":tick,
                    "code":code,"arg":arg,"entry":index}));
            }
        }
    }
    // The mission's script: the signals reach its trigger 10, then its main
    // thread and the threads it started run, with the fighters' objects in its
    // list. Its calls come after.
    let sora_damages = std::mem::take(&mut game.hit_state.sora_damages);
    if let Some(mut script) = game.mission.as_mut().and_then(|m| m.script.take()) {
        // `event_is_exec` (1:34) sees King Mickey's events.
        script.facts.event_running = mickey::event_current(&game);
        // 1:301 (FUN_1403bbea0): a tutorial window is up.
        script.facts.tutorial_open = game.world_signals.tutorial_open;
        // Sora's sheet as the mission reads it (`sheet_max_hp`): TT14_MS109
        // sets Roxas's floor from his maximum.
        script.facts.player_hp = game
            .enemy
            .as_ref()
            .map(|_| (game.sora.vitals.hp, game.sora.vitals.target.max_hp));
        let mut rng = game
            .enemy
            .as_mut()
            .map_or_else(Default::default, |e| std::mem::take(&mut e.rng));
        let player = game.sora.player.position;
        // The fighters hit since the last tick.
        let mut struck = Vec::new();
        for actor in &mut gallery.actors {
            if let Some(other) = enemy_battle::fighter_brain(actor) {
                let (id, count) = other.damage_count();
                let seen = game
                    .mission_state
                    .mission_damage_seen
                    .insert(id, count)
                    .unwrap_or(0);
                if count != seen {
                    struck.push(id);
                }
                other.lend_objects(&mut script);
            }
        }
        // The score natives' records and the Struggle counts are the save's
        // (FUN_1403e6690, FUN_140406bf0), read before the signals and hits
        // run: a skateboard mission writes its best on a signal (#199).
        {
            let base = &game.save.base;
            let m = script.mission_state();
            m.records = (0..save::state::MINIGAME_COUNT)
                .map(|i| {
                    let at = save::state::MINIGAMES + 8 * i;
                    (base.u8_at(at), base.u32_at(at + 4))
                })
                .collect();
            m.struggle = std::array::from_fn(|k| base.u8_at(STRUGGLE + k));
        }
        let broadcast = signals.clone();
        for (code, arg) in signals {
            script.mission_signal(&game.world, player, &mut rng, code, arg);
        }
        for damage in sora_damages {
            script.mission_damage(
                &game.world,
                player,
                &mut rng,
                (
                    enemy::world::PLAYER_HANDLE,
                    enemy::world::PLAYER_DAMAGE_RECORD,
                ),
                Some(damage),
            );
        }
        for id in struck {
            script.mission_damage(
                &game.world,
                player,
                &mut rng,
                (
                    enemy::world::object_handle(id),
                    enemy::damage::damage_handle(id),
                ),
                None,
            );
        }
        // The menu flags are the save's (DAT_1409abc40): the script sees the
        // area's and its writes go back through FUN_1403e3930 / FUN_1403e3910
        // (0:69 runs the link table, FUN_1403f0ea0).
        // The progress flags scripts set (0:14) go to the area's progress
        // with their scripts (FUN_14039afc0); the scripts then see the area's.
        if let Some(a) = area.as_deref_mut() {
            for flag in enemy::world::take_progress_requests() {
                if !a.source.progress().test(flag) {
                    a.source.progress_mut().set(flag);
                    let tick = game.tick;
                    game.event(serde_json::json!({"event":"script_progress_flag",
                        "tick":tick,"flag":flag,"name":crate::dev_names::progress(flag)}));
                }
            }
            enemy::world::set_progress_words(a.source.progress().flag_words());
        }
        let menu_before = area
            .as_deref()
            .map(|a| a.source.progress().world.menu_flags.to_vec());
        if let Some(words) = &menu_before {
            script.menu_flags_mut().clone_from(words);
        }
        let calls = script.mission_tick(&game.world, player, &mut rng);
        // Its 1:226 calls (MU01_MS102's OBJ_DAMAGE on a struck enemy):
        // `PRIZE_MU`'s prizes, only while the room holds one (FUN_140414220
        // tests DAT_142aea388).
        for (value, at) in std::mem::take(&mut script.mulan_prizes) {
            let n = if super::struggle_orbs::mulan_prize() {
                super::struggle_orbs::mulan_spawn(
                    &mut game.battle_rules.struggle_orbs,
                    value,
                    at,
                    &mut || rng.range(0., 1.),
                )
            } else {
                0
            };
            game.event(serde_json::json!({"event":"mulan_prizes","tick":tick,
                "value":value,"count":n,"at":at}));
        }
        if let (Some(before), Some(a)) = (menu_before, area.as_deref_mut()) {
            let after = script.menu_flags_mut().clone();
            for bit in 0..(before.len() * 32) as u32 {
                let w = (bit >> 5) as usize;
                let was = before[w] >> (bit & 31) & 1 != 0;
                let now = after.get(w).is_some_and(|v| v >> (bit & 31) & 1 != 0);
                if now && !was {
                    a.source.progress_mut().set_menu_flag(bit);
                } else if was && !now {
                    a.source.progress_mut().clear_menu_flag(bit);
                }
            }
        }
        // `trap_worldflag_set`: the save's world events.
        let marks = std::mem::take(&mut script.mission_state().world_events);
        if let Some(a) = area.as_deref_mut() {
            for id in marks {
                a.source.progress_mut().set_world_event(id);
            }
        }
        {
            let m = script.mission_state();
            let (records, struggle) = (m.records.clone(), m.struggle);
            let mut changed = Vec::new();
            let base = &mut game.save.base;
            for (i, (state, value)) in records.into_iter().enumerate() {
                let at = save::state::MINIGAMES + 8 * i;
                if (base.u8_at(at), base.u32_at(at + 4)) != (state, value) {
                    changed.push(serde_json::json!([i, state, value]));
                }
                base.set_u8(at, state);
                base.set_u32(at + 4, value);
            }
            for (k, v) in struggle.into_iter().enumerate() {
                base.set_u8(STRUGGLE + k, v);
            }
            // (A record the script changed: a minigame's best, `score_update`.)
            if !changed.is_empty() {
                let tick = game.tick;
                game.event(serde_json::json!({"event":"minigame_records","tick":tick,
                    "changed":changed}));
            }
        }
        for actor in &mut gallery.actors {
            if let Some(other) = enemy_battle::fighter_brain(actor) {
                other.take_back_objects(&mut script);
            }
        }
        // FUN_1403aabe0 -> FUN_1403b4270: every object on the list gets the
        // signal too (vt+0x60), after the mission (FUN_1403f4980).
        for &(code, arg) in &broadcast {
            for actor in &mut gallery.actors {
                if let Some(other) = enemy_battle::fighter_brain(actor) {
                    other.mission_signal(&game.world, player, &mut rng, code, arg);
                }
            }
        }
        if let Some(e) = game.enemy.as_mut() {
            e.rng = rng;
        }
        game.mission_state.no_gameover = script.status() & enemy::world::status::NO_GAMEOVER != 0;
        enemy::world::set_no_gameover(game.mission_state.no_gameover);
        game.mission_state.pete_curtain = script.status() & enemy::world::status::PETE_CURTAIN != 0;
        game.mission_state.command_cage =
            script.command_cage() && game.mission.as_ref().is_some_and(|m| m.end.is_none());
        if let Some(fault) = script.fault.take() {
            game.event(serde_json::json!({"event":"mission_fault","tick":tick,"fault":fault}));
        }
        // The mission's own 1:41 calls raise signals too; they reach its
        // trigger 10 on the next step.
        game.world_signals
            .mission_signals
            .append(&mut script.signals);
        // Its 1:296 calls (FUN_1404316e0) open the system tutorial window,
        // which the field's tutorial host draws (field_tutorial.rs).
        game.world_signals.tutorials.append(&mut script.tutorials);
        // Its 1:322 calls give the Items command back (TT32_MS303).
        super::field_tutorial::item_switches(&mut game, &mut script.menu_switches);
        // Its 1:155 calls on the player: TT14_MS110 heals Roxas by his
        // maximum when he reaches his floor.
        let heals = std::mem::take(&mut script.sora_hp);
        if let Some(m) = game.mission.as_mut() {
            m.script = Some(script);
        }
        for delta in heals {
            sora_hp_change(&mut game, delta);
        }
        // `KH2RW_TOUR_MISSION_END=<tick>:<code>` [Tour aid]: once, at or
        // after that tick, the running mission ends with that code (7
        // complete, 0x10 boss down) as its script's call would, so an
        // unattended story run gets past a mission it can't play.
        if let Some((at, code)) = tour_mission_end()
            && tick >= at
            && game.mission.as_ref().is_some_and(|m| m.end.is_none())
            && !TOUR_MISSION_ENDED.swap(true, std::sync::atomic::Ordering::Relaxed)
        {
            game.event(serde_json::json!({"event":"tour_mission_end","tick":tick,"code":code}));
            end_mission(&mut game, area.as_deref(), code, -1);
        }
        // [Rewrite design] In a party the mission ends as it does in the game
        // that runs the room, with what the ending does to the counts.
        let mut over = false;
        let calls = match game.mission.as_mut() {
            Some(m) => {
                let own = calls.clone();
                let now;
                (now, over) = super::shared_mission::settle(&mut m.share, calls, theirs.as_ref());
                if now.iter().any(|c| !own.contains(c))
                    && let Ok(mut t) = enemy_script::fighters_teamwork().lock()
                {
                    t.end_mission();
                }
                now
            }
            None => calls,
        };
        if over {
            game.mission_state.mission_cleared = true;
            if let Some(m) = game.mission.as_mut() {
                m.script = None;
            }
            game.event(serde_json::json!({"event":"mission_over_there","tick":tick}));
        }
        for call in calls {
            game.event(serde_json::json!({"event":"mission_call","tick":tick,
                "call":format!("{call:?}")}));
            match call {
                // FUN_1404334d0: FUN_1403a41e0 with 0x10.
                enemy::world::MissionCall::DeadBoss(arg) => {
                    end_mission(&mut game, area.as_deref(), 0x10, arg)
                }
                // FUN_1404334c0: 7, or 0x9c when the area's signal-7 entry
                // for the argument already ran (a cup cleared again).
                enemy::world::MissionCall::Complete(arg) => {
                    let code = complete_code(game.mission.as_ref(), area.as_deref(), arg);
                    end_mission(&mut game, area.as_deref(), code, arg)
                }
                // FUN_1404334f0: the end sequence, the mission torn down
                // (FUN_1403a3460: its script stops) and FUN_1403aabe0(0xf,
                // arg) to the area's entries (TT07_MS101's Exit(-1) answers
                // entry 15: event 104). [I] The mission's HUD widgets stay.
                enemy::world::MissionCall::Exit(arg) => {
                    game.mission_state.mission_cleared = true;
                    if let Some(m) = game.mission.as_mut() {
                        m.script = None;
                    }
                    game.world_signals.mission_signals.push((MISSION_EXIT, arg));
                    let tick = game.tick;
                    game.event(serde_json::json!({"event":"mission_exit","tick":tick,"arg":arg}));
                }
                // thunk_FUN_1403a3800: the record's +0x18 sound (bank 0) and
                // the failure overlay; [`fail_over`] goes on from its end.
                enemy::world::MissionCall::Failed => {
                    let sound = game.mission.as_ref().map_or(0, |m| m.fail_sound);
                    if sound != 0 {
                        game.sound_requests
                            .sound_queue
                            .push((sound, "mission_failed"));
                    }
                    // FUN_1403fb000(+0xf8): the failure overlay starts (none
                    // when the record has no kind-3 sub-record).
                    let end = game
                        .mission
                        .as_mut()
                        .and_then(|m| m.fail_event.as_mut())
                        .map(|o| {
                            o.frame = Some(0.);
                            o.end()
                        });
                    let tick = game.tick;
                    game.event(
                        serde_json::json!({"event":"mission_fail_overlay","tick":tick,
                        "end_frame":end}),
                    );
                    game.mission_state.mission_failed = true;
                }
                // FUN_1403a3f60: the message in the information bar; 0 is
                // the mission's objective.
                enemy::world::MissionCall::Information(id) => {
                    let id = if id == 0 {
                        game.mission.as_ref().map_or(0, |m| i32::from(m.message))
                    } else {
                        id
                    };
                    let world = area.as_ref().map_or(0, |a| a.current.world);
                    if let Some(text) = u16::try_from(id)
                        .ok()
                        .filter(|&id| id != 0)
                        .and_then(|id| mission_text(&gallery.source, world, id))
                    {
                        game.unattended.info_texts.push(text);
                    }
                }
                // FUN_1403a3ec0: the failed state lifted (the crate cleared
                // +4 bit 4 and the lock). [U] FUN_1403ab4a0's battle state
                // and the status bit 1 the room does not keep.
                enemy::world::MissionCall::Return => {
                    game.mission_state.mission_failed = false;
                    if let Some(m) = game.mission.as_mut() {
                        m.fail_fade = Default::default();
                        m.fail_done = false;
                    }
                }
                // [U] FUN_1403a3e90's pause menu entry: the room keeps no
                // per-kind pause entries.
                enemy::world::MissionCall::ResetPauseMode => {}
            }
        }
    } else if let Some(a) = area.as_deref_mut() {
        // With no mission the field's objects' flags (0:14) still reach the
        // area's progress: F_HB070's `dead` act sets FM_MAP1_ROCK_OFF in
        // hb21, which has none.
        for flag in enemy::world::take_progress_requests() {
            if !a.source.progress().test(flag) {
                a.source.progress_mut().set(flag);
                let tick = game.tick;
                game.event(serde_json::json!({"event":"script_progress_flag",
                    "tick":tick,"flag":flag,"name":crate::dev_names::progress(flag)}));
            }
        }
        enemy::world::set_progress_words(a.source.progress().flag_words());
    }
    // FUN_1403a35c0's states 3 and 4. Each overlay's frame advances at the
    // event rate (30 per second, half a frame per tick) times the game
    // speed (frame time).
    let speed = game.battle_rules.game_speed;
    let step = crate::cutscene::EVENT_FPS / crate::cutscene::TICK_HZ as f32 * speed;
    let sora = (
        game.sora.player.yaw,
        Vec3::from_array(game.sora.player.position),
    );
    let boss = gallery
        .actors
        .iter()
        .find(|a| {
            a.battle.as_ref().is_some_and(|b| {
                matches!(b.brain, enemy_battle::Brain::Script(_)) && b.brain.hp() <= 0
            })
        })
        .and_then(|a| {
            let b = a.battle.as_ref()?;
            // FUN_140406a90 states 4 and 8: the dead boss's matrix
            // (DAT_142ae7d30), then the position of his death effect
            // (DAT_142ae7d38, FUN_1402be970) while it lives
            // (FUN_1402be780); once it has ended the base stays.
            let follow = match &b.brain {
                enemy_battle::Brain::Script(s) => s
                    .dead_boss_effect_key()
                    .and_then(|k| game.fx_state.fx_live.get(&k))
                    .filter(|l| l.tracked && l.alive)
                    .map(|l| Vec3::from_array(l.pos)),
                _ => None,
            };
            Some((a.yaw, a.position, follow))
        });
    let mut done = false;
    let mut camera = None;
    let mut blur = None;
    let mut repeat_sound = false;
    let mut tag_log = Vec::new();
    let mut fade_out = false;
    if let Some(m) = game.mission.as_mut() {
        for (which, o, anchor) in [
            ("start", &mut m.start_event, Anchor::Sora),
            ("boss", &mut m.boss_event, Anchor::DeadBoss),
            ("clear", &mut m.clear_event, Anchor::Sora),
            ("fail", &mut m.fail_event, Anchor::Sora),
        ] {
            let Some(o) = o.as_mut() else {
                continue;
            };
            let end = o.end();
            if let Some(f) = o.frame.as_mut()
                && *f < end
            {
                *f += step;
                // The event's Tag records call FUN_1403ac630, which picks the
                // base. [I] Before (or without) a tag 1 / 2 the overlay keeps
                // the base its kind had here.
                for tag in o.pass_tags() {
                    if tag_call(tag, o.screen_request) == TagCall::FadeOut {
                        fade_out = true;
                    }
                    tag_log.push((which, tag, o.frame.unwrap_or(0.)));
                }
                let anchor = o.tag_base.unwrap_or(anchor);
                // (yaw, the matrix's place, what the place follows).
                let (yaw, root, at) = match anchor {
                    Anchor::Sora => Some((sora.0, sora.1, Some(sora.1))),
                    Anchor::DeadBoss => boss,
                }
                .map_or((None, None, None), |(y, r, p)| (Some(y), Some(r), p));
                // The matrix is taken once; the position follows.
                o.anchor = match (o.anchor, yaw, root, at) {
                    (Some((y, _)), _, _, Some(p)) => Some((y, p)),
                    (None, Some(y), Some(r), p) => Some((y, p.unwrap_or(r))),
                    (old, ..) => old,
                };
            }
            // The later overlay's camera and blur win (the clear one draws
            // over the boss one's last frames).
            if let Some(c) = o.camera() {
                camera = Some(c);
            }
            if let Some(w) = o.blur() {
                blur = Some((w, o.frame.unwrap_or(0.).floor() as i32));
            }
        }
        if let Some(o) = m.fail_event.as_ref()
            && let Some(f) = o.frame
        {
            if m.fail_fade.state == visual::fade::State::Idle
                && let Some((n, white)) = o.fade_out_by(f)
            {
                m.fail_fade.fade_out(n, white);
            }
            m.fail_fade.update(1.);
        }
        if m.state == 3 {
            // The clear overlay starts once the boss one has four frames
            // (DAT_140623b90) or fewer left.
            let left = m
                .boss_event
                .as_ref()
                .filter(|o| o.running())
                .map_or(0., |o| o.end() - o.frame.unwrap_or(0.));
            if left <= 4. {
                // FUN_1403f4b10(2) after a dead boss, (1) otherwise; a repeat
                // clear's sound 0x1b68 first.
                if m.end.is_some_and(|(code, _)| code != 0x10) {
                    if let Some(o) = m.complete_event.take() {
                        m.clear_event = Some(o);
                    }
                    repeat_sound = m.end.is_some_and(|(code, _)| code == REPEAT_CLEAR);
                }
                if let Some(o) = m.clear_event.as_mut() {
                    o.frame = Some(0.);
                }
                m.state = 4;
            }
        } else if m.state == 4
            && !m.boss_event.as_ref().is_some_and(Overlay::running)
            && !m.clear_event.as_ref().is_some_and(Overlay::running)
        {
            // FUN_1403a3540(code, arg): the area's entry for the end's
            // signal (event 602 and its jump after a boss) takes over.
            m.state = 5;
            done = true;
        }
        let speeds = [&m.start_event, &m.boss_event, &m.clear_event, &m.fail_event]
            .into_iter()
            .flatten()
            .filter(|o| o.running())
            .filter_map(Overlay::speed)
            .next_back();
        game.battle_rules.game_speed = speeds.unwrap_or(1.);
    }
    if let Some(view) = camera
        && tick.is_multiple_of(15)
    {
        let frames: Vec<_> = game
            .mission
            .iter()
            .flat_map(|m| {
                [
                    m.start_event.as_ref(),
                    m.boss_event.as_ref(),
                    m.clear_event.as_ref(),
                ]
            })
            .map(|o| o.and_then(|o| o.frame.zip(o.anchor)))
            .collect();
        game.event(serde_json::json!({"event":"overlay_camera","tick":tick,
            "eye":view.eye.to_array(),"target":view.target.to_array(),"roll":view.roll,
            "fov":view.fov,"blur":blur.map(|b| b.0),"overlays":format!("{frames:?}")}));
    }
    // A fighter's object camera, under the mission's overlays.
    let camera = camera.or(fighter_camera(&mut game, &mut gallery));
    game.screen_state.overlay_camera = camera;
    game.screen_state.overlay_blur = blur;
    for (which, tag, frame) in tag_log {
        game.event(
            serde_json::json!({"event":"overlay_tag","tick":tick,"overlay":which,
            "tag":tag,"frame":frame}),
        );
    }
    if fade_out {
        // FUN_140156ce0(fade, 0xf, 0): black over n = 15, held until the
        // area's entry the end raises takes the screen over.
        game.screen_state.screen_fade.fade_out(15, false);
        game.event(serde_json::json!({"event":"overlay_screen_fade","tick":tick}));
    }
    if repeat_sound {
        game.sound_requests
            .sound_queue
            .push((0x1b68, "mission_repeat_clear"));
    }
    fail_over(&mut game, area.as_deref());
    if done {
        game.mission_state.mission_cleared = true;
        let end = game.mission.as_ref().and_then(|m| m.end);
        let kind = game.mission.as_ref().map_or(0, |m| m.kind);
        // [I] The entry's event takes the screen over with its own fades
        // (the event player's layers here): the overlay's black is let go
        // as the end goes out.
        if game
            .mission
            .as_ref()
            .and_then(|m| m.boss_event.as_ref())
            .is_some_and(|o| o.screen_request)
        {
            game.screen_state.screen_fade = Default::default();
        }
        raise_end(&mut game, kind, end);
        game.event(serde_json::json!({"event":"mission_clear","tick":tick,"end":end}));
    }
    // A slowed field steps once its accumulated speed reaches a whole step.
    // [rewrite design] A code mod's slow motion or stop (`field_speed`)
    // slows it further.
    game.battle_rules.speed_carry += game.battle_rules.game_speed * game.mod_ui.acts.speed();
    game.battle_rules.field_step = game.battle_rules.speed_carry >= 1.;
    if game.battle_rules.field_step {
        game.battle_rules.speed_carry -= 1.;
    }
}

/// FUN_1403aaf30, every frame: a signal reserved on an object goes out when its
/// HP is down to its floor (kind 1). FUN_1403aabe0 then drops every reservation
/// of that code. [U] Kind 0, on an HP rate (FUN_1403ab0c0), is not ported.
fn reserved_signals(game: &mut Game, gallery: &mut enemy_gallery::EnemyGallery) {
    let store = enemy_script::fighters_teamwork();
    let Ok(mut team) = store.lock() else {
        return;
    };
    if team.reserved.is_empty() {
        return;
    }
    let mut fired = Vec::new();
    let player_floor = team.player_floor.unwrap_or(0);
    for r in &team.reserved {
        // The player's own reservation (TT14_MS109's signal 20 on Roxas)
        // watches his HP against the floor his sheet was given.
        let down = if r.object == enemy::world::PLAYER_OBJECT {
            let (hp, tick) = (game.sora.vitals.hp, game.tick);
            let down = game.enemy.is_some() && hp <= player_floor;
            if down {
                game.event(
                    serde_json::json!({"event":"player_floor_signal","tick":tick,
                    "code":r.code,"hp":hp,"floor":team.player_floor}),
                );
            }
            down
        } else {
            gallery
                .actors
                .iter_mut()
                .filter_map(enemy_battle::fighter_brain)
                .find(|b| b.object_id() == r.object)
                .is_some_and(|b| b.hp_at_floor())
        };
        if down {
            // [Rewrite design] An enemy's is the whole party's, a player's
            // his own (TT14_MS110 heals him on it).
            if r.object != enemy::world::PLAYER_OBJECT {
                super::shared_enemies::note_signal(game.tick, 0, r.code, r.argument);
            }
            fired.push((r.code, r.argument));
        }
    }
    team.reserved
        .retain(|r| !fired.iter().any(|&(code, _)| code == r.code));
    game.world_signals.mission_signals.extend(fired);
}

/// The object cameras the fighters' scripts start (1:157 / 1:164 / 1:219):
/// FUN_1403db2f0 makes the event `name` of the object's archive the current
/// one, based on the object the call names (FUN_1403ad270), and a new one
/// ends the one before (FUN_1403ad2d0). They play as the summon's do
/// (`summon::start_cameras`). Returns the view while one runs.
fn fighter_camera(
    game: &mut Game,
    gallery: &mut enemy_gallery::EnemyGallery,
) -> Option<OverlayView> {
    let tick = game.tick;
    let sora = (
        game.sora.player.yaw,
        Vec3::from_array(game.sora.player.position),
    );
    // Where a script's object stands and faces: Sora, or an object of the
    // fighter's world.
    let frame = |brain: &enemy_script::ScriptBrain, id: u32| {
        if id == enemy::world::PLAYER_OBJECT {
            return Some(sora);
        }
        let (at, yaw) = brain.object_frame(id)?;
        Some((yaw, Vec3::from_array(at)))
    };
    let mut starts = Vec::new();
    let mut cancel = None;
    for a in &mut gallery.actors {
        let actor = a.id;
        let Some(brain) = enemy_battle::fighter_brain(a) else {
            continue;
        };
        if let Some(&keep) = brain.camera_cancels.last() {
            cancel = Some((actor, keep));
        }
        brain.camera_cancels.clear();
        for call in std::mem::take(&mut brain.picture_calls) {
            use super::summon_picture::Call;
            use enemy_script::PictureCall;
            let call = match call {
                // The object's model: its objentry's (`obj/<model>.a.us`).
                PictureCall::Show {
                    object,
                    scene,
                    handle,
                } => object
                    .and_then(|o| brain.object_entry(o))
                    .and_then(|entry| {
                        gallery
                            .catalog
                            .entries
                            .iter()
                            .find(|e| e.object_id == entry)
                    })
                    .map(|e| Call::Show {
                        model: e.model_name.trim_end_matches(char::from(0)).to_string(),
                        scene,
                        handle,
                    }),
                PictureCall::Change { handle, scene } => Some(Call::Change { handle, scene }),
                PictureCall::Pos { handle, at } => Some(Call::Pos { handle, at }),
            };
            if let Some(call) = call
                && let Ok(list) = gallery.pictures.get_mut()
            {
                list.push(call);
            }
        }
        for call in std::mem::take(&mut brain.scope_calls) {
            gallery.scope.call(actor, call);
            if matches!(
                call,
                enemy_script::ScopeCall::Begin { .. } | enemy_script::ScopeCall::End
            ) {
                game.event(serde_json::json!({"event":"scope_camera","tick":tick,
                    "actor":actor,"call":format!("{call:?}")}));
            }
        }
        for start in std::mem::take(&mut brain.cameras) {
            let base = start
                .base
                .and_then(|id| frame(brain, id).map(|(yaw, at)| (id, yaw, at)));
            starts.push((actor, start, base));
        }
    }
    if let Some((actor, _)) = gallery.scope.on
        && scope_object(gallery, actor).is_none()
    {
        gallery.scope.on = None;
        game.event(serde_json::json!({"event":"scope_camera","tick":tick,
            "actor":actor,"call":"gone"}));
    }
    if tick.is_multiple_of(30)
        && let Some((eye, look)) = scope_view(gallery)
    {
        let s = gallery.scope;
        game.event(serde_json::json!({"event":"scope_view","tick":tick,
            "eye":eye,"look":look,"zoom":s.zoom,"closeup":s.closeup,
            "object":s.on.and_then(|(id, _)| scope_object(gallery, id)),
            "sora":game.sora.player.position}));
    }
    for (actor, start, base) in starts {
        let source = gallery.source.clone();
        let events = gallery.camera_events.entry(start.entry).or_insert_with(|| {
            super::enemy_prepare::objects(&source)
                .ok()
                .and_then(|objects| {
                    let o = objects.iter().find(|o| o.object_id == start.entry)?;
                    let model = String::from_utf8_lossy(&o.model_name).into_owned();
                    Some(super::object_camera::archive_events(
                        &source,
                        model.trim_end_matches(char::from(0)),
                    ))
                })
                .unwrap_or_default()
        });
        let started = events
            .iter()
            .find(|(n, _)| *n == start.name)
            .and_then(|(_, b)| super::object_camera::Running::start(b, start.name, base));
        let name = String::from_utf8_lossy(&start.name)
            .trim_end_matches(char::from(0))
            .to_string();
        game.event(
            serde_json::json!({"event":"fighter_camera","tick":tick,"actor":actor,
            "entry":start.entry,"name":name,"base":start.base,"started":started.is_some(),
            "follows":started.as_ref().map(|c| c.follows()),
            "at":base.map(|b| b.2.to_array()),"yaw":base.map(|b| b.1)}),
        );
        if let Some(c) = started {
            gallery.fighter_camera = Some((actor, c));
        }
    }
    // `camera_cancel` (1:223, FUN_140430be0): the running event ends now;
    // with a nonzero argument the field camera starts from its last view
    // (DAT_140b64fa0 -> FUN_140177f20(1)), else it takes over where it was.
    if let Some((by, keep)) = cancel
        && let Some((actor, _)) = gallery.fighter_camera.take()
    {
        let view = gallery.fighter_view.take().filter(|_| keep);
        if let Some(v) = view
            && let Ok(mut slot) = gallery.camera_hand_over.lock()
        {
            *slot = Some(v);
        }
        game.event(
            serde_json::json!({"event":"fighter_camera_cancel","tick":tick,
            "actor":actor,"by":by,"keep":keep,"handed_over":view.is_some()}),
        );
        return None;
    }
    let (actor, c) = gallery.fighter_camera.as_mut()?;
    let actor = *actor;
    let at = c.base.and_then(|id| {
        gallery
            .actors
            .iter_mut()
            .find(|a| a.id == actor)
            .and_then(enemy_battle::fighter_brain)
            .and_then(|b| frame(b, id))
            .map(|f| f.1)
    });
    let step =
        crate::cutscene::EVENT_FPS / crate::cutscene::TICK_HZ as f32 * game.battle_rules.game_speed;
    let view = c.tick(step, at, sora);
    gallery.fighter_view = view.or(gallery.fighter_view);
    if !c.is_running() {
        gallery.fighter_camera = None;
        gallery.fighter_view = None;
        game.event(serde_json::json!({"event":"fighter_camera_end","tick":tick,"actor":actor}));
        return None;
    }
    view
}

/// The floor a script set on the player's HP pool (1:231), or 0.
pub fn player_floor() -> i32 {
    enemy_script::fighters_teamwork()
        .lock()
        .ok()
        .and_then(|t| t.player_floor)
        .unwrap_or(0)
}

/// FUN_14040b9e0's reach: a flying medal arrives within this of its object.
const MEDAL_REACH: f32 = 100.;
/// FUN_14040b9e0: its speed toward the object (DAT_140623bc8) and the share of
/// its velocity it keeps (DAT_1406239f8).
const MEDAL_SPEED: f32 = 20.;
const MEDAL_KEEP: f32 = 0.1;
/// The signal a medal's pick-up raises.
const MEDAL_TAKEN: i32 = 0x11;

/// The medals of the Grim Reaper's fight. A free one falls as a prize does and
/// Sora collects it when it has landed; a flying one homes on its object
/// (FUN_14040b9e0) and adds to its count there. [I] Sora's collecting them by
/// the ordinary prizes' rule: FUN_14040b8b0 hands them to the player's vt+0x160,
/// which is not traced.
pub fn medal_tick(game: &mut Game, gallery: &mut enemy_gallery::EnemyGallery) {
    let store = enemy_script::fighters_teamwork();
    let Ok(mut team) = store.lock() else {
        return;
    };
    tour_medals(game, gallery, &mut team.medals.player);
    if team.medals.prizes.is_empty() {
        return;
    }
    let sora = game.sora.player.position;
    let draw = game.sora.player.abilities.draw;
    let medals = std::mem::take(&mut team.medals.prizes);
    let mut kept = Vec::with_capacity(medals.len());
    for mut m in medals {
        // Given back (1:338): only shown, until it lands.
        if let Some(landing) = m.back {
            if m.return_tick(landing) {
                kept.push(m);
            }
            continue;
        }
        let Some(target) = m.target else {
            let [x, y, z] = m.orb.position;
            let floor = game.world.floor(x, z, y + 30.).unwrap_or(0.);
            m.orb.tick(floor);
            if m.orb.collected_by(sora, draw) && !game.sora.player.dead() {
                team.medals.player += 1;
                // FUN_14040b670 / FUN_14040b420: the count goes up and
                // FUN_1403aabe0(0x11, 0) tells the mission and the area
                // (Port Royal's first-medal hints, ca09..ca15).
                game.world_signals.mission_signals.push((MEDAL_TAKEN, 0));
            } else {
                kept.push(m);
            }
            continue;
        };
        m.orb.age = m.orb.age.saturating_add(1);
        let brain = gallery
            .actors
            .iter_mut()
            .filter_map(enemy_battle::fighter_brain)
            .find(|b| b.object_id() == target);
        let Some(brain) = brain else {
            continue;
        };
        let to = Vec3::from_array(brain.position()) - Vec3::from_array(m.orb.position);
        if to.length() < MEDAL_REACH {
            brain.add_medal(1);
            continue;
        }
        let v = to.normalize_or_zero() * MEDAL_SPEED;
        let velocity = v.lerp(Vec3::from_array(m.orb.velocity), MEDAL_KEEP);
        m.orb.velocity = velocity.to_array();
        m.orb.position = (Vec3::from_array(m.orb.position) + velocity).to_array();
        kept.push(m);
    }
    team.medals.prizes = kept;
    if game.tick.is_multiple_of(100) {
        let (tick, out, sora) = (game.tick, team.medals.prizes.len(), team.medals.player);
        let back = team
            .medals
            .prizes
            .iter()
            .filter(|m| m.back.is_some())
            .count();
        let chest: i32 = gallery
            .actors
            .iter_mut()
            .filter(|a| {
                a.battle
                    .as_ref()
                    .is_some_and(|b| b.assets.object_id == MEDAL_CHEST)
            })
            .filter_map(enemy_battle::fighter_brain)
            .map(|b| b.medal())
            .sum();
        game.event(
            serde_json::json!({"event":"medals","tick":tick,"out":out,"sora":sora,
            "back":back,"chest":chest}),
        );
    }
}

/// The medal chest (F_CA690_BTL), which takes Sora's medals back (1:338).
const MEDAL_CHEST: u32 = 1740;

/// [Tour aid] `KH2RW_TOUR_MEDALS=<tick>:<n>`: at that tick Sora holds `n`
/// medals and stands 150 in front of the medal chest, so a tour that presses
/// the command shown (`KH2RW_TOUR_RC_MASH`) gives them back.
fn tour_medals(game: &mut Game, gallery: &mut enemy_gallery::EnemyGallery, medals: &mut i32) {
    let Some((at, n)) = visual::env::var("KH2RW_TOUR_MEDALS")
        .and_then(|v| v.split_once(':'))
        .and_then(|(t, n)| Some((t.parse::<u64>().ok()?, n.parse::<i32>().ok()?)))
    else {
        return;
    };
    if game.tick != at {
        return;
    }
    let chest = gallery.actors.iter().find(|a| {
        a.battle
            .as_ref()
            .is_some_and(|b| b.assets.object_id == MEDAL_CHEST)
    });
    let Some(chest) = chest else {
        game.event(serde_json::json!({"event":"tour_medals","tick":at,"chest":false}));
        return;
    };
    let (s, c) = chest.yaw.sin_cos();
    let p = chest.position + Vec3::new(s, 0., c) * 150.;
    game.sora.player.position = p.to_array();
    *medals = n;
    game.event(
        serde_json::json!({"event":"tour_medals","tick":at,"chest":true,
        "at":p.to_array(),"medals":n}),
    );
}

/// FUN_1404334d0 (`trap_mission_dead_boss`): the bonus, the clear sound, the
/// won state (DAT_142a11400 bit 1: commands locked, Sora unhurt) and the boss
/// overlay ("re_deadboss-0a"). [U] The HUD reset, the pause definitions and
/// the overlays' opcodes 0x41/0x46/0x51 are not carried out.
/// The end code of a mission completed again (FUN_1404334c0).
const REPEAT_CLEAR: i32 = 0x9c;
/// The signal `trap_mission_exit` (4:22, FUN_1404334f0) raises with its
/// argument once the mission is gone.
const MISSION_EXIT: i32 = 0xf;

/// FUN_1404334c0: a mission of kind 0x1e whose area entry for signal 7 and
/// `arg` names a story flag that is already set ends with 0x9c, any other
/// with 7.
fn complete_code(mission: Option<&Mission>, area: Option<&AreaRes>, arg: i32) -> i32 {
    let again = mission.is_some_and(|m| m.kind == 0x1e)
        && area.is_some_and(|a| {
            let events = &a.current.state.setup.events;
            ::area::script::find_entry(events, 7, arg)
                .and_then(|i| events[i].flag)
                .is_some_and(|f| f >= 0 && a.source.progress().test(f as u32))
        });
    if again { REPEAT_CLEAR } else { 7 }
}

/// The tour's mission end is taken once (`tour_mission_end`).
static TOUR_MISSION_ENDED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// `KH2RW_TOUR_MISSION_END=<tick>:<code>` (see `mission_tick`).
fn tour_mission_end() -> Option<(u64, i32)> {
    let v = visual::env::var("KH2RW_TOUR_MISSION_END")?;
    let (at, code) = v.split_once(':')?;
    let code = code.trim();
    let code = match code.strip_prefix("0x") {
        Some(h) => i32::from_str_radix(h, 16).ok()?,
        None => code.parse().ok()?,
    };
    Some((at.trim().parse().ok()?, code))
}

/// FUN_1403a41e0: the mission ends with `code` and `arg`. With the kind-2
/// overlay (its end layout, mission +0xa0 [I]) the boss overlay plays and
/// the end waits for the overlays (state 3, or state 4 with no clear
/// overlay when no entry answers the code or +4 has bit 0x40); without one
/// the end's signal goes out at once.
fn end_mission(game: &mut Game, area: Option<&AreaRes>, code: i32, arg: i32) {
    let answered = area.is_some_and(|a| {
        ::area::script::find_entry(&a.current.state.setup.events, code, -1).is_some()
    });
    let Some(m) = game.mission.as_mut() else {
        return;
    };
    m.end = Some((code, arg));
    let (bonus, sound) = (m.bonus, m.clear_sound);
    let clear = code == 0x10 || code == REPEAT_CLEAR || (answered && m.flags & 0x40 == 0);
    if let Some(o) = m.boss_event.as_mut() {
        o.frame = Some(0.);
        // FUN_1403fb000's third argument: the record's bit 3 when an entry
        // answers the code and no clear overlay follows. [I] Without the
        // story's entries (story_events) nothing would take the black over,
        // so the fade waits for them.
        o.screen_request = !clear && answered && story_events::enabled();
        m.state = if clear { 3 } else { 4 };
    } else {
        m.state = 4;
        m.clear_event = None;
        m.complete_event = None;
    }
    game.battle_rules.battle_won = true;
    // FUN_1403a3ec0 → FUN_1403ab4a0: the mission's end lets go of the
    // battle state it held (its record's bit 0, FUN_1403a3cf0 →
    // FUN_1403ab690, or its script's cage): DAT_142a11404 = 0, and the
    // enemies decide it again. Held on, no field-only command (a notice's
    // Examine) was offered again until the room was left for another
    // program.
    game.battle_rules.battle_style = 0;
    game.mission_state.command_cage = false;
    if sound != 0 {
        // FUN_1401de0c0: bank 0 sound `sound`.
        game.sound_requests
            .sound_queue
            .push((sound, "mission_clear"));
    }
    if bonus != 0
        && let Some(bons) = game.drive.as_ref().map(|d| d.src.growth.bons.clone())
    {
        let Game { enemy, sora, .. } = game;
        if let Some(rt) = enemy.as_mut() {
            let _ = level_growth::apply_bonus(rt, sora, &bons, bonus);
        }
    }
    let tick = game.tick;
    game.event(
        serde_json::json!({"event":"mission_end","tick":tick,"code":code,"arg":arg,
        "bonus":bonus,"bonus_name":data::openkh_names::bonus_event(bonus),"sound":sound,
        "clear_overlay":clear}),
    );
}

/// What a failed mission comes to once its overlay is over and the fade it
/// began holds (FUN_1403a3800, then FUN_1403a35c0 state 4 with code 8, and the
/// game-over task's own wait for the fade, FUN_1403fcec0 state 2). The area's
/// entry for signal 8 takes over, or the menu of the kinds [`raise_end`] knows
/// (FUN_1403a3540); with neither the mission is torn down for the game over
/// (FUN_1403a3910): the ordinary list, or for the kinds 2, 0x1e and 0x23 the
/// one with a mission's rows.
fn fail_over(game: &mut Game, area: Option<&AreaRes>) {
    // [rewrite design] A code mod's own mission is its mod's to end.
    if !game.mission_state.mission_failed || game.mod_ui.progress.mission_by.is_some() {
        return;
    }
    let Some(m) = game.mission.as_mut() else {
        return;
    };
    let waits = m.fail_event.as_ref().is_some_and(Overlay::running)
        || m.fail_fade.state == visual::fade::State::Out;
    if m.fail_done || waits {
        return;
    }
    m.fail_done = true;
    let (kind, overlay) = (m.kind, m.fail_event.is_some());
    let answered = story_events::enabled()
        && area.is_some_and(|a| {
            ::area::script::find_entry(&a.current.state.setup.events, FAILED, -1).is_some()
        });
    // (Without an overlay or an entry the game over comes at once.)
    let menu = kind_menu(kind) && (overlay || answered);
    let list = matches!(kind, 2 | 0x1e | 0x23);
    let tick = game.tick;
    game.event(
        serde_json::json!({"event":"mission_fail_over","tick":tick,"kind":kind,
        "answered":answered,"menu":menu,"list":list}),
    );
    if menu || answered {
        drop_fail_fade(game);
        raise_end(game, kind, Some((FAILED, -1)));
    } else if list {
        // FUN_1403fcad0. [U] Sora's model and the game-over set behind its
        // list are not made: it stands over the field.
        drop_fail_fade(game);
        game.sound_requests
            .sound_queue
            .push((super::game_over::GAME_OVER_SOUND, "game_over"));
        game.mission_state.choice_wanted = Some((mission_choice::FAILED_MENU, kind == 0x1e));
    } else {
        // FUN_1403fcb10.
        game.mission_state.game_over_wanted = true;
    }
    super::story_fights::failed();
}

/// The failure overlay's fade is let go: what comes next has its own.
fn drop_fail_fade(game: &mut Game) {
    if let Some(m) = game.mission.as_mut() {
        m.fail_fade = Default::default();
        m.fail_event = None;
    }
}

/// The signal a failed mission raises (FUN_1403a3800's code).
const FAILED: i32 = 8;

/// FUN_1403a3540's mask: the mission kinds whose end opens a list.
fn kind_menu(kind: u8) -> bool {
    kind < 0x21 && 0x1_0200_0004u64 >> kind & 1 != 0
}

/// FUN_1403a3540: missions of kinds 2, 25 and 32 and a repeat clear open
/// pause definition 0x1a (FUN_1403ad480 / FUN_1402e4c20, mission_choice.rs); any other
/// end raises its code to the area's entries (FUN_1403aabe0).
fn raise_end(game: &mut Game, kind: u8, end: Option<(i32, i32)>) {
    let Some((code, arg)) = end else {
        return;
    };
    let menu = kind_menu(kind) || code == REPEAT_CLEAR;
    let tick = game.tick;
    if menu {
        game.event(
            serde_json::json!({"event":"mission_end_menu","tick":tick,"menu":0x1a,
            "code":code,"arg":arg}),
        );
        game.mission_state.choice_wanted = Some((mission_choice::REPEAT_CLEAR_MENU, kind == 0x1e));
        return;
    }
    if story_events::enabled() {
        game.world_signals.story_signals.push((code, arg));
    }
}

/// The objentry of `PRIZE_COLOSSEUM` (type 0x16).
pub const PRIZE_COLOSSEUM: u32 = 0x859;

/// Whether a place's sets hold a `PRIZE_COLOSSEUM` (the rounds' `b_z0`;
/// each cup's last round has none).
pub fn has_colosseum_prize(area: &::area::Area) -> bool {
    area.objects
        .iter()
        .any(|o| o.point.entities.iter().any(|e| e.object == PRIZE_COLOSSEUM))
}

/// FUN_140414b50's points for one kill: one per small prize (each of the
/// prize row's nine counts scaled by the drop rate, doubled in double-score
/// mode, FUN_1403ecef0) and ten per big one (half the running combo, at
/// most six).
pub fn colosseum_points(counts: &[u8; 9], rate: f32, double: bool, combo: i32) -> (i32, i32) {
    let rate = if double { rate * 2. } else { rate };
    let small = counts
        .iter()
        .map(|&c| (f32::from(c) * rate).ceil() as i32)
        .sum();
    let big = (combo / 2).clamp(0, 6);
    (small, big)
}

/// The special battle's damage scale (`combat::battle_scale`) from the
/// fighters' world: its no-game-over status and world work +8.
pub fn battle_scale() -> i32 {
    enemy::world::battle_scale(&enemy_script::fighters_teamwork(), false)
}

/// A kill with the Coliseum's prize up (FUN_1403dc170 -> FUN_140414b50):
/// its points go to count 0 (FUN_1403fb330 [I: the count its second
/// argument names, left as 0]) and to the world work's running score
/// (+4), as each prize is made. Returns the points and the small and big
/// prizes to make (`struggle_orbs::colosseum_spawn`).
pub fn colosseum_kill(counts: &[u8; 9], rate: f32) -> Option<(i32, i32, i32)> {
    let store = enemy_script::fighters_teamwork();
    let mut t = store.lock().ok()?;
    let double = t.world_work[5] as i32 > 0;
    let (small, big) = colosseum_points(counts, rate, double, t.combo.value);
    let points = small + 10 * big;
    let v = t.count(0).map_or(0, |c| c.value);
    t.set_count(0, v + points);
    t.world_work[1] = t.world_work[1].wrapping_add(points as u32);
    Some((points, small, big))
}
