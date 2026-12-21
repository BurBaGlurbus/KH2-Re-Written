//! Opening and loading an area from the selected source: the source itself,
//! forks for background loads, the area's load, its kinds and townspeople.

use super::*;

/// A progress with the installed flag scripts and tables and no flag set:
/// 00progress.bin's scripts and `dsa`, 00battle.bin's `btlv` and the world
/// map tables. `AreaSource::open` sets the story's flags on it; the ending
/// sets the clear's on a save's state (`ending::write_clear`).
pub(crate) fn story_progress(library: &mut Library) -> Result<Progress> {
    let progress_bytes = library.read("00progress.bin")?;
    let table = bar::read_bar(&progress_bytes)?;
    let scripts = progress::WORLDS
        .iter()
        .map(|code| {
            let mut name = [0u8; 4];
            name[..2].copy_from_slice(code.as_bytes());
            table
                .entries
                .iter()
                .find(|e| e.name_bytes == name)
                .and_then(|e| {
                    progress_bytes
                        .get(e.offset as usize..e.offset as usize + e.size as usize)
                        .map(<[u8]>::to_vec)
                })
        })
        .collect();
    let mut progress = Progress::new(scripts);
    if let Some(e) = table.entries.iter().find(|e| e.name_bytes[..3] == *b"dsa")
        && let Some(b) = progress_bytes.get(e.offset as usize..e.offset as usize + e.size as usize)
    {
        progress.set_dsa(b);
    }
    // 00battle.bin 'btlv': what the story adds to each world's enemy level.
    if let Some(rows) = library.read("00battle.bin").ok().and_then(|b| {
        let table = data::bar::read_bar(&b).ok()?;
        let e = table.entries.iter().find(|e| e.name_bytes == *b"btlv")?;
        let bytes = b.get(e.offset as usize..e.offset as usize + e.size as usize)?;
        progress::read_battle_rows(bytes)
    }) {
        progress.set_battle_rows(rows);
    }
    // The world map tables (FUN_14039acd0, FUN_1403f1470, FUN_1403f2250):
    // with them a flag set also runs the link table and marks world
    // events, and a new game first runs world event 0 (FUN_1403df060).
    if let (Ok(landing), Ok(points)) = (
        library.read("70landing.bar"),
        library.read("00worldpoint.bin"),
    ) && let Ok(tables) = WorldTables::read(&progress_bytes, &landing, &points)
    {
        progress.set_world_tables(Arc::new(tables));
        progress.start_world_events();
    }
    Ok(progress)
}

impl AreaSource {
    /// Opens the indexes and sets story flags `first..=last` of the world in
    /// ascending order (FUN_14039afc0 each), which fixes every area's
    /// programs for that point of the story.
    pub fn open(source: Arc<ProbeSource>, story: &[(u32, u32)]) -> Result<Self> {
        let mut library = Library::open(&source)?;
        // The developers' names, for the debug menu and the logs.
        crate::dev_names::load(&mut library);
        let mut progress = story_progress(&mut library)?;
        // The sandbox sets no story flag (crate::sandbox).
        let story = if crate::sandbox::on() { &[] } else { story };
        for &(first, last) in story {
            for flag in first..=last {
                if !progress.test(flag) {
                    progress.set(flag);
                }
            }
        }
        // Outside New Game's story every area is reachable: no story-blocked
        // destination. In the story the flag scripts' blocks (ops 2 to 5) and
        // world 0x10's table (FUN_1403a53a0) stand, as in the game.
        if !crate::story::on() {
            progress.unblock_all();
        }
        if crate::sandbox::on() {
            progress.open_sandbox();
        }
        let objects = objentry::read(&library.read("00objentry.bin")?)?;
        let object_index = objects
            .iter()
            .enumerate()
            .map(|(i, o)| (o.object_id, i))
            .collect();
        // place.bin: per world (type-2 entry named by the world code) a
        // table of {u16 message, u16 offset}, one record per area; the text
        // is a sys.bar message.
        let mut place_names = HashMap::new();
        let mut unknown_place = Vec::new();
        if let Ok(place) = library.read("msg/us/place.bin")
            && let Ok(table) = bar::read_bar(&place)
            && let Some(sys) = library.find("msg/us/sys.bar")
        {
            let mut keys = Vec::new();
            let mut ids = Vec::new();
            // (A made world's rooms are named as the game's are: its mod
            // adds the world's entry.)
            for (world, code) in data::worlds::codes().iter().enumerate() {
                let Some(rows) = table
                    .entries
                    .iter()
                    .find(|e| e.entry_type == 2 && e.name_bytes[..2] == *code.as_bytes())
                    .and_then(|e| {
                        place.get(e.offset as usize..e.offset as usize + e.size as usize)
                    })
                else {
                    continue;
                };
                for (area, r) in rows.as_chunks::<4>().0.iter().enumerate() {
                    keys.push((world as u8, area as u8));
                    ids.push(u16::from_le_bytes([r[0], r[1]]) as u32);
                }
            }
            ids.push(0x82b8);
            if let Ok(texts) =
                hud::load_messages_optional(&source, sys.index, sys.ordinal, sys.name_hash, &ids)
            {
                for (&key, t) in keys.iter().zip(&texts) {
                    if let Some(t) = t {
                        place_names.insert(key, t.clone());
                    }
                }
                unknown_place = texts.last().cloned().flatten().unwrap_or_default();
            }
        }
        let rooms = data::worlds::codes()
            .iter()
            .map(|code| {
                (0..progress::AREAS_PER_WORLD as u8)
                    .filter(|n| library.find(&format!("map/{code}{n:02}.map")).is_some())
                    .collect()
            })
            .collect();
        // 03system.bin, read and its BAR table parsed once for its four tables.
        let system = library.read("03system.bin").ok();
        let system_table = system.as_deref().and_then(|sys| bar::read_bar(sys).ok());
        let system_entry = |name: &[u8; 4]| -> Option<&[u8]> {
            let (sys, table) = (system.as_deref()?, system_table.as_ref()?);
            let e = table.entries.iter().find(|e| e.name_bytes == *name)?;
            sys.get(e.offset as usize..e.offset as usize + e.size as usize)
        };
        let arif = system_entry(b"arif")
            .map(<[u8]>::to_vec)
            .unwrap_or_default();
        let members = system_entry(b"memt")
            .and_then(|bytes| MemberTable::read(bytes).ok())
            .unwrap_or_default();
        let commands = system_entry(b"cmd\0")
            .and_then(|bytes| data::command_table::read(bytes).ok())
            .into_iter()
            .flatten()
            .map(|c| (c.id, (c.execute, c.argument)))
            .collect();
        let program_areas = library
            .read("07localset.bin")
            .ok()
            .and_then(|b| data::world_map::read_program_areas(&b).ok())
            .unwrap_or_default();
        let treasures = system_entry(b"trsr")
            .and_then(|bytes| data::journal_table::read_treasures(bytes).ok())
            .unwrap_or_default();
        let pieces = library
            .read("15jigsaw.bin")
            .ok()
            .and_then(|b| data::journal_table::read_pieces(&b).ok())
            .unwrap_or_default();
        Ok(Self {
            source,
            library,
            progress,
            commands,
            program_areas,
            members,
            treasures,
            pieces,
            arif,
            last_pair: None,
            place_names,
            rooms,
            unknown_place,
            reasons: HashMap::new(),
            objects,
            object_index,
            kinds: Vec::new(),
            kind_index: HashMap::new(),
            kind_programs: Vec::new(),
            kind_base: 0,
            rng: ScriptRandom::default(),
            language: "us",
        })
    }

    /// A copy that loads the next area off the main thread: its own open
    /// indexes and the same story, random and music state. `adopt` takes
    /// the copy's state back once its load is done.
    ///
    /// The state is copied now; the indexes are opened by
    /// `UnopenedFork::open` on the thread that loads with it (each open
    /// reads and checks an index file, which a door's frame should not
    /// wait for).
    pub fn fork(&self) -> UnopenedFork {
        let source = Arc::clone(&self.source);
        let progress = self.progress.clone();
        let objects = self.objects.clone();
        let object_index = self.object_index.clone();
        let kind_index = self.kind_index.clone();
        let kind_programs = self.kind_programs.clone();
        let treasures = self.treasures.clone();
        let pieces = self.pieces.clone();
        let kind_base = self.kind_base + self.kinds.len();
        let rng = self.rng;
        let arif = self.arif.clone();
        let last_pair = self.last_pair;
        let language = self.language;
        let commands = self.commands.clone();
        let program_areas = self.program_areas.clone();
        let members = self.members.clone();
        UnopenedFork {
            source: Arc::clone(&self.source),
            make: Box::new(move |library| Self {
                source,
                library,
                progress,
                objects,
                object_index,
                kinds: Vec::new(),
                kind_index,
                kind_programs,
                treasures,
                pieces,
                kind_base,
                rng,
                place_names: HashMap::new(),
                rooms: Vec::new(),
                arif,
                last_pair,
                unknown_place: Vec::new(),
                reasons: HashMap::new(),
                language,
                commands,
                program_areas,
                members,
            }),
        }
    }

    /// Takes back a fork's state after it loaded an area: the townsperson
    /// models it added, the script random state and the music pair.
    pub fn adopt(&mut self, fork: Self) {
        debug_assert_eq!(fork.kind_base, self.kind_base + self.kinds.len());
        self.kinds.extend(fork.kinds);
        self.kind_index = fork.kind_index;
        self.kind_programs = fork.kind_programs;
        self.rng = fork.rng;
        self.last_pair = fork.last_pair;
    }

    /// The room's objects an event plays among: the chests and save points
    /// the area's scripts place under `request`'s programs (−1: the story
    /// table's, as `load`). The exe keeps a room's objects drawn while an
    /// event plays (FUN_1403baad0 only stops their update) unless the event
    /// hides them (SeqHideObject 0x4D, FUN_1403bf7a0).
    ///
    /// `save` gives the story state the scripts test and the programs table.
    /// Nothing else of the area is read: no map, no townspeople, no enemies.
    pub fn scene_objects(
        &mut self,
        world: u8,
        area: u8,
        request: [i16; 3],
        save: Option<&save::data::SaveData>,
    ) -> Result<SceneObjects> {
        if let Some(save) = save {
            crate::test_room::game_save::apply_progress(&mut self.progress, save);
        }
        let code = progress::world_code(world).ok_or("world index outside the world table")?;
        let name = format!("{code}{area:02}");
        let ard_bytes = self
            .library
            .read(&format!("ard/{}/{name}.ard", self.language))?;
        let ard_bar = bar::read_bar(&ard_bytes)?;
        let entry = |kind: u16, name: u32| -> Option<&[u8]> {
            ard_bar
                .entries
                .iter()
                .find(|e| e.entry_type == kind && u32::from_le_bytes(e.name_bytes) == name)
                .and_then(|e| ard_bytes.get(e.offset as usize..e.offset as usize + e.size as usize))
        };
        let mut programs = self.progress.programs(world, area);
        for (p, r) in programs.iter_mut().zip(request) {
            if r != -1 {
                *p = r;
            }
        }
        let location = Location {
            world,
            area,
            entrance: 0,
            programs,
        };
        let scripts = ["map", "btl", "evt"].map(|n| entry(13, tag(n)));
        // Each objentry's type and sub type (+4, +5).
        let types: HashMap<u32, (u8, u8)> = self
            .objects
            .iter()
            .map(|o| (o.object_id, (o.object_type, o.sub_type)))
            .collect();
        let mut game = Flags(&self.progress);
        let setup = script::run(&location, scripts, &mut self.rng, &mut game)
            .map_err(|e| format!("{name}: area scripts did not run: {e:?}"))?;
        let mut state = Area::new(world, area, 0, setup, |n| {
            entry(12, n).and_then(|d| spawn_set_now(d, world, area, &self.progress))
        });
        let spawns = state.activate(|id| types.get(&id).copied()).to_vec();
        let points = self.save_points(&spawns);
        let world_points = self.world_points(&spawns);
        let mut pax =
            |name: &str| data::object_effect::read_file_pax(&mut self.library, name).map(Arc::new);
        let save_pax = (!points.is_empty())
            .then(|| pax("obj/SAVE_POINT.a.us"))
            .flatten();
        let world_pax = world_points
            .iter()
            .any(|&w| w)
            .then(|| pax("obj/WORLD_POINT.a.us"))
            .flatten();
        let save_points = points
            .iter()
            .zip(&world_points)
            .filter_map(|(&(at, _), &world)| {
                let (first, second) = if world {
                    (&world_pax, &save_pax)
                } else {
                    (&save_pax, &world_pax)
                };
                Some((at, first.clone().or_else(|| second.clone())?))
            })
            .collect();
        Ok(SceneObjects {
            programs,
            chests: self.chests(world, area, &spawns),
            save_points,
        })
    }

    /// [Rewrite] The names of the events a room's script archive holds
    /// (its type-22 entries), for a code mod's `cutscene_play`: the event
    /// player is started only with an event that is there.
    pub fn event_names(&mut self, world: u8, area: u8) -> Vec<String> {
        let Some(code) = progress::world_code(world) else {
            return Vec::new();
        };
        let Ok(ard) = self
            .library
            .read(&format!("ard/{}/{code}{area:02}.ard", self.language))
        else {
            return Vec::new();
        };
        let Ok(table) = bar::read_bar(&ard) else {
            return Vec::new();
        };
        table
            .entries
            .iter()
            .filter(|e| e.entry_type == 22 && e.offset > 0)
            .map(|e| {
                String::from_utf8_lossy(&e.name_bytes)
                    .trim_end_matches('\0')
                    .to_owned()
            })
            .collect()
    }

    /// [Rewrite] The objects an area's scripts place under the save table's
    /// programs for the story state now: its spawns and its points'
    /// entities, read from the scripts alone (no map, no models). Used to
    /// read ahead the areas next door (`boss::area_captures`); the door
    /// may choose other programs, which the area's own load then adds.
    pub fn area_objects(&mut self, world: u8, area: u8) -> Result<Vec<u32>> {
        let (state, spawns) = self.scripted_state(world, area)?;
        let mut objects: Vec<u32> = spawns
            .iter()
            .map(|s| s.entity.object)
            .chain(
                state
                    .objects
                    .iter()
                    .flat_map(|o| o.point.entities.iter().map(|e| e.object)),
            )
            .collect();
        objects.sort_unstable();
        objects.dedup();
        Ok(objects)
    }

    /// [Rewrite] The areas an area's open exits lead to under the save
    /// table's programs for the story state now, read from the scripts
    /// alone as `area_objects`. For the story drive's way through a world
    /// (`story_drive::route`).
    pub fn area_exits(&mut self, world: u8, area: u8) -> Result<Vec<u8>> {
        let (state, _) = self.scripted_state(world, area)?;
        let mut exits: Vec<u8> = state
            .objects
            .iter()
            .filter(|o| o.point.kind == 1 && o.flags & 2 != 0 && o.flags & 1 == 0)
            .map(|o| o.point.exit_area())
            .collect();
        exits.sort_unstable();
        exits.dedup();
        Ok(exits)
    }

    /// An area's state as its scripts make it under the save table's
    /// programs, and the spawns it starts with: no map, no models.
    fn scripted_state(&mut self, world: u8, area: u8) -> Result<(Area, Vec<Spawn>)> {
        let code = progress::world_code(world).ok_or("world index outside the world table")?;
        let name = format!("{code}{area:02}");
        let ard_bytes = self
            .library
            .read(&format!("ard/{}/{name}.ard", self.language))?;
        let ard_bar = bar::read_bar(&ard_bytes)?;
        let entry = |kind: u16, name: u32| -> Option<&[u8]> {
            ard_bar
                .entries
                .iter()
                .find(|e| e.entry_type == kind && u32::from_le_bytes(e.name_bytes) == name)
                .and_then(|e| ard_bytes.get(e.offset as usize..e.offset as usize + e.size as usize))
        };
        let location = Location {
            world,
            area,
            entrance: 0,
            programs: self.progress.programs(world, area),
        };
        let scripts = ["map", "btl", "evt"].map(|n| entry(13, tag(n)));
        // Each objentry's type and sub type (+4, +5).
        let types: HashMap<u32, (u8, u8)> = self
            .objects
            .iter()
            .map(|o| (o.object_id, (o.object_type, o.sub_type)))
            .collect();
        // The script random is kept as it was: this read is not a load.
        let mut rng = self.rng;
        let mut game = Flags(&self.progress);
        let setup = script::run(&location, scripts, &mut rng, &mut game)
            .map_err(|e| format!("{name}: area scripts did not run: {e:?}"))?;
        let mut state = Area::new(world, area, 0, setup, |n| {
            entry(12, n).and_then(|d| spawn_set_now(d, world, area, &self.progress))
        });
        let spawns = state.activate(|id| types.get(&id).copied()).to_vec();
        Ok((state, spawns))
    }

    /// FUN_140152be0 (programs from the save table) then the area loader.
    /// `request` overrides the save table's programs where it is not −1
    /// (FUN_140152be0).
    pub fn load(
        &mut self,
        world: u8,
        area: u8,
        entrance: u8,
        request: [i16; 3],
    ) -> Result<(LoadedRoom, LoadedArea)> {
        let code = progress::world_code(world).ok_or("world index outside the world table")?;
        let name = format!("{code}{area:02}");
        let mut timer = crate::load_timer::LoadTimer::new();
        // The map decoded ahead while Sora stood next door (`read_ahead`).
        let mut ahead = read_ahead::take(&self.source, &name);
        let map = match ahead.as_mut() {
            Some(parts) => std::mem::take(&mut parts.map),
            None => self.library.read(&format!("map/{name}.map"))?,
        };
        let ard_bytes = self
            .library
            .read(&format!("ard/{}/{name}.ard", self.language))?;
        let ard_bar = bar::read_bar(&ard_bytes)?;
        timer.mark("area: map and ard read");
        let entry = |kind: u16, name: u32| -> Option<&[u8]> {
            ard_bar
                .entries
                .iter()
                .find(|e| e.entry_type == kind && u32::from_le_bytes(e.name_bytes) == name)
                .and_then(|e| ard_bytes.get(e.offset as usize..e.offset as usize + e.size as usize))
        };
        let mut programs = self.progress.programs(world, area);
        for (p, r) in programs.iter_mut().zip(request) {
            if r != -1 {
                *p = r;
            }
        }
        let location = Location {
            world,
            area,
            entrance,
            programs,
        };
        let scripts = ["map", "btl", "evt"].map(|n| entry(13, tag(n)));
        // Each objentry's type and sub type (+4, +5).
        let types: HashMap<u32, (u8, u8)> = self
            .objects
            .iter()
            .map(|o| (o.object_id, (o.object_type, o.sub_type)))
            .collect();
        // The story point's map program; when it places no player at this
        // entrance (an area its story state has not opened) the area's other
        // map programs are tried in file order so every area can be entered.
        let mut candidates = vec![location.programs[0]];
        if let Some(group) = scripts[0]
            && let Ok(ids) = ard::program_ids(group)
        {
            candidates.extend(ids.into_iter().filter(|&i| i != location.programs[0]));
        }
        let mut chosen = None;
        let mut asked = None;
        for (n, &candidate) in candidates.iter().enumerate() {
            let mut location = Location {
                world,
                area,
                entrance,
                programs: location.programs,
            };
            location.programs[0] = candidate;
            let mut game = Flags(&self.progress);
            let Ok(setup) = script::run(&location, scripts, &mut self.rng, &mut game) else {
                continue;
            };
            let mut state = Area::new(world, area, entrance, setup, |n| {
                entry(12, n).and_then(|d| spawn_set_now(d, world, area, &self.progress))
            });
            let spawns = state.activate(|id| types.get(&id).copied()).to_vec();
            if Area::player_spawn(&spawns).is_some() || n + 1 == candidates.len() {
                chosen = Some((state, spawns, location));
                break;
            }
            if n == 0 && request[0] != -1 {
                asked = Some((state, spawns, location));
            }
        }
        // [I] A jump that names its map program keeps that program's sets
        // even when they place no player at this entrance (nm10's map
        // program 63, the Wrapping Room's machines for NM10_MS203); Sora and
        // the members stand where the first program with a player puts them.
        if let (Some((state, mut own, location)), Some((_, spawns, _))) = (asked, chosen.as_ref()) {
            let party = [::area::PLAYER, ::area::FRIEND_1, ::area::FRIEND_2];
            own.extend(
                spawns
                    .iter()
                    .filter(|s| party.contains(&s.entity.object))
                    .cloned(),
            );
            chosen = Some((state, own, location));
        }
        let (mut state, mut spawns, mut location) = chosen.ok_or("area scripts did not run")?;
        // The sandbox: an area the finished story leaves without enemies
        // takes the latest battle program the story gave it that has some
        // (crate::sandbox).
        let enemy = |object: u32| types.get(&object).is_some_and(|&(t, _)| t == 4 || t == 21);
        let has_enemies = |a: &Area| {
            a.objects
                .iter()
                .any(|o| o.point.entities.iter().any(|e| enemy(e.object)))
        };
        if crate::sandbox::on() && request[1] == -1 && !has_enemies(&state) {
            for battle in self.progress.sandbox_battles(world, area) {
                if battle == location.programs[1] {
                    continue;
                }
                let mut programs = location.programs;
                programs[1] = battle;
                let tried = Location {
                    world,
                    area,
                    entrance,
                    programs,
                };
                let mut game = Flags(&self.progress);
                let Ok(setup) = script::run(&tried, scripts, &mut self.rng, &mut game) else {
                    continue;
                };
                let mut next = Area::new(world, area, entrance, setup, |n| {
                    entry(12, n).and_then(|d| spawn_set_now(d, world, area, &self.progress))
                });
                if has_enemies(&next) {
                    spawns = next.activate(|id| types.get(&id).copied()).to_vec();
                    (state, location) = (next, tried);
                    break;
                }
            }
        }
        timer.mark("area: area scripts");
        let programs = location.programs;
        // The map's remaster images: its textures' (and its effects').
        let replacements = match ahead.as_mut() {
            Some(parts) => std::mem::take(&mut parts.replacements),
            None => self
                .library
                .read_map_replacements(&format!("map/{name}.map"))
                .unwrap_or_default(),
        };
        let ahead_effects = ahead.as_mut().map(|p| (p.pax.take(), p.occluders.take()));
        // The room and its map objects decode on a thread of their own while
        // the townspeople and music load (neither reads the other).
        let (room, bobs, npcs, deferred, scripts, lines, music) = std::thread::scope(|s| {
            let scenery = s.spawn(|| match ahead {
                Some(parts) => (parts.room, parts.bobs),
                None => {
                    let room =
                        load_room_archive(&map, None, &replacements).map_err(|e| e.to_string());
                    let bobs = visual::scenery::load(&map, &replacements).unwrap_or_else(|e| {
                        eprintln!("{name}: map objects not loaded: {e}");
                        visual::scenery::LoadedBobs {
                            models: Vec::new(),
                            placements: Vec::new(),
                        }
                    });
                    (room, bobs)
                }
            });
            let (npcs, deferred, scripts, lines) =
                self.townspeople(code, area, &state, &spawns, &types);
            timer.mark("area: townspeople");
            let music = self.music_change(world, area, state.setup.bgm);
            timer.mark("area: music");
            let (room, bobs) = scenery.join().expect("room thread");
            (room, bobs, npcs, deferred, scripts, lines, music)
        });
        let room = room?;
        timer.mark("area: room and map objects (alongside the townspeople)");
        let collision = map_collision(&map, state.setup.bg_mask)?;
        let crowds = self.crowds(&spawns, &collision);
        timer.mark("area: crowds");
        let (pax, occluders) = ahead_effects.unwrap_or_else(|| {
            (
                map_pax(&map, &replacements).map(Arc::new),
                map_occluders(&map).map(Arc::new),
            )
        });
        timer.mark("area: collision and map effects");
        let save_points = self.save_points(&spawns);
        let save_entrances = self.save_entrances(&spawns);
        let world_points = self.world_points(&spawns);
        let chests = self.chests(world, area, &spawns);
        let pieces = self.pieces(world, area, &spawns);
        let (gates, talk_points) = self.gates(code, &spawns, &state.setup.events);
        // Every placement of the active points: a town's shopkeepers pop in by
        // zone (spawn type 2), which `activate` passes over.
        let placed: Vec<_> = state
            .objects
            .iter()
            .filter(|o| !o.deferred)
            .flat_map(|o| o.point.entities.iter())
            .cloned()
            .collect();
        let shops = self.shops(&placed);
        let shop_points = placed
            .iter()
            .filter(|e| {
                self.object_index
                    .get(&e.object)
                    .is_some_and(|&i| self.objects[i].object_type == 0x14)
            })
            .map(|e| {
                let [x, y, z] = e.position;
                (
                    e.object as u16,
                    Vec3::new(x, -y, -z),
                    std::f32::consts::PI - e.rotation[1],
                )
            })
            .collect();
        let members = self.members(world, area, &state.setup.party_set);
        let save_point_pax = if save_points.is_empty() {
            None
        } else {
            data::object_effect::read_file_pax(&mut self.library, "obj/SAVE_POINT.a.us")
                .map(Arc::new)
        };
        let world_point_pax = if world_points.iter().any(|&w| w) {
            data::object_effect::read_file_pax(&mut self.library, "obj/WORLD_POINT.a.us")
                .map(Arc::new)
        } else {
            None
        };
        let player = Area::player_spawn(&spawns)
            .map(|s| {
                let [x, y, z] = s.entity.position;
                // Engine yaw Y faces (sin Y, 0, cos Y); in the scene (x, −y,
                // −z) that is (sin Y, −cos Y) = (sin φ, cos φ), φ = π − Y.
                (Vec3::new(x, -y, -z), std::f32::consts::PI - s.yaw)
            })
            // A course minigame (FUN_1403fc530's escape and ride) places Sora
            // itself; its program has no player spawn.
            .or_else(|| {
                state
                    .setup
                    .missions
                    .iter()
                    .any(|(id, _)| minigame::start_for_mission(*id).is_some())
                    .then_some((Vec3::ZERO, 0.))
            })
            // A room entered where its programs place no player but open
            // with an arrival event (signal 0) that jumps on: Hollow
            // Bastion's hb05 at [5, 0, 8], entrance 50, after Space
            // Paranoids' event 117, whose event 401 moves Sora to the next
            // programs. The event plays from here; Sora is not drawn
            // before it. [U] Where the executable places him is not traced.
            .or_else(|| {
                state
                    .setup
                    .events
                    .iter()
                    .any(|e| e.signal == 0 && e.event.is_some() && e.jump.is_some())
                    .then_some((Vec3::ZERO, 0.))
            })
            .ok_or_else(|| format!("{name} has no player spawn for entrance {entrance}"))?;
        // The areas this one's exits lead to are decoded next, in the
        // background (`read_ahead`).
        read_ahead::want(
            &self.source,
            read_ahead::neighbour_maps(
                code,
                area,
                state
                    .objects
                    .iter()
                    .filter(|o| o.point.kind == 1)
                    .map(|o| o.point.exit_area()),
            ),
            &name,
        );
        Ok((
            room,
            LoadedArea {
                world,
                area,
                programs,
                collision: Some(collision),
                crowds,
                state,
                spawns,
                music,
                bobs,
                npcs,
                chests,
                pieces,
                deferred,
                scripts,
                lines,
                player,
                pax,
                occluders,
                save_points,
                save_entrances,
                world_points,
                gates,
                talk_points,
                shops,
                shop_points,
                members,
                save_point_pax,
                world_point_pax,
            },
        ))
    }

    /// Loads the townsperson kinds of `spawns` not loaded yet, on several
    /// threads (each with its own library), and registers them in the order
    /// they are first met. Returns the load errors by object id.
    pub(super) fn load_kinds<'a>(
        &mut self,
        spawns: impl Iterator<Item = &'a Spawn>,
    ) -> HashMap<u32, String> {
        let mut missing: Vec<u32> = Vec::new();
        for s in spawns {
            let id = s.entity.object;
            if let Some(&oi) = self.object_index.get(&id)
                && self.objects[oi].object_type == 15
                && !self.kind_index.contains_key(&id)
                && !missing.contains(&id)
            {
                missing.push(id);
            }
        }
        let (source, objects, object_index) = (&self.source, &self.objects, &self.object_index);
        let loaded: Vec<std::result::Result<NpcKind, String>> = std::thread::scope(|scope| {
            let threads: Vec<_> = missing
                .iter()
                .map(|id| {
                    let object = &objects[object_index[id]];
                    scope.spawn(move || {
                        let mut library = Library::open(source).map_err(|e| e.to_string())?;
                        NpcKind::load(source, &mut library, object).map_err(|e| e.to_string())
                    })
                })
                .collect();
            threads
                .into_iter()
                .map(|t| t.join().expect("townsperson thread"))
                .collect()
        });
        let mut failed = HashMap::new();
        for (id, kind) in missing.into_iter().zip(loaded) {
            match kind {
                Ok(kind) => {
                    self.kind_programs.push(kind.program);
                    self.kinds.push(kind);
                    self.kind_index
                        .insert(id, self.kind_base + self.kinds.len() - 1);
                }
                Err(e) => {
                    failed.insert(id, e);
                }
            }
        }
        failed
    }

    #[allow(clippy::type_complexity)]
    pub(super) fn townspeople(
        &mut self,
        code: &str,
        area: u8,
        state: &Area,
        spawns: &[Spawn],
        types: &HashMap<u32, (u8, u8)>,
    ) -> (
        Vec<FieldNpc>,
        Vec<Deferred>,
        HashMap<u16, Vec<Op>>,
        HashMap<u32, Vec<u8>>,
    ) {
        let zone = state.zone_spawns(|id| types.get(&id).map(|t| t.0));
        // A deferred set's townspeople stand once a script activates it
        // (`func_area_activate_unit`); their kinds load now.
        let units = state.deferred_spawns(|id| types.get(&id).copied());
        let failed = self.load_kinds(spawns.iter().chain(&zone).chain(&units));
        // A townsperson whose kind did not load is left out (reported once
        // per spawn, as before).
        let kind_of = |this: &Self, s: &Spawn| -> Option<usize> {
            let &oi = this.object_index.get(&s.entity.object)?;
            if this.objects[oi].object_type != 15 {
                return None;
            }
            let kind = this.kind_index.get(&s.entity.object).copied();
            if kind.is_none()
                && let Some(e) = failed.get(&s.entity.object)
            {
                eprintln!("NPC {} not loaded: {e}", s.entity.object);
            }
            kind
        };
        let mut random = Lcg(0x4b1d_0000 ^ (area as u32) << 8 ^ 0x2545);
        let mut npcs = Vec::new();
        for (i, s) in spawns.iter().enumerate() {
            let Some(kind) = kind_of(self, s) else {
                continue;
            };
            npcs.push(build_npc(
                state,
                kind,
                s,
                i,
                self.kind_programs[kind],
                &mut random,
            ));
        }
        let mut deferred = Vec::new();
        for s in zone {
            let Some(kind) = kind_of(self, &s) else {
                continue;
            };
            deferred.push(Deferred {
                spawn: s,
                unit: None,
                kind,
                npc: None,
                away: 0,
            });
        }
        for s in units {
            let Some(kind) = kind_of(self, &s) else {
                continue;
            };
            deferred.push(Deferred {
                unit: Some(s.set),
                spawn: s,
                kind,
                npc: None,
                away: 0,
            });
        }
        // Talk scripts: libretto-<world>.bar type-2 entry (kh2_first #474 for
        // tt): {u32 3, i32 count, count × {u16 talk, u16 kind, u32 offset}}.
        // (The game's files hold one such entry. A made world's holds one
        // for each room whose people say words of their own,
        // `creator::area`.)
        let mut scripts = HashMap::new();
        let talk_file = self
            .library
            .read(&format!("libretto-{code}.bar"))
            .unwrap_or_default();
        let talk_entries: Vec<&[u8]> = bar::read_bar(&talk_file)
            .map(|table| {
                table
                    .entries
                    .iter()
                    .filter(|e| e.entry_type == 2)
                    .filter_map(|e| {
                        talk_file.get(e.offset as usize..e.offset as usize + e.size as usize)
                    })
                    .filter(|entry| entry.len() >= 8)
                    .collect()
            })
            .unwrap_or_default();
        for entry in talk_entries {
            let count = i32::from_le_bytes(entry[4..8].try_into().unwrap()).max(0) as usize;
            for r in 0..count {
                let Some(rec) = entry.get(8 + r * 8..16 + r * 8) else {
                    break;
                };
                let id = u16::from_le_bytes([rec[0], rec[1]]);
                let off = u32::from_le_bytes(rec[4..8].try_into().unwrap()) as usize;
                // The type-8 objects' talks too (`TalkPoint`).
                let wanted = npcs.iter().any(|n| n.talk == id)
                    || deferred.iter().any(|d| d.spawn.entity.talk == id)
                    || spawns.iter().any(|s| {
                        s.entity.talk == id && types.get(&s.entity.object).map(|t| t.0) == Some(8)
                    });
                if wanted && let Some(script) = entry.get(off..) {
                    scripts.insert(id, dialogue::read_script(script));
                }
            }
        }
        let mut ids: Vec<u32> = scripts
            .values()
            .flatten()
            .filter_map(|op| match op {
                Op::Message(id) => Some(*id),
                _ => None,
            })
            .collect();
        ids.sort_unstable();
        ids.dedup();
        let mut lines = HashMap::new();
        if let (false, Some((index, ordinal, hash))) = (
            ids.is_empty(),
            self.locate(&format!("msg/{}/{code}.bar", self.language)),
        ) && let Ok(texts) =
            hud::load_messages_optional(&self.source, &index, ordinal, hash, &ids)
        {
            for (id, text) in ids.iter().zip(texts) {
                if let Some(t) = text {
                    lines.insert(*id, t);
                }
            }
        }
        (npcs, deferred, scripts, lines)
    }
}

/// A room's spawn set as it stands now: without the points of a made room
/// whose story flag rule does not hold (`data::made_story`).
fn spawn_set_now(d: &[u8], world: u8, area: u8, progress: &Progress) -> Option<ard::SpawnSet> {
    let mut set = ard::spawn_set(d).ok()?;
    if data::made_story::room_has_points(world, area) {
        set.points.retain(|p| {
            data::made_story::point_shown(world, area, p.id, &|flag| progress.test(flag))
        });
    }
    Some(set)
}
