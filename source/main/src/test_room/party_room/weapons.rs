//! The members' weapons: their objects, re-arming and swapping.

use super::*;
use crate::test_room::party_limit;
use crate::test_room::room_load::bar_entry;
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

/// A rebuilt kind takes the member's place, and its weapon meshes are
/// spawned again (the body too when it is another model).
#[allow(clippy::too_many_arguments)]
pub fn swap_weapons(
    mut commands: Commands,
    mut game: ResMut<Game>,
    roots: Query<(Entity, &PartyRoot)>,
    parts: Query<(Entity, &PartyPart)>,
    weapon_roots: Query<(Entity, &ChildOf), With<PartyWeaponRoot>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FogMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let tick = game.tick;
    let mut events = Vec::new();
    let mut replaced = Vec::new();
    for (i, m) in game.party.iter_mut().enumerate() {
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
        if replacing.is_none() {
            kind.voices = m.kind.voices.clone();
        }
        m.kind = Arc::new(kind);
        if let Some(new) = replacing {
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
        let root = roots.iter().find(|(_, r)| r.0 == i).map(|(e, _)| e);
        for (e, part) in &parts {
            if part.member == i && (part.weapon || rebody) {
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
                    i,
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
                i,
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
