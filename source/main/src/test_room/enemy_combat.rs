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
}

impl enemy::world::SheetSource for EnmpSheets {
    fn sheet(&self, id: i32) -> Option<enemy::world::Sheet> {
        let e = battle_tables::enemy_or_fallback(&self.enmp, u16::try_from(id).ok()?).ok()?;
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
    atkp: Vec<u8>,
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
        0x4000 => Mat4::from_diagonal(Vec4::new(-1., -1., 1., 1.)),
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
/// FUN_14041a210, which all start with FUN_140411700.
fn map_body(
    collision: &[object_collision::Entry],
    object_type: u8,
    flags: u16,
) -> Option<enemy::env::MapBody> {
    if !matches!(object_type, 3 | 4 | 12 | 13 | 21) {
        return None;
    }
    let e = collision.iter().find(|e| e.kind == 0 || e.kind == 4)?;
    Some(enemy::env::MapBody {
        radius: f32::from(e.radius),
        height: f32::from(e.height),
        offset: f32::from(e.position_height),
        mode: u32::from(e.kind != 0),
        class: 1 + u32::from(flags >> 3 & 1),
    })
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
            // A script-only object can have none.
            [] if bones == 0 => (Vec::new(), 0),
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
        let spheres = camera_spheres(&collision);
        let battle = super::enemy_prepare::read(source, "00battle.bin")?;
        let enemy = battle_tables::enemy(payload(&battle, b"enmp")?, binding.enmp_id)
            .map_err(|e| e.to_string())?;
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
        let atkp = payload(&battle, b"atkp")?.to_vec();
        let sheets = EnmpSheets {
            enmp: std::sync::Arc::new(payload(&battle, b"enmp")?.to_vec()),
            lvpm: std::sync::Arc::new(payload(&battle, b"lvpm")?.to_vec()),
            battle_level,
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

    pub fn attack_steps(&self, id: u16, sub: u8) -> Result<Vec<battle_tables::Attack>> {
        battle_tables::attack_steps_sub(&self.atkp, id, sub).map_err(|e| e.to_string())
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
        apply_root: bool,
    ) -> Result<(ShapePose, ActorBones)> {
        if !position.is_finite() || !yaw.is_finite() || !frame.is_finite() {
            return Err("combat pose inputs must be finite".into());
        }
        let (pose, evaluated) = kind
            .model
            .skinning
            .sample_evaluated(&motion.motion, frame)
            .map_err(|e| e.to_string())?;
        let matrices: Vec<_> = pose
            .matrix_bits
            .iter()
            .map(|m| Mat4::from_cols_array(&m.map(f32::from_bits)))
            .collect();
        let root = if apply_root {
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
/// on a bone of the skeleton or the actor's origin. [U] Other attachments
/// (0x4001..) are left out.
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
/// object's rotation (+0x40) in engine axes, where up is -y and the engine yaw
/// is pi minus the scene's: in the frame a scene yaw turns, x and y change sign.
/// [`attack_shapes`]'s `[0, -200, -281]` of B_BB100 stands above the floor.
pub fn origin_offset(offset: Vec3) -> Vec3 {
    Vec3::new(-offset.x, -offset.y, offset.z)
}

/// The kind-18 entries that are live without script help: FUN_1403c9c00
/// zeroes a sphere unless its bone field carries bit 14 (or the actor's flag
/// +0x9b8 bit 10 is set, which no supported actor sets), and only the plain
/// actor-origin attachment (0x4000) is modelled; the other 0x4001..0x4009
/// attachments need the executable's bone-pair anchors (FUN_1403b5450).
fn camera_spheres(entries: &[object_collision::Entry]) -> Vec<HitShape> {
    entries
        .iter()
        .enumerate()
        .filter(|(_, e)| e.kind == 18 && e.bone == 0x4000 && e.radius > 0)
        .map(|(ordinal, e)| HitShape {
            ordinal,
            group: e.group,
            bone: 0x4000,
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
        if bone != 0x4000 && bone >= bones {
            return Err(format!("collision shape {ordinal} bone outside skeleton"));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_body_centre_codes_take_the_first_live_obj_and_kind_nine_entries() {
        let entry =
            |kind: u8, group: u8, position: [i16; 3], height: i16| object_collision::Entry {
                kind,
                group,
                bone: 0x4000,
                position,
                position_height: height,
                parts: 0,
                argument: 0,
                shape: 0,
                radius: 50,
                height: 0,
            };
        let entries = [
            entry(1, 1, [0, 0, 0], 300),
            entry(1, 0, [10, -20, 30], 90),
            entry(9, 0, [0, 0, 0], 120),
        ];
        // Group 1 is off, so the second OBJ entry is the body centre; the
        // engine's +y down and x flip become the scene frame.
        let [body, heal] = centre_offsets(&entries, 1);
        assert_eq!(body, Vec3::new(-10., 110., 30.));
        assert_eq!(heal, Vec3::new(0., 120., 0.));
        // Without the entries both stay on the origin.
        assert_eq!(centre_offsets(&entries[..1], 1), [Vec3::ZERO; 2]);
    }
    fn entry(kind: u8, shape: u8) -> object_collision::Entry {
        object_collision::Entry {
            group: 0,
            parts: 0,
            argument: 1,
            kind,
            shape,
            bone: 0,
            position: [1, 2, 3],
            position_height: 0,
            radius: 20,
            height: 25,
        }
    }
    #[test]
    fn preserves_non_sphere_dimensions_and_keeps_each_shapes_pool() {
        let mut entries = vec![
            entry(object_collision::HIT, 0),
            entry(object_collision::TARGET, 3),
        ];
        let (body, targets, _) = collision_shapes(&entries, 1).unwrap();
        assert_eq!(
            (body[0].shape, body[0].radius, body[0].height),
            (0, 20., 25.)
        );
        assert_eq!(targets.len(), 1);
        entries[0].parts = 1;
        let (body, ..) = collision_shapes(&entries, 1).unwrap();
        assert_eq!(body[0].parts, 1);
        entries[0].parts = 0;
        entries[0].bone = 1;
        assert!(collision_shapes(&entries, 1).is_err());
        entries[0].bone = 0;
        entries[0].shape = 2;
        let (body, ..) = collision_shapes(&entries, 1).unwrap();
        assert!(body.is_empty(), "a shape of no known kind hits nothing");
    }
    #[test]
    fn target_entries_with_argument_bit_0_are_listed_as_unlockable() {
        let mut entries = vec![
            entry(object_collision::TARGET, 0),
            entry(object_collision::HIT, 0),
            entry(object_collision::TARGET, 0),
            entry(object_collision::TARGET, 0),
        ];
        entries[2].argument = 0;
        entries[3].argument = 0x100;
        // Only the low byte's bit 0 counts, and only on TARGET entries.
        assert_eq!(unlockable_targets(&entries), [0]);
    }
    #[test]
    fn attack_window_is_half_open_and_rejects_nonfinite_time() {
        let w = AttackWindow {
            start: 4.,
            end: 8.,
            id: 1,
            group: 1,
            continues: false,
        };
        assert!(!w.active(3.));
        assert!(w.active(4.));
        assert!(w.active(7.9));
        assert!(!w.active(8.));
        assert!(!w.active(f32::NAN));
    }

    #[test]
    fn a_continuing_window_shares_the_hit_id_of_the_last_one_started() {
        let w = |start: f32, continues: bool| AttackWindow {
            start,
            end: start + 4.,
            id: 1,
            group: 1,
            continues,
        };
        // The second continues the first; the third starts afresh; the
        // fourth continues the third, the latest started before it.
        let windows = [w(0., false), w(2., true), w(6., false), w(9., true)];
        assert_eq!(hit_keys(&windows), [0, 0, 2, 2]);
        // A continuing window with none before it keeps its own.
        assert_eq!(hit_keys(&[w(3., true)]), [0]);
    }

    #[test]
    fn collision_pose_tracks_bone_root_policy_and_actor_transform() {
        let (body, targets, attacks) = collision_shapes(
            &[
                entry(object_collision::HIT, 3),
                entry(object_collision::TARGET, 0),
            ],
            1,
        )
        .unwrap();
        // Only kind-18 entries attached to the actor origin (0x4000) are live;
        // a plain bone stays inert without the actor flag.
        let mut root_sphere = entry(18, 3);
        root_sphere.bone = 0x4000;
        root_sphere.position = [0, 0, 200];
        root_sphere.position_height = 7;
        assert_eq!(
            origin_offset(Vec3::new(1., -200., -281.)),
            Vec3::new(-1., 200., -281.)
        );
        let spheres = camera_spheres(&[root_sphere, entry(18, 3), entry(object_collision::HIT, 3)]);
        assert_eq!(spheres.len(), 1);
        let data = EnemyCombat {
            camera: Vec::new(),
            spheres,
            object_id: 1,
            character: 1,
            enmp_id: 1,
            level: 1,
            stats: combat::TargetStats::enemy(100, 10000, 0, [100; 7], 20, 2),
            attacker: combat::AttackerStats::default(),
            sstm: actor_physics::Sstm::read(&[0; 0x48]).unwrap(),
            difficulty: combat::Difficulty::Standard,
            lock_range: 1000.,
            body,
            targets,
            attacks,
            exp: (0, 0),
            prize: None,
            atkp: Vec::new(),
            przt: Default::default(),
            object_type: 4,
            reactions: Vec::new(),
            default_groups: 1,
            unlockable_targets: Vec::new(),
            wall_radius: 0.,
            map_body: None,
            obj_shapes: Vec::new(),
            weight: 100.,
            centres: [Vec3::ZERO; 2],
            meshes: None,
            sheets: EnmpSheets {
                enmp: Default::default(),
                lvpm: Default::default(),
                battle_level: 1,
            },
            patn: Vec::new(),
        };
        let matrices = [Mat4::from_translation(Vec3::new(10., 20., 30.))];
        let pose = data
            .transform_shapes(
                &matrices,
                Vec3::new(5., 10., 15.),
                Vec3::new(100., 200., 300.),
                0.,
            )
            .unwrap();
        assert_eq!(pose.body[0].centre, Vec3::new(106., 212., 318.));
        assert_eq!(pose.targets[0].centre, pose.body[0].centre);
        // The origin attachment ignores the bone matrices and the removed
        // root, and follows the actor's position and yaw.
        assert_eq!(pose.spheres[0].centre, Vec3::new(100., 207., 500.));
        assert_eq!(pose.spheres[0].radius, 20.);
        let turned = data
            .transform_shapes(
                &matrices,
                Vec3::ZERO,
                Vec3::new(100., 200., 300.),
                std::f32::consts::FRAC_PI_2,
            )
            .unwrap();
        assert!((turned.spheres[0].centre - Vec3::new(300., 207., 300.)).length() < 1e-3);
        assert!(
            data.transform_shapes(&[], Vec3::ZERO, Vec3::ZERO, 0.)
                .is_err()
        );
        assert!(
            data.transform_shapes(&matrices, Vec3::ZERO, Vec3::ZERO, f32::NAN)
                .is_err()
        );
    }
}
