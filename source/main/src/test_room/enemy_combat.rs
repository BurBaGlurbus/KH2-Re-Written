//! Combat assets from the selected original archives. Enemy parameter sheets
//! are supplied by a qualified script initialization, never guessed from names.
use super::enemy_catalog::{Entry, Kind};
use bevy::prelude::*;
use data::{
    bar, battle_tables, motion::SelectedMotion, object_collision, probe_source::ProbeSource,
};
use player::{actor_physics, combat};
use std::collections::HashMap;

type Result<T> = std::result::Result<T, String>;

/// A skeleton as `evaluated_matrices` gives it: the bones' matrices and the
/// evaluation they are from.
pub type Skeleton = (Vec<[[f32; 4]; 4]>, data::motion_eval::Evaluated);

/// What of its motion's root an actor's pose keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RootPose {
    /// All of it: the actor stays where it is and the pose moves.
    Kept,
    /// The actor has moved by it; the pose keeps its turn.
    Moved,
    /// The actor has moved and turned by it (FUN_1403ccb90).
    Turned,
}

impl RootPose {
    pub fn of(turned: bool) -> Self {
        if turned { Self::Turned } else { Self::Moved }
    }
}

/// The attack table of these bytes: the one read last when they are the same.
fn attack_table(bytes: &[u8]) -> Result<std::sync::Arc<battle_tables::AttackTable>> {
    type Read = (Vec<u8>, std::sync::Arc<battle_tables::AttackTable>);
    static LAST: std::sync::Mutex<Option<Read>> = std::sync::Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((of, table)) = last.as_ref()
        && of == bytes
    {
        return Ok(table.clone());
    }
    let table =
        std::sync::Arc::new(battle_tables::AttackTable::read(bytes).map_err(|e| e.to_string())?);
    *last = Some((bytes.to_vec(), table.clone()));
    Ok(table)
}

#[derive(Clone, Copy, Debug)]
pub struct EnemyBinding {
    pub enmp_id: u16,
    /// A source script's scatter-prize argument, when established. None uses
    /// the ENMP prize field; zero means no scatter rather than a fake drop.
    pub prize_id: Option<u16>,
}

/// The sheets `btlobj_set_sheet` binds (FUN_1403c0280 -> FUN_1403c2240):
/// an ENMP row (row 69 when the id is absent) at its own level, or at the
/// battle's level when the row's is 0.
#[derive(Clone, Debug)]
pub struct EnmpSheets {
    pub enmp: std::sync::Arc<Vec<u8>>,
    pub lvpm: std::sync::Arc<Vec<u8>>,
    pub battle_level: u16,
    /// The object whose script binds them: a made enemy's own object binds
    /// its own row where the script names the row it is based on
    /// (`data::enemy_pattern::made_row`).
    pub object: u32,
}

impl enemy::world::SheetSource for EnmpSheets {
    fn sheet(&self, id: i32) -> Option<enemy::world::Sheet> {
        let id = data::enemy_pattern::made_row(self.object, u16::try_from(id).ok()?);
        let id = crate::mods::enemy_stand_in(id);
        let e = battle_tables::enemy_or_fallback(&self.enmp, id).ok()?;
        let level = if e.level == 0 {
            self.battle_level
        } else {
            e.level
        };
        let row = battle_tables::enemy_level(&self.lvpm, level).ok()?;
        // The sheet initializer reads the low byte of each weakness field.
        let stats = combat::TargetStats::enemy(
            e.hp_percent,
            e.damage_cap,
            e.damage_min,
            e.weakness.map(|w| w & 0xff),
            row.hp,
            row.defense,
        );
        let pools = e.pools[1..]
            .iter()
            .map(|&p| {
                let max = (i32::from(p) * i32::from(row.hp) + 99) / 100;
                enemy::sysobj::Pool {
                    hp: max,
                    max,
                    min: 0,
                }
            })
            .collect();
        Some(enemy::world::Sheet {
            stats,
            pools,
            attacker: combat::AttackerStats {
                strength: i32::from(row.strength),
                magic: i32::from(row.strength),
                max: i32::from(row.max_strength),
                min: i32::from(row.min_strength),
                ..Default::default()
            },
        })
    }
}

#[derive(Clone, Debug)]
pub struct HitShape {
    pub ordinal: usize,
    /// Record group byte (the lock reference's key for the camera anchor).
    pub group: u8,
    pub bone: usize,
    pub offset: Vec3,
    pub position_height: f32,
    pub radius: f32,
    pub height: f32,
    pub shape: u8,
    pub parts: u8,
    pub high: bool,
}

#[derive(Clone, Debug)]
pub struct WorldShape {
    pub ordinal: usize,
    pub group: u8,
    pub centre: Vec3,
    pub radius: f32,
    pub height: f32,
    pub shape: u8,
    pub parts: u8,
    pub high: bool,
}

/// A battle actor's bones of this tick in model space, and the root
/// translation its position already carries.
#[derive(Clone, Debug, Default)]
pub struct ActorBones {
    pub matrices: std::sync::Arc<Vec<Mat4>>,
    pub removed_root: Vec3,
}

pub struct ShapePose {
    /// REACTION shapes (kind 5, or 14 for a clashed attack's command) with
    /// their kind and argument (the command id for kind 5).
    pub reactions: Vec<(WorldShape, u8, i16)>,
    pub camera: Vec<WorldShape>,
    /// Live kind-18 camera-collision spheres (see `camera_spheres`).
    pub spheres: Vec<WorldShape>,
    pub body: Vec<WorldShape>,
    pub targets: Vec<WorldShape>,
    pub attacks: HashMap<u8, Vec<WorldShape>>,
}

#[derive(Clone, Copy, Debug)]
pub struct AttackWindow {
    pub start: f32,
    pub end: f32,
    pub id: u16,
    pub group: u8,
    /// Range 0x21 with its third parameter set: the attack keeps the hit id
    /// of the object's last attack (FUN_1403d25d0's last argument, the
    /// attack set's +4), so what that one struck is not struck again.
    pub continues: bool,
}
impl AttackWindow {
    /// Native range dispatch uses a half-open interval. Stored key time and
    /// the event clock are separate; the caller supplies the event clock.
    pub fn active(self, frame: f32) -> bool {
        self.start <= frame && frame < self.end
    }
}

#[derive(Clone)]
pub struct EnemyCombat {
    pub camera: Vec<HitShape>,
    /// Kind-18 shapes the camera ray is cut at (FUN_1403c9c00 via
    /// FUN_140167c20).
    pub spheres: Vec<HitShape>,
    pub object_id: u32,
    pub character: u16,
    pub enmp_id: u16,
    pub level: u16,
    pub stats: combat::TargetStats,
    pub attacker: combat::AttackerStats,
    pub sstm: actor_physics::Sstm,
    pub difficulty: combat::Difficulty,
    /// Global native manual/cycle lock range, SSTM record +0x4c.
    pub lock_range: f32,
    pub body: Vec<HitShape>,
    pub targets: Vec<HitShape>,
    pub attacks: HashMap<u8, Vec<HitShape>>,
    pub exp: (u16, u16),
    pub prize: Option<battle_tables::Prize>,
    atkp: std::sync::Arc<battle_tables::AttackTable>,
    /// The przt table, for the rows a script scatters.
    przt: std::sync::Arc<Vec<u8>>,
    /// The objentry type byte (+4): 3 is the boss class.
    pub object_type: u8,
    /// The collision table's REACTION shapes (kind, argument) and its
    /// default group mask.
    pub reactions: Vec<(HitShape, u8, i16)>,
    pub default_groups: u32,
    /// TARGET entries (by ordinal) whose byte 2 bit 0 is set: every lock
    /// chooser passes them over (FUN_1403be4b0, FUN_1403bea30, ...).
    pub unlockable_targets: Vec<usize>,
    /// What the object's script binds with `btlobj_set_sheet`.
    pub sheets: EnmpSheets,
    /// 00battle.bin `patn` (the reaction overrides by state pattern).
    pub patn: Vec<[u8; 32]>,
    /// The radius of the first OBJ shape (collision kind 1), the body circle
    /// a script object keeps out of the walls; 0 without one.
    pub wall_radius: f32,
    /// The map collision body (see [`map_body`]); `None` for the classes
    /// whose constructor is not traced, which keep the host's movement.
    pub map_body: Option<enemy::env::MapBody>,
    /// The model has no such shape, so the object never meets the map.
    pub bodyless: bool,
    /// Body shapes (kind 1, groups on by default) and objentry weight
    /// (+0x50): Sora and it push each other apart (FUN_14040ad70).
    pub obj_shapes: Vec<object_collision::Entry>,
    pub weight: f32,
    /// Bone codes 0x4001 / 0x4009: see [`centre_offsets`].
    pub centres: [Vec3; 2],
    /// Its own collision meshes (see [`ObjectMeshes`]).
    pub meshes: Option<std::sync::Arc<ObjectMeshes>>,
}

/// An object's own collision meshes (`obj/<model>.a.us` BAR type 0x26,
/// FUN_1403da940 -> FUN_14040a2b0), unplaced.
pub struct ObjectMeshes {
    /// Objentry +0x48 bit 6: they push bodies, not only hold them up.
    pub solid: bool,
    /// Each mesh's bone code and collision.
    pub meshes: Vec<(i32, collision::World)>,
}

/// An object's collision meshes, if its effect archive (`obj/<model>.a.us`)
/// has them.
pub fn object_meshes(archive: &[u8], flags: u16) -> Option<ObjectMeshes> {
    let table = bar::read_bar(archive).ok()?;
    let e = table
        .entries
        .iter()
        .find(|e| e.entry_type == data::object_collision_meshes::ENTRY_TYPE && e.size > 8)?;
    let bytes = archive.get(e.offset as usize..e.offset as usize + e.size as usize)?;
    let meshes = data::object_collision_meshes::read(bytes)
        .ok()?
        .into_iter()
        // FUN_1401722f0(coct, .., -1): every group on.
        .filter_map(|m| Some((m.bone, collision::World::new(&m.collision, !0).ok()?)))
        .collect();
    Some(ObjectMeshes {
        solid: flags >> 6 & 1 != 0,
        meshes,
    })
}

/// FUN_1403b50f0's matrix for a collision mesh, in the engine's frame as a
/// row-vector array (`p' = p · M`, glam's column array): the object's frame
/// (0x4000) or a posed bone, both on the object's place and heading. The
/// scene is (x, -y, -z) of the engine. None for codes the meshes don't use.
pub fn mesh_matrix(bone: i32, bones: &ActorBones, position: Vec3, yaw: f32) -> Option<[f32; 16]> {
    let flip = Mat4::from_diagonal(Vec4::new(1., -1., -1., 1.));
    let root = Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), position);
    // As `transform_shapes` places a shape: the origin's offsets turned by
    // [`origin_offset`], a bone's through its matrix less the root its
    // position already carries.
    let local = match bone {
        0x4000 => flip,
        b if b >= 0 => {
            Mat4::from_translation(-bones.removed_root) * *bones.matrices.get(b as usize)?
        }
        _ => return None,
    };
    let m = flip * root * local;
    m.is_finite().then(|| m.to_cols_array())
}

/// Bone codes 0x4001 / 0x4009 (FUN_1403b50f0): the centre of the first
/// kind-1 (OBJ) or kind-9 entry whose group is on (FUN_1403c9b80 and
/// FUN_1403ba550, here the groups on by default), placed by FUN_1403c9c00:
/// the entry's offset on its bone, lifted by its height offset. Given as
/// offsets from the object's origin in its turned scene frame (see
/// [`origin_offset`]). Without such an entry 0x4001 takes the object's
/// position and 0x4009 its matrix, so no offset. [I] An entry on a skeleton
/// bone is taken as if on the origin, its bone not posed here;
/// FUN_1403c9c00 itself zeroes such a centre unless the object's +0x9b8
/// bit 10 is set.
pub fn centre_offsets(entries: &[object_collision::Entry], groups: u32) -> [Vec3; 2] {
    [1, 9].map(|kind| {
        entries
            .iter()
            .find(|e| e.kind == kind && groups >> (e.group & 31) & 1 != 0)
            .map_or(Vec3::ZERO, |e| {
                origin_offset(Vec3::from_array(e.position.map(f32::from)))
                    + Vec3::Y * f32::from(e.position_height)
            })
    })
}

/// The map body of a battle object: FUN_1403b3200 reads the first
/// collision entry of kind 0 or 4, and FUN_140411700 sets class 1, or 2
/// when the object entry's +0x48 bit 3 is set. FUN_1403df930 builds
/// objentry types 3 and 12 (bosses, FUN_1403f8da0), 4 and 21 (ordinary
/// enemies, FUN_140419e30 / FUN_14041ab50) on FUN_1403db840 and type 13 on
/// FUN_14041a210, which all start with FUN_140411700. Every object's base
/// (FUN_1403d2da0 -> FUN_1403da940) reads the body; type 23 (FUN_14041a800)
/// starts as they do; type 9 (FUN_140406940:
/// Beast's Castle's servants, the Sidecar) clears the class bits of +0x740,
/// so it walks on the polygons Sora does (class 0). Types 8 and 14, a room's
/// fixtures, are FUN_140419640's: class 1 whatever the entry says.
fn map_body(
    collision: &[object_collision::Entry],
    object_type: u8,
    flags: u16,
) -> Option<enemy::env::MapBody> {
    if !matches!(object_type, 3 | 4 | 8 | 9 | 12 | 13 | 14 | 21 | 23) {
        return None;
    }
    let e = collision.iter().find(|e| e.kind == 0 || e.kind == 4)?;
    Some(enemy::env::MapBody {
        radius: f32::from(e.radius),
        height: f32::from(e.height),
        offset: f32::from(e.position_height),
        mode: u32::from(e.kind != 0),
        class: match object_type {
            9 => 0,
            8 | 14 => 1,
            _ => 1 + u32::from(flags >> 3 & 1),
        },
    })
}

/// FUN_1403f4c30 -> FUN_1403eed50: the battle file's stop table, which the
/// objects' stop requests read their flags from ([`enemy::stop`]).
pub fn keep_stop_table(battle: &[u8]) {
    if let Some(rows) = payload(battle, b"stop")
        .ok()
        .and_then(|b| battle_tables::stop_rows(b).ok())
    {
        enemy::stop::set_table(rows.iter().map(|r| (r.id, r.flags)).collect());
    }
}

fn payload<'a>(bytes: &'a [u8], name: &[u8; 4]) -> Result<&'a [u8]> {
    let table = bar::read_bar(bytes).map_err(|e| e.to_string())?;
    let entries: Vec<_> = table
        .entries
        .iter()
        .filter(|e| &e.name_bytes == name && e.size != 0)
        .collect();
    if entries.len() != 1 {
        return Err(format!(
            "combat BAR entry {} missing or ambiguous",
            String::from_utf8_lossy(name)
        ));
    }
    entry_payload(bytes, entries[0])
}
fn entry_payload<'a>(bytes: &'a [u8], entry: &bar::BarEntry) -> Result<&'a [u8]> {
    let start = usize::try_from(entry.offset).map_err(|_| "negative combat BAR payload")?;
    let end = start
        .checked_add(entry.size as usize)
        .ok_or("combat BAR range overflow")?;
    bytes
        .get(start..end)
        .ok_or_else(|| "combat BAR payload outside archive".into())
}

impl EnemyCombat {
    pub fn summary(&self) -> serde_json::Value {
        serde_json::json!({
            "object_id":self.object_id,"character":self.character,"enmp":self.enmp_id,
            "enmp_name":data::openkh_names::enemy(self.enmp_id),
            "level":self.level,"difficulty":format!("{:?}",self.difficulty),
            "hp":self.stats.max_hp,"defense":self.stats.defense,
            "damage_cap":self.stats.cap,"damage_min":self.stats.min,
            "weakness":self.stats.weakness,"strength":self.attacker.strength,
            "body_shapes":self.body.len(),"target_shapes":self.targets.len(),
            "camera_shapes":self.camera.len(),
            "attack_shapes":self.attacks.values().map(Vec::len).sum::<usize>(),
            "exp":self.exp,"has_prize":self.prize.is_some(),
            "sstm_fall_max":self.sstm.fall_max,
            "lock_range":self.lock_range,
        })
    }

    pub fn load(
        source: &ProbeSource,
        entry: &Entry,
        kind: &Kind,
        binding: EnemyBinding,
        battle_level: u16,
        difficulty: combat::Difficulty,
    ) -> Result<Self> {
        source.verify_session().map_err(|e| e.to_string())?;
        // Read once for the source (`enemy_prepare`).
        let objects = super::enemy_prepare::objects(source)?;
        let object = objects
            .iter()
            .find(|o| o.object_id == entry.object_id)
            .ok_or("combat object id absent")?;
        if object.model_name != entry.model_name.as_bytes()
            || object.character != entry.character
            || object.animation_name != entry.animation_name.as_bytes()
        {
            return Err("combat object differs from selected source catalog".into());
        }
        let archive =
            super::enemy_prepare::read(source, &format!("obj/{}.mdlx", entry.model_name))?;
        let table = bar::read_bar(&archive).map_err(|e| e.to_string())?;
        let collision_entries: Vec<_> = table
            .entries
            .iter()
            .filter(|e| e.entry_type == 23 && e.size != 0)
            .collect();
        let bones = kind.model.skinning.bones.len();
        let (mut collision, default_groups) = match collision_entries.as_slice() {
            [entry] => {
                let bytes = entry_payload(&archive, entry)?;
                (
                    object_collision::read(bytes).map_err(|e| e.to_string())?,
                    object_collision::default_groups(bytes).map_err(|e| e.to_string())?,
                )
            }
            // A script-only object can have none, and so can a field
            // gimmick that takes part (`enemy_battle::field_gimmick`):
            // F_TR100, the Light Cycle track's walls, has bones, no entry 23
            // and its own collision meshes (T1200). Nor has Halloween
            // Town's wrapping gun, which Sora stands in (`nm_gun`).
            [] if bones == 0
                || super::nm_gun::is_gun(entry.object_id)
                || super::carpet_room::is_field_carpet(entry.object_id)
                || (matches!(object.object_type, 8 | 13 | 23)
                    && super::enemy_battle::field_gimmick(&entry.model_name)) =>
            {
                (Vec::new(), 0)
            }
            _ => return Err("combat collision entry absent or ambiguous".into()),
        };
        // [I] With no bones its shapes stand on the object's origin.
        if bones == 0 {
            for e in collision.iter_mut().filter(|e| e.bone >= 0) {
                e.bone = 0x4000;
            }
        }
        let wall_radius = collision
            .iter()
            .find(|e| e.kind == 1)
            .map_or(0., |e| f32::from(e.radius));
        let map_body = map_body(&collision, object.object_type, object.flags);
        let bodyless = !collision.iter().any(|e| e.kind == 0 || e.kind == 4);
        let obj_shapes = collision
            .iter()
            .filter(|e| e.kind == 1 && default_groups >> (e.group & 31) & 1 != 0)
            .copied()
            .collect();
        let weight = object.weight();
        let centres = centre_offsets(&collision, default_groups);
        let meshes = super::enemy_prepare::meshes(source, &entry.model_name, object.flags);
        let reactions = reaction_shapes(&collision, kind.model.skinning.bones.len());
        let (body, targets, attacks) =
            collision_shapes(&collision, kind.model.skinning.bones.len())?;
        let unlockable_targets = unlockable_targets(&collision);
        let camera_entries = collision
            .iter()
            .enumerate()
            .filter(|(_, e)| e.kind == 7 && e.bone >= 0)
            .collect::<Vec<_>>();
        // Source order is kept; the lock anchor picks the record whose group
        // equals the held TARGET record's group.
        let camera = camera_entries
            .into_iter()
            .map(|(ordinal, e)| {
                let bone = e.bone as usize;
                if bone != 0x4000 && bone >= kind.model.skinning.bones.len() {
                    return Err("camera anchor references an absent bone".into());
                }
                Ok(HitShape {
                    ordinal,
                    group: e.group,
                    bone,
                    offset: Vec3::from_array(e.position.map(f32::from)),
                    position_height: e.position_height as f32,
                    radius: e.radius as f32,
                    height: e.height as f32,
                    shape: e.shape,
                    parts: e.parts,
                    high: false,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let spheres = camera_spheres(&collision, bones);
        let battle = super::enemy_prepare::read(source, "00battle.bin")?;
        keep_stop_table(&battle);
        let enmp_id = data::enemy_pattern::made_row(entry.object_id, binding.enmp_id);
        let enmp_id = crate::mods::enemy_stand_in(enmp_id);
        let enemy =
            battle_tables::enemy(payload(&battle, b"enmp")?, enmp_id).map_err(|e| e.to_string())?;
        let level = if enemy.level == 0 {
            battle_level
        } else {
            enemy.level
        };
        let row = battle_tables::enemy_level(payload(&battle, b"lvpm")?, level)
            .map_err(|e| e.to_string())?;
        let stats = combat::TargetStats::enemy(
            enemy.hp_percent,
            enemy.damage_cap,
            enemy.damage_min,
            // The installed sheet initializer reads only the low byte of
            // each preserved u16 ENMP weakness field.
            enemy.weakness.map(|value| value & 0xff),
            row.hp,
            row.defense,
        );
        if stats.max_hp <= 0 {
            return Err(
                "enemy primary HP pool is empty; multipart/script combat unsupported".into(),
            );
        }
        let system = super::enemy_prepare::read(source, "03system.bin")?;
        let sstm_bytes = payload(payload(&system, b"pref")?, b"sstm")?;
        let sstm_offset = u32::from_le_bytes(
            sstm_bytes
                .get(4..8)
                .ok_or("combat SSTM pointer absent")?
                .try_into()
                .map_err(|_| "combat SSTM pointer invalid")?,
        ) as usize;
        let sstm = sstm_bytes
            .get(sstm_offset..)
            .and_then(actor_physics::Sstm::read)
            .ok_or("combat SSTM record truncated")?;
        let lock_at = sstm_offset
            .checked_add(0x4c)
            .ok_or("combat lock range offset overflow")?;
        let lock_range = f32::from_le_bytes(
            sstm_bytes
                .get(lock_at..lock_at + 4)
                .ok_or("combat SSTM lock range truncated")?
                .try_into()
                .map_err(|_| "combat lock range invalid")?,
        );
        if !lock_range.is_finite() || lock_range <= 0. {
            return Err("combat SSTM lock range must be finite and positive".into());
        }
        if [
            sstm.fall_max,
            sstm.blow_brake_xz,
            sstm.blow_min_xz,
            sstm.blow_brake_up,
            sstm.blow_up,
            sstm.blow_speed,
            sstm.blow_to_hit_back,
            sstm.hit_back,
            sstm.hit_back_small,
            sstm.hit_back_to_jump,
        ]
        .iter()
        .any(|v| !v.is_finite())
        {
            return Err("combat SSTM contains a nonfinite parameter".into());
        }
        let prize_id = binding.prize_id.unwrap_or(enemy.prize);
        let prize = if prize_id == 0 {
            None
        } else {
            Some(
                battle_tables::prize(payload(&battle, b"przt")?, prize_id)
                    .map_err(|e| e.to_string())?,
            )
        };
        let atkp = attack_table(payload(&battle, b"atkp")?)?;
        let sheets = EnmpSheets {
            enmp: std::sync::Arc::new(payload(&battle, b"enmp")?.to_vec()),
            lvpm: std::sync::Arc::new(payload(&battle, b"lvpm")?.to_vec()),
            battle_level,
            object: entry.object_id,
        };
        let patn = battle_tables::reaction_patterns(payload(&battle, b"patn")?)
            .map_err(|e| e.to_string())?;
        source.verify_session().map_err(|e| e.to_string())?;
        Ok(Self {
            camera,
            spheres,
            object_id: object.object_id,
            character: object.character,
            enmp_id: binding.enmp_id,
            level,
            stats,
            attacker: combat::AttackerStats {
                strength: row.strength as i32,
                magic: row.strength as i32,
                max: row.max_strength as i32,
                min: row.min_strength as i32,
                ..Default::default()
            },
            sstm,
            difficulty,
            lock_range,
            body,
            targets,
            attacks,
            exp: (enemy.exp, row.exp),
            prize,
            atkp,
            przt: std::sync::Arc::new(payload(&battle, b"przt")?.to_vec()),
            object_type: object.object_type,
            reactions,
            default_groups,
            unlockable_targets,
            sheets,
            patn,
            wall_radius,
            map_body,
            bodyless,
            obj_shapes,
            weight,
            centres,
            meshes,
        })
    }

    /// The przt row a script's `obj_scatter_prize` names (FUN_1403dc170 ->
    /// FUN_1403ecc70, whose absent rows fall back to 0x48). The scripts test
    /// the id is not negative before they call it.
    pub fn prize_row(&self, id: i32) -> Option<battle_tables::Prize> {
        battle_tables::prize(&self.przt, u16::try_from(id).ok()?).ok()
    }

    pub fn attack_steps(&self, id: u16, sub: u8) -> Result<&[battle_tables::Attack]> {
        self.atkp.steps(id, sub).map_err(|e| e.to_string())
    }

    /// The attack table itself, to read rows from while the actor changes.
    pub fn attack_table(&self) -> std::sync::Arc<battle_tables::AttackTable> {
        self.atkp.clone()
    }

    pub fn windows(&self, motion: &SelectedMotion) -> Result<Vec<AttackWindow>> {
        let mut windows = Vec::new();
        for range in motion
            .triggers
            .iter()
            .flat_map(|t| &t.records.ranges)
            .filter(|r| r.trigger == 10 || r.trigger == 0x21)
        {
            // Range 10 and 0x21 (FUN_14040d810 -> FUN_1403dafe0 -> the
            // class's vt+0x98 -> FUN_1403d25d0): the ATKP id, the group and,
            // for 0x21, whether the hit id carries over.
            if range.parameters.len() != if range.trigger == 10 { 2 } else { 3 } {
                return Err("attack window parameter layout unsupported".into());
            }
            let id = range.parameters[0] as u16;
            let group = u8::try_from(range.parameters[1])
                .map_err(|_| "attack collision group outside byte range")?;
            // A window may name a group the collision table has no ATTACK
            // shape in (M_EX540's group 3): the attack test walks the
            // table's shapes of that group, so the window hits nothing.
            // [U] A window may also name an ATKP row the table does not have
            // (B_EX110's): nothing here can come of it.
            if self.attack_steps(id, 0).is_err() {
                continue;
            }
            let start = range.start_frame as u16 as f32;
            let end = range.end_frame as u16 as f32;
            if !end.is_finite() || end < start {
                return Err("attack window frame interval invalid".into());
            }
            windows.push(AttackWindow {
                start,
                end,
                id,
                group,
                continues: range.parameters.get(2).is_some_and(|&p| p != 0),
            });
        }
        Ok(windows)
    }

    /// Evaluate only the active pose. Root policy must match the mesh renderer;
    /// no full animation set's matrix/vertex frames are retained here. Returns
    /// the pose's shapes and the model-space bone matrices they came from,
    /// with the root translation taken out of them (the object's position
    /// already carries it).
    pub fn sample_shapes(
        &self,
        kind: &Kind,
        motion: &SelectedMotion,
        frame: f32,
        position: Vec3,
        yaw: f32,
        root_pose: RootPose,
    ) -> Result<(ShapePose, ActorBones)> {
        let (pose, bones, _) = self.sample_kept(kind, motion, frame, position, yaw, root_pose)?;
        Ok((pose, bones))
    }

    /// `sample_shapes`, and the skeleton as evaluated for it.
    pub fn sample_kept(
        &self,
        kind: &Kind,
        motion: &SelectedMotion,
        frame: f32,
        position: Vec3,
        yaw: f32,
        root_pose: RootPose,
    ) -> Result<(ShapePose, ActorBones, Skeleton)> {
        if !position.is_finite() || !yaw.is_finite() || !frame.is_finite() {
            return Err("combat pose inputs must be finite".into());
        }
        // The shapes follow the bones only: the skeleton is evaluated without
        // skinning the model's vertices, which nothing here reads.
        let skinning = &kind.model.skinning;
        let skeleton = if root_pose == RootPose::Turned {
            skinning.unturned_matrices(&motion.motion, frame)
        } else {
            skinning.evaluated_matrices(&motion.motion, frame)
        }
        .map_err(|e| e.to_string())?;
        let (matrices, evaluated) = &skeleton;
        if !kind.model.skinning.bones_match(matrices) {
            return Err("skin matrix count mismatch".into());
        }
        let matrices: Vec<_> = matrices.iter().map(Mat4::from_cols_array_2d).collect();
        let root = if root_pose == RootPose::Kept {
            Vec3::ZERO
        } else {
            Vec3::from_array(evaluated.root_translation)
        };
        let pose = self.transform_shapes(&matrices, root, position, yaw)?;
        Ok((
            pose,
            ActorBones {
                matrices: std::sync::Arc::new(matrices),
                removed_root: root,
            },
            skeleton,
        ))
    }

    pub fn transform_shapes(
        &self,
        matrices: &[Mat4],
        removed_root: Vec3,
        position: Vec3,
        yaw: f32,
    ) -> Result<ShapePose> {
        if !removed_root.is_finite() || !position.is_finite() || !yaw.is_finite() {
            return Err("combat transform inputs must be finite".into());
        }
        let turn = Quat::from_rotation_y(yaw);
        let transform = |shapes: &[HitShape]| -> Result<Vec<WorldShape>> {
            shapes
                .iter()
                .map(|shape| {
                    let matrix = if shape.bone == 0x4000 {
                        Mat4::IDENTITY
                    } else {
                        *matrices
                            .get(shape.bone)
                            .ok_or("combat shape references absent evaluated bone")?
                    };
                    if !matrix.is_finite() {
                        return Err("combat bone matrix nonfinite".into());
                    }
                    let root = if shape.bone == 0x4000 {
                        Vec3::ZERO
                    } else {
                        removed_root
                    };
                    let offset = if shape.bone == 0x4000 {
                        origin_offset(shape.offset)
                    } else {
                        shape.offset
                    };
                    let local =
                        matrix.transform_point3(offset) - root + Vec3::Y * shape.position_height;
                    let centre = position + turn * local;
                    if !centre.is_finite() {
                        return Err("combat shape centre nonfinite".into());
                    }
                    Ok(WorldShape {
                        ordinal: shape.ordinal,
                        group: shape.group,
                        centre,
                        radius: shape.radius,
                        height: shape.height,
                        shape: shape.shape,
                        parts: shape.parts,
                        high: shape.high,
                    })
                })
                .collect()
        };
        let reactions = self
            .reactions
            .iter()
            .map(|(s, kind, argument)| {
                Ok((
                    transform(std::slice::from_ref(s))?.remove(0),
                    *kind,
                    *argument,
                ))
            })
            .collect::<Result<_>>()?;
        Ok(ShapePose {
            reactions,
            camera: transform(&self.camera)?,
            spheres: transform(&self.spheres)?,
            body: transform(&self.body)?,
            targets: transform(&self.targets)?,
            attacks: self
                .attacks
                .iter()
                .map(|(&group, shapes)| Ok((group, transform(shapes)?)))
                .collect::<Result<_>>()?,
        })
    }
}

/// The REACTION shapes (kinds 5 and 14, FUN_1403b6250 with mask 0x4020)
/// on a bone of the skeleton or the actor's origin. No collision table of
/// the source uses FUN_1403b50f0's other codes (0x4001..0x4009, or a bone
/// through the alias table, bit 15): T1001's census
/// (`collision_bone_census`) found only 0x4000 among 13908 entries.
fn reaction_shapes(entries: &[object_collision::Entry], bones: usize) -> Vec<(HitShape, u8, i16)> {
    entries
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            matches!(e.kind, object_collision::REACTION | 14)
                && (e.bone == 0x4000 || (0..bones as i16).contains(&e.bone))
                && e.radius > 0
        })
        .map(|(ordinal, e)| {
            (
                HitShape {
                    ordinal,
                    group: e.group,
                    bone: e.bone as usize,
                    offset: Vec3::from_array(e.position.map(f32::from)),
                    position_height: e.position_height as f32,
                    radius: e.radius as f32,
                    height: e.height as f32,
                    shape: e.shape,
                    parts: e.parts,
                    high: false,
                },
                e.kind,
                e.argument,
            )
        })
        .collect()
}

/// A shape on the actor's origin (FUN_1403b50f0 case 0x4000) is offset by the
/// object's rotation (+0x40) in engine axes, where up is -y. That rotation is
/// the heading plus pi: an object looks along its matrix's -z (FUN_1403b56e0
/// reads an attached one's heading so, FUN_1403b7ca0 turns the motion's step
/// by either). So the offset goes to the scene like any point of a model:
/// `[0, -200, -281]` of B_BB100's attack is 200 over the floor, 281 ahead.
pub fn origin_offset(offset: Vec3) -> Vec3 {
    Vec3::new(offset.x, -offset.y, -offset.z)
}

/// The kind-18 camera-collision spheres FUN_140167c20 collects through
/// FUN_1403b3e90 -> FUN_1403c9c00, on the actor's origin (0x4000) or on a
/// bone of its skeleton; FUN_1403ba550's group test is made each time the
/// camera clips ([`super::enemy_target::camera_spheres`]). FUN_1403c9c00 zeroes a skeleton-bone centre only
/// while the actor's +0x9b8 bit 10 is clear, and the motion calculation
/// (FUN_1403beec0 / FUN_1403bfab0) sets that bit on every object it poses,
/// so a posed actor's bone spheres are live: the Groundshaker's back and
/// legs carry two dozen. FUN_1403b50f0's other codes (0x4001..0x4009) are
/// used by no collision table (T1001's census), so none is left out.
fn camera_spheres(entries: &[object_collision::Entry], bones: usize) -> Vec<HitShape> {
    entries
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            e.kind == 18
                && (e.bone == 0x4000 || (0..bones as i16).contains(&e.bone))
                && e.radius > 0
        })
        .map(|(ordinal, e)| HitShape {
            ordinal,
            group: e.group,
            bone: e.bone as usize,
            offset: Vec3::from_array(e.position.map(f32::from)),
            position_height: e.position_height as f32,
            radius: e.radius as f32,
            height: e.height as f32,
            shape: e.shape,
            parts: e.parts,
            high: false,
        })
        .collect()
}

type CollisionShapes = (Vec<HitShape>, Vec<HitShape>, HashMap<u8, Vec<HitShape>>);

/// A model's ATTACK shapes by group, for an object whose other shapes this
/// room does not use (a summon): spheres and cylinders on a bone of the
/// skeleton or its origin; the others are left out.
pub fn attack_shapes(
    entries: &[object_collision::Entry],
    bones: usize,
) -> HashMap<u8, Vec<HitShape>> {
    let mut attacks: HashMap<u8, Vec<HitShape>> = HashMap::new();
    for (ordinal, e) in entries.iter().enumerate() {
        let bone = e.bone as usize;
        if e.kind != object_collision::ATTACK
            || e.bone < 0
            || (bone != 0x4000 && bone >= bones)
            || !matches!(e.shape, 0 | object_collision::SPHERE)
            || e.radius <= 0
        {
            continue;
        }
        attacks.entry(e.group).or_default().push(HitShape {
            ordinal,
            group: e.group,
            bone,
            offset: Vec3::from_array(e.position.map(|n| n as f32)),
            position_height: e.position_height as f32,
            radius: e.radius as f32,
            height: e.height as f32,
            shape: e.shape,
            parts: e.parts,
            high: matches!(e.argument, 0 | 2 | 3 | 4 | 5),
        });
    }
    attacks
}

/// The hit-id key of each window: its own index, or for a continuing one
/// the key of the window that started last before it (ties to the earlier
/// record).
pub fn hit_keys(windows: &[AttackWindow]) -> Vec<usize> {
    let mut keys: Vec<usize> = (0..windows.len()).collect();
    let mut order = keys.clone();
    order.sort_by(|&a, &b| {
        windows[a]
            .start
            .total_cmp(&windows[b].start)
            .then(a.cmp(&b))
    });
    for (n, &i) in order.iter().enumerate() {
        if windows[i].continues && n > 0 {
            keys[i] = keys[order[n - 1]];
        }
    }
    keys
}

/// A motion's attack windows (frame trigger range 10: the ATKP id and the
/// collision group) whose group has shapes. [I] Range 0x21 is not read for
/// these.
pub fn motion_attack_windows(
    motion: &SelectedMotion,
    attacks: &HashMap<u8, Vec<HitShape>>,
) -> Vec<AttackWindow> {
    motion
        .triggers
        .iter()
        .flat_map(|t| &t.records.ranges)
        .filter(|r| r.trigger == 10 && r.parameters.len() == 2)
        .filter_map(|r| {
            let group = u8::try_from(r.parameters[1]).ok()?;
            attacks.contains_key(&group).then(|| AttackWindow {
                start: r.start_frame as u16 as f32,
                end: r.end_frame as u16 as f32,
                id: r.parameters[0] as u16,
                group,
                continues: false,
            })
        })
        .collect()
}

/// The TARGET entries the lock choosers skip: byte 2 (the low byte of the
/// argument) has bit 0 set.
fn unlockable_targets(entries: &[object_collision::Entry]) -> Vec<usize> {
    entries
        .iter()
        .enumerate()
        .filter(|(_, e)| e.kind == object_collision::TARGET && e.argument & 1 != 0)
        .map(|(ordinal, _)| ordinal)
        .collect()
}

fn collision_shapes(entries: &[object_collision::Entry], bones: usize) -> Result<CollisionShapes> {
    let mut body = Vec::new();
    let mut targets = Vec::new();
    let mut attacks: HashMap<u8, Vec<HitShape>> = HashMap::new();
    for (ordinal, e) in entries.iter().enumerate().filter(|(_, e)| {
        matches!(
            e.kind,
            object_collision::HIT | object_collision::TARGET | object_collision::ATTACK
        )
    }) {
        if e.bone < 0 {
            continue;
        }
        let bone = e.bone as usize;
        // No installed object names a bone past its skeleton; a mod's
        // shape that does (Mirage Arena Addon's Noheart) is left out, as
        // one of no size is.
        if bone != 0x4000 && bone >= bones {
            continue;
        }
        // FUN_1403c94c0 knows kinds 0, 1 (an upright cylinder) and 3; a shape
        // of another kind, or of no size, hits nothing.
        if !matches!(e.shape, 0 | 1 | object_collision::SPHERE) || e.radius <= 0 || e.height <= 0 {
            continue;
        }
        // HIT shapes of any group are kept: the hit test asks the object
        // which groups are on (FUN_1403ba550).
        let shape = HitShape {
            ordinal,
            group: e.group,
            bone,
            offset: Vec3::from_array(e.position.map(|n| n as f32)),
            position_height: e.position_height as f32,
            radius: e.radius as f32,
            height: e.height as f32,
            shape: e.shape,
            parts: e.parts,
            high: matches!(e.argument, 0 | 2 | 3 | 4 | 5),
        };
        match e.kind {
            object_collision::HIT => body.push(shape),
            object_collision::TARGET => targets.push(shape),
            _ => attacks.entry(e.group).or_default().push(shape),
        }
    }
    // An object without HIT shapes (B_EX220, No. 13) cannot be struck on its
    // body, and one without TARGET shapes cannot be locked on: both are kept.
    Ok((body, targets, attacks))
}
