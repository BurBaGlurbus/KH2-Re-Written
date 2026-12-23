//! Starting the world map: the story flags argument, preparing the app
//! (`prepare`) and `main`.

use super::*;

pub(super) fn parse_story(spec: &str) -> Result<(u32, u32)> {
    let num = |s: &str| -> Result<u32> {
        let s = s.trim();
        Ok(match s.strip_prefix("0x") {
            Some(h) => u32::from_str_radix(h, 16)?,
            None => s.parse()?,
        })
    };
    let (a, b) = spec.split_once(':').ok_or("--story wants <first>:<last>")?;
    Ok((num(a)?, num(b)?))
}

/// What starts the world map, and what a flight or a Gummi menu hands back
/// to it.
#[derive(Clone, Debug, PartialEq)]
pub struct WorldMapOptions {
    /// The selected source: Steam root and manifest.
    pub root: PathBuf,
    pub manifest: PathBuf,
    /// `--from <world code>`: the world left (tt when not given).
    pub from: String,
    /// `--story <first>:<last>`: story flag ranges set.
    pub story: Vec<(u32, u32)>,
    pub load_only: bool,
    /// `--all-worlds`: the state the story ends with
    /// (`Progress::finish_story`).
    pub all_worlds: bool,
    pub autoplay: Option<PathBuf>,
    pub decide: bool,
    /// `--touch`: world points to mark touched (save points visited), as a
    /// save would hold them.
    pub touched: Vec<u32>,
    /// `--slot <n>:<state>`: a symbol slot's state (save +0x4158 + n − 1),
    /// as a save would hold it (the Gummi routes use slots 1..=9).
    pub slots: Vec<(usize, u8)>,
    /// `--event <id>`: libretto-wm.bar events played after the queued ones.
    pub events: Vec<u32>,
    /// `--at <x>,<z>`: the cursor starts at this ground position instead.
    pub at: Option<[f32; 2]>,
    /// `--field <test-room config>`: the config whose sources a landing's
    /// field uses.
    pub field: Option<PathBuf>,
    /// `--seen`: world-event bits to mark seen (FUN_1403deab0), as a save
    /// would hold them.
    pub seen: Vec<u32>,
    /// `--play-time <h>:<m>`: the total play time a save would hold (save
    /// +0x2444), in frames.
    pub play_time: u32,
    /// `--world-time <world>:<h>:<m>`: each world's own play time (save
    /// +0x244c + 4 × world), in frames.
    pub world_times: [u32; 19],
    /// `--load-image <save>`: a save to start from (read as the map
    /// decodes).
    pub load_image: Option<PathBuf>,
    /// `--save-dump <file>`: a landing's save also goes there (tests).
    pub save_dump: Option<PathBuf>,
    /// `--gummi-result`: a flight's result (route, level, EX, score, best
    /// medal, destroyed, rank, rank up, end).
    pub gummi_result: Option<[u32; 9]>,
    /// `--gummi-found`: the treasure bits a flight found (its DAT_140af5330
    /// list).
    pub gummi_found: Vec<u32>,
    /// `--gummi-settings`: the flight's pause settings (DAT_1409ba860 bits
    /// 0..2), which FUN_1401e2080 wrote into the save.
    pub gummi_settings: Option<u8>,
    /// `--gummi-advice`: the advice a flight's opening showed
    /// (FUN_1402c7e70's bits).
    pub gummi_advice: Vec<u32>,
    /// `--gummi-plan` / `--gummi-custom`: the ship the flight flew, so Retry
    /// flies it again.
    pub gummi_plan: Option<i16>,
    pub gummi_custom: Option<usize>,
}

impl WorldMapOptions {
    /// The world map of this source with nothing else set.
    pub fn new(root: PathBuf, manifest: PathBuf) -> Self {
        Self {
            root,
            manifest,
            from: "tt".to_owned(),
            story: Vec::new(),
            load_only: false,
            all_worlds: false,
            autoplay: None,
            decide: false,
            touched: Vec::new(),
            slots: Vec::new(),
            events: Vec::new(),
            at: None,
            field: None,
            seen: Vec::new(),
            play_time: 0,
            world_times: [0; 19],
            load_image: None,
            save_dump: None,
            gummi_result: None,
            gummi_found: Vec::new(),
            gummi_settings: None,
            gummi_advice: Vec::new(),
            gummi_plan: None,
            gummi_custom: None,
        }
    }

    /// `wm`'s command line: `<Steam-root> <manifest>` and options.
    pub fn from_args(args: &[PathBuf]) -> std::result::Result<Self, String> {
        let [root, manifest, flags @ ..] = args else {
            return Err("usage: kh2fm wm <Steam-root> <manifest> [--from <world code>] [--story <first>:<last>]... [--touch <world point>,...] [--seen <world-event bit>,...] [--slot <n>:<state>]... [--at <x>,<z>] [--event <id>]... [--field <test-room config>] [--play-time <h>:<m>] [--world-time <world>:<h>:<m>]... [--all-worlds] [--load-only] [--autoplay <new-capture-dir> [--decide]]".into());
        };
        let mut o = Self::new(root.clone(), manifest.clone());
        o.add_flags(flags)?;
        Ok(o)
    }

    /// The options after the two paths.
    pub fn add_flags(&mut self, flags: &[PathBuf]) -> std::result::Result<(), String> {
        self.read_flags(flags).map_err(|e| e.to_string())
    }

    /// Unattended (captures): the window stays behind the owner's.
    pub fn unattended(&self) -> bool {
        self.autoplay.is_some()
    }

    /// This map as a flight or the Gummi menu's World Map hands it back:
    /// all but the save and a flight's result.
    pub fn handed_back(&self) -> Self {
        Self {
            load_image: None,
            gummi_result: None,
            gummi_found: Vec::new(),
            gummi_settings: None,
            gummi_advice: Vec::new(),
            gummi_plan: None,
            gummi_custom: None,
            ..self.clone()
        }
    }

    fn read_flags(&mut self, flags: &[PathBuf]) -> Result<()> {
        let o = self;
        let mut options = flags.iter();
        while let Some(option) = options.next() {
            let mut value = || -> Result<String> {
                Ok(options
                    .next()
                    .and_then(|v| v.to_str())
                    .ok_or("option value absent")?
                    .to_owned())
            };
            match option.to_str() {
                Some("--from") => o.from = value()?,
                Some("--story") => o.story.push(parse_story(&value()?)?),
                Some("--load-only") => o.load_only = true,
                Some("--all-worlds") => o.all_worlds = true,
                Some("--autoplay") => o.autoplay = Some(PathBuf::from(value()?)),
                Some("--decide") => o.decide = true,
                Some("--event") => {
                    let v = value()?;
                    let v = v.trim();
                    o.events.push(match v.strip_prefix("0x") {
                        Some(h) => u32::from_str_radix(h, 16)?,
                        None => v.parse()?,
                    });
                }
                Some("--slot") => {
                    let v = value()?;
                    let (n, s) = v.split_once(':').ok_or("--slot wants <n>:<state>")?;
                    o.slots.push((n.trim().parse()?, s.trim().parse()?));
                }
                Some("--at") => {
                    let v = value()?;
                    let (x, z) = v.split_once(',').ok_or("--at wants <x>,<z>")?;
                    o.at = Some([x.trim().parse()?, z.trim().parse()?]);
                }
                Some("--field") => o.field = Some(PathBuf::from(value()?)),
                Some("--load-image") => o.load_image = Some(PathBuf::from(value()?)),
                Some("--save-dump") => o.save_dump = Some(PathBuf::from(value()?)),
                Some("--gummi-result") => {
                    let v = value()?;
                    let n: Vec<u32> = v
                        .split(':')
                        .map(|p| p.trim().parse::<u32>())
                        .collect::<std::result::Result<_, _>>()?;
                    o.gummi_result = Some(std::array::from_fn(|k| n.get(k).copied().unwrap_or(0)));
                }
                Some("--gummi-found") => {
                    for b in value()?.split(',').filter(|b| !b.trim().is_empty()) {
                        o.gummi_found.push(b.trim().parse()?);
                    }
                }
                Some("--gummi-settings") => o.gummi_settings = Some(value()?.trim().parse()?),
                Some("--gummi-plan") => o.gummi_plan = Some(value()?.trim().parse()?),
                Some("--gummi-custom") => o.gummi_custom = Some(value()?.trim().parse()?),
                Some("--gummi-advice") => {
                    for id in value()?.split(',').filter(|b| !b.trim().is_empty()) {
                        o.gummi_advice.push(id.trim().parse()?);
                    }
                }
                Some("--seen") => {
                    for b in value()?.split(',') {
                        let b = b.trim();
                        o.seen.push(match b.strip_prefix("0x") {
                            Some(h) => u32::from_str_radix(h, 16)?,
                            None => b.parse()?,
                        });
                    }
                }
                Some("--play-time") => {
                    let v = value()?;
                    let (h, m) = v.split_once(':').ok_or("--play-time wants <h>:<m>")?;
                    let (h, m): (u32, u32) = (h.trim().parse()?, m.trim().parse()?);
                    o.play_time = (h * 3600 + m * 60) * 60;
                }
                Some("--world-time") => {
                    let v = value()?;
                    let mut it = v.split(':').map(|x| x.trim().parse::<u32>());
                    let (Some(Ok(w)), Some(Ok(h)), Some(Ok(m))) = (it.next(), it.next(), it.next())
                    else {
                        return Err("--world-time wants <world>:<h>:<m>".into());
                    };
                    if let Some(t) = o.world_times.get_mut(w as usize) {
                        *t = (h * 3600 + m * 60) * 60;
                    }
                }
                Some("--touch") => {
                    for p in value()?.split(',') {
                        o.touched.push(p.trim().parse()?);
                    }
                }
                _ => return Err("unknown world map option".into()),
            }
        }
        Ok(())
    }
}

/// Decodes the world map for the host (`crate::host`).
pub fn prepare(options: WorldMapOptions) -> Result<crate::host::Part> {
    // The save to start from, read here on the load worker; a flight's
    // pause settings and advice go into it.
    let mut load_image = match &options.load_image {
        Some(path) => Some(crate::test_room::game_save::read_image(path)?),
        None => None,
    };
    if let Some(image) = load_image.as_mut()
        && (options.gummi_settings.is_some() || !options.gummi_advice.is_empty())
    {
        let mut bytes = image.bytes().to_vec();
        if let Some(bits) = options.gummi_settings {
            ::gummi::record::set_settings(&mut bytes, bits);
        }
        for &id in &options.gummi_advice {
            ::gummi::advice::set_seen(&mut bytes, id);
        }
        image.set_slice(0, &bytes);
        image.seal();
    }
    let launch = options.handed_back();
    let WorldMapOptions {
        root,
        manifest,
        mut from,
        mut story,
        load_only,
        all_worlds,
        autoplay,
        decide,
        touched,
        slots,
        events: extra_events,
        at,
        field,
        seen,
        mut play_time,
        mut world_times,
        load_image: load_image_path,
        save_dump,
        gummi_result: gummi_return,
        gummi_found,
        gummi_plan,
        gummi_custom,
        ..
    } = options;
    let args = [root, manifest];
    let sandbox = crate::sandbox::on();
    if sandbox {
        story.clear();
    } else if story.is_empty() && load_image.is_none() {
        story.push(DEFAULT_STORY);
    }
    // A save's clock, and the world the player left (FUN_140154e20 keeps it
    // as the entrance). A save on the map itself enters at its own entrance
    // (a route's, 13..=21, after the Gummi menu or a flight: FUN_140153160).
    let mut map_entrance = None;
    if let Some(image) = &load_image {
        use save::slots::field as save_field;
        let p = save::state::Persistent::read(image);
        play_time = p.play_frames;
        world_times = p.world_frames;
        let world = image.u8_at(save_field::WORLD);
        if world == world_state::WORLD_MAP {
            map_entrance = Some(image.u8_at(save_field::ENTRANCE));
        }
        let left = if world == world_state::WORLD_MAP {
            world_state::WORLD_MAP_ENTRANCES
                .iter()
                .find(|&&(e, _)| e == image.u8_at(save_field::ENTRANCE))
                .map(|&(_, w)| w)
        } else {
            Some(world)
        };
        if let Some(code) = left.and_then(::area::progress::world_code) {
            code.clone_into(&mut from);
        }
    }
    let source = Arc::new(ProbeSource::bind_session(&args[0], &args[1])?);
    if let Some(dir) = &autoplay {
        source.output_path(&dir.join("world-map-00.png"))?;
        if !dir.is_dir() || std::fs::read_dir(dir)?.next().is_some() {
            return Err("autoplay capture directory must exist and be empty".into());
        }
    }
    let mut timer = crate::load_timer::LoadTimer::new();
    eprintln!("Validating the selected KH2FM source, then loading the world map...");
    source.verify_session()?;
    let from_world = ::area::progress::world_index(&from).ok_or("unknown world code")?;
    let mut target = map_entrance.map_or_else(
        || world_state::world_map_entry(from_world),
        |e| world_state::Target::at(world_state::WORLD_MAP, 0, e),
    );
    // Beside a made world: the map's entrance 0, and the cursor at that
    // world's symbol.
    let made_route_from = made::route_entrance(&mut target);
    let made_from = made::entrance(&mut target);
    let mut src = AreaSource::open(Arc::clone(&source), &story)?;
    if let Some(image) = &load_image {
        crate::test_room::game_save::apply_progress(src.progress_mut(), image);
    }
    // [Test aid] A chained story run's landing (`KH2RW_WM_AUTOPLAY_LAND`
    // with `KH2RW_CHAIN=1`): the cursor starts beside the world the next
    // story step lands in, where a player would fly before landing.
    let story_world = (autoplay.is_some()
        && crate::save_files::chain_test()
        && visual::env::is_set("KH2RW_WM_AUTOPLAY_LAND"))
    .then(|| story_landing(&src))
    .flatten();
    if let Some(world) = story_world {
        eprintln!("Story landing aid: the cursor starts beside world {world} [scripted].");
        target = world_state::world_map_entry(world);
    }
    timer.mark("wm: source and landing");
    // --all-worlds opens every world, on top of a loaded save's state too.
    // The sandbox is already open, with no flag (`AreaSource::open`).
    if all_worlds && !sandbox {
        src.progress_mut().finish_story();
        story = src.progress().story_ranges();
    }
    let (room, mut loaded) = src
        .load(target.world, target.area, target.entrance, [-1; 3])
        .map_err(|e| format!("world map area: {e}"))?;
    let glow = src.glow(target.world, target.area);
    // FUN_14038cf20 → FUN_14038de90(0) → FUN_14038dc60: the queued world
    // events' scripts run on arrival; their world map events (#89) are
    // listed, not played.
    // FUN_1401e1ba0 state 0x10: a flight that reached its goal (result end
    // 0) marked its route's world event before the map came back.
    if let Some(r) = gummi_return.filter(|r| r[8] == 0)
        && let Ok(route) = u8::try_from(r[0])
    {
        src.progress_mut().mark_route_clear(route);
    }
    let before_world = src.progress().world.clone();
    let (mut events_queued, set) = src.progress_mut().play_queued_world_events();
    events_queued.extend(extra_events.iter().copied());
    let events = events_queued.clone();
    for &p in &touched {
        src.progress_mut().world.touch_point(p);
    }
    for &b in &seen {
        if let Some(w) = src.progress_mut().world.event_bits.get_mut(b as usize / 32) {
            *w |= 1 << (b % 32);
        }
    }
    for &(n, s) in &slots {
        if let Some(slot) = n
            .checked_sub(1)
            .and_then(|i| src.progress_mut().world.symbol_slots.get_mut(i))
        {
            *slot = s;
        }
    }
    timer.mark("wm: area");
    let mut library = Library::open(&source)?;
    let mut actors = Vec::new();
    let mut cursor = None;
    // The world map objects and their models: each model is read once, the
    // models on several threads (each with its own index handles), then
    // the objects are made in spawn order.
    let mut placed = Vec::new();
    let mut names: Vec<(String, Kind)> = Vec::new();
    for s in &loaded.spawns {
        let Some(entry) = src.object(s.entity.object) else {
            continue;
        };
        if entry.object_type != 0x11 {
            continue;
        }
        let kind = match entry.sub_type {
            0 => match objects::symbol(s.entity.object) {
                Some(e) => Kind::Symbol(*e),
                None => continue,
            },
            1 => Kind::Gumi(s.entity.arg1 as u8),
            2 => Kind::Cursor,
            _ => continue,
        };
        let name = String::from_utf8_lossy(&entry.model_name).into_owned();
        if !names.iter().any(|(n, _)| *n == name) {
            names.push((name.clone(), kind));
        }
        placed.push((s, entry.weight(), kind, name));
    }
    let read: Vec<ObjectRead> = visual::par::map_indexed(names.len(), |i| {
        let (name, kind) = &names[i];
        read_object(&source, name, *kind)
    })?;
    let mut models: HashMap<String, Loaded> = HashMap::new();
    let mut paxes: HashMap<String, Option<Arc<object_effect::Pax>>> = HashMap::new();
    let mut untextured = Vec::new();
    for ((name, _), (loaded_model, pax, failed)) in names.iter().zip(read) {
        if let Some(reason) = failed {
            untextured.push(serde_json::json!({"model": name, "reason": reason}));
        }
        models.insert(name.clone(), loaded_model);
        paxes.insert(name.clone(), pax);
    }
    for (s, weight, kind, name) in placed {
        let (model, motions, triggers, ranges, shapes, push) = &models[&name];
        if matches!(kind, Kind::Cursor) {
            cursor = Some(actors.len());
        }
        actors.push(Actor {
            live_sounds: Vec::new(),
            kind,
            model: model.clone(),
            motions: motions.clone(),
            triggers: triggers.clone(),
            ranges: ranges.clone(),
            push: push.clone(),
            weight,
            position: s.entity.position,
            yaw: s.yaw,
            motion: match kind {
                Kind::Symbol(_) => SYMBOL_CLOSED,
                _ => 0,
            },
            time: 0.,
            drawn: true,
            tint: [1.; 4],
            shapes: shapes.clone(),
            reacts: false,
            pax: paxes.get(&name).cloned().flatten(),
            hidden_parts: 0,
            clock: None,
            held: [None; 3],
            episode_effect: None,
            applied: (0, 0),
            blend: 0.,
        });
    }
    let cursor = cursor.ok_or("the world map has no cursor at this entrance")?;
    other_ships::add(&mut actors, cursor);
    if let Some([x, z]) = at {
        actors[cursor].position[0] = x;
        actors[cursor].position[2] = z;
    }
    // The cursor's movement block (FUN_14040a440 defaults, then the PRTY
    // record its objentry +0x4e names, FUN_14040a480).
    let system = library.read("03system.bin")?;
    timer.mark("wm: models");
    let system_bar = bar::read_bar(&system)?;
    let entry = |bytes: &[u8], table: &bar::BarInventory, name: &[u8; 4]| -> Result<Vec<u8>> {
        let e = table
            .entries
            .iter()
            .find(|e| e.name_bytes == *name)
            .ok_or("03system entry missing")?;
        Ok(bytes[e.offset as usize..e.offset as usize + e.size as usize].to_vec())
    };
    // 'cmd': 0x30-byte records {u16 id, u16 execute, u16, u8, u8, i32
    // text, u32 flags, ...} after a version and a count.
    let (commands, command_texts): (HashMap<u16, u16>, HashMap<u16, (u32, u32)>) = {
        let c = entry(&system, &system_bar, b"cmd\0")?;
        let n = u32::from_le_bytes(c.get(4..8).ok_or("cmd count")?.try_into()?) as usize;
        let records: Vec<(u16, u16, u32, u32)> = (0..n)
            .filter_map(|k| {
                let r = c.get(8 + k * 0x30..8 + k * 0x30 + 16)?;
                Some((
                    u16::from_le_bytes([r[0], r[1]]),
                    u16::from_le_bytes([r[2], r[3]]),
                    u32::from_le_bytes([r[8], r[9], r[10], r[11]]),
                    u32::from_le_bytes([r[12], r[13], r[14], r[15]]),
                ))
            })
            .collect();
        (
            records.iter().map(|&(id, exec, _, _)| (id, exec)).collect(),
            records
                .iter()
                .map(|&(id, _, text, flags)| (id, (text, flags)))
                .collect(),
        )
    };
    let pref = entry(&system, &system_bar, b"pref")?;
    let pref_bar = bar::read_bar(&pref)?;
    let sstm_bytes = entry(&pref, &pref_bar, b"sstm")?;
    let sstm_offset = u32::from_le_bytes(sstm_bytes.get(4..8).ok_or("SSTM pointer")?.try_into()?);
    let sstm = sstm_bytes
        .get(sstm_offset as usize..)
        .and_then(actor_physics::Sstm::read)
        .ok_or("SSTM record truncated")?;
    // SSTM +0x4c: the manual lock's range (FUN_1403bea30).
    let lock_range = sstm_bytes
        .get(sstm_offset as usize + 0x4c..sstm_offset as usize + 0x50)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .ok_or("SSTM lock range absent")?;
    let mut params = ObjParams::defaults(sstm.fall_max);
    let mut dash_speed = 0.;
    let cursor_entry = src
        .object(objects::CURSOR)
        .ok_or("cursor objentry missing")?;
    let prty_index = cursor_entry.neo_moveset as i16 as i32;
    if prty_index != 0 {
        let prty = data::party_records::read_prty(&entry(&pref, &pref_bar, b"prty")?)?;
        let offset =
            actor_physics::prty_offset(&prty.offsets, prty_index).ok_or("PRTY record absent")?;
        let record = prty
            .records
            .iter()
            .find(|r| r.offset == offset && !r.overlaps_table)
            .ok_or("PRTY record absent")?;
        params.apply_prty(&record.words);
        // +0x24: ActionDash's speed (FUN_140563a70 / FUN_1405639e0).
        dash_speed = f32::from_bits(record.words[9]);
    }
    made::place(
        &mut actors,
        cursor,
        &src,
        &commands,
        made_from.as_ref(),
        at.is_some(),
    );
    made::place_routes(&mut actors, cursor, made_route_from.as_ref(), at.is_some());
    let body = map_body(&actors[cursor].shapes).unwrap_or(area::SORA_BODY);
    timer.mark("wm: system tables and area");
    let collision = Some(loaded.take_collision());
    let start = actors[cursor].position;
    let initial = Pose {
        eye: [start[0], start[1] - 2300., start[2] - 3000.],
        target: [start[0], start[1] - 500., start[2]],
        fov: world_map::camera::FOV_DEGREES.to_radians(),
    };
    let mut wm = WorldMap {
        actors,
        cursor,
        velocity: [0.; 2],
        sampler: Sampler::default(),
        params,
        camera: ObjCamera::new(initial),
        pose: initial,
        eh_symbol: None,
        collision,
        body,
        bg_mask: loaded.state.setup.bg_mask,
        hidden_bobs: Vec::new(),
        tick: 0,
        frames: 0,
        settled: 0,
        started: false,
        tick_frame: 0,
        stick: [0.; 3],
        right: [0.; 3],
        last_raw: 0,
        autoplay: autoplay.clone(),
        autoplay_decide: decide,
        story: super::story_aid::StoryAid::new(story_world),
        program_areas: library
            .read("07localset.bin")
            .ok()
            .and_then(|b| data::world_map::read_program_areas(&b).ok())
            .unwrap_or_default(),
        gummi_save: load_image.clone(),
        load_image_path,
        field: field.map(|arena| FieldHandoff {
            arena,
            root: args[0].clone(),
            manifest: args[1].clone(),
            story: story.iter().map(|&(a, b)| [a, b]).collect(),
            image: crate::test_room::game_save::story_image(
                src.progress(),
                load_image
                    .as_ref()
                    .unwrap_or(&save::data::SaveData::blank()),
            ),
            dump: save_dump,
        }),
        captures_taken: 0,
        capture_pending: false,
        log: Vec::new(),
        raw: 0,
        pad: controller::Pad::default(),
        reaction: None,
        reaction_cmd: None,
        landing: None,
        info: None,
        route_info: None,
        made_route: made_route_from.as_ref().map(|m| m.index),
        gummi: None,
        gummi_result: None,
        gummi_list: None,
        flight: None,
        ship_plans: gummi_plan.map(|p| [p, -1, -1]),
        ship_custom: gummi_custom,
        reenter: None,
        gummi_return,
        gummi_found,
        gummi_handout: Default::default(),
        launch,
        jump: None,
        commands,
        sounds: Vec::new(),
        sound_fades: Vec::new(),
        event_queue: events_queued.iter().copied().collect(),
        event: None,
        event_camera: None,
        window: None,
        fade: visual::fade::Fade::default(),
        after_world: None,
        tables: None,
        eh_flag: false,
        event_ticks: 0,
        scene: widgets::Scene::default(),
        archives: HashMap::new(),
        widget_models: Vec::new(),
        voices: Vec::new(),
        map_pax: loaded.pax.clone(),
        fx_requests: Vec::new(),
        next_fx: 0,
        sound_stops: Vec::new(),
        sound_mutes: Vec::new(),
        new_worlds: Vec::new(),
        events_ended: false,
        riding: false,
        action: Action::Ship,
        dash_speed,
        lock_range,
        lock: None,
        lock_camera: None,
        cursor_fx: [None; 3],
        floor: 0,
        command_texts,
        command: None,
        reticle: lock_on::Reticle::default(),
        reticle_draw: None,
        total: None,
        play_time,
        leaving: None,
        leaving_by: None,
        wall: (0xffff, 0.),
        knock: None,
        pushed: false,
        camp_up: false,
        journal_request: false,
        devices: (true, None),
        world_times,
    };
    // The jump that opened the map was mode 1 (FUN_140154e20 → FUN_140152990
    // with flags | 1): the area fades in from black over n = 15
    // (FUN_1401561b0 → FUN_140156c90).
    wm.fade.fade_in(15, false);
    let progress = src.progress();
    // FUN_14038cf20 creates the objects before its task runs the queued
    // events' scripts: they show the state from before the scripts until
    // an event refreshes them (op 0x105 / 0x113).
    let eh_flag = progress.test(objects::EH_EFFECT_FLAG);
    apply_world_state(
        &mut wm,
        &before_world,
        progress.world_tables(),
        eh_flag,
        loaded.bobs.placements.len(),
    );
    if wm.event_queue.is_empty() {
        apply_world_state(
            &mut wm,
            &progress.world,
            progress.world_tables(),
            eh_flag,
            loaded.bobs.placements.len(),
        );
    }
    wm.after_world = Some(progress.world.clone());
    wm.tables = progress.world_tables().cloned();
    wm.eh_flag = eh_flag;
    let records: Vec<_> = progress
        .world
        .records
        .iter()
        .map(|r| (r.state, r.landing_set, r.flags))
        .collect();
    let summary = serde_json::json!({"event":"world_map_loaded","entrance":target.entrance,
        "from":from,"story":story,"queued_events":events,"draw_group_set":set,
        "records":records,"symbol_slots":progress.world.symbol_slots,
        "bg_mask":format!("{:#018x}",wm.bg_mask),
        "hidden_map_objects":wm.hidden_bobs.iter().enumerate().filter(|(_, h)| **h).map(|(i, _)| i).collect::<Vec<_>>(),
        "actors":wm.actors.iter().map(|a| serde_json::json!({
            "kind":match a.kind { Kind::Cursor => "cursor".to_owned(), Kind::Symbol(e) => format!("symbol {:#x} world {}", e.object, e.world), Kind::Gumi(r) => format!("gumi {r}"), Kind::Other(s) => format!("player {s}") },
            "drawn":a.drawn,"reacts":a.reacts,"yaw":a.yaw,"motion":a.motion,"motions":a.motions.keys().collect::<Vec<_>>(),"position":a.position,
            "close":a.shapes.iter().filter(|s| s.kind == 7).map(|s| (s.position, s.radius, s.height)).collect::<Vec<_>>(),
            "target":a.shapes.iter().filter(|s| s.kind == object_collision::TARGET).map(|s| (s.position, s.radius)).collect::<Vec<_>>(),
            "push":a.push.iter().map(|s| (s.shape, s.position, s.radius, s.height)).collect::<Vec<_>>(),
            "reaction":a.shapes.iter().filter(|s| s.kind == object_collision::REACTION).map(|s| (shape_at(a, s), s.radius, s.argument)).collect::<Vec<_>>()})).collect::<Vec<_>>(),
        "cursor_motions":wm.actors[cursor].motions.iter().map(|(k, m)| (k, m.frame_window().ok())).collect::<Vec<_>>(),
        "cursor_params":{"walk":params.walk,"run":params.run,"turn":params.turn,"inertia":params.word10,"drag":params.word11,"prty":prty_index,"dash":wm.dash_speed,"lock_range":wm.lock_range},
        "body":{"radius":body.radius,"height":body.height,"offset":body.offset},
        "map_objects":loaded.bobs.placements.iter().enumerate().map(|(i, p)| serde_json::json!({
            "index":i,"model":p.model,"group":p.group,"at":p.translation.to_array().map(|v| v.round()),
            "shown":!wm.hidden_bobs[i] && wm.bg_mask >> p.group & 1 != 0})).collect::<Vec<_>>(),
        "untextured":untextured});
    timer.mark("wm: area state");
    println!("{summary}");
    let worlds: Vec<u8> = wm.actors.iter().filter_map(actor_world).collect();
    let routes: Vec<u8> = wm.actors.iter().filter_map(actor_route).collect();
    let ui = ui::Ui::load(
        &source,
        &mut library,
        &src,
        &worlds,
        &routes,
        load_image.as_ref().map(|i| i.bytes()),
    )?;
    // FUN_14038cf20 → FUN_14038e880: dk::WM_TOTAL_INFO at the area start.
    wm.total = Some(TotalInfo::new(
        &ui.layout.layout.sequences[world_map_menu::SEQUENCE],
    ));
    // The cursor's deck (FUN_1403f3ac0(mgr, 0, 0) → FUN_1403b2800(mgr, 10)):
    // a list deck of one row, rebuilt each tick (FUN_1403947a0).
    wm.command = ui.command.as_ref().map(|(name, sheet)| {
        let mut menu = CommandMenu::new(&sheet.sequence, Vec::new());
        menu.list = Some(vec![cursor::SELECTOR]);
        menu.list_mode = field_command_menu::WORLD_MAP_DECK;
        menu.layout_style = Some(field_command_menu::layout_style(name, true));
        menu
    });
    timer.mark("wm: menus");
    println!(
        "{}",
        serde_json::json!({"event":"hud_prepared",
            "command":ui.command.as_ref().map(|(n, s)| (n.clone(), s.sequence.groups.len())),
            "field":ui.field.as_ref().map(|(n, s)| (n.clone(), s.sequence.groups.len())),
            "dash":String::from_utf8_lossy(&ui.message(cursor::MSG_DASH)),
            "warp":String::from_utf8_lossy(&ui.message(cursor::MSG_WARP)),
            "land":String::from_utf8_lossy(&ui.message(0x46a5)),
            "route":String::from_utf8_lossy(&ui.message(0x46a6))})
    );
    wm.new_worlds = ui
        .worlds
        .iter()
        .filter(|(_, p)| p.episodes.iter().any(|e| e.new))
        .map(|(&w, _)| w)
        .collect();
    wm.new_worlds.sort_unstable();
    timer.mark("wm: hud");
    println!(
        "{}",
        serde_json::json!({"event":"effects_prepared","new_worlds":wm.new_worlds,
            "map_pax":wm.map_pax.as_ref().map(|p| p.elements.iter().map(|e| (e.id, e.group, e.effect_number, e.sound, e.category)).collect::<Vec<_>>()),
            "triggers":wm.actors.iter().map(|a| a.triggers.iter().map(|(m, l)| (*m, l.iter().map(|t| (t.0, t.1, t.2.clone())).collect::<Vec<_>>())).collect::<Vec<_>>()).collect::<Vec<_>>(),
            "objects":wm.actors.iter().map(|a| a.pax.as_ref().map(|p| (p.name.clone(), p.elements.iter().map(|e| (e.id, e.effect_number, e.flags, e.sound)).collect::<Vec<_>>()))).collect::<Vec<_>>()})
    );
    let prepared: Vec<_> = worlds
        .iter()
        .filter_map(|w| ui.worlds.get(w).map(|p| (w, p)))
        .map(|(w, p)| serde_json::json!({"world":w,"cells":p.grid.cells.iter().map(|c| c.map(|c| (c.point, c.picture, c.blocked.is_some()))).collect::<Vec<_>>(),
            "default":format!("{:?}",p.default_target),"episodes":p.episodes.len(),"visits":p.visits,"battle_level":p.battle_level,"name_bytes":p.name.len()}))
        .collect();
    timer.mark("wm: effects");
    println!(
        "{}",
        serde_json::json!({"event":"landing_prepared","worlds":prepared,
        "layout":{"props":ui.layout.layout.props.len(),"scenes":ui.layout.layout.scenes.len(),"images":ui.layout.image_sizes},
        "pictures":ui.pictures.len(),"ws_i":ui.ws_i.is_some()})
    );
    // The events' character scenes: each event's archive (op 0x101), its
    // voices, and the models its widgets show (op 0x102).
    let mut voice_files: Vec<((u32, u32), String)> = Vec::new();
    let mut widget_names: HashMap<u32, Option<Arc<InspectionModel>>> = HashMap::new();
    let mut scene_log = Vec::new();
    // The queued events, and those the land reaction may play.
    let mut scene_events = events.clone();
    scene_events.extend(objects::LAND_EVENTS.iter().map(|e| e.3));
    // The widgets' models, read ahead on several threads (each with index
    // handles of its own): the loop below reads each object's model the
    // first time it meets the object, one after another, which was most of
    // this step (T1320). The loop takes them in its own order, so an error
    // stops it where it did.
    let mut widget_reads: HashMap<u32, std::result::Result<_, String>> = {
        let mut wanted: Vec<(u32, String)> = Vec::new();
        for &id in &scene_events {
            let Some(script) = ui.events.get(&(id as u16)) else {
                continue;
            };
            for (_, object) in scene::widget_objects(script) {
                if let Some(entry) = src.object(object)
                    && !wanted.iter().any(|(o, _)| *o == object)
                {
                    wanted.push((
                        object,
                        String::from_utf8_lossy(&entry.model_name).into_owned(),
                    ));
                }
            }
        }
        let read = visual::par::map_indexed(wanted.len(), |i| {
            let read = Library::open(&source)
                .ok()
                .map(|mut l| read_model(&source, &mut l, &wanted[i].1).map_err(|e| e.to_string()));
            Ok::<_, std::convert::Infallible>(read)
        })
        .unwrap_or_else(|never| match never {});
        wanted
            .into_iter()
            .zip(read)
            .filter_map(|((object, _), read)| Some((object, read?)))
            .collect()
    };
    for &id in &scene_events {
        let Some(script) = ui.events.get(&(id as u16)) else {
            continue;
        };
        if script.contains(&events::Op::Archive) && !wm.archives.contains_key(&id) {
            let name = events::archive_name(id, scene::LANGUAGE);
            match library.read(&name) {
                Ok(bytes) => {
                    let archive = scene::read_archive(&bytes, &mut scene_log)?;
                    for (&entry, file) in &archive.voices {
                        voice_files.push(((id, entry), file.clone()));
                    }
                    scene_log.push(serde_json::json!({"event":"event_archive","id":id,
                        "name":name,"entries":archive.clips.len(),
                        "motions":archive.clips.iter().filter(|c| c.is_some()).count(),
                        "voices":archive.voices.len()}));
                    wm.archives.insert(id, archive);
                }
                Err(e) => scene_log.push(serde_json::json!({"event":"event_archive_absent",
                    "id":id,"name":name,"error":e.to_string()})),
            }
        }
        for (slot, object) in scene::widget_objects(script) {
            if wm
                .widget_models
                .iter()
                .any(|w| w.slot == slot && w.object == object)
            {
                continue;
            }
            if let std::collections::hash_map::Entry::Vacant(v) = widget_names.entry(object) {
                let model = match src.object(object) {
                    Some(entry) => {
                        let name = String::from_utf8_lossy(&entry.model_name).into_owned();
                        let (model, failed) = match widget_reads.remove(&object) {
                            Some(read) => read,
                            None => {
                                read_model(&source, &mut library, &name).map_err(|e| e.to_string())
                            }
                        }
                        .map_err(|e| format!("obj/{name}.mdlx: {e}"))?;
                        if let Some(reason) = failed {
                            untextured.push(serde_json::json!({"model": name, "reason": reason}));
                        }
                        model.map(Arc::new)
                    }
                    None => None,
                };
                v.insert(model);
            }
            if let Some(model) = widget_names[&object].clone() {
                let plays = model.textures.as_ref().map_or(0, |t| t.play.len());
                wm.widget_models.push(WidgetModel {
                    slot,
                    object,
                    model,
                    faces: vec![WidgetFace::default(); plays],
                });
            }
        }
    }
    timer.mark("wm: landing and scenes");
    println!(
        "{}",
        serde_json::json!({"event":"scenes_prepared","archives":scene_log,
        "widgets":wm.widget_models.iter().map(|w| (w.slot, format!("{:#x}", w.object))).collect::<Vec<_>>(),
        "voices":voice_files.len(),"untextured":untextured})
    );
    if load_only {
        return Ok(crate::host::Part::finished());
    }
    // The system sounds (se000) and the area's field BGM (its arif pair,
    // FUN_1403a5960), decoded on a worker thread as the title does.
    let mut banks = visual::sound::Banks::default();
    // se000 (menus) and se016 (op 0x105's 16008) [I: the banks the world
    // map loads were not traced; these are the ones its requests name].
    // se997: the Gummi menu's (FUN_140243bc0 loads it into slot 4).
    for bank in [
        "se/se000.win32.scd",
        "se/se016.win32.scd",
        "gumibattle/se/se997.win32.scd",
    ] {
        if let Ok(bytes) = library.read(bank) {
            banks.insert(bytes)?;
        }
    }
    // The banks the effects' own sounds name.
    let mut effect_banks: Vec<u32> = wm
        .map_pax
        .iter()
        .chain(wm.actors.iter().filter_map(|a| a.pax.as_ref()))
        .flat_map(|p| p.elements.iter())
        .filter(|e| e.sound > 0)
        .map(|e| e.sound as u32 / 1000)
        .collect();
    effect_banks.sort_unstable();
    effect_banks.dedup();
    for bank in effect_banks {
        if !banks.numbers().contains(&(bank as u16))
            && let Ok(bytes) = library.read(&format!("se/se{bank:03}.win32.scd"))
        {
            banks.insert(bytes)?;
        }
    }
    let texcommon = object_effect::read_dpd_file(&mut library, "effect/texcommon.dpd").ok();
    // The banks the widget motions' sound triggers name.
    let mut trigger_banks: Vec<u32> = wm
        .archives
        .values()
        .flat_map(|a| a.clips.iter().flatten())
        .flat_map(|c| c.sounds.iter().map(|&(_, id)| id / 1000))
        .collect();
    trigger_banks.sort_unstable();
    trigger_banks.dedup();
    for bank in trigger_banks {
        if banks.numbers().contains(&(bank as u16)) {
            continue;
        }
        if let Ok(bytes) = library.read(&format!("se/se{bank:03}.win32.scd")) {
            banks.insert(bytes)?;
        }
    }
    let mut voices = HashMap::new();
    for (key, file) in voice_files {
        match library
            .read(&file)
            .map_err(|e| e.to_string())
            .and_then(|b| crate::cutscene::decode_voice(&b).map_err(|e| e.to_string()))
        {
            Ok(clip) => {
                voices.insert(key, clip);
            }
            Err(e) => eprintln!("{file}: voice unreadable: {e}"),
        }
    }
    let music = match std::mem::take(&mut loaded.music.slots[0]) {
        Some(Some(bytes)) => Some(visual::sound::decode_music_in_background(bytes)),
        _ => None,
    };
    let output = match audio::Output::open() {
        Ok(o) => Some(o),
        Err(e) => {
            eprintln!("Sound output unavailable: {e}");
            None
        }
    };
    // The camp and journal from the field configuration (the launcher's
    // `--field`); without one START does nothing here.
    let camp = match &wm.field {
        Some(h) => match crate::test_room::world_map_camp::load(
            Arc::clone(&source),
            &h.arena,
            wm.autoplay.is_some(),
        ) {
            Ok(c) => Some(c),
            Err(e) => {
                eprintln!("Camp menu unavailable on the world map: {e}");
                None
            }
        },
        None => None,
    };
    let mut camp = camp;
    if let (Some(c), Some(h)) = (camp.as_mut(), wm.field.as_ref())
        && h.image.u8_at(save::slots::field::PARTY + 5) != 0
    {
        c.apply_save(&h.image);
    }
    timer.mark("wm: sounds, voices and camp");
    println!(
        "{}",
        serde_json::json!({"event":"camp_prepared","camp":camp.is_some()})
    );
    Ok(crate::host::Part::new(
        "Kingdom Hearts II Re:Written (world map; rewrite) | WASD/stick fly, F land, R lock on, Space dash/warp, Enter/Space/arrows/R/LShift menu, Esc exits",
        move |app| {
            // The 2D layer lies over the map's 3D view.
            visual::overlay::configure_camera(app.world_mut(), 1, true);
            app.insert_resource(CampHost(camp));
            app.init_resource::<crate::test_room::journal_model::JournalModelSlot>();
            app.insert_resource(wm)
                .insert_resource(AudioRes {
                    output,
                    banks,
                    music,
                    bgm_started: false,
                    voices,
                })
                .insert_resource(UiRes {
                    ui,
                    images: Vec::new(),
                    gummi_images: Vec::new(),
                    gummi_sprite_images: Vec::new(),
                    gummi_list_images: Vec::new(),
                    pictures: Vec::new(),
                    font: 0,
                    icon: 0,
                    window: None,
                    event_font: None,
                    white: 0,
                    command: None,
                    fiel: None,
                })
                .insert_resource(StartupRes(Some(Startup {
                    room,
                    area: loaded,
                    glow,
                })))
                .insert_resource(effects::Effects::new(texcommon))
                .init_resource::<PosedBones>()
                .insert_resource(Time::<Fixed>::from_hz(TICK_HZ))
                .insert_resource(ClearColor(Color::BLACK))
                .insert_resource(visual::frame_limit::FrameLimit::new(
                    visual::frame_limit::ORIGINAL_FPS,
                ))
                .add_systems(Startup, (refresh_clock, setup, setup_ui))
                .add_systems(
                    FixedUpdate,
                    (
                        read_stick,
                        tick,
                        other_ships::tick,
                        camp_tick,
                        effects_tick,
                        play_audio,
                    )
                        .chain(),
                )
                .add_systems(
                    Update,
                    (
                        apply_draw_groups,
                        present,
                        other_ships::shown,
                        present_made,
                        journal_model_present,
                        present_widgets,
                        widget_faces,
                        present_effects,
                        draw_ui,
                        finish,
                    )
                        .chain(),
                );
        },
    ))
}

/// Runs this program with its arguments; `interactive` = started from the
/// launcher menu.
pub fn main(args: Vec<PathBuf>, _interactive: bool) -> std::process::ExitCode {
    crate::host::run_program("wm", args)
}

/// The world the story's next unmet step is in (the story walk's first step
/// whose flag is clear): its landing, or the world it is played in.
fn story_landing(src: &AreaSource) -> Option<u8> {
    let walk = crate::test_room::story_drive::walk(src)?;
    let progress = src.progress();
    // Not before a step the story drive has passed (its floor): a step
    // a chain started part-way left unflagged is behind it.
    let floor = crate::test_room::story_drive::floor();
    let hop = walk.hops.iter().skip(floor).find(|h| {
        h.flag
            .filter(|&f| f >= 0)
            .is_some_and(|f| !progress.test(f as u32))
    })?;
    // (A step the walk has in a world, not on the map, is the world the
    // player lands on for it too: the Final Mix mushroom of the world just
    // left, say.)
    (hop.world != world_state::WORLD_MAP).then_some(hop.world)
}
