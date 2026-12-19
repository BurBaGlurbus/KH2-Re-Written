//! The members' weapons: their objects, re-arming and swapping.

use super::*;
use crate::test_room::party_limit;
use crate::test_room::room_load::bar_entry;
use crate::test_room::room_sound::Audio;
use visual::area_fog::FogMaterial;

/// FUN_1403ef8b0: the weapon object of `item` in the WENT set of the
/// member object `member` (objentry +0x4e), by the item record's +4.
pub fn weapon_object(src: &ReloadSource, member: &str, item: u16) -> Option<String> {
    let o = src
        .objects
        .iter()
        .find(|o| o.model_name == member.as_bytes())?;
    let went = bar_entry(&src.system, b"went").ok()?;
    let set = data::weapon_entry::set(went, usize::from(o.neo_moveset)).ok()?;
    let amount = src.items.iter().find(|i| i.id == item)?.amount;
    let id = data::weapon_entry::object_id(&set, amount)?;
    let e = src.objects.iter().find(|e| e.object_id == id)?;
    String::from_utf8(e.model_name.clone()).ok()
}

/// The record's weapon changed: rebuild the member's kind with that weapon
/// object on a thread (`swap_weapons` puts it in place).
pub fn start_reweapon(
    src: &Arc<ReloadSource>,
    limits: &Arc<party_limit::LimitSource>,
    m: &mut MemberRt,
) {
    let item = m.save.weapon;
    if item == m.weapon_item || m.reload.as_ref().is_some_and(|(i, _)| *i == item) {
        return;
    }
    let weapon = match item {
        0 => None,
        _ => match weapon_object(src, m.kind.name, item) {
            Some(w) => Some(w),
            None => {
                eprintln!("{}: no weapon object for item {item}", m.kind.name);
                return;
            }
        },
    };
    eprintln!(
        "{}: weapon item {item} -> {}",
        m.kind.name,
        weapon.as_deref().unwrap_or("the base weapon")
    );
    let (src, limits) = (src.clone(), limits.clone());
    let (name, member) = (m.kind.name, m.kind.member);
    let handle = std::thread::spawn(move || {
        let mut library = Library::open(&src.source).map_err(|e| e.to_string())?;
        load(
            &src.source,
            &mut library,
            &src.system,
            bar_entry(&src.battle, b"lvup").unwrap_or(&[]),
            bar_entry(&src.battle, b"plrp").unwrap_or(&[]),
            &src.objects,
            name,
            member,
            limits.motions(member.character),
            weapon.as_deref(),
        )
        .map_err(|e| e.to_string())
    });
    m.reload = Some((item, handle));
}

/// Rebuilds a member's kind on the body `model` (the debug menu's Outfits
/// page); `swap_weapons` puts it in place. Its records and level stay the
/// member's.
pub fn wear(game: &mut Game, character: u8, model: &str) {
    let (Some(src), limits) = (
        game.party_state.party_reload.clone(),
        game.limits.party_limits.clone(),
    ) else {
        return;
    };
    let Some(m) = game
        .party
        .iter_mut()
        .find(|m| m.kind.member.character == character)
    else {
        return;
    };
    let name: &'static str = Box::leak(model.to_owned().into_boxed_str());
    let item = m.save.weapon;
    let weapon = (item != 0)
        .then(|| weapon_object(&src, name, item))
        .flatten();
    let member = m.kind.member;
    let handle = std::thread::spawn(move || {
        let mut library = Library::open(&src.source).map_err(|e| e.to_string())?;
        load(
            &src.source,
            &mut library,
            &src.system,
            bar_entry(&src.battle, b"lvup").unwrap_or(&[]),
            bar_entry(&src.battle, b"plrp").unwrap_or(&[]),
            &src.objects,
            name,
            member,
            limits.motions(member.character),
            weapon.as_deref(),
        )
        .map_err(|e| e.to_string())
    });
    m.rebody = true;
    m.reload = Some((item, handle));
}

/// A loaded kind's sounds into the room's banks, as the room's load puts
/// its members' (`room_load::finish_party_load`): the weapon's and the
/// body's banks, and the battle voices a joining or replacing member read.
fn take_sounds(kind: &mut PartyKind, audio: Option<&mut Audio>, battle: &[u8]) {
    let Some(audio) = audio else {
        return;
    };
    let banks = &mut audio.banks;
    let mut put = |bytes: Option<Vec<u8>>| -> Option<u16> {
        let bytes = bytes?;
        let number = data::scd::read(&bytes).ok()?.number;
        if !banks.numbers().contains(&number) {
            banks.insert(bytes).ok()?;
        }
        Some(number)
    };
    if let Some(n) = put(kind.weapon_bank_bytes.take()) {
        kind.weapon_bank = Some(n);
    }
    if let Some(n) = put(kind.body_bank_bytes.take()) {
        kind.body_bank = Some(n);
    }
    if let Some(bytes) = kind.voice_bank_bytes.take()
        && let Ok(bank) = audio.banks.insert(bytes)
        && let Ok(vtbl) = bar_entry(battle, b"vtbl")
    {
        kind.voices = crate::test_room::drive_room::Voices::read(vtbl, bank);
    }
}

/// A rebuilt kind takes the member's place, and its weapon meshes are
/// spawned again (the body too when it is another model).
#[allow(clippy::too_many_arguments)]
pub fn swap_weapons(
    mut commands: Commands,
    mut game: ResMut<Game>,
    mut roots: Query<(Entity, &mut PartyRoot)>,
    mut parts: Query<(Entity, &mut PartyPart)>,
    weapon_roots: Query<(Entity, &ChildOf), With<PartyWeaponRoot>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
    scene: Option<Res<crate::test_room::room_area::SceneRoot>>,
    mut audio: Option<ResMut<Audio>>,
) {
    let battle = game
        .party_state
        .party_reload
        .as_ref()
        .map(|s| s.battle.clone())
        .unwrap_or_default();
    drop_extra(&mut commands, &mut game, &mut roots, &mut parts);
    join_member(
        &mut commands,
        &mut game,
        scene.map(|s| s.0),
        &mut meshes,
        &mut materials,
        &mut images,
        audio.as_deref_mut(),
        &battle,
    );
    let tick = game.tick;
    let mut events = Vec::new();
    let mut replaced = Vec::new();
    // The numbers the members' meshes carry: a reorder `renumber` has not
    // yet carried to them keeps their old ones.
    let numbers: Vec<usize> = (0..game.party.len())
        .map(|i| mesh_number(&game, i))
        .collect();
    for (i, m) in game.party.iter_mut().enumerate() {
        let number = numbers[i];
        if !m.reload.as_ref().is_some_and(|(_, h)| h.is_finished()) {
            continue;
        }
        let Some((item, handle)) = m.reload.take() else {
            continue;
        };
        let rebody = std::mem::take(&mut m.rebody);
        let mut kind = match handle.join() {
            Ok(Ok(kind)) => kind,
            Ok(Err(e)) => {
                eprintln!("{}: rebuild failed: {e}", m.kind.name);
                events.push(serde_json::json!({"event":"party_weapon_error","tick":tick,
                    "member":m.kind.name,"item":item,"error":e}));
                continue;
            }
            Err(_) => continue,
        };
        let replacing = m.replacing.take();
        take_sounds(&mut kind, audio.as_deref_mut(), &battle);
        if replacing.is_none() {
            kind.voices = m.kind.voices.clone();
        }
        m.kind = Arc::new(kind);
        if let Some(new) = replacing {
            // The newcomer speaks with its own voices, not the leaver's.
            m.voices = m.kind.voices.clone();
            // FUN_1403e90e0: the leaver's record is already written.
            m.hp = new.hp;
            m.max_hp = new.max_hp;
            m.mp = player::magic::Mp::new(new.max_mp);
            let delta = new.mp - m.mp.cur;
            if delta != 0 {
                m.mp.add(delta);
            }
            m.save = new.save;
            m.follower = m.follower.with_personality(party_members::Personality {
                jump_max: m.kind.jump_max,
                ..m.kind.member.personality
            });
            m.bash_keys.clear();
            m.forced = None;
            m.limit = None;
            m.heal_ticks = 0.;
            replaced.push(i);
        }
        m.weapon_item = item;
        // FUN_1403d7c70: a new weapon object starts hidden (FUN_1403ef750).
        m.weapon_draw = Default::default();
        let root = roots.iter().find(|(_, r)| r.0 == number).map(|(e, _)| e);
        for (e, part) in &parts {
            if part.member == number && (part.weapon || rebody) {
                commands.entity(e).try_despawn();
            }
        }
        // A weapon skinned on the GPU leaves with its root (and its joints).
        for (e, holder) in &weapon_roots {
            if Some(holder.parent()) == root {
                commands.entity(e).try_despawn();
            }
        }
        if rebody {
            // The old body's motion may not be in the new kind.
            m.follower.attack = None;
            m.cast = None;
            if let (Some(root), Some(idle)) = (root, m.kind.motions.get(&0)) {
                spawn_body(
                    &mut commands,
                    &m.kind,
                    idle,
                    root,
                    number,
                    &mut meshes,
                    &mut materials,
                    &mut images,
                );
            }
            events.push(serde_json::json!({"event":"party_body","tick":tick,
                "member":m.kind.name,"parts":m.kind.model.parts.len()}));
        }
        if let (Some(root), Some(idle)) = (root, m.kind.motions.get(&0)) {
            spawn_weapon(
                &mut commands,
                &m.kind,
                idle,
                root,
                number,
                &mut meshes,
                &mut materials,
                &mut images,
            );
        }
        events.push(serde_json::json!({"event":"party_weapon","tick":tick,
            "member":m.kind.name,"item":item,
            "parts":m.kind.weapon.as_ref().map(|w| w.parts.len())}));
    }
    for e in events {
        game.event(e);
    }
    for i in replaced {
        finish_replace(&mut game, i);
    }
}

/// Members leave the party: each one a code mod asked to remove
/// (`party_remove`, `PartyState::removing`), and with no mod managing the
/// party (`party_manage`) and more than two members, the one the world's
/// row leaves out of the field (one away first, else one the row holds as
/// its reserve, else the last). The two left follow the row as the
/// original's do (`follow_party_table`), one back from away standing near
/// Sora. [rewrite design: the original has two members]
fn drop_extra(
    commands: &mut Commands,
    game: &mut Game,
    roots: &mut Query<(Entity, &mut PartyRoot)>,
    parts: &mut Query<(Entity, &mut PartyPart)>,
) {
    let busy = game.party_state.joining.is_some()
        || game.party_state.change_in.is_some()
        || game
            .party
            .iter()
            .any(|m| m.reload.is_some() || m.replacing.is_some());
    if busy {
        return;
    }
    let removing = std::mem::take(&mut game.party_state.removing);
    for c in removing {
        match game.party.iter().position(|m| m.kind.character == c) {
            // The last member goes only while a mod manages the party (a
            // party of other players has no Donald or Goofy).
            Some(i) if game.party.len() > 1 || crate::mods::code::party_managed() => {
                remove_member(commands, game, roots, parts, i);
            }
            _ => game.party_state.mod_events.push((
                code_mods::frame::event::PARTY_REMOVED,
                i32::from(c),
                -1,
            )),
        }
    }
    if crate::mods::code::party_managed() || game.party.len() <= 2 {
        return;
    }
    let world = game.save.world.unwrap_or(0);
    let row = game_save::world_party(&game.save.party_table, world);
    let active = [game_save::party_type(row[1]), game_save::party_type(row[2])];
    let held = |m: &MemberRt| active.contains(&game_save::character_type(m.kind.character));
    let i = game
        .party
        .iter()
        .rposition(|m| m.away)
        .or_else(|| game.party.iter().rposition(|m| !held(m)))
        .unwrap_or(game.party.len() - 1);
    remove_member(commands, game, roots, parts, i);
    let was_away: Vec<bool> = game.party.iter().map(|m| m.away).collect();
    follow_party_table(game, world);
    let sora = game.sora.player.position;
    for k in 0..game.party.len() {
        if was_away.get(k) == Some(&true) && !game.party[k].away {
            let (mut seed, mut sector) = (game.tick as u32 | 1, k as u8);
            let (at, yaw) = player::forms::return_spot(&game.world, sora, &mut seed, &mut sector);
            let f = &mut game.party[k].follower;
            f.position = at;
            f.yaw = yaw;
        }
    }
}

/// Member `i` leaves the party: its record to the save, its meshes with it,
/// and the later members' numbers move down. A code mod hears of it
/// (`PARTY_REMOVED`). [rewrite design: the original has two members]
fn remove_member(
    commands: &mut Commands,
    game: &mut Game,
    roots: &mut Query<(Entity, &mut PartyRoot)>,
    parts: &mut Query<(Entity, &mut PartyPart)>,
    i: usize,
) {
    // The meshes carry the numbers before a reorder `renumber` has not yet
    // carried to them: the leaver's goes, and the order loses its place.
    let number = mesh_number(game, i);
    if game.save.party_moved {
        drop_from_order(&mut game.save.party_order, i);
    }
    let m = game.party.remove(i);
    game_save::store_reserve(
        &Reserve {
            character: m.kind.character,
            object: 0,
            save: m.save,
            hp: m.hp,
            max_hp: m.max_hp,
            mp: m.mp.cur,
            max_mp: m.mp.max,
        },
        &mut game.save.base,
    );
    for (e, mut r) in roots.iter_mut() {
        match r.0.cmp(&number) {
            std::cmp::Ordering::Equal => commands.entity(e).try_despawn(),
            std::cmp::Ordering::Greater => r.0 -= 1,
            std::cmp::Ordering::Less => {}
        }
    }
    for (e, mut p) in parts.iter_mut() {
        match p.member.cmp(&number) {
            std::cmp::Ordering::Equal => commands.entity(e).try_despawn(),
            std::cmp::Ordering::Greater => p.member -= 1,
            std::cmp::Ordering::Less => {}
        }
    }
    for (k, m) in game.party.iter_mut().enumerate() {
        m.follower.slot = k as u8;
    }
    game.party_state.mod_events.push((
        code_mods::frame::event::PARTY_REMOVED,
        i32::from(m.kind.character),
        i as i32,
    ));
    let tick = game.tick;
    let party: Vec<u8> = game.party.iter().map(|m| m.kind.character).collect();
    game.event(serde_json::json!({"event":"party_drop","tick":tick,
        "character":m.kind.character,"member":m.kind.name,"party":party}));
}

/// A member joining beside the others (`party_join`, `loading::start_join`)
/// is loaded: it becomes the party's next member, with a root, body and
/// weapon of its own under the scene, and stands as a replacement does
/// (`finish_replace`). [rewrite design: the original has two members]
#[allow(clippy::too_many_arguments)]
fn join_member(
    commands: &mut Commands,
    game: &mut Game,
    scene: Option<Entity>,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<FogMaterial>,
    images: &mut Assets<Image>,
    audio: Option<&mut Audio>,
    battle: &[u8],
) {
    if !game
        .party_state
        .joining
        .as_ref()
        .is_some_and(|j| j.load.1.is_finished())
    {
        return;
    }
    // It stands under the scene: with none yet it waits.
    let Some(world) = scene else { return };
    let Some(Joining {
        new,
        load: (item, handle),
    }) = game.party_state.joining.take()
    else {
        return;
    };
    let tick = game.tick;
    let mut kind = match handle.join() {
        Ok(Ok(kind)) => kind,
        Ok(Err(e)) => {
            eprintln!("party member {}: join failed: {e}", new.character);
            game.party_state.mod_events.push((
                code_mods::frame::event::PARTY_JOINED,
                i32::from(new.character),
                -1,
            ));
            game.event(serde_json::json!({"event":"party_join_error","tick":tick,
                "character":new.character,"error":e}));
            return;
        }
        Err(_) => {
            game.party_state.mod_events.push((
                code_mods::frame::event::PARTY_JOINED,
                i32::from(new.character),
                -1,
            ));
            game.event(serde_json::json!({"event":"party_join_error","tick":tick,
                "character":new.character,"error":"the load thread panicked"}));
            return;
        }
    };
    take_sounds(&mut kind, audio, battle);
    let i = game.party.len();
    // FUN_1403c2fc0's spot 200 to 300 from Sora, as a member back from a
    // Drive form stands.
    let (mut seed, mut sector) = (game.tick as u32 | 1, i as u8);
    let (at, yaw) = player::forms::return_spot(
        &game.world,
        game.sora.player.position,
        &mut seed,
        &mut sector,
    );
    let mut m = crate::test_room::room_launch::start_member(i, Arc::new(kind), at, yaw, &[]);
    m.hp = new.hp;
    m.max_hp = new.max_hp;
    m.mp = player::magic::Mp::new(new.max_mp);
    let delta = new.mp - m.mp.cur;
    if delta != 0 {
        m.mp.add(delta);
    }
    m.save = new.save;
    m.weapon_item = item;
    // A new index no pending reorder moves: its number is its index.
    let root = commands
        .spawn((
            PartyRoot(i),
            ChildOf(world),
            Transform::from_translation(Vec3::from_array(at)),
            Visibility::default(),
        ))
        .id();
    if let Some(idle) = m.kind.motions.get(&0) {
        spawn_body(commands, &m.kind, idle, root, i, meshes, materials, images);
        spawn_weapon(commands, &m.kind, idle, root, i, meshes, materials, images);
    }
    let name = m.kind.name;
    game.party.push(m);
    game.party_state.mod_events.push((
        code_mods::frame::event::PARTY_JOINED,
        i32::from(new.character),
        i as i32,
    ));
    game.event(
        serde_json::json!({"event":"party_join","tick":tick,"slot":i,
        "character":new.character,"member":name}),
    );
    finish_replace(game, i);
}
