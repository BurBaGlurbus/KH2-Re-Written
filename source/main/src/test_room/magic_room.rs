//! Sora's magic in the test room: the owned spells, the cast command
//! (`player::magic`), the running spells' volumes and what they do to
//! the Shadow and to Sora (heals, recoil, Leaf Bracer).
//!
//! Spell attacks go through the same hit pipeline as the Keyblade (attack
//! ids, hit records, ATKP level rows by sub-table) in `combat_tick`; this
//! module only owns the casts and the volumes they emit.
use super::camp_load::ELEMENT_ITEMS;
use super::fighter::Fighter;
use super::room_load::{bar_entry, ensure_attack_rows, params_of};
use super::room_state::Game;
use super::spell_fx::Call;
use data::object_effect;
use data::probe_source::ProbeSource;
use player::magic::{self, Feedback, Spell};
use player::{Action, World, combat};
use std::collections::HashMap;
use std::sync::Arc;

/// The room's world id for `magc` record selection (a record applies in
/// world 0 or its own; Pride Lands' 0x0a variants are not used here).
const WORLD: u8 = 2;
/// Attack-instance keys of spell volumes live above the weapon windows'
/// `(action_started << 7) | hand << 5 | window` ids.
pub const KEY_BASE: u64 = 1 << 62;
/// The key of the party list's first name in `MagicSource::names` (Sora,
/// Donald, Goofy follow it).
pub const MEMBER_NAMES: u16 = 0xf000;
/// Sound id of the "cannot" cue (system bank 5, command-01 §6.3).
const SE_ERROR: u32 = 5;

/// 03system and 00battle data of the six spells.
#[derive(Clone)]
pub struct MagicSource {
    pub records: Vec<magic::Record>,
    pub rows: Vec<magic::Row>,
    pub commands: HashMap<u16, data::command_table::Command>,
    /// The spell commands' names (system-font strings) by command id.
    pub names: HashMap<u16, Vec<u8>>,
    /// Sora's TARGET shape lift above his origin (Blizzard starts there).
    pub target_lift: f32,
    /// The body centre (bone 0x4001) and heal point (0x4009) above Sora's
    /// origin.
    pub body_lift: f32,
    pub heal_lift: f32,
    /// The effect container (PAX, BAR entry type 18) of each spell file
    /// by the `magc` record's file name, and the resident common textures.
    pub paxes: HashMap<String, Arc<object_effect::Pax>>,
    pub texcommon: Option<Arc<object_effect::Dpd>>,
    /// The spells the enabled mods created, by their own magic type: each
    /// runs the program of one of the six with its own attack rows and
    /// numbers. [rewrite design, Mythril Studio's docs/creator-kit.md: the game has six
    /// spells and nothing like this]
    pub created: HashMap<u8, Arc<crate::mods::CreatedSpell>>,
}

/// `magc` (00battle), `pref/magi` and the `cmd` table.
pub fn load(
    battle: &[u8],
    pref: &[u8],
    system: &[u8],
    target_lift: f32,
) -> Result<MagicSource, Box<dyn std::error::Error>> {
    let magc = bar_entry(battle, b"magc")?;
    let count = magc
        .get(4..8)
        .map(|w| u32::from_le_bytes(w.try_into().unwrap()) as usize)
        .ok_or("magc truncated")?;
    let records = (0..count)
        .map(|k| {
            magc.get(8 + k * magic::Record::SIZE..)
                .and_then(magic::Record::read)
                .ok_or("magc record truncated")
        })
        .collect::<Result<Vec<_>, _>>()?;
    // `pref/magi`: i32 count, then one offset per row; an empty offset or
    // an index past the count reads row 0 (FUN_1403e9560).
    let magi = bar_entry(pref, b"magi")?;
    let n = magi
        .get(0..4)
        .map(|w| u32::from_le_bytes(w.try_into().unwrap()) as usize)
        .ok_or("magi truncated")?;
    let mut rows = Vec::new();
    for i in 0..n.min(64) {
        let off = magi
            .get(4 + i * 4..8 + i * 4)
            .map(|w| u32::from_le_bytes(w.try_into().unwrap()) as usize)
            .ok_or("magi truncated")?;
        let row = if off == 0 {
            None
        } else {
            magi.get(off..).and_then(magic::Row::read)
        };
        rows.push(row);
    }
    let first = rows.first().copied().flatten().unwrap_or_default();
    let rows = rows.into_iter().map(|r| r.unwrap_or(first)).collect();
    let commands = data::command_table::read(bar_entry(system, b"cmd\0")?)?
        .into_iter()
        .map(|c| (c.id, c))
        .collect();
    Ok(MagicSource {
        records,
        rows,
        commands,
        names: HashMap::new(),
        target_lift,
        body_lift: 85.,
        heal_lift: 105.,
        paxes: HashMap::new(),
        texcommon: None,
        created: crate::mods::created_spells()
            .into_iter()
            .map(|spell| (spell.magic_type, Arc::new(spell)))
            .collect(),
    })
}

/// Reads the effect container of every spell file the records name
/// (`magic/FIRE_1.mag` ...) and `effect/texcommon.dpd`. A file that cannot
/// be read leaves its spell without effects.
pub fn load_effects(source: &ProbeSource, src: &mut MagicSource) {
    let Ok(mut library) = data::path_lookup::Library::open(source) else {
        eprintln!("Spell effects unavailable: the installation's file library did not open");
        return;
    };
    src.texcommon = object_effect::read_dpd_file(&mut library, "effect/texcommon.dpd")
        .ok()
        .map(Arc::new);
    let files: Vec<String> = src
        .records
        .iter()
        .filter(|r| r.world == 0)
        .map(|r| r.file.clone())
        .collect();
    for file in files {
        if src.paxes.contains_key(&file) {
            continue;
        }
        let pax = object_effect::read_file_pax(&mut library, &file).map(Arc::new);
        match pax {
            Some(p) => {
                src.paxes.insert(file, p);
            }
            None => eprintln!("Spell effects: {file} could not be read"),
        }
    }
}

/// The cast motion ids the records use (world 0 only), without
/// repeats.
pub fn motion_ids(records: &[magic::Record]) -> Vec<u16> {
    let mut out: Vec<u16> = Vec::new();
    for r in records.iter().filter(|r| r.world == 0) {
        for m in [r.ground.0, r.finisher.0, r.air.0] {
            if m >= 0 && !out.contains(&(m as u16)) {
                out.push(m as u16);
            }
        }
    }
    out
}

/// The target key of the room's own enemy (gallery actors are their id + 1).
pub const ROOM_ENEMY: u64 = u64::MAX;

/// Live magic state for the session.
pub struct MagicRt {
    pub src: MagicSource,
    /// Owned element items by magic type (the level).
    pub levels: [u8; 6],
    /// Camp Customize's "Don't MP Charge" bits by magic type.
    pub dont_charge: u8,
    pub spells: Vec<Spell>,
    pub serial: u64,
    /// What the last tick's collisions told the spells.
    pub feedback: Feedback,
    /// Clash counts of guard volumes by key, kept across ticks.
    pub reflected: HashMap<u64, u32>,
    /// This tick's volumes, for `combat_tick`.
    pub volumes: Vec<magic::Volume>,
    /// The volume keys that hit last tick (Wisdom's shots read them).
    pub last_hits: Vec<u64>,
    /// This tick's hits by struck object (volume key, the victim's target
    /// key: [`ROOM_ENEMY`] or a gallery actor's id + 1), and last tick's: a
    /// script attack's hit callback is given the struck object (Pearl's
    /// L894 compares it with its target, obj_cmp).
    pub struck: Vec<(u64, u64)>,
    pub last_struck: Vec<(u64, u64)>,
    /// The open Magic submenu's rows, by magic type.
    pub menu_types: Vec<u8>,
    /// The cast in progress (script trigger 20's thread) and Reflect's
    /// shared block.
    pub cast: Option<CastFx>,
    pub barrier: Option<u64>,
    pub barrier_count: u32,
    /// The effect container of each spell's serial (for `Fx::Start`).
    pax_of: HashMap<u64, Arc<object_effect::Pax>>,
    /// The created spell behind a running spell's serial.
    created_of: HashMap<u64, Arc<crate::mods::CreatedSpell>>,
    /// [Test] The unattended tour casts a created spell in place of the
    /// spell it is like (`KH2RW_TOUR_CREATED`).
    tour_created: bool,
    /// Hit sparks started (their handles).
    sparks: u64,
    /// This tick's heals that reach others round the healed: from where, how
    /// far and how much (`other_players` raises another player with it).
    pub given: Vec<([f32; 3], f32, i32)>,
}

/// A cast between its start and its release or interruption.
pub struct CastFx {
    pub serial: u64,
    pub released: bool,
    pub magic_type: u8,
    pub level: u8,
    pub pax: Option<Arc<object_effect::Pax>>,
    /// Cure's chosen party slot.
    pub target: usize,
}

impl MagicRt {
    /// Every spell ends now (a round's end, a room change); a cast still in
    /// its motion ends with the motion, as an interrupted one does.
    pub fn end_spells(&mut self) {
        self.spells.clear();
        self.barrier = None;
        self.barrier_count = 0;
        self.feedback = Default::default();
        self.reflected.clear();
        self.volumes.clear();
        self.last_hits.clear();
        self.struck.clear();
        self.last_struck.clear();
    }

    pub fn new(src: MagicSource, levels: [u8; 6]) -> Self {
        MagicRt {
            src,
            levels,
            dont_charge: 0,
            spells: Vec::new(),
            serial: 0,
            feedback: Feedback::default(),
            reflected: HashMap::new(),
            volumes: Vec::new(),
            last_hits: Vec::new(),
            struck: Vec::new(),
            last_struck: Vec::new(),
            menu_types: Vec::new(),
            cast: None,
            barrier: None,
            barrier_count: 0,
            pax_of: HashMap::new(),
            created_of: HashMap::new(),
            tour_created: visual::env::is_set("KH2RW_TOUR_CREATED"),
            sparks: 0,
            given: Vec::new(),
        }
    }

    /// The spell whose program `magic_type` runs: itself for the game's
    /// six, the one a created spell is like.
    pub fn program(&self, magic_type: u8) -> u8 {
        self.src
            .created
            .get(&magic_type)
            .map_or(magic_type, |spell| spell.base)
    }

    /// Camp Customize's "Don't MP Charge" for a magic type (the game's six
    /// have a bit each).
    fn keeps_mp(&self, magic_type: u8) -> bool {
        magic_type < 8 && self.dont_charge >> magic_type & 1 != 0
    }

    /// FUN_1403c59d0: the record in force for a magic type. (A created
    /// spell has no element item and is owned as it is.)
    pub fn current(&self, magic_type: u8) -> Option<&magic::Record> {
        // A created spell with tiers casts the tier the spell it is like
        // has reached (its first tier while that one is not owned).
        // [rewrite design]
        let grows_with = self
            .src
            .created
            .get(&magic_type)
            .map_or(magic_type, |spell| spell.base);
        magic::Record::current(
            &self.src.records,
            magic_type,
            self.levels.get(grows_with as usize).copied().unwrap_or(0),
            WORLD,
        )
    }

    /// The command of the record `magic_type` would cast at `level`
    /// (FUN_1403c5dc0 with that count), whose name is the tier's.
    pub fn command_at(&self, magic_type: u8, level: u8) -> Option<u16> {
        magic::Record::current(&self.src.records, magic_type, level, WORLD).map(|r| r.command)
    }

    /// FUN_1403f2290 after the slots' rebuild: a shortcut whose command casts
    /// a spell (Execute 2; FUN_1403b68b0 leaves command 2 alone) becomes that
    /// spell's current tier, FUN_1403c5900 of the command's argument (0 when
    /// the spell is not owned).
    pub fn current_shortcuts(&self, shortcuts: [u16; 4]) -> [u16; 4] {
        shortcuts.map(|cmd| match self.src.commands.get(&cmd) {
            Some(c) if c.execute == 2 && cmd != 2 => {
                self.current(c.argument as u8).map_or(0, |r| r.command)
            }
            _ => cmd,
        })
    }

    /// FUN_1403c41c0 for the element items (type 0x12 → FUN_1403c5900 of the
    /// item's magic type): each owned spell's current command and its name,
    /// by element item.
    pub fn spell_commands(&self) -> Vec<(u16, u16, Vec<u8>)> {
        ELEMENT_ITEMS
            .iter()
            .enumerate()
            .filter_map(|(t, &item)| {
                let command = self.current(t as u8)?.command;
                let name = self.src.names.get(&command).cloned().unwrap_or_default();
                Some((item, command, name))
            })
            .collect()
    }

    /// FUN_1403f2910: the Magic submenu's entries in magic-type order, each
    /// with its menu colour.
    pub fn menu_list(&self, mp: &magic::Mp) -> Vec<(u8, usize)> {
        // The created spells follow the six, in the order they were made.
        let mut created: Vec<u8> = self.src.created.keys().copied().collect();
        created.sort_unstable();
        (0..6u8)
            .chain(created)
            .filter_map(|t| self.colour(t, mp).map(|c| (t, c)))
            .collect()
    }

    /// The menu colour of the spell of `magic_type` (FUN_140401d60).
    pub fn colour(&self, magic_type: u8, mp: &magic::Mp) -> Option<usize> {
        let rec = self.current(magic_type)?;
        let cmd = self.src.commands.get(&rec.command)?;
        Some(magic::colour(
            cmd.cost,
            mp,
            self.keeps_mp(magic_type),
            false,
        ))
    }
}

/// The hit spark of a spell's volume (`attack_set_pax`: the element of the
/// spell's own PAX chosen by the ATKP's hit-effect category, FUN_1402c6730),
/// started at the contact point facing the hit direction. None when the
/// volume is not a spell's or its PAX has no such element.
pub fn spark(
    m: &mut MagicRt,
    volume: u64,
    effect: u8,
    contact: [f32; 3],
    direction: [f32; 3],
    context: u64,
) -> Option<Vec<Call>> {
    // Volume keys are `serial << 8 | slot`; the Wisdom shots' and others
    // are not.
    let pax = m.pax_of.get(&(volume >> 8))?.clone();
    // mask = (0x100000000 << (hitEffect − 1)) | context (FUN_1403d1b40).
    let mask = super::hit_bits(effect.wrapping_sub(1)) | context;
    let element = pax.by_category(mask)?;
    m.sparks += 1;
    let key = 1 << 63 | m.sparks;
    Some(vec![
        Call {
            pax: Some(pax.clone()),
            fx: magic::Fx::Start {
                key,
                id: element.id,
                bound: None,
                at: Some(contact),
            },
        },
        Call {
            pax: None,
            fx: magic::Fx::Dir(key, direction),
        },
    ])
}

/// The cast command for a magic type (menu or shortcut). Returns whether a
/// cast started.
pub fn request(game: &mut Game, magic_type: u8, tick: u64) -> bool {
    let Game {
        fx_state: crate::test_room::room_state::FxState { fx_calls, .. },
        magic,
        sora: Fighter { player, .. },
        clips,
        party_state: crate::test_room::room_state::PartyState { cure_target, .. },
        sound_requests: crate::test_room::room_state::SoundRequests { sound_queue, .. },
        drive,
        tours: super::room_state::Tours {
            magic: magic_tour, ..
        },
        voices,
        ..
    } = game;
    let Some(m) = magic.as_mut() else {
        return false;
    };
    // The unattended tour casts with a full bar each time.
    if *magic_tour {
        player.mp = magic::Mp::new(player.mp.max);
        player.mp_charging = false;
    }
    // [Test] The tour's casts become the created spell that is like them.
    let magic_type = if *magic_tour && m.tour_created {
        let mut like: Vec<u8> = m
            .src
            .created
            .values()
            .filter(|spell| spell.base == magic_type)
            .map(|spell| spell.magic_type)
            .collect();
        like.sort_unstable();
        like.first().copied().unwrap_or(magic_type)
    } else {
        magic_type
    };
    // The program it runs: a created spell's is the spell it is like.
    let program = m.program(magic_type);
    // A created spell with a timeline runs it in place of the program
    // (`move_runner`): no cast effect, no release. [rewrite design]
    let own_timeline = m
        .src
        .created
        .get(&magic_type)
        .is_some_and(|spell| spell.has_timeline());
    let Some(rec) = m.current(magic_type).cloned() else {
        return false;
    };
    let Some(cmd) = m.src.commands.get(&rec.command).copied() else {
        return false;
    };
    let colour = magic::colour(cmd.cost, &player.mp, m.keeps_mp(magic_type), false);
    // The command's form mask (cmd +0x2c) is checked against the form 0.
    if colour >= 4 {
        sound_queue.push((SE_ERROR, "magic_denied"));
        return false;
    }
    // Cure on a shortcut targets Sora himself; from the menu, the member
    // picked in the target list.
    let cure_target = std::mem::take(cure_target);
    let target_is_self = program == magic::CURE && cure_target == 0;
    // obj+0xde0: the Drive form picks the variant row (Wisdom +10, Master
    // +20, Final +30).
    let form = drive.as_ref().map_or(0, |d| d.form);
    let Some((action, start)) = player.cast(&rec, cmd.cost, form, target_is_self, clips) else {
        let (combo_window, finisher_window, ready, combo) = player.command_gate(clips);
        let record = serde_json::json!({"event":"cast_refused","tick":tick,"magic":magic_type,
            "action":format!("{:?}", player.action),"frame":player.motion_frame(clips),
            "combo_window":combo_window,"finisher_window":finisher_window,"ready":ready,
            "combo_step":combo.step,"combo_finish":combo.finish});
        game.event(record);
        return false;
    };
    // The cast's battle voice (FUN_1403c5170: vt+0xa0 = FUN_1403d69b0, the
    // frame trigger 14 voice; none in Antiform).
    let anti = drive
        .as_ref()
        .is_some_and(|d| d.active && d.form == player::forms::ANTI);
    // His voice player takes the line by its priority (FUN_1403dad90 ->
    // FUN_1403ce580), below.
    let line = (start.voice >= 0 && !anti)
        .then(|| {
            voices
                .as_mut()
                .and_then(|v| v.pick_line(1, start.voice as i16))
        })
        .flatten();
    // Script trigger 20: the cast effect starts with the motion; an earlier
    // cast that never released leaves its effect.
    if let Some(old) = m.cast.take()
        && !old.released
    {
        fx_calls.push(Call {
            pax: None,
            fx: magic::Fx::Kill(magic::cast_key(old.serial)),
        });
    }
    m.serial += 1;
    let pax = m.src.paxes.get(&rec.file).cloned();
    if let Some(p) = &pax {
        m.pax_of.insert(m.serial, p.clone());
    }
    let cast_fx = if own_timeline {
        Vec::new()
    } else {
        magic::cast_effects(program, start.row, magic::cast_key(m.serial))
    };
    for fx in cast_fx {
        fx_calls.push(Call {
            pax: pax.clone(),
            fx,
        });
    }
    m.cast = Some(CastFx {
        serial: m.serial,
        released: false,
        magic_type: program,
        level: rec.level,
        pax,
        target: cure_target,
    });
    // Leaf Bracer (ability 114): Cure on oneself gives 60 ticks of
    // invulnerability and a super guard from the cast's start.
    let leaf = program == magic::CURE && player.abilities.has(114);
    if leaf {
        m.serial += 1;
        let ctx_party = [player.position];
        let ground = |_: [f32; 3], _: f32| None;
        let bg = |_: [f32; 3], _: f32| false;
        let ctx = magic::Context {
            dt: 1.,
            caster: player.position,
            facing: [player.yaw.sin(), player.yaw.cos()],
            caster_centre: [
                player.position[0],
                player.position[1] + m.src.target_lift,
                player.position[2],
            ],
            body_centre: [
                player.position[0],
                player.position[1] + m.src.body_lift,
                player.position[2],
            ],
            airborne: false,
            casting: true,
            target: None,
            party: &ctx_party,
            ground: &ground,
            bg_hit: &bg,
            barrier: None,
            barrier_count: 0,
        };
        let serial = m.serial;
        m.spells.push(Spell::leaf_bracer(serial, &ctx));
    }
    let mp = player.mp;
    let record = serde_json::json!({"event":"cast","tick":tick,"magic":magic_type,
        "level":rec.level,"command":rec.command,"action":format!("{action:?}"),
        "motion":start.motion,"row":start.row,"finisher":start.finisher,
        "airborne":start.airborne,"mp":mp.cur,"charging":mp.charging(),
        "timeline":own_timeline});
    game.hit_state.action_started = tick;
    game.event(record);
    // For code mods (host API 1.13): a spell cast.
    game.party_state.mod_events.push((
        code_mods::frame::event::MAGIC_CAST,
        magic_type as i32,
        rec.level as i32,
    ));
    if own_timeline {
        super::move_runner::cast(game, magic_type);
    }
    if let Some((id, priority)) = line {
        super::voice_slot::request(game, super::motion_sound::Owner::Sora, id, priority);
    }
    true
}

/// One tick of the casts: release, then every spell's volumes, effects,
/// heals, recoil and invulnerability.
pub fn tick(game: &mut Game, tick: u64) {
    let mut events: Vec<serde_json::Value> = Vec::new();
    {
        let Game {
            fx_state:
                crate::test_room::room_state::FxState {
                    fx_calls, fx_live, ..
                },
            target_state:
                crate::test_room::room_state::TargetState {
                    selected_target, ..
                },
            magic,
            enemy,
            sora: Fighter { player, vitals, .. },
            world,
            tours: super::room_state::Tours {
                magic: magic_tour, ..
            },
            clips,
            party: members,
            move_runner,
            ..
        } = game;
        let Some(m) = magic.as_mut() else { return };
        // The tour records the windows the installed motions give (range
        // triggers 11, 50 and 0-2, frame trigger 17), the data the combo gate
        // reads.
        if *magic_tour && tick == 1 {
            // The tour owns Magic Lock-On so Thunder and the rest find the enemy.
            player.abilities.set(player::abilities::bit::MAGIC_LOCK_ON);
            let window = |c: &player::Clip| {
                serde_json::json!({"end":c.end,"combo":c.combo_windows,
                    "finisher":c.finisher_windows,"actionable":c.actionable})
            };
            events.push(serde_json::json!({"event":"motion_windows","tick":tick,
                "attacks":clips.attacks.iter().map(|a| window(&a.clip)).collect::<Vec<_>>(),
                "spells":clips.spells.iter().map(|s| {
                    let mut w = window(&s.clip);
                    w["motion"] = s.motion.into();
                    w["release"] = serde_json::json!(s.clip.release);
                    w
                }).collect::<Vec<_>>()}));
        }
        // The party members start hurt so Cure has something to heal.
        if *magic_tour && tick == 1 {
            for member in members.iter_mut() {
                member.hp = member.max_hp / 2;
            }
        }
        // The tour's enemy takes every hit and stays.
        if *magic_tour && let Some(rt) = enemy.as_mut() {
            rt.enemy.hp = rt.enemy.hp.max(500);
        }
        let pos = player.position;
        let facing = [player.yaw.sin(), player.yaw.cos()];
        let action = player.action;
        let centre = [pos[0], pos[1] + m.src.target_lift, pos[2]];
        // Party members' origins (a member a Drive form absorbed is out of
        // range).
        let party_pos: Vec<[f32; 3]> = std::iter::once(pos)
            .chain(members.iter().map(|m| {
                if m.stored {
                    [f32::INFINITY; 3]
                } else {
                    m.follower.position
                }
            }))
            .collect();
        // The locked target's TARGET centre: the enemy while it can be hit.
        let target = *selected_target;
        let ground = |from: [f32; 3], max: f32| -> Option<[f32; 3]> {
            world
                .floor(from[0], from[2], from[1])
                .filter(|h| from[1] - h <= max)
                .map(|h| [from[0], h, from[2]])
        };
        // FUN_1403d0bb0 stand-in: the centre left the floor (arena edge) or
        // entered a wall.
        let bg = |p: [f32; 3], _r: f32| -> bool {
            world.floor(p[0], p[2], p[1]).is_none() || {
                let w = world.resolve_walls([p[0], p[2]], 1., p[1] - 1., p[1] + 1.);
                (w[0] - p[0]).abs() > 1e-3 || (w[1] - p[2]).abs() > 1e-3
            }
        };
        let ctx =
            |airborne: bool, casting: bool, barrier: Option<u64>, count: u32| magic::Context {
                dt: 1.,
                caster: pos,
                facing,
                caster_centre: centre,
                body_centre: [pos[0], pos[1] + m.src.body_lift, pos[2]],
                airborne,
                casting,
                target,
                party: &party_pos,
                ground: &ground,
                bg_hit: &bg,
                barrier,
                barrier_count: count,
            };
        // Feedback from last tick's collisions and effect update reaches the
        // spells now.
        m.feedback.reflected = m.reflected.iter().map(|(&k, &c)| (k, c)).collect();
        m.feedback.fx = fx_live.iter().map(|(&k, &v)| (k, v)).collect();
        if let Some(r) = player.take_released() {
            let (cast_serial, pax, cure_slot) = match m.cast.as_mut() {
                Some(c) => {
                    c.released = true;
                    (c.serial, c.pax.clone(), c.target)
                }
                None => (0, None, 0),
            };
            m.serial += 1;
            if let Some(p) = &pax {
                m.pax_of.insert(m.serial, p.clone());
            }
            let mut row = m
                .src
                .rows
                .get(r.row)
                .or(m.src.rows.first())
                .copied()
                .unwrap_or_default();
            // A created spell runs the program it is like with its own
            // numbers.
            let created = m.src.created.get(&r.magic_type).cloned();
            let program = created.as_ref().map_or(r.magic_type, |spell| spell.base);
            // A spell with its own timeline: the runner has it from the
            // cast's start; the program does not run.
            let own_timeline = created.as_ref().is_some_and(|spell| spell.has_timeline());
            if let Some(spell) = created.filter(|_| !own_timeline) {
                for &(field, bits) in &spell.numbers {
                    if let Some(word) = row.0.get_mut(field) {
                        *word = bits;
                    }
                }
                m.created_of.insert(m.serial, spell);
            }
            if !own_timeline {
                let c = ctx(r.airborne, true, m.barrier, m.barrier_count);
                let spell = Spell::new(m.serial, program, r.level, r.row, row, r.form, &c)
                    .with_cast(magic::cast_key(cast_serial), r.volley)
                    .with_target(cure_slot);
                m.spells.push(spell);
            }
            // The release's sounds are the effect elements' own (trigger 21
            // starts them).
            events.push(serde_json::json!({"event":"spell_release","tick":tick,
                "magic":r.magic_type,"level":r.level,"row":r.row,"finisher":r.finisher,
                "volley":r.volley,"form":r.form,"timeline":own_timeline,
                "mp":player.mp.cur,"charging":player.mp.charging(),
                "target":target.map(|t| t.to_vec())}));
        }
        // A created spell's game moves: the game spell's own program,
        // started at its frame of the timeline (`move_runner`), with its
        // tier's record and row; the spell's own rows where it is like it.
        for (own, program, tier) in std::mem::take(&mut move_runner.programs) {
            let Some(rec) = magic::Record::current(&m.src.records, program, tier, WORLD).cloned()
            else {
                continue;
            };
            let airborne = player.in_air();
            let row = if airborne { rec.air.1 } else { rec.ground.1 }.max(0) as usize;
            let values = m
                .src
                .rows
                .get(row)
                .or(m.src.rows.first())
                .copied()
                .unwrap_or_default();
            m.serial += 1;
            if let Some(p) = m.src.paxes.get(&rec.file) {
                m.pax_of.insert(m.serial, p.clone());
            }
            if let Some(spell) = m.src.created.get(&own).filter(|s| s.base == program) {
                m.created_of.insert(m.serial, spell.clone());
            }
            let c = ctx(airborne, false, m.barrier, m.barrier_count);
            let spell = Spell::new(m.serial, program, rec.level, row, values, 0, &c)
                .with_cast(magic::cast_key(m.serial), 0);
            m.spells.push(spell);
            events.push(serde_json::json!({"event":"program_start","tick":tick,
                "program":program,"tier":tier,"level":rec.level,"row":row,"file":rec.file}));
        }
        // A cast whose motion ended without releasing ends its effect.
        if let Some(c) = m.cast.as_ref()
            && !player.casting()
        {
            if !c.released {
                fx_calls.push(Call {
                    pax: None,
                    fx: magic::Fx::Kill(magic::cast_key(c.serial)),
                });
                events.push(serde_json::json!({"event":"cast_interrupted","tick":tick,
                    "magic":c.magic_type,"level":c.level}));
            }
            m.cast = None;
        }
        let mut volumes = Vec::new();
        let mut strikes = Vec::new();
        m.given.clear();
        let mut recoil = None;
        let mut invulnerable: Option<f32> = None;
        let fb = std::mem::take(&mut m.feedback);
        m.last_hits = fb.hit.clone();
        m.last_struck = std::mem::take(&mut m.struck);
        let airborne = matches!(action, Action::AirCast(_) | Action::AirAttack(_));
        let casting = matches!(action, Action::Cast(_) | Action::AirCast(_));
        let (mut barrier, mut barrier_count) = (m.barrier, m.barrier_count);
        for s in m.spells.iter_mut() {
            let mut out = s.tick(&ctx(airborne, casting, barrier, barrier_count), &fb);
            // A created spell hits and heals with its own attack rows.
            if let Some(spell) = m.created_of.get(&s.serial()) {
                let own = |row: u16| {
                    spell
                        .attacks
                        .iter()
                        .find(|(like, _)| *like == row)
                        .map_or(row, |(_, own)| *own)
                };
                for v in &mut out.volumes {
                    v.atkp = own(v.atkp);
                }
                for st in &mut out.strikes {
                    st.atkp = own(st.atkp);
                }
            }
            volumes.extend(out.volumes);
            strikes.extend(out.strikes);
            for fx in out.fx {
                let pax = match &fx {
                    magic::Fx::Start { key, .. } => m.pax_of.get(&(key >> 8)).cloned(),
                    _ => None,
                };
                fx_calls.push(Call { pax, fx });
            }
            if let Some(b) = out.barrier {
                barrier = b;
            }
            if let Some(n) = out.barrier_count {
                barrier_count = n;
            }
            if out.recoil.is_some() {
                recoil = out.recoil;
            }
            if let Some(t) = out.invulnerable {
                invulnerable = Some(invulnerable.map_or(t, |v| v.max(t)));
            }
        }
        (m.barrier, m.barrier_count) = (barrier, barrier_count);
        m.spells.retain(|s| !s.finished());
        if !m.created_of.is_empty() {
            let live: Vec<u64> = m.spells.iter().map(Spell::serial).collect();
            m.created_of.retain(|serial, _| live.contains(serial));
        }
        // Serials of long finished spells no longer start effects.
        let newest = m.serial;
        m.pax_of.retain(|&k, _| k + 64 > newest);
        m.volumes = volumes;
        if let Some(strength) = recoil {
            // obj_hitback(S, roty(obj_dir, pi), f7): back along the facing.
            player.recoil([-facing[0], -facing[1]], strength);
        }
        if let Some(rt) = enemy.as_mut() {
            if let Some(t) = invulnerable {
                vitals.invulnerable = vitals.invulnerable.max(t);
            }
            // attack_strike on the party: Cure's heal is an ATKP Type 6 row
            // (Power x Magic + 99) / 100, added to HP and clamped.
            for st in strikes {
                if !ensure_attack_rows(rt, st.atkp, st.sub) {
                    continue;
                }
                let attack = params_of(&rt.steps[&(st.atkp, st.sub)][0]);
                let full = combat::TargetState::full(vitals.target.max_hp);
                let heal = combat::damage_with(&vitals.attacker, &attack, &vitals.target, &full);
                if st.from.1 > 0. {
                    m.given.push((st.from.0, st.from.1, heal));
                }
                if st.party == 0 {
                    vitals.hp = (vitals.hp + heal).min(vitals.target.max_hp);
                    events.push(
                        serde_json::json!({"event":"heal","tick":tick,"atkp":st.atkp,
                        "sub":st.sub,"amount":heal,"sora_hp":vitals.hp}),
                    );
                } else if let Some(member) = members.get_mut(st.party - 1) {
                    // A dead member is revived by the heal (FUN_1403c3c30).
                    let revived = super::party_room::heal_member(member, heal);
                    events.push(
                        serde_json::json!({"event":"heal","tick":tick,"atkp":st.atkp,
                        "sub":st.sub,"amount":heal,"member":member.kind.name,"hp":member.hp,
                        "revived":revived}),
                    );
                }
            }
        }
    }
    for e in events {
        game.event(e);
    }
}
