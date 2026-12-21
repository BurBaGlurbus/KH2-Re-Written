//! Field treasure chests (objentry type 10, YS::TREASURE_BOX: init
//! FUN_140402200, open FUN_1404025c0). A chest has no per-tick code of its own
//! and no script: it stands on a one-pose motion and the reaction search
//! offers its command 32 until it is opened.
use crate::npcs::{Anim, build_anim};
use bevy::prelude::*;
use data::model_inspection::InspectionModel;
use data::objentry::ObjectEntry;
use data::path_lookup::Library;
use data::probe_source::ProbeSource;
use data::{journal_table::Treasure, motion, object_collision};
use std::sync::Arc;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// The chest's motions (an RTN set: the id is the slot): closed, opened, opening.
const SLOTS: [usize; 3] = [151, 152, 153];

/// One object's model, poses and shapes.
pub struct ChestKind {
    pub model: InspectionModel,
    pub closed: Vec<Vec3>,
    pub opened: Vec<Vec3>,
    pub opening: Anim,
    /// The opening motion's frame triggers: sound 8 and effect 1.
    pub sounds: Vec<(u32, u32)>,
    pub effects: Vec<(u32, u16)>,
    /// The REACTION entry (command 32). Its centre is carried in `position`.
    pub reaction: object_collision::Entry,
    /// The TARGET entry the reaction command's marker stands on
    /// (`object_collision::target_for`, FUN_1403be0f0): F_EX030's and
    /// F_EX040's sit on the root, 20 and 40 up, where the REACTION entry's
    /// centre is 150 up.
    pub mark: Option<object_collision::Entry>,
    /// The first kind-1 shape: radius, height, centre height.
    pub body: [f32; 3],
    /// The object's own effects (`obj/F_EX030.a.us`).
    pub pax: Option<Arc<data::object_effect::Pax>>,
    /// The `.a.us` holds an event `00`: a big chest (FUN_140402460 +0xbf8).
    pub big: bool,
    /// That event's script (`re_f_ex040-00`).
    pub event: Option<Vec<u8>>,
    /// The opening motion's range 13, first and last frame: while it holds a
    /// big chest carries Sora (FUN_1403d9fe0(sora, chest, 0x4002, 1) and
    /// FUN_1403b4980's check of the holder's +0x18c bit 15).
    pub carry: Option<(u32, u32)>,
}

impl ChestKind {
    pub fn load(source: &ProbeSource, library: &mut Library, object: &ObjectEntry) -> Result<Self> {
        let model_name = String::from_utf8_lossy(&object.model_name).into_owned();
        let found = library
            .find(&format!("obj/{model_name}.mdlx"))
            .ok_or_else(|| format!("obj/{model_name}.mdlx is not installed"))?;
        let mut models = data::model_inspection::read_model_at(
            source,
            found.index,
            found.ordinal,
            found.name_hash,
        )?;
        if models.is_empty() {
            return Err("chest model has no mesh".into());
        }
        let mut model = models.remove(0);
        model.merge_parts_by_texture();
        let set_name = String::from_utf8_lossy(&object.animation_name).into_owned();
        let set = library
            .find(&format!(
                "obj/{}",
                if set_name.ends_with(".mset") {
                    set_name.clone()
                } else {
                    format!("{set_name}.mset")
                }
            ))
            .ok_or_else(|| format!("{set_name} motion set is not installed"))?;
        let mut read = motion::read_slots_each(
            source,
            set.index,
            set.ordinal,
            set.name_hash,
            SLOTS.as_slice(),
        )?
        .into_iter();
        let mut next = || -> Result<Arc<motion::SelectedMotion>> {
            read.next()
                .flatten()
                .map(Arc::new)
                .ok_or_else(|| "chest set lacks a motion".into())
        };
        let (closed, opened, opening) = (next()?, next()?, next()?);
        let pose = |m: &Arc<motion::SelectedMotion>| -> Result<Vec<Vec3>> {
            Ok(build_anim(&model, m, None)?
                .frames
                .into_iter()
                .next()
                .unwrap_or_default())
        };
        let closed_pose = pose(&closed)?;
        let opened_pose = pose(&opened)?;
        let sounds = crate::test_room::sound_triggers(&opening, -1);
        let effects = opening
            .triggers
            .iter()
            .flat_map(|t| &t.records.frames)
            .filter(|f| f.trigger == 1)
            .filter_map(|f| {
                Some((
                    f.frame.max(0) as u32,
                    u16::try_from(*f.parameters.first()?).ok()?,
                ))
            })
            .collect();
        // Range 13 (+0x18c bit 15, FUN_14040d810 case 0xd): what Sora rides
        // the big chest on.
        let carry = opening
            .triggers
            .iter()
            .flat_map(|t| &t.records.ranges)
            .find(|r| r.trigger == 13)
            .map(|r| (r.start_frame.max(0) as u32, r.end_frame.max(0) as u32));
        let opening = build_anim(&model, &opening, None)?;
        let archive = library.read_found(&found)?;
        let table = data::bar::read_bar(&archive)?;
        let collision = table
            .entries
            .iter()
            .find(|e| e.entry_type == 23 && e.size > 0)
            .map(|e| &archive[e.offset as usize..e.offset as usize + e.size as usize]);
        let shapes = collision
            .map(object_collision::read)
            .transpose()?
            .unwrap_or_default();
        let groups = collision
            .map(object_collision::default_groups)
            .transpose()?
            .unwrap_or(0);
        let reaction = shapes
            .iter()
            .find(|e| e.kind == object_collision::REACTION)
            .copied()
            .ok_or("chest has no REACTION shape")?;
        let mark = object_collision::target_for(&shapes, groups, reaction.group);
        let body = shapes
            .iter()
            .find(|e| e.kind == 1)
            .map_or([50., 30., 30.], |e| {
                [e.radius as f32, e.height as f32, e.position_height as f32]
            });
        let effect_file = format!("obj/{model_name}.a.us");
        let pax = data::object_effect::read_file_pax(library, &effect_file).map(Arc::new);
        let event = library.read(&effect_file).ok().and_then(|b| {
            let table = data::bar::read_bar(&b).ok()?;
            let e = table.entries.iter().find(|e| e.entry_type == 22)?;
            Some(
                b.get(e.offset as usize..e.offset as usize + e.size as usize)?
                    .to_vec(),
            )
        });
        let big = event.is_some();
        Ok(ChestKind {
            model,
            closed: closed_pose,
            opened: opened_pose,
            opening,
            sounds,
            effects,
            reaction,
            mark,
            body,
            pax,
            big,
            event,
            carry,
        })
    }
}

/// What the chest is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChestState {
    /// Not read yet: the save decides when the area starts.
    Unread,
    Closed,
    /// The opening motion, at this tick.
    Opening(u32),
    Opened,
}

pub struct Chest {
    pub kind: Arc<ChestKind>,
    pub object: u32,
    /// Scene position and yaw (facing (sin yaw, cos yaw)).
    pub position: Vec3,
    pub yaw: f32,
    /// FUN_1403a19c0: its `trsr` row: the item and the opened bit (0: none).
    pub item: Option<u16>,
    pub bit: u16,
    pub state: ChestState,
    /// [rewrite design] A code mod hides it (host API 1.18 `chest_hide`):
    /// not drawn and not to be opened.
    pub hidden: bool,
}

impl Chest {
    /// The vertex positions to show.
    pub fn pose(&self) -> &[Vec3] {
        match self.state {
            ChestState::Unread | ChestState::Closed => &self.kind.closed,
            ChestState::Opened => &self.kind.opened,
            ChestState::Opening(t) => {
                let frames = &self.kind.opening.frames;
                frames
                    .get(t as usize)
                    .or(frames.last())
                    .map_or(&self.kind.closed, |f| f)
            }
        }
    }
}

/// FUN_1403a19c0: the first `trsr` row of type 0 for this place and sub index.
pub fn row(treasures: &[Treasure], world: u8, area: u8, sub: u8) -> Option<&Treasure> {
    treasures
        .iter()
        .find(|t| t.kind == 0 && t.game_world == world && t.room == area && t.sub == sub)
}
