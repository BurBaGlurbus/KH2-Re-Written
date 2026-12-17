//! Reading the world map's models, motions, objects, shapes and collision
//! from the selected source.

use super::*;

pub(super) fn model_options() -> ModelOptions {
    ModelOptions {
        pose_profiles: vec![PoseProfile::Legacy],
        textures: true,
        texture_modes: vec![TextureMode::OriginalIndexed],
        uv_profiles: vec![UvProfile::Kkdf2IntegerTruncated],
    }
}

/// FUN_1403c7c50: a motion set whose BAR header word +0xc has bit 0 set
/// holds four variants per motion number; the world map's sets do not, so
/// the number is the entry index. Each motion comes with its frame triggers
/// (the ANB's type-16 entry): (60 Hz tick, trigger, parameters).
pub(super) fn read_motions(mset: &[u8], ids: &[u16]) -> Result<(MotionMap, TriggerMap, RangeMap)> {
    let table = bar::read_bar(mset)?;
    let variants = table.header_field_12 & 1 != 0;
    let mut out = HashMap::new();
    let mut triggers = HashMap::new();
    let mut ranges = HashMap::new();
    for &id in ids {
        let present = |slot: usize| {
            table
                .entries
                .get(slot)
                .is_some_and(|e| e.offset > 0 && e.size > 0)
        };
        let slot = if variants {
            motion::motion_set_index(present, id, false, false)
        } else {
            present(id as usize).then_some(id as usize)
        };
        let Some(slot) = slot else { continue };
        let e = &table.entries[slot];
        let anb = &mset[e.offset as usize..e.offset as usize + e.size as usize];
        let sel = motion::read_anb(anb, slot)?;
        let list: Vec<Trigger> = sel
            .triggers
            .iter()
            .flat_map(|t| &t.records.frames)
            .map(|f| (f.frame as f32, f.trigger, f.parameters.clone()))
            .collect();
        triggers.insert(id, Arc::new(list));
        let windows: Vec<Range> = sel
            .triggers
            .iter()
            .flat_map(|t| &t.records.ranges)
            .map(|r| (r.start_frame, r.end_frame, r.trigger))
            .collect();
        ranges.insert(id, Arc::new(windows));
        out.insert(id, Arc::new(sel.motion));
    }
    Ok((out, triggers, ranges))
}

/// A frame trigger: its tick, kind and parameters.
pub(super) type Trigger = (f32, u8, Vec<i16>);

pub(super) type MotionMap = HashMap<u16, Arc<InterpolatedMotion>>;

pub(super) type TriggerMap = HashMap<u16, Arc<Vec<Trigger>>>;

/// A range trigger: its start frame, end frame (-1 to the motion's end)
/// and kind.
pub(super) type Range = (i16, i16, u8);

pub(super) type RangeMap = HashMap<u16, Arc<Vec<Range>>>;

/// An object's model, or none when its archive holds only collision (the
/// Gummi route objects). A texture set the reader cannot decode yet leaves
/// the model untextured; the reason is returned for the run's log.
pub(super) fn read_model(
    source: &ProbeSource,
    library: &mut Library,
    name: &str,
) -> Result<(Option<InspectionModel>, Option<String>)> {
    let found = library
        .find(&format!("obj/{name}.mdlx"))
        .ok_or_else(|| format!("obj/{name}.mdlx is not installed"))?;
    let archive = library.read_found(&found)?;
    if !bar::read_bar(&archive)?
        .entries
        .iter()
        .any(|e| e.entry_type == 4)
    {
        return Ok((None, None));
    }
    let items = [ModelItem {
        index: found.index.into(),
        ordinal: found.ordinal,
        name_hash: found.name_hash,
    }];
    let mut options = model_options();
    let (mut models, untextured) = match model_inspection::read_models(source, &items, &options) {
        Ok(models) => (models, None),
        Err(e) => {
            options.textures = false;
            (
                model_inspection::read_models(source, &items, &options)?,
                Some(e.to_string()),
            )
        }
    };
    Ok(((!models.is_empty()).then(|| models.remove(0)), untextured))
}

/// How a mesh group draws, from its header word 0: bit 0 puts it in the
/// translucent pass and bit 21 makes that pass additive. [I: the bit
/// meanings follow the community model layout; the PC renderer's reader is
/// not traced yet. The world symbols' glow cards set both.]
pub(super) fn blend(attributes: u32) -> AlphaMode {
    if attributes & 1 == 0 {
        AlphaMode::Opaque
    } else if attributes >> 21 & 1 != 0 {
        AlphaMode::Add
    } else {
        AlphaMode::Blend
    }
}

/// An object's own effects: the PAX (BAR type 18) of its `obj/<name>.a.us`.
pub(super) fn read_object_pax(library: &mut Library, name: &str) -> Option<object_effect::Pax> {
    object_effect::read_file_pax(library, &format!("obj/{name}.a.us"))
}

/// A world map object's model, motions with their triggers and ranges,
/// collision and push shapes (`Loaded`), its PAX and why its textures could
/// not be read.
pub(super) type Loaded = (
    Option<Arc<InspectionModel>>,
    MotionMap,
    TriggerMap,
    RangeMap,
    Vec<object_collision::Entry>,
    Vec<object_collision::Entry>,
);

pub(super) type ObjectRead = (Loaded, Option<Arc<object_effect::Pax>>, Option<String>);

/// The motions each kind of world map object plays (FUN_140393f50's
/// classes).
pub(super) fn object_motions(kind: Kind) -> &'static [u16] {
    match kind {
        Kind::Cursor | Kind::Other(_) => &[
            CURSOR_IDLE,
            CURSOR_FAST,
            CURSOR_RIDE,
            cursor::MOTION_DASH,
            cursor::MOTION_WARP,
        ],
        Kind::Symbol(_) => &[0, SYMBOL_CLOSED, SYMBOL_OPEN],
        Kind::Gumi(_) => &[0],
    }
}

/// Reads object `name` (its own index handles, so several can run at
/// once).
pub(super) fn read_object(
    source: &ProbeSource,
    name: &str,
    kind: Kind,
) -> std::result::Result<ObjectRead, String> {
    let mut library = Library::open(source).map_err(|e| e.to_string())?;
    let (model, failed) =
        read_model(source, &mut library, name).map_err(|e| format!("obj/{name}.mdlx: {e}"))?;
    let (motions, triggers, ranges) = match library.find(&format!("obj/{name}.mset")) {
        Some(f) => {
            let bytes = library.read_found(&f).map_err(|e| e.to_string())?;
            read_motions(&bytes, object_motions(kind)).map_err(|e| e.to_string())?
        }
        None => (HashMap::new(), HashMap::new(), HashMap::new()),
    };
    let archive = library.read(&format!("obj/{name}.mdlx")).ok();
    let shapes = archive.as_deref().map(read_shapes).unwrap_or_default();
    let push = archive.as_deref().map(read_push_shapes).unwrap_or_default();
    let pax = read_object_pax(&mut library, name).map(Arc::new);
    Ok((
        (model.map(Arc::new), motions, triggers, ranges, shapes, push),
        pax,
        failed,
    ))
}

/// An object's collision shapes (its BAR type-23 entry).
pub(super) fn read_shapes(archive: &[u8]) -> Vec<object_collision::Entry> {
    collision_table(archive).map_or_else(Vec::new, |(shapes, _)| shapes)
}

/// The collision table's entries and default group mask.
pub(super) fn collision_table(archive: &[u8]) -> Option<(Vec<object_collision::Entry>, u32)> {
    let table = bar::read_bar(archive).ok()?;
    let e = table.entries.iter().find(|e| e.entry_type == 23)?;
    let bytes = archive.get(e.offset as usize..e.offset as usize + e.size as usize)?;
    Some((
        object_collision::read(bytes).ok()?,
        object_collision::default_groups(bytes).ok()?,
    ))
}

/// FUN_14040a9e0(obj, table, 1): the push shapes, kind 1 in the table's
/// default groups.
pub(super) fn read_push_shapes(archive: &[u8]) -> Vec<object_collision::Entry> {
    collision_table(archive).map_or_else(Vec::new, |(shapes, groups)| {
        shapes
            .into_iter()
            .filter(|c| c.kind == 1 && groups >> (c.group & 31) & 1 != 0)
            .collect()
    })
}

/// The map body of an object: its object-collision entry of kind 4 (the
/// cursor's is the same as Sora's: r 90, h 90, centre 115 up).
pub(super) fn map_body(shapes: &[object_collision::Entry]) -> Option<Body> {
    let s = shapes.iter().find(|s| s.kind == 4)?;
    Some(Body {
        radius: s.radius as f32,
        height: s.height as f32,
        offset: s.position_height as f32,
        mode: 1,
        class: 0,
    })
}
