//! Loading Sora and the room from the selected source: archive and BAR
//! reads, attack rows and PTYA records, the ability source, Sora's
//! parameters and the main `load`.

use super::camp_load::{
    CampSource, HudSource, JournalSource, KINGDOM_KEY, MENU_MESSAGES, load_camp_source,
    load_journal,
};
use super::field_npcs::{NpcSource, TALK_LABEL, load_npc};
use super::room_area::{AreaTalk, RoomWorld, floor_levels};
use super::room_config::{AreaConfig, Config, Locator};
use super::room_effects::{EffectSources, PLAYER_OBJECT, read_effect_sources};
use super::room_enemy::{EnemyRuntime, EnemySource, load_enemy};
use super::room_input::{FIELD_PARTY, party_names};
use super::room_simulate::{
    BODY_HEIGHT, BODY_RADIUS, FLOOR_MIN_NORMAL_Y, PARTY_COLLIDE, PARTY_STAND, STEP_HEIGHT,
    WALK_THRESHOLD,
};
use super::room_sound::{read_footsteps, vibration_library};
use super::{
    ability_inventory, boss, character_kit, drive_room, game_over, game_save, gear, item_room,
    level_growth, magic_room, menu_friend, outfit, party_change, party_limit, party_room,
    reaction_command, second_deck, settings_room, summon,
};
use crate::area::{AreaSource, LoadedArea, MapWorld};
use crate::load_timer::LoadTimer;
use bevy::prelude::*;
use data::probe_source::ProbeSource;
use data::{
    bar, model_inspection, motion, object_effect, objentry, original_payload, party_records, ptya,
    sklt,
};
use player::{Action, Params, TriangleWorld, World, abilities, actor_physics, combat};
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::Arc;
use visual::room::{LoadedRoom, load_rooms};
use visual::sound::Banks;
use visual::{hud, pause_menu, sound};

pub fn read_limited(path: &Path) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut bytes = Vec::new();
    File::open(path)?.take(1_048_577).read_to_end(&mut bytes)?;
    if bytes.len() > 1_048_576 {
        return Err("selection exceeds 1 MiB".into());
    }
    Ok(bytes)
}

pub fn read_archive(
    source: &ProbeSource,
    locator: &Locator,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut checked = source.open_index(&locator.index)?;
    let entry = checked
        .inventory
        .entries
        .get(locator.ordinal)
        .filter(|e| e.name_hash == locator.name_hash)
        .ok_or("archive source entry mismatch")?;
    let original = original_payload::read_original(&mut checked.reader, entry)?;
    checked.verify_unchanged()?;
    Ok(original.bytes)
}

/// A file of an index found by its path's name hash (None: not there).
pub fn read_named(
    source: &ProbeSource,
    index: &str,
    path: &str,
) -> Result<Option<Vec<u8>>, Box<dyn std::error::Error>> {
    let hash = data::name_hash::of_path(path);
    let mut checked = source.open_index(index)?;
    let Some(entry) = checked
        .inventory
        .entries
        .iter()
        .find(|e| e.name_hash == hash)
    else {
        return Ok(None);
    };
    let bytes = original_payload::read_original(&mut checked.reader, entry)?.bytes;
    checked.verify_unchanged()?;
    Ok(Some(bytes))
}

pub fn bar_entry<'a>(
    bytes: &'a [u8],
    name: &[u8; 4],
) -> Result<&'a [u8], Box<dyn std::error::Error>> {
    let table = bar::read_bar(bytes)?;
    let matches: Vec<_> = table
        .entries
        .iter()
        .filter(|e| &e.name_bytes == name && e.offset > 0 && e.size > 0)
        .collect();
    let [entry] = matches.as_slice() else {
        return Err(format!("expected one {} entry", String::from_utf8_lossy(name)).into());
    };
    bytes
        .get(entry.offset as usize..entry.offset as usize + entry.size as usize)
        .ok_or_else(|| "BAR entry exceeds archive".into())
}

/// Clip timing and honoured range triggers from one decoded motion.
/// Clip timing relative to FrameStart, plus the key time of FrameStart.
/// Loads the ATKP rows of `id` in sub-table `sub` into the runtime (and the
/// id's base row and hit sound for the clash rules) on first use.
pub fn ensure_attack_rows(rt: &mut EnemyRuntime, id: u16, sub: u8) -> bool {
    if rt.steps.contains_key(&(id, sub)) {
        return true;
    }
    match data::battle_tables::attack_steps_sub(&rt.atkp, id, sub) {
        Ok(rows) => {
            let first = rows[0];
            rt.rows.entry(id).or_insert(first);
            rt.hit_sounds.entry(id).or_insert(first.hit_sound);
            rt.steps.insert((id, sub), rows);
            true
        }
        Err(_) => false,
    }
}

/// The damage routine's view of an ATKP row.
pub fn params_of(a: &data::battle_tables::Attack) -> combat::AttackParams {
    combat::AttackParams {
        power: a.power,
        stat: a.stat,
        element: a.element,
        reaction: a.reaction,
        knockback: a.knockback,
        attack_type: a.kind,
        combo_kind: a.combo_kind,
        flags: a.flags,
    }
}

/// A PTYA record for the attack chooser (the 0x44 bytes as read).
pub fn ptya_record(e: &ptya::PtyaEntry) -> player::ptya::Record {
    let f = |k: usize| f32::from_bits(e.float_bits[k]);
    player::ptya::Record {
        id: e.id,
        kind: e.kind,
        alternate: e.sub,
        combo_offset: e.combo_offset,
        flags: e.flag,
        motion: e.motion_id,
        blend_arg: e.next_motion_id,
        jump: f(0),
        jump_max: f(1),
        jump_min: f(2),
        speed_min: f(3),
        speed_max: f(4),
        near: f(5),
        far: f(6),
        high: f(7),
        low: f(8),
        cos_min: f(9),
        cos_max: f(10),
        blend: f(11),
        reach: f(12),
        ability: e.ability,
        w42: e.score,
    }
}

/// What builds the battle ability record (stats +0x1d0): the SSTM adders,
/// each ability item's bit (+4) and action/growth class (+6 non-zero), and the
/// equipment items' granted abilities.
pub struct AbilitySource {
    pub rates: abilities::Rates,
    pub items: HashMap<u16, (u16, bool)>,
    pub equipment_abilities: HashMap<u16, u16>,
    /// Each equipment item's stat row (FUN_1403e3ef0) by item id.
    pub rows: HashMap<u16, player::equipment_stats::Row>,
    /// The Keyblades, armor and accessories the development room owns.
    pub owned: Vec<u16>,
    pub inventory: ability_inventory::Inventory,
}

impl AbilitySource {
    /// FUN_1403c1d90's ability part: reset (FUN_1404016b0), the weapon's
    /// stat-row ability (FUN_1403c1190), then the equipped slots
    /// (FUN_1404014a0).
    pub fn build(
        &self,
        slots: &[u16],
        equipment: &pause_menu::items::Equipment,
    ) -> abilities::Abilities {
        self.build_with_form(slots, equipment, None)
    }

    /// The same with an active Drive form's record linked (stats+0x254):
    /// Sora's growth abilities give way to the form's slots.
    pub fn build_with_form(
        &self,
        slots: &[u16],
        equipment: &pause_menu::items::Equipment,
        form: Option<&player::forms::FormRecord>,
    ) -> abilities::Abilities {
        let mut a = abilities::Abilities::default();
        // FUN_1403c1d90: member weapons, linked form weapon, armor, accessories,
        // then the slot pass. Each occurrence adds independently, even duplicates.
        for item in std::iter::once(equipment.weapon)
            .chain(std::iter::once(equipment.secondary_weapon))
            .chain(form.map(|r| r.keyblade))
            .chain(equipment.armor.iter().copied())
            .chain(equipment.accessories.iter().copied())
        {
            if let Some(&ability) = self.equipment_abilities.get(&item)
                && let Some(&(bit, _)) = self.items.get(&ability)
            {
                a.add(ability, bit, &self.rates);
            }
        }
        a.equip(
            slots,
            form.map(|r| r.abilities.as_slice()),
            |id| self.items.get(&id).copied(),
            &abilities::GROWTH,
            &self.rates,
        );
        a
    }

    /// What the equipment adds to the status totals (FUN_1403c1d90 through
    /// FUN_1403c1190): the member weapons, the linked form weapon, armor and
    /// accessories, in that order.
    pub fn gear(
        &self,
        equipment: &pause_menu::items::Equipment,
        form_weapon: Option<u16>,
    ) -> player::equipment_stats::Totals {
        gear::totals(&self.rows, equipment, form_weapon)
    }
}

pub struct Loaded {
    pub room: LoadedRoom,
    /// 03system `item`: what a save's stock is stored by.
    pub item_rows: Vec<data::item_table::Item>,
    pub arena_mesh: Option<visual::room::ArenaMesh>,
    pub params: Params,
    /// SSTM battle parameters (blow, hit-back, fall max).
    pub sstm: actor_physics::Sstm,
    /// The 00battle ATKP table and the room Keyblade's attack spheres, for
    /// the swings' environment test (wall_hit.rs).
    pub atkp: Vec<u8>,
    pub wall_blade: character_kit::Blade,
    /// The vibration waves of the battle archive's `vbrt` block.
    pub vibration: Option<player::vibration::Library>,
    pub abilities: AbilitySource,
    pub magic: Option<magic_room::MagicSource>,
    /// The second command deck's tables and labels.
    pub second_deck: Option<second_deck::SecondDeck>,
    pub summons: Option<summon::Source>,
    /// The party limits' files.
    pub party_limits: party_limit::LimitSource,
    pub items: Option<item_room::ItemSource>,
    /// Base Sora's kit, and what builds the Drive forms' kits.
    pub kit: character_kit::Kit,
    pub forms: Option<drive_room::FormSources>,
    /// 03system `cmd` with the names of the commands offered in battle.
    pub reaction_commands: Option<reaction_command::Commands>,
    /// Sora's objentry weight (+0x50).
    pub sora_weight: f32,
    pub enemy_character: u16,
    /// The room enemy's objentry weight (+0x50, FUN_1403b5e00).
    pub enemy_weight: f32,
    pub fmab: player::growth::Fmab,
    pub voices: Option<drive_room::Voices>,
    /// The world's 12soundinfo rows (Sora's footstep bank by room).
    pub step_info: Option<(u8, visual::footsteps::WorldInfo)>,
    /// Donald and Goofy's models and motions (empty when not installed).
    pub party: Vec<std::sync::Arc<party_room::PartyKind>>,
    /// Each member's camp model (MENU_FRIEND_n), in `party` order.
    pub menu_friends: Vec<Option<menu_friend::MenuFriend>>,
    pub party_reload: Option<party_room::ReloadSource>,
    pub spawn: Vec3,
    /// Sora's facing at the spawn (scene yaw).
    pub yaw: f32,
    pub world: RoomWorld,
    /// The field area, when the room is a game area.
    pub area: Option<(AreaSource, LoadedArea)>,
    /// Message window art, font and labels for townspeople talk.
    pub area_talk: Option<AreaTalk>,
    pub stay: bool,
    /// The config's arrival mode (AreaConfig::arrival).
    pub arrival: u8,
    pub summary: serde_json::Value,
    pub hud: Option<HudSource>,
    pub enemy: Option<EnemySource>,
    pub banks: Banks,
    pub effects: Option<EffectSources>,
    pub npc: Option<NpcSource>,
    pub camp: Option<CampSource>,
    pub journal: Option<JournalSource>,
    /// The game-over sequence's files (absent when the install lacks any).
    pub game_over: Option<game_over::Source>,
    /// The menus' configured files, for a text language change.
    pub language: Option<settings_room::LanguageSources>,
    /// Field and battle music SCD bytes.
    pub music: Option<[Vec<u8>; 2]>,
}

/// The movement block (obj+0x128) of the object named `name`:
/// FUN_14040a440 defaults with SSTM FallMax, then FUN_14040a480 copies the
/// PRTY record named by its objentry +0x4e (FUN_1403e9590 lookup) when it
/// is nonzero. Returns the parameters, the PRTY index and its offset.
pub fn player_params(
    objects: &[objentry::ObjectEntry],
    name: &str,
    pref: &[u8],
    sstm: &actor_physics::Sstm,
) -> Result<(Params, i32, Option<u32>), Box<dyn std::error::Error>> {
    let mut obj_params = actor_physics::ObjParams::defaults(sstm.fall_max);
    let player_object = objects
        .iter()
        .find(|o| o.model_name == name.as_bytes())
        .ok_or("player object entry absent")?;
    let prty_index = player_object.neo_moveset as i16 as i32;
    let mut prty_offset = None;
    if prty_index != 0 {
        let prty = party_records::read_prty(bar_entry(pref, b"prty")?)?;
        let offset =
            actor_physics::prty_offset(&prty.offsets, prty_index).ok_or("PRTY record absent")?;
        let record = prty
            .records
            .iter()
            .find(|r| r.offset == offset && !r.overlaps_table)
            .ok_or("PRTY record absent or overlaps table")?;
        obj_params.apply_prty(&record.words);
        prty_offset = Some(offset);
    }
    let params = Params {
        walk_speed: obj_params.walk,
        run_speed: obj_params.run,
        jump_height: obj_params.jump,
        turn_speed: obj_params.turn,
        fall_max: obj_params.fall_max,
        land_inertia: obj_params.word10,
        land_drag: obj_params.word11,
        head_height: obj_params.head,
        hang: player::ledge_hang::Reach {
            height: obj_params.hang_height,
            margin: obj_params.hang_margin,
            above: sstm.hang_above,
            below: sstm.hang_below,
            side: sstm.hang_side,
        },
        step_height: STEP_HEIGHT,
        walk_threshold: WALK_THRESHOLD,
        radius: BODY_RADIUS,
        height: BODY_HEIGHT,
    };
    params.validate()?;
    Ok((params, prty_index, prty_offset))
}

/// The room's HUD sheets (`gaug`, the face sheets, the members' faces, the
/// iris and the field layout), its starting stats (`plrp`) and its command
/// menu, when the room configures a HUD.
fn load_hud(
    source: &ProbeSource,
    config: &Config,
    battle: &[u8],
) -> Result<Option<HudSource>, Box<dyn std::error::Error>> {
    Ok(match &config.hud {
        Some(l) => {
            let mut sheets = vec![hud::load(
                source,
                &l.index,
                l.ordinal,
                l.name_hash,
                b"gaug",
            )?];
            if let Some(f) = &config.face {
                sheets.push(hud::load(
                    source,
                    &f.index,
                    f.ordinal,
                    f.name_hash,
                    b"face",
                )?);
            }
            let menu = match &config.menu {
                Some(m) => Some((
                    hud::load(
                        source,
                        &m.command.index,
                        m.command.ordinal,
                        m.command.name_hash,
                        b"comw",
                    )?,
                    hud::load_system_font(
                        source,
                        (
                            &m.font_image.index,
                            m.font_image.ordinal,
                            m.font_image.name_hash,
                        ),
                        (
                            &m.font_info.index,
                            m.font_info.ordinal,
                            m.font_info.name_hash,
                        ),
                    )?,
                    hud::load_font(
                        source,
                        (
                            &m.font_image.index,
                            m.font_image.ordinal,
                            m.font_image.name_hash,
                        ),
                        (
                            &m.font_info.index,
                            m.font_info.ordinal,
                            m.font_info.name_hash,
                        ),
                        b"icon",
                    )?,
                    hud::load_messages(
                        source,
                        &m.messages.index,
                        m.messages.ordinal,
                        m.messages.name_hash,
                        &MENU_MESSAGES,
                    )?,
                )),
                None => None,
            };
            // The same field2d archive (<world>0field.2dd) holds 'mapj', the
            // area-change iris (FUN_140153e50 table entry 2) [exit-01 §4.2].
            let iris = match config.area {
                Some(_) => Some(hud::load(
                    source,
                    &l.index,
                    l.ordinal,
                    l.name_hash,
                    b"mapj",
                )?),
                None => None,
            };
            // The members' faces: the 'face' sequence of their own archives
            // (obj/<model>.a.<lang>), after Sora's.
            let mut friend_faces = [None; 3];
            if let Ok(library) = data::path_lookup::Library::open(source) {
                for (i, name) in party_names().into_iter().enumerate().take(3) {
                    if let Some(found) = library.find(&format!("obj/{name}.a.us"))
                        && let Ok(sheet) =
                            hud::load(source, found.index, found.ordinal, found.name_hash, b"face")
                    {
                        friend_faces[i] = Some(sheets.len());
                        sheets.push(sheet);
                    }
                }
            }
            Some(HudSource {
                field: hud::load(source, &l.index, l.ordinal, l.name_hash, b"fiel")?,
                friend_faces,
                sheets,
                iris,
                stats: hud::starting_stats(bar_entry(battle, b"plrp")?)?,
                menu,
            })
        }
        None => None,
    })
}

/// The Drive forms' texts for the menus: the forms' commands, Attack, Magic,
/// Drive and Revert, and the level-up panels' item names and lines.
fn menu_forms(
    source: &ProbeSource,
    config: &Config,
    system: &[u8],
    forms: Option<drive_room::FormSources>,
) -> Result<Option<drive_room::FormSources>, Box<dyn std::error::Error>> {
    Ok(match (forms, &config.menu) {
        (Some(mut f), Some(menu)) => {
            let mut wanted = f.named_commands();
            wanted.push((0, MENU_MESSAGES[0]));
            wanted.push((0, MENU_MESSAGES[1]));
            wanted.push((0, MENU_MESSAGES[3]));
            wanted.push((0, drive_room::REVERT_LABEL));
            let ids: Vec<u32> = wanted.iter().map(|w| w.1).collect();
            let texts = hud::load_messages_optional(
                source,
                &menu.messages.index,
                menu.messages.ordinal,
                menu.messages.name_hash,
                &ids,
            )?;
            for ((cmd, id), text) in wanted.into_iter().zip(texts) {
                let text = text.unwrap_or_default();
                match id {
                    drive_room::REVERT_LABEL => f.revert_label = text,
                    i if i == MENU_MESSAGES[3] && cmd == 0 => f.drive_label = text,
                    i if i == MENU_MESSAGES[0] && cmd == 0 => f.attack_label = text,
                    i if i == MENU_MESSAGES[1] && cmd == 0 => f.magic_label = text,
                    _ => {
                        f.names.insert(cmd, text);
                    }
                }
            }
            // The level-up panels' names (item table +8) and sys texts.
            let table = data::item_table::read(bar_entry(system, b"item")?)?;
            let mut items: Vec<u16> = drive_room::FORM_ITEMS.to_vec();
            items.extend(player::forms::GROWTH_ITEMS.iter().flatten());
            items.extend(f.fmlv.iter().map(|r| r.ability).filter(|&a| a != 0));
            // Sora's level rows and bonus levels teach abilities (types
            // 0x12..=0x14): their names are panel lines.
            items.extend(
                table
                    .iter()
                    .filter(|r| (0x12..=0x14).contains(&r.kind))
                    .map(|r| r.id),
            );
            items.sort_unstable();
            items.dedup();
            let rows: Vec<_> = items
                .iter()
                .filter_map(|id| table.iter().find(|r| r.id == *id))
                .collect();
            let mut ids: Vec<u32> = rows.iter().map(|r| r.name as u32).collect();
            ids.extend([0x43f2, 0x51f]);
            ids.extend(level_growth::STAT_MESSAGES);
            ids.extend(level_growth::BONUS_MESSAGES);
            ids.extend(level_growth::NAMES.map(|n| n.1));
            ids.push(super::summon::LEVEL_UP_LINE);
            let texts = hud::load_messages_optional(
                source,
                &menu.messages.index,
                menu.messages.ordinal,
                menu.messages.name_hash,
                &ids,
            )?;
            for (r, text) in rows.iter().zip(&texts) {
                if let Some(t) = text {
                    f.item_names.insert(r.id, t.clone());
                }
            }
            let n = rows.len();
            f.gauge_up = texts.get(n).cloned().flatten().unwrap_or_default();
            f.sora_title = texts.get(n + 1).cloned().flatten().unwrap_or_default();
            let text = |k: usize| texts.get(k).cloned().flatten().unwrap_or_default();
            for (i, t) in f.growth.stat.iter_mut().enumerate() {
                *t = text(n + 2 + i);
            }
            for (i, t) in f.growth.bonus.iter_mut().enumerate() {
                *t = text(n + 6 + i);
            }
            for (i, t) in f.growth.names.iter_mut().enumerate() {
                *t = text(n + 12 + i);
            }
            f.summon_up = text(n + 12 + level_growth::NAMES.len());
            Some(f)
        }
        (f, _) => f,
    })
}

/// What the party's load thread hands back: each member's kind with its
/// camp walk (or why it failed).
type PartyLoad = Vec<
    Result<
        (
            party_room::PartyKind,
            &'static player::party_roster::Member,
            Option<menu_friend::Walk>,
        ),
        String,
    >,
>;

/// A member's limit motions: (motion id, its motion, its weapons').
type LimitMotions = Vec<super::party_limit::LimitMotion>;

/// Starts the party's load (rooms with a fight to join) on a thread of its
/// own: Donald and Goofy with their limit motions, each on a thread with its
/// own library, and each body's camp walk (the camp shows the field's body:
/// `menu_friend`).
fn start_party_load(
    source: &Arc<ProbeSource>,
    config: &Config,
    system: &[u8],
    battle: &[u8],
    objects: &[objentry::ObjectEntry],
    member_limit_motions: &mut HashMap<u8, LimitMotions>,
) -> Option<std::thread::JoinHandle<PartyLoad>> {
    config.enemy.as_ref().map(|_| {
        let jobs: Vec<_> = party_names()
            .into_iter()
            .filter_map(|name| {
                // The personality of the object's character id
                // (FUN_1401b06e0).
                let Some(member) = objects
                    .iter()
                    .find(|o| o.model_name == name.as_bytes())
                    .and_then(|o| player::party_roster::by_character(o.character as u8))
                else {
                    eprintln!("party member {name}: no friend personality");
                    return None;
                };
                let motions = member_limit_motions
                    .remove(&member.character)
                    .unwrap_or_default();
                Some((name, member, motions))
            })
            .collect();
        let source = source.clone();
        let (system, battle, objects) = (system.to_vec(), battle.to_vec(), objects.to_vec());
        std::thread::spawn(move || {
            // The members load on their own threads, each with its own
            // library; the results keep the roster order.
            let (source, system, objects) = (&source, &system, &objects);
            let lvup = bar_entry(&battle, b"lvup").unwrap_or(&[]);
            let plrp = bar_entry(&battle, b"plrp").unwrap_or(&[]);
            std::thread::scope(|s| {
                let threads: Vec<_> = jobs
                    .into_iter()
                    .map(|(name, member, motions)| {
                        s.spawn(move || {
                            let mut library = data::path_lookup::Library::open(source)
                                .map_err(|e| format!("party member {name}: {e}"))?;
                            let kind = party_room::load(
                                source,
                                &mut library,
                                system,
                                lvup,
                                plrp,
                                objects,
                                name,
                                member,
                                motions,
                                None,
                            )
                            .map_err(|e| format!("party member {name}: {e}"))?;
                            // The camp's walk of the same body (MENU_FRIEND_n
                            // resolves to the member's object).
                            let walk = menu_friend::set_of(objects, name)
                                .ok_or_else(|| "no object".to_owned())
                                .and_then(|set| {
                                    menu_friend::walk(source, &mut library, &kind.model, &set)
                                        .map_err(|e| e.to_string())
                                })
                                .map_err(|e| eprintln!("camp walk of {name}: {e}"))
                                .ok();
                            Ok((kind, member, walk))
                        })
                    })
                    .collect();
                threads
                    .into_iter()
                    .map(|t| t.join().expect("party member thread"))
                    .collect()
            })
        })
    })
}

/// The party's load, joined: each member's kind with its sounds (its own
/// bank and the weapon's, in the room's banks) and battle voices, and each
/// party slot's camp model into `menu_friends`.
fn finish_party_load(
    source: &ProbeSource,
    party_thread: Option<std::thread::JoinHandle<PartyLoad>>,
    banks: &mut Banks,
    voice_world: &str,
    battle: &[u8],
    menu_friends: &mut Vec<Option<menu_friend::MenuFriend>>,
) -> Vec<Arc<party_room::PartyKind>> {
    match party_thread {
        Some(thread) => {
            let loaded = thread.join().expect("party thread");
            let mut kinds = Vec::new();
            if let Ok(mut library) = data::path_lookup::Library::open(source) {
                for result in loaded {
                    let (mut k, member, walk) = match result {
                        Ok(v) => v,
                        Err(e) => {
                            eprintln!("{e}");
                            continue;
                        }
                    };
                    // The weapon's own sound bank (FUN_1403dadf0's swap); one
                    // whose number is already held is not replaced.
                    if let Some(bytes) = k.weapon_bank_bytes.take()
                        && let Ok(number) = data::scd::read(&bytes).map(|b| b.number)
                    {
                        if !banks.numbers().contains(&number) {
                            let _ = banks.insert(bytes);
                        }
                        k.weapon_bank = Some(number);
                    }
                    // The body's own bank: its motions' trigger-8 sounds.
                    if let Some(bytes) = k.body_bank_bytes.take()
                        && let Ok(number) = data::scd::read(&bytes).map(|b| b.number)
                    {
                        if !banks.numbers().contains(&number) {
                            let _ = banks.insert(bytes);
                        }
                        k.body_bank = Some(number);
                    }
                    eprintln!(
                        "party member {} loaded (weapon sound bank {:?}, body sound bank {:?})",
                        k.name, k.weapon_bank, k.body_bank
                    );
                    // The member's battle voices: the same vtbl rows and
                    // `voice/us/battle/<world>0_<name>` (the exe's `%s%d_%s`,
                    // names by character id).
                    let who = member.voice;
                    k.voices = library
                        .read(&format!("voice/us/battle/{voice_world}0_{who}.win32.scd"))
                        .or_else(|_| {
                            library
                                .read(&format!("voice/us/battle/{}0_{who}.win32.scd", member.home))
                        })
                        .ok()
                        .and_then(|bytes| banks.insert(bytes).ok())
                        .and_then(|bank| {
                            drive_room::Voices::read(bar_entry(battle, b"vtbl").ok()?, bank)
                        });
                    let k = std::sync::Arc::new(k);
                    // The camp model of the first two (the field's), on the
                    // member's own body.
                    if kinds.len() < 2 {
                        menu_friends.push(walk.map(|walk| menu_friend::MenuFriend {
                            body: k.name.to_owned(),
                            model: menu_friend::Body::Field(k.clone()),
                            walk,
                        }));
                    }
                    kinds.push(k);
                }
            }
            kinds
        }
        None => Vec::new(),
    }
}

/// The ability rules the field rebuilds Sora's record from: SSTM's rates,
/// the ability items, the equipment's abilities, the gear rows and the
/// inventory.
fn ability_source(
    sstm_bytes: &[u8],
    sstm_offset: u32,
    system: &[u8],
    battle: &[u8],
) -> Result<AbilitySource, Box<dyn std::error::Error>> {
    let rates = sstm_bytes
        .get(sstm_offset as usize..)
        .and_then(abilities::Rates::read)
        .ok_or("SSTM record truncated")?;
    let item = bar_entry(system, b"item")?;
    let table = data::item_table::read(item)?;
    let stats = data::item_table::read_stats(item)?;
    // Ability items (types 0x12..0x14): bit at +4, action/growth class at +6.
    let items = table
        .iter()
        .filter(|r| (0x12..=0x14).contains(&r.kind))
        .map(|r| (r.id, (r.amount, r.weapon_stats & 0xff != 0)))
        .collect();
    // FUN_1403e3ef0 selects weapons' +6 or armor/accessories' +4.
    let equipment_abilities = table
        .iter()
        .filter_map(|r| {
            let stat = r.equipment_stats_id()?;
            stats
                .iter()
                .find(|s| s.id == stat)
                .map(|s| (r.id, s.ability))
        })
        .collect();
    Ok(AbilitySource {
        rates,
        items,
        equipment_abilities,
        rows: gear::rows(&table, &stats),
        owned: gear::owned(&table),
        inventory: {
            let mut inventory = ability_inventory::load(&table, battle)?;
            // A preview of a mod's creations (`kh2create preview`)
            // starts with their abilities turned on.
            if visual::env::is_set("KH2RW_EQUIP_CREATED") {
                let created = crate::mods::created_abilities();
                for slot in &mut inventory.slots {
                    if created.contains(&(*slot & 0x7fff)) {
                        *slot |= 0x8000;
                    }
                }
            }
            inventory
        },
    })
}

/// What the camp, journal and music decode into on their own thread.
type Background = std::thread::JoinHandle<
    Result<
        (
            Option<super::camp_load::CampSource>,
            Option<super::camp_load::JournalSource>,
            Option<[Vec<u8>; 2]>,
        ),
        String,
    >,
>;

/// The camp, journal and music decode on a thread of their own while the
/// rest loads: they need only the archives and their locators.
fn start_background(
    source: &Arc<ProbeSource>,
    battle: &[u8],
    system: &[u8],
    config: &Config,
) -> Background {
    let (source, battle, system) = (source.clone(), battle.to_vec(), system.to_vec());
    let (camp_l, journal_l) = (config.camp.clone(), config.journal.clone());
    let (menu, music_l) = (config.menu.clone(), config.music.clone());
    std::thread::spawn(move || -> Result<_, String> {
        let fail = |e: Box<dyn std::error::Error>| e.to_string();
        let camp = match (&camp_l, &menu) {
            (Some(l), Some(m)) => {
                Some(load_camp_source(&source, l, m, &battle, &system).map_err(fail)?)
            }
            _ => None,
        };
        let journal = match (&journal_l, &menu, &camp) {
            (Some(j), Some(m), Some(_)) => {
                Some(load_journal(&source, j, &m.messages, &system).map_err(fail)?)
            }
            _ => None,
        };
        let music = match &music_l {
            Some(m) => Some([
                sound::load_bank(
                    &source,
                    &m.field.index,
                    m.field.ordinal,
                    m.field.name_hash,
                    None,
                )
                .map_err(fail)?,
                sound::load_bank(
                    &source,
                    &m.battle.index,
                    m.battle.ordinal,
                    m.battle.name_hash,
                    None,
                )
                .map_err(fail)?,
            ]),
            None => None,
        };
        Ok((camp, journal, music))
    })
}

/// The room's sound banks: each configured bank (an object's that a mod
/// left out goes without), then the limit files' own (bank 400 and up).
fn room_banks(
    source: &Arc<ProbeSource>,
    config: &Config,
    limit_source: &mut party_limit::LimitSource,
) -> Result<Banks, Box<dyn std::error::Error>> {
    let mut banks = Banks::default();
    for b in &config.sounds {
        let l = &b.locator;
        let bank = sound::load_bank(
            source,
            &l.index,
            l.ordinal,
            l.name_hash,
            b.replacement.as_deref(),
        );
        // A bank an object's archive carries can be gone with a mod on: the
        // PC mod tools keep an archive's sound bank only when the mod's
        // changed file names one. `load_bank` then reads the game's own
        // archive for it; should that fail too, the object goes without
        // its sounds, as it does in the original game with such a mod.
        match (bank, &b.replacement) {
            (Ok(bank), _) => {
                banks.insert(bank)?;
            }
            (Err(error), Some(name)) => {
                eprintln!("Sound bank {name} left out: {error}");
            }
            (Err(error), None) => return Err(error),
        }
    }
    // The limit files' own banks (bank 400 and up, Mushu's voices).
    for (file, bytes) in limit_source.take_banks() {
        match banks.insert(bytes) {
            Ok(number) => eprintln!("limit {file}: sound bank {number}"),
            Err(error) => eprintln!("limit {file}: sound bank not registered: {error}"),
        }
    }
    Ok(banks)
}

/// The spells' names for the Magic submenu (cmd +8 message ids), the party
/// list's names and the item commands' names, from the menu's messages.
fn magic_names(
    source: &Arc<ProbeSource>,
    magic_src: Option<magic_room::MagicSource>,
    menu: Option<&super::camp_load::MenuSources>,
) -> Result<Option<magic_room::MagicSource>, Box<dyn std::error::Error>> {
    // The spells' names for the Magic submenu (cmd +8 message ids).
    let magic_src = match (magic_src, menu) {
        (Some(mut m), Some(menu)) => {
            let mut wanted: Vec<(u16, u32)> = m
                .records
                .iter()
                .filter_map(|r| m.commands.get(&r.command).map(|c| (r.command, c.name)))
                .collect();
            // The party list's names (message 0x851e + the character id).
            wanted.extend((0..3).map(|i| (magic_room::MEMBER_NAMES + i, 0x51f + i as u32)));
            // The item commands (execute 3) for the Items submenu, and
            // command 0's name for an empty shortcut.
            wanted.extend(
                m.commands
                    .values()
                    .filter(|c| c.execute == 3 || c.id == 0)
                    .map(|c| (c.id, c.name)),
            );
            let ids: Vec<u32> = wanted.iter().map(|w| w.1).collect();
            let texts = hud::load_messages_optional(
                source,
                &menu.messages.index,
                menu.messages.ordinal,
                menu.messages.name_hash,
                &ids,
            )?;
            for ((cmd, _), text) in wanted.into_iter().zip(texts) {
                if let Some(t) = text {
                    m.names.insert(cmd, t);
                }
            }
            Some(m)
        }
        (m, _) => m,
    };
    Ok(magic_src)
}

/// The second deck's tables (00battle sumn / limt, 03system cmd and item)
/// and its labels from the menu's messages.
fn second_deck_tables(
    source: &Arc<ProbeSource>,
    menu: Option<&super::camp_load::MenuSources>,
    battle: &[u8],
    system: &[u8],
) -> Result<Option<second_deck::SecondDeck>, Box<dyn std::error::Error>> {
    // The second deck's tables (00battle sumn / limt, 03system cmd and
    // item) and its labels.
    let second_deck = match menu {
        Some(menu) => match second_deck::load(battle, system) {
            Ok(mut d) => {
                let wanted = d.wanted_names();
                let ids: Vec<u32> = wanted.iter().map(|w| w.1).collect();
                let texts = hud::load_messages_optional(
                    source,
                    &menu.messages.index,
                    menu.messages.ordinal,
                    menu.messages.name_hash,
                    &ids,
                )?;
                for ((cmd, _), text) in wanted.into_iter().zip(texts) {
                    if let Some(t) = text {
                        d.names.insert(cmd, t);
                    }
                }
                Some(d)
            }
            Err(e) => {
                eprintln!("second command deck tables: {e}");
                None
            }
        },
        None => None,
    };
    Ok(second_deck)
}

/// The talk window for the area's townspeople: the window sheet and font,
/// the world's text colour and palette (03system ftst) and the talk label.
fn area_talk(
    source: &Arc<ProbeSource>,
    area_load: &Option<(AreaSource, LoadedArea)>,
    config: &Config,
) -> Result<Option<AreaTalk>, Box<dyn std::error::Error>> {
    let area_talk = match (&area_load, &config.menu) {
        (Some((src, area)), Some(menu)) => {
            let loc = |name: &str| src.locate(name).ok_or(format!("{name} is not installed"));
            let (fi, fm) = (loc("msg/us/fontinfo.bar")?, loc("msg/us/fontimage.bar")?);
            // (A made world's message file holds its people's words and no
            // window art, unless a mod brings a whole file: the window is
            // then the one of the world its recipe names for it.)
            let code = data::worlds::code_or_zz(area.world);
            let sheet_of = |code: &str| {
                let wm = loc(&format!("msg/us/{code}.bar"))?;
                hud::load_window_sheet(
                    source,
                    (fi.0.as_str(), fi.1, fi.2),
                    (wm.0.as_str(), wm.1, wm.2),
                )
            };
            let sheet = match sheet_of(code) {
                Ok(sheet) => sheet,
                Err(e) => {
                    let of = data::worlds::asset(area.world, data::worlds::Asset::Window);
                    if of == area.world {
                        return Err(e);
                    }
                    sheet_of(data::worlds::code_or_zz(of))?
                }
            };
            // (A made world's own picture of the window: the window it
            // borrows, painted anew.)
            let mut sheet = sheet;
            if let Some(picture) = data::worlds::made(area.world).and_then(|m| m.own.window) {
                sheet.repaint(&picture);
            }
            let mut font = hud::load_font(
                source,
                (fm.0.as_str(), fm.1, fm.2),
                (fi.0.as_str(), fi.1, fi.2),
                b"evt\0",
            )?;
            // The talk window draws the event font with program 5.
            visual::dialogue::event_font_rgba(&mut font.rgba);
            let system = read_archive(source, &config.system)?;
            let colour = hud::ftst_colour(
                &system,
                visual::dialogue::WINDOW_COLOUR_ID,
                area.world as usize,
            )?;
            let palette = hud::ftst_palette(&system, area.world as usize)?;
            let label = hud::load_messages(
                source,
                &menu.messages.index,
                menu.messages.ordinal,
                menu.messages.name_hash,
                &[TALK_LABEL],
            )?
            .remove(0);
            Some(AreaTalk {
                sheet,
                font,
                colour,
                palette,
                label,
            })
        }
        _ => None,
    };
    Ok(area_talk)
}

/// The game-over sequence (obj/GAMEOVER.mset, pause.2ld, the death event),
/// on Sora's weapon joint.
fn game_over_source(
    source: &Arc<ProbeSource>,
    objects: &[objentry::ObjectEntry],
) -> Option<game_over::Source> {
    {
        let joint = objects
            .iter()
            .find(|o| o.model_name == b"P_EX100")
            .map_or(1, |o| o.weapon_joint);
        match data::path_lookup::Library::open(source)
            .map_err(|e| e.to_string())
            .and_then(|mut library| {
                game_over::Source::load(source, &mut library, joint).map_err(|e| e.to_string())
            }) {
            Ok(g) => Some(g),
            Err(e) => {
                eprintln!("Game over assets unavailable: {e}");
                None
            }
        }
    }
}

/// Sora's model and the room weapon's, each the first model of its archive
/// (two mods adding a model each to one archive leave two, and the game
/// takes the first of a kind), their parts merged by texture.
fn actor_and_weapon(
    source: &Arc<ProbeSource>,
    base: &Path,
    config: &Config,
) -> Result<
    (
        model_inspection::InspectionModel,
        model_inspection::InspectionModel,
    ),
    Box<dyn std::error::Error>,
> {
    let mut actors =
        model_inspection::read_selected_models(source, &base.join(&config.actor_selection))?;
    // (An archive with several models gives its first: two mods adding a
    // model each to one archive leave two, and the game takes the first
    // of a kind in an archive.)
    if actors.is_empty() {
        return Err("the character's archive holds no model".into());
    }
    let mut actor = actors.remove(0);
    actor.merge_parts_by_texture();
    let mut weapons =
        model_inspection::read_selected_models(source, &base.join(&config.weapon_selection))?;
    if weapons.is_empty() {
        return Err("the weapon's archive holds no model".into());
    }
    let mut weapon = weapons.remove(0);
    weapon.merge_parts_by_texture();
    Ok((actor, weapon))
}

pub fn load(
    source: &Arc<ProbeSource>,
    config_path: &Path,
    basic_fk: bool,
    start: Option<&save::data::SaveData>,
) -> Result<Loaded, Box<dyn std::error::Error>> {
    let mut timer = LoadTimer::new();
    let mut config: Config = serde_json::from_slice(&read_limited(config_path)?)?;
    // A loaded save opens its own place (FUN_1403a05f0), with the room's
    // sources: the configured start and story give way, not a jump's
    // program overrides or its arrival.
    if let Some(image) = start {
        let (world, area, entrance) = (
            image.u8_at(save::slots::field::WORLD),
            image.u8_at(save::slots::field::AREA),
            image.u8_at(save::slots::field::ENTRANCE),
        );
        // A made world that is not there (its mod is off): the room of
        // the game its way back leads to.
        let (world, area, entrance) = match data::worlds::made(world) {
            Some(made)
                // (The room's map file itself, which only a mod brings: a
                // recipe's changes to it alone make no room. Asked of the
                // mods' files: the packages are not open yet.)
                if data::mod_files::original(
                    &data::path_lookup::md5(format!("map/{}{area:02}.map", made.code).as_bytes()),
                    data::original_payload::MAX_MOD_BYTES,
                )
                .is_none() =>
            {
                eprintln!(
                    "The save stands in {}, which is not there now: opening it at the world's way back.",
                    made.name
                );
                made.back.unwrap_or_else(crate::save_files::safe_place)
            }
            // A number past the game's worlds that no mod of this run has.
            None if !data::worlds::of_game(world) => {
                eprintln!("The save stands in a world that is not there now: opening it in Twilight Town.");
                crate::save_files::safe_place()
            }
            _ => (world, area, entrance),
        };
        let code = ::area::progress::world_code(world)
            .filter(|_| world != 0 && world != ::area::world_state::WORLD_MAP)
            .ok_or("this save's place is not a field area")?;
        config.arena = None;
        config.room_selection = None;
        config.spawn = None;
        config.spawn_yaw = None;
        config.npc = None;
        let jump = config.area.take();
        config.area = Some(AreaConfig {
            world: (*code).to_owned(),
            area,
            entrance,
            story: Vec::new(),
            // The config's tour choice holds for the loaded place too (T627:
            // without it an unattended run walked the loaded Sora to the
            // nearest exit, which read as an arrival walk).
            stay: jump.as_ref().is_some_and(|j| j.stay),
            // FUN_140152be0: a jump's own programs win; otherwise the
            // save's program table for the place (New Game writes 52 for
            // tt01, DAT_14074d238). An empty entry keeps the area's own.
            programs: jump.as_ref().map_or_else(
                || {
                    // (The table holds the game's worlds: a made world's
                    // room keeps its own.)
                    if !data::worlds::of_game(world) {
                        return [-1; 3];
                    }
                    let at =
                        save::state::PROGRAMS + (usize::from(world) * 0x40 + usize::from(area)) * 6;
                    [0, 1, 2].map(|k| match image.u16_at(at + 2 * k) as i16 {
                        v if v > 0 => v,
                        _ => -1,
                    })
                },
                |j| j.programs,
            ),
            arrival: jump.as_ref().map_or(1, |j| j.arrival),
        });
    }
    if config.schema_version != 1 || config.source_content_identity != source.content_identity() {
        return Err("test room configuration identity/schema invalid".into());
    }
    let base = config_path.parent().ok_or("configuration directory")?;
    // The session check (executable and indexes rehashed, every package
    // byte read verified by chunk) admits this session.
    source.verify_session()?;
    timer.mark("source check");
    let (actor, weapon) = actor_and_weapon(source, base, &config)?;
    timer.mark("models");
    let objects = objentry::read(&read_archive(source, &config.objentry)?)?;
    visual::actor_shadow::register_objects(&objects);
    // Sora's weight (FUN_1403b5e00: his own objentry's +0x50, P_EX100's
    // 100), which vacuums scale with and bodies push by. Entry 0x236 is
    // only the scripts' alias for the player (FUN_1403b4110); its weight
    // field is 0.
    let sora_weight = objects
        .iter()
        .find(|o| o.model_name == config.player_object_name.as_bytes())
        .map_or(100., |o| o.weight());
    let object = objects
        .iter()
        .find(|o| o.model_name == config.object_model_name.as_bytes())
        .ok_or("weapon object entry absent")?;
    let objentry_joint = object.weapon_joint as usize;
    let object_candidates: Vec<_> = objects
        .iter()
        .filter(|o| o.model_name.starts_with(b"P_EX100") || o.model_name.starts_with(b"W_EX010"))
        .map(|o| serde_json::json!({"id":o.object_id,"type":o.object_type,"joint":o.weapon_joint,
            "model":String::from_utf8_lossy(&o.model_name),"motion":String::from_utf8_lossy(&o.animation_name)}))
        .collect();
    // PRTY walk/run/jump/turn and SSTM fall max (public labels).
    let system = read_archive(source, &config.system)?;
    let weapon_joint = match config.sklt_character_id {
        Some(id) => {
            let entries = sklt::read(bar_entry(&system, b"sklt")?)?;
            let entry = entries
                .iter()
                .find(|e| e.character_id == id)
                .ok_or("SKLT entry for the character absent")?;
            usize::try_from(entry.primary_bone).map_err(|_| "SKLT primary bone negative")?
        }
        None => objentry_joint,
    };
    if weapon_joint >= actor.skinning.bones.len() {
        return Err("weapon joint outside the actor skeleton".into());
    }
    let mut area_load: Option<(AreaSource, LoadedArea)> = None;
    // An area decodes on a worker thread while Sora's kit loads below, and
    // its world's footstep banks on another.
    let mut area_job = None;
    let mut footsteps_job = None;
    let (room, arena_mesh) = match (&config.arena, &config.room_selection) {
        (Some(a), _) => {
            let a = a.expanded()?;
            let (room, mesh) = visual::room::arena(a.half_size, a.wall_height, a.tile);
            (Some(room), Some(mesh))
        }
        (None, Some(path)) => (Some(load_rooms(source, &base.join(path))?), None),
        (None, None) => match &config.area {
            Some(a) => {
                let world = ::area::progress::world_index(&a.world).ok_or("unknown world code")?;
                let story: Vec<(u32, u32)> = a.story.iter().map(|r| (r[0], r[1])).collect();
                footsteps_job = Some({
                    let source = Arc::clone(source);
                    std::thread::spawn(move || read_footsteps(&source, world))
                });
                let source = Arc::clone(source);
                let (number, entrance, programs) = (a.area, a.entrance, a.programs);
                let image = start.cloned();
                area_job = Some(std::thread::Builder::new().name("area load".into()).spawn(
                    move || {
                        let mut src =
                            AreaSource::open(source, &story).map_err(|e| e.to_string())?;
                        if let Some(image) = &image {
                            game_save::apply_progress(src.progress_mut(), image);
                            // New Game's blank image: the story state the
                            // game has before tt01 (START_1 and its INIT
                            // flags, `area::story_chain::START_FLAG`).
                            if game_save::is_new_game_image(image) {
                                ::area::story_chain::new_game_flags(src.progress_mut());
                            }
                        }
                        let (room, loaded) = src
                            .load(world, number, entrance, programs)
                            .map_err(|e| e.to_string())?;
                        Ok::<_, String>((room, src, loaded))
                    },
                )?);
                (None, None)
            }
            None => {
                return Err("configuration needs a room selection, an area or an arena".into());
            }
        },
    };

    // Movement block (obj+0x128): FUN_14040a440 defaults with SSTM
    // FallMax, then FUN_14040a480 copies the PRTY record named by the
    // player's objentry +0x4e (FUN_1403e9590 lookup) when it is nonzero.
    let pref = bar_entry(&system, b"pref")?;
    let sstm_bytes = bar_entry(pref, b"sstm")?;
    let sstm_offset = u32::from_le_bytes(sstm_bytes.get(4..8).ok_or("SSTM pointer")?.try_into()?);
    let sstm = sstm_bytes
        .get(sstm_offset as usize..)
        .and_then(actor_physics::Sstm::read)
        .ok_or("SSTM record truncated")?;
    timer.mark("objects and room start");
    // The HUD's faces and the party below go by the place's party, which the
    // area's programs and the story settle.
    *FIELD_PARTY.lock().unwrap_or_else(|e| e.into_inner()) = None;
    let early_area = match area_job.take() {
        Some(job) => {
            let loaded = job.join().map_err(|_| "area load thread panicked")??;
            let members = &loaded.2.members;
            // With a code mod managing the party (`party_manage`) all of
            // the place's members load, up to three, Donald's and Goofy's
            // types first so their gauges keep their slots.
            let full = crate::mods::code::party_managed();
            let mut objects = members.friends.clone();
            if full {
                objects.sort_by_key(|&o| {
                    members
                        .objects
                        .iter()
                        .position(|&t| t == o)
                        .unwrap_or(usize::MAX)
                });
            }
            let friends = objects
                .iter()
                .filter_map(|&o| loaded.1.model_name(u32::from(o)))
                .map(|n| &*Box::leak(n.into_boxed_str()))
                .take(if full { 3 } else { 2 })
                .collect();
            *FIELD_PARTY.lock().unwrap_or_else(|e| e.into_inner()) = Some(friends);
            Some(loaded)
        }
        None => None,
    };
    let battle = read_archive(source, &config.battle)?;
    // The effect containers and the enemies' sound banks likewise.
    // The party limits' files (rooms with a fight), likewise: Sora's kit
    // waits for their motions.
    let limits_job = config.enemy.is_some().then(|| {
        let (source, battle) = (source.clone(), battle.clone());
        // The room's world (Timeless River has limit files of its own; a
        // guest's limit loads in its home world) and Sora's object.
        let code = config.area.as_ref().map(|a| a.world.clone());
        let world = code.as_ref().and_then(|c| {
            ::area::progress::WORLDS
                .iter()
                .position(|w| w == c)
                .and_then(|w| u8::try_from(w).ok())
        });
        let player = config.player_object_name.clone();
        std::thread::spawn(move || {
            let mut library = data::path_lookup::Library::open(&source).ok()?;
            Some(party_limit::load(
                &source,
                &mut library,
                &battle,
                "us",
                world,
                code.as_deref().unwrap_or(""),
                &player,
            ))
        })
    });
    let effects_job = config.effects.clone().map(|e| {
        let (source, player) = (source.clone(), config.player_object_name.clone());
        std::thread::spawn(move || read_effect_sources(&source, &e, &player))
    });
    // The camp, journal and music decode on a thread of their own while the
    // rest loads: they need only the archives and their locators.
    let background = start_background(source, &battle, &system, &config);
    let ability_source = ability_source(sstm_bytes, sstm_offset, &system, &battle)?;
    let (params, prty_index, prty_offset) =
        player_params(&objects, &config.player_object_name, pref, &sstm)?;
    // The growth abilities' rows (pref `fmab`, FUN_1403e92d0).
    let fmab = bar_entry(pref, b"fmab")
        .ok()
        .and_then(player::growth::Fmab::read)
        .unwrap_or_default();

    // PTYA attack entries chosen by ID for the grounded and aerial combos.
    timer.mark("battle and abilities");
    let hud = load_hud(source, &config, &battle)?;
    timer.mark("HUD");
    let ptya_bytes = bar_entry(&battle, b"ptya")?;
    // The six spells' tables and cast motions (magc, pref/magi, cmd).
    let mut magic_src = magic_room::load(&battle, pref, &system, 70.)
        .map_err(|e| format!("magic tables: {e}"))
        .ok();
    if let Some(m) = magic_src.as_mut() {
        magic_room::load_effects(source, m);
    }
    let spell_ids = magic_src
        .as_ref()
        .map(|m| magic_room::motion_ids(&m.records))
        .unwrap_or_default();
    let selection = motion::MotionSetSelection {
        index: config.motion_set.index.clone(),
        ordinal: config.motion_set.ordinal,
        name_hash: config.motion_set.name_hash,
        battle: config.battle_mode,
        has_weapon: config.has_weapon,
    };
    let weapon_set = config
        .weapon_motion_set
        .as_ref()
        .map(|set| motion::MotionSetSelection {
            index: set.index.clone(),
            ordinal: set.ordinal,
            name_hash: set.name_hash,
            battle: config.battle_mode,
            has_weapon: config.has_weapon,
        });
    // Sora's HIT spheres (object collision type 2), for enemy attacks.
    let collision_archive = match &config.enemy {
        Some(e) => Some(read_archive(source, &e.actor_model)?),
        None => None,
    };
    // Sora's object effects (obj/P_EX100.a.us), 00effect's and the
    // resident common effect textures.
    timer.mark("magic");
    let (
        base_pax,
        texcommon,
        prize_pax,
        prize_tt_pax,
        prize_po_pax,
        prize_colosseum_pax,
        prize_tr_pax,
        prize_mushroom_pax,
        prize_he_pax,
        prize_mu_pax,
    ) = match data::path_lookup::Library::open(source) {
        Ok(mut library) => (
            drive_room::object_pax(&mut library, &config.player_object_name),
            object_effect::read_dpd_file(&mut library, "effect/texcommon.dpd").ok(),
            drive_room::file_pax(&mut library, "obj/PRIZE.mdlx"),
            drive_room::file_pax(&mut library, "obj/PRIZE_TT.mdlx"),
            drive_room::file_pax(&mut library, "obj/PRIZE_PO.mdlx"),
            drive_room::file_pax(&mut library, "obj/PRIZE_COLOSSEUM.mdlx"),
            drive_room::file_pax(&mut library, "obj/PRIZE_TR.mdlx"),
            drive_room::file_pax(&mut library, "obj/PRIZE_M_EX350_03.mdlx"),
            drive_room::file_pax(&mut library, "obj/PRIZE_HE.mdlx"),
            drive_room::file_pax(&mut library, "obj/PRIZE_MU.mdlx"),
        ),
        Err(_) => (None, None, None, None, None, None, None, None, None, None),
    };
    let system_pax = config
        .effects
        .as_ref()
        .and_then(|e| e.system.as_ref())
        .and_then(|l| visual::effects::load_pax(source, &l.index, l.ordinal, l.name_hash).ok());
    // The party limits' files: Sora's motions join his kit, the friends'
    // their motion tables.
    timer.mark("effects");
    let mut limit_source = limits_job
        .and_then(|job| job.join().expect("party limits thread"))
        .unwrap_or_default();
    timer.mark("limits");
    // The friends' limit motions, for their motion tables. The party (rooms
    // with a fight to join) loads on a thread of its own while Sora's kit
    // and the rest decode.
    let mut member_limit_motions: HashMap<u8, Vec<_>> = limit_source
        .friends()
        .into_iter()
        .map(|c| (c, limit_source.motions(c)))
        .collect();
    let party_thread = start_party_load(
        source,
        &config,
        &system,
        &battle,
        &objects,
        &mut member_limit_motions,
    );
    // A fight's objects name the motions Sora is captured into, so the area's
    // spawns come before his kit.
    let base_external = {
        let mut m: Vec<_> = limit_source
            .motions(1)
            .into_iter()
            .map(|(clip, body, weapon, _)| (clip, body, weapon))
            .collect();
        m.extend(summon::capture_motions(source, &battle));
        m.extend(boss::capture_motions(
            source,
            early_area.iter().flat_map(|(_, _, a)| {
                let standing = a.spawns.iter().map(|s| s.entity.object);
                let groups = a.state.objects.iter();
                standing.chain(groups.flat_map(|o| o.point.entities.iter().map(|e| e.object)))
            }),
        ));
        m
    };
    let mut kit = character_kit::load_kit(
        source,
        character_kit::KitInputs {
            form: 0,
            actor,
            weapon,
            weapon2: None,
            blades: Default::default(),
            blade_reach: [character_kit::KINGDOM_KEY_REACH; 2],
            weapon_pax: None,
            weapon2_pax: None,
            weapon_name: config.object_model_name.clone(),
            weapon_bank: None,
            weapon2_bank: None,
            weapon_joint,
            second_joint: None,
            motion_set: selection.clone(),
            fallback: None,
            lenient: false,
            shared_bones: usize::MAX,
            weapon_motion_set: weapon_set.clone(),
            second_weapon_motion_set: None,
            ptya: ptya_bytes,
            ptya_pointer: config.ptya_pointer,
            spell_ids: spell_ids.clone(),
            hurt: config.enemy.is_some(),
            collision_archive,
            basic_fk,
            params,
            pax: base_pax,
            scripted: vec![
                player::WALL_RECOIL_AIR,
                summon::CALL_MOTION,
                party_change::CALL_MOTION,
                summon::APPEAR_MOTION,
                player::ledge_hang::HANG_MOTION,
                player::ledge_hang::CLIMB_MOTION,
            ],
            external: base_external.clone(),
        },
    )?;
    // FUN_1403b58c0's HEAD entry in a room with no enemy, whose kit reads no
    // collision list: from Sora's own model.
    if kit.head_shape.is_none() && config.enemy.is_none() {
        kit.head_shape = data::path_lookup::Library::open(source)
            .ok()
            .and_then(|mut l| {
                l.read(&format!("obj/{}.mdlx", config.player_object_name))
                    .ok()
            })
            .and_then(|bytes| character_kit::head_shape(&bytes));
    }
    timer.mark("Sora's kit");
    let sora_body = kit.body.clone();
    let (sora_target_radius, sora_target_lift) = (kit.target_radius, kit.target_lift);
    let (sora_body_lift, sora_heal_lift) = (kit.body_lift, kit.heal_lift);
    let forms = drive_room::FormSources::new(
        &system,
        &battle,
        &objects,
        weapon_joint,
        &config.player_object_name,
        selection,
        spell_ids,
        config.enemy.is_some(),
        basic_fk,
        sstm,
    )
    .inspect_err(|e| eprintln!("Drive forms unavailable: {e}"))
    .ok()
    .map(|mut f| {
        f.base_external = base_external.into();
        // A body worn in base Sora's place takes its own limits' motions.
        f.worn_limits = limit_source
            .keys
            .get(&1)
            .into_iter()
            .flatten()
            .map(|&k| (k, limit_source.worn_motions(k)))
            .filter(|(_, m)| !m.is_empty())
            .collect();
        f.system_pax = system_pax.map(Arc::new);
        f.texcommon = texcommon;
        f.prize_pax = prize_pax.map(Arc::new);
        f.prize_tt_pax = prize_tt_pax.map(Arc::new);
        f.prize_po_pax = prize_po_pax.map(Arc::new);
        f.prize_colosseum_pax = prize_colosseum_pax.map(Arc::new);
        f.prize_tr_pax = prize_tr_pax.map(Arc::new);
        f.prize_mushroom_pax = prize_mushroom_pax.map(Arc::new);
        f.prize_he_pax = prize_he_pax.map(Arc::new);
        f.prize_mu_pax = prize_mu_pax.map(Arc::new);
        if let Ok(library) = data::path_lookup::Library::open(source) {
            f.outfits = outfit::catalog(&objects, |path| library.find(path).is_some());
        }
        f
    });
    // The forms' and Revert's names for the command menu.
    let reaction_commands = config.menu.as_ref().and_then(|menu| {
        reaction_command::load(&system, |ids| {
            hud::load_messages_optional(
                source,
                &menu.messages.index,
                menu.messages.ordinal,
                menu.messages.name_hash,
                ids,
            )
            .map_err(|e| e.to_string())
        })
        .inspect_err(|e| eprintln!("Reaction commands unavailable: {e}"))
        .ok()
    });
    let forms = menu_forms(source, &config, &system, forms)?;
    // The enemy's character id (objentry +0x4c) by its model's name hash:
    // Wisdom and Final Form EXP count defeated Heartless / Nobodies.
    timer.mark("forms and party");
    let enemy_object = config.enemy.as_ref().and_then(|e| {
        objects.iter().find(|o| {
            let name = format!("obj/{}.mdlx", String::from_utf8_lossy(&o.model_name));
            data::path_lookup::md5(name.as_bytes()) == e.model.name_hash
        })
    });
    let enemy_character = enemy_object.map_or(0, |o| o.character);
    let enemy_weight = enemy_object.map_or(100., |o| o.weight());

    let room = match (room, early_area, area_job) {
        (Some(room), ..) => room,
        (None, Some((room, src, loaded)), _) => {
            area_load = Some((src, loaded));
            room
        }
        (None, None, Some(job)) => {
            let (room, src, loaded) = job.join().map_err(|_| "area load thread panicked")??;
            area_load = Some((src, loaded));
            room
        }
        (None, None, None) => return Err("no room loaded".into()),
    };
    // Floors must carry partyStand and walls partyCollide (public labels).
    let triangles = TriangleWorld::new(
        room.collision_triangles
            .iter()
            .filter(|t| t.surface_flags & (PARTY_STAND | PARTY_COLLIDE) != 0)
            .map(|t| {
                (
                    t.corners.map(|v| v.to_array()),
                    t.surface_flags & PARTY_STAND != 0,
                    t.surface_flags & PARTY_COLLIDE != 0,
                )
            }),
        FLOOR_MIN_NORMAL_Y,
    );
    let (floors, walls) = triangles.counts();
    let world = match &mut area_load {
        Some((_, a)) => RoomWorld::Map(MapWorld::new(a.take_collision())),
        None => RoomWorld::Triangles(triangles),
    };
    let mut flag_counts: HashMap<u32, usize> = HashMap::new();
    for t in &room.collision_triangles {
        *flag_counts.entry(t.surface_flags).or_default() += 1;
    }
    let flag_counts: HashMap<String, usize> = flag_counts
        .into_iter()
        .map(|(f, n)| (format!("{f:#x}"), n))
        .collect();
    let low = room
        .frame_points
        .iter()
        .fold(Vec3::splat(f32::MAX), |a, &b| a.min(b));
    let high = room
        .frame_points
        .iter()
        .fold(Vec3::splat(f32::MIN), |a, &b| a.max(b));
    let levels = floor_levels(&room.collision_triangles);
    let weapon_points: Vec<Vec3> = kit.weapon.poses[0]
        .position_bits
        .iter()
        .map(|p| Vec3::from_array(p.map(f32::from_bits)))
        .collect();
    let weapon_bounds = [
        weapon_points
            .iter()
            .fold(Vec3::splat(f32::MAX), |a, &b| a.min(b))
            .to_array(),
        weapon_points
            .iter()
            .fold(Vec3::splat(f32::MIN), |a, &b| a.max(b))
            .to_array(),
    ];
    let idle_clip = kit
        .actions
        .iter()
        .find(|(a, _)| *a == (Action::Idle, true))
        .map_or(0, |a| a.1);
    let idle_hand = kit.clip_poses[idle_clip].weapon[0].to_cols_array();
    let weapon_root = kit.weapon.poses[0].matrix_bits[0].map(f32::from_bits);
    let [sx, sy, sz] = match (config.spawn, &area_load) {
        (placed, Some((_, a))) => placed.unwrap_or(a.player.0.to_array()),
        (Some(spawn), None) => spawn,
        // Default: the walkable level with the most floor area.
        (None, None) => levels.first().map(|l| l.1).ok_or("no walkable floor")?,
    };
    // An area places Sora at the entrance's authored point without a
    // ground snap (FUN_1403b3200); the first physics frames settle him.
    let (spawn, yaw) = match &area_load {
        Some((_, a)) => (
            config.spawn.map_or(a.player.0, Vec3::from_array),
            config.spawn_yaw.unwrap_or(a.player.1),
        ),
        None => {
            let ground_height = world
                .floor(sx, sz, sy)
                .ok_or("no walkable collision floor below the spawn point")?;
            (Vec3::new(sx, ground_height, sz), 0.)
        }
    };
    let summary = serde_json::json!({"event":"admission","source_qualification":"quarantined_unqualified",
        "params":{"walk_speed":params.walk_speed,"run_speed":params.run_speed,"jump_height":params.jump_height,
            "turn_speed":params.turn_speed,"fall_max":params.fall_max,"gravity":actor_physics::G,"run_magnitude":WALK_THRESHOLD,
            "prty_index":prty_index,"prty_offset":prty_offset,"land_inertia":params.land_inertia,"land_drag":params.land_drag,"sstm":format!("{sstm:?}")},
        "test_room_choices":{"step_height":STEP_HEIGHT,
            "body_radius":BODY_RADIUS,"body_height":BODY_HEIGHT,"floor_min_normal_y":FLOOR_MIN_NORMAL_Y,
            "blend_ticks":"per action (player::blend_for, PTYA +0x38 after attacks)","clock":"fixed 60 Hz, one motion tick per update"},
        "ptya":{"records":kit.set.iter().map(|e| serde_json::json!({"id":e.id,"kind":e.kind,"alternate":e.sub,"combo_offset":e.combo_offset,"flag":e.flag,"motion_id":e.motion_id,"ability":e.ability,"floats":e.float_bits.map(f32::from_bits)})).collect::<Vec<_>>(),
            "legacy_combo_ids":[&config.ground_combo_ids,&config.air_combo_ids]},
        "motions":kit.summary["motions"],"collision":{"floors":floors,"walls":walls,"surface_flags":flag_counts,"bounds":[low.to_array(),high.to_array()],
            "largest_levels":levels.iter().take(8).map(|(area,p)| serde_json::json!({"area":area,"point":p})).collect::<Vec<_>>()},
        "spawn":spawn.to_array(),"pose_evaluator":if basic_fk {"basic public FK (T053)"} else {"motion_eval IK/constraints (T057)"},
        "evaluation_totals":kit.summary["evaluation_totals"],"weapon_joint":weapon_joint,"objentry_joint":objentry_joint,"weapon_bounds":weapon_bounds,"idle_hand_matrix":idle_hand,"weapon_root_matrix":weapon_root,"weapon_bones":kit.weapon.skinning.bones.len(),"object_candidates":object_candidates,
        "object_count":objects.len(),
        "missing":["scale channels","up-vector/path/camera constraint types","limiter damping","root rotation","weapon constraint motion","hit detection","enemies","measured installed timing"],
        "inferred_rules":["direction constraints aim local +X","two-joint IK bends the middle joint about local Z","expression list/condition semantics","Hermite tangents scaled by key span"],
        "gameplay_verified":false});
    timer.mark("room join and collision");
    let mut banks = room_banks(source, &config, &mut limit_source)?;
    // Sora's battle voices: `voice/us/battle/<world>0_sora.win32.scd` (the
    // arena counts as Twilight Town [I]) and 00battle `vtbl`.
    // (A made world has the voices of the world its recipe names for them.)
    let voice_world = config.area.as_ref().map_or("tt".to_owned(), |a| {
        match ::area::progress::world_index(&a.world) {
            Some(w) => {
                data::worlds::code_or_zz(data::worlds::asset(w, data::worlds::Asset::Voices))
                    .to_owned()
            }
            None => a.world.clone(),
        }
    });
    timer.mark("sound banks");
    let voices = data::path_lookup::Library::open(source)
        .ok()
        .and_then(|mut library| {
            library
                .read(&format!("voice/us/battle/{voice_world}0_sora.win32.scd"))
                .ok()
        })
        .and_then(|bytes| banks.insert(bytes).ok())
        .and_then(|bank| drive_room::Voices::read(bar_entry(&battle, b"vtbl").ok()?, bank));
    // The second resident bank, `se/se999` (bank 999, loaded at boot with
    // se000; fieldsfx-01): the growth motions' sounds (Aerial Dodge's
    // 999019), the spells' and Drive forms' effect sounds.
    match data::path_lookup::Library::open(source)
        .map_err(|e| e.to_string())
        .and_then(|mut library| {
            library
                .read("se/se999.win32.scd")
                .map_err(|e| e.to_string())
        })
        .and_then(|bytes| banks.insert(bytes).map_err(|e| e.to_string()))
    {
        Ok(number) if number != 999 => eprintln!("se/se999 registered as bank {number}"),
        Ok(_) => {}
        Err(error) => eprintln!("se/se999 not registered: {error}"),
    }
    // Footsteps: the world's step banks, read on their own thread since
    // the start (`read_footsteps`), registered here.
    let step_info = footsteps_job
        .and_then(|job| job.join().ok().flatten())
        .filter(|_| area_load.is_some())
        .map(|(world, info, read)| {
            for (bank, bytes) in read {
                match bytes {
                    Ok(bank_bytes) => {
                        if let Err(error) = banks.insert(bank_bytes) {
                            eprintln!("Sound bank {bank} not registered: {error}");
                        }
                    }
                    Err(error) => eprintln!("Sound bank {bank} not read: {error}"),
                }
            }
            (world, info)
        });
    // The area's ambient bed plays in the room's first tick.
    if let Some(bed) = area_load
        .as_ref()
        .and_then(|(_, a)| super::room_sound::room_ambient(&step_info, a.world, a.area))
    {
        banks.decode_ahead(bed);
    }
    timer.mark("voices and footsteps");
    let npc = match &config.npc {
        Some(n) => Some(load_npc(source, base, &config, n)?),
        None => None,
    };
    timer.mark("NPC");
    // Read on their own thread since the start (`read_effect_sources`);
    // the enemies' banks register here, in the order they did before.
    let effects = match effects_job {
        Some(job) => {
            let (mut sources, enemy_bank_bytes) = job.join().expect("effect sources thread")?;
            for (key, bank, voice) in enemy_bank_bytes {
                if let Some(bytes) = bank
                    && let Ok(number) = banks.insert(bytes)
                {
                    if key == PLAYER_OBJECT {
                        eprintln!("Sora's object sound bank: {number}");
                    }
                    sources.enemy_banks.insert(key, number);
                }
                if let Some(bytes) = voice
                    && let Ok(number) = banks.insert(bytes)
                {
                    sources.enemy_voices.insert(key, number);
                }
            }
            Some(sources)
        }
        None => None,
    };
    timer.mark("effect sources");
    let (camp, journal, music) = background.join().expect("camp and music thread")?;
    timer.mark("camp, journal and music (on their own thread)");
    let magic_src = magic_src.map(|mut m| {
        m.target_lift = sora_target_lift;
        m.body_lift = sora_body_lift;
        m.heal_lift = sora_heal_lift;
        m
    });
    let magic_src = magic_names(source, magic_src, config.menu.as_ref())?;
    let second_deck = second_deck_tables(source, config.menu.as_ref(), &battle, &system)?;
    // The summons: the `sumn` rows and the SSTM record (03system pref).
    let summons = second_deck.as_ref().and_then(|d| {
        let pref = bar_entry(&system, b"pref").ok()?;
        let sstm = bar_entry(pref, b"sstm").ok()?;
        let at = u32::from_le_bytes(sstm.get(4..8)?.try_into().ok()?) as usize;
        summon::Source::new(d.summons.clone(), sstm.get(at..)?)
    });
    timer.mark("menu names and second deck");
    let enemy = match &config.enemy {
        Some(e) => Some(load_enemy(
            source,
            base,
            e,
            &battle,
            &kit.clip_poses,
            sora_body,
            sora_target_radius,
        )?),
        None => None,
    };
    timer.mark("enemy");
    let area_talk = area_talk(source, &area_load, &config)?;
    timer.mark("area talk");
    let keyblades = bar_entry(&system, b"went")
        .and_then(|went| {
            crate::keyblade_model::Keyblades::read(
                went,
                bar_entry(&system, b"item")?,
                &objects,
                &config.player_object_name,
            )
        })
        .unwrap_or_else(|e| {
            eprintln!("Keyblade models not read: {e}");
            Default::default()
        });
    eprintln!(
        "Equipped Keyblade {KINGDOM_KEY:#x} model: {:?} (room weapon {}), motions {:?}",
        keyblades.model(KINGDOM_KEY),
        config.object_model_name,
        keyblades
            .model(KINGDOM_KEY)
            .and_then(|m| keyblades.animation(m)),
    );
    timer.mark("Keyblades");
    // The game-over sequence (obj/GAMEOVER.mset, pause.2ld, the death event).
    let game_over = game_over_source(source, &objects);
    // The room Keyblade's attack spheres (obj/<model>.mdlx), for the map test.
    timer.mark("game over");
    let wall_blade = keyblades
        .model(KINGDOM_KEY)
        .and_then(|name| {
            let mut library = data::path_lookup::Library::open(source).ok()?;
            let found = library.find(&format!("obj/{name}.mdlx"))?;
            Some(character_kit::blade_spheres(
                &library.read_found(&found).ok()?,
            ))
        })
        .unwrap_or_default();
    timer.mark("music and the rest");
    let mut menu_friends = Vec::new();
    let party = finish_party_load(
        source,
        party_thread,
        &mut banks,
        &voice_world,
        &battle,
        &mut menu_friends,
    );
    timer.mark("party");
    Ok(Loaded {
        atkp: bar_entry(&battle, b"atkp")?.to_vec(),
        wall_blade,
        vibration: vibration_library(&battle),
        room,
        arena_mesh,
        area_talk,
        stay: config.area.as_ref().is_some_and(|a| a.stay),
        arrival: config.area.as_ref().map_or(0, |a| a.arrival),
        params,
        sstm,
        abilities: ability_source,
        magic: magic_src,
        second_deck,
        summons,
        party_limits: std::mem::take(&mut limit_source),
        items: item_room::load(&system).ok(),
        party,
        menu_friends,
        item_rows: data::item_table::read(bar_entry(&system, b"item").unwrap_or(&[]))
            .unwrap_or_default(),
        party_reload: config.enemy.as_ref().map(|_| party_room::ReloadSource {
            source: source.clone(),
            system: system.clone(),
            battle: battle.clone(),
            objects: objects.clone(),
            items: data::item_table::read(bar_entry(&system, b"item").unwrap_or(&[]))
                .unwrap_or_default(),
        }),
        forms,
        reaction_commands,
        sora_weight,
        enemy_character,
        enemy_weight,
        fmab,
        voices,
        step_info,
        kit,
        spawn,
        yaw,
        world,
        area: area_load,
        summary,
        hud,
        enemy,
        banks,
        effects,
        npc,
        camp,
        journal,
        game_over,
        language: match (&config.camp, &config.menu) {
            (Some(camp), Some(menu)) => Some(settings_room::LanguageSources {
                camp: camp.clone(),
                menu: menu.clone(),
                journal: config.journal.clone(),
                battle: config.battle.clone(),
                system: config.system.clone(),
            }),
            _ => None,
        },
        music,
    })
}

/// The single BAR entry of a type.
pub fn bar_entry_typed(bytes: &[u8], kind: u16) -> Result<&[u8], Box<dyn std::error::Error>> {
    let table = bar::read_bar(bytes)?;
    let e = table
        .entries
        .iter()
        .find(|e| e.entry_type == kind && e.offset > 0 && e.size > 0)
        .ok_or("BAR entry type absent")?;
    bytes
        .get(e.offset as usize..e.offset as usize + e.size as usize)
        .ok_or_else(|| "BAR entry exceeds archive".into())
}
