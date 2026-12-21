//! What an area holds, read from its tables: save points, chests, pieces,
//! crowds, gates, shops, party members, talk signals, entries and jumps,
//! music and place names, blocked destinations.

use super::*;

impl AreaSource {
    /// The spawns of the `SAVE_POINT` object with the REACTION entry of its
    /// model archive (`obj/SAVE_POINT.mdlx` holds only a collision table:
    /// one kind-5 sphere, argument 0x37, centre 50 up, radius and height 50).
    pub(super) fn is_save_point(&self, id: u32) -> bool {
        self.object_index.get(&id).is_some_and(|&i| {
            let o = &self.objects[i];
            o.object_type == 7
                && (o.model_name.starts_with(b"SAVE_POINT")
                    || o.model_name.starts_with(b"WORLD_POINT"))
        })
    }

    pub(super) fn world_points(&self, spawns: &[Spawn]) -> Vec<bool> {
        spawns
            .iter()
            .filter(|s| self.is_save_point(s.entity.object))
            .map(|s| {
                self.object_index
                    .get(&s.entity.object)
                    .is_some_and(|&i| self.objects[i].model_name.starts_with(b"WORLD_POINT"))
            })
            .collect()
    }

    /// The spawns of type-10 objects, each on its `trsr` row (world, area,
    /// entity arg1; FUN_140402200). A kind is read once per area.
    pub(super) fn chests(
        &mut self,
        world: u8,
        area: u8,
        spawns: &[Spawn],
    ) -> Vec<crate::chests::Chest> {
        use crate::chests::{Chest, ChestKind, ChestState};
        let mut kinds: HashMap<u32, Arc<ChestKind>> = HashMap::new();
        let mut out = Vec::new();
        for s in spawns {
            let id = s.entity.object;
            let Some(&oi) = self.object_index.get(&id) else {
                continue;
            };
            if self.objects[oi].object_type != 10 {
                continue;
            }
            let kind = match kinds.get(&id) {
                Some(k) => k.clone(),
                None => {
                    let object = self.objects[oi].clone();
                    match ChestKind::load(&self.source, &mut self.library, &object) {
                        Ok(k) => {
                            let k = Arc::new(k);
                            kinds.insert(id, k.clone());
                            k
                        }
                        Err(e) => {
                            eprintln!("Chest {id} not loaded: {e}");
                            continue;
                        }
                    }
                }
            };
            let row = crate::chests::row(&self.treasures, world, area, s.entity.arg1 as u8);
            let [x, y, z] = s.entity.position;
            out.push(Chest {
                kind,
                object: id,
                position: Vec3::new(x, -y, -z),
                yaw: s.yaw,
                item: row.map(|r| r.item),
                bit: row.map_or(0, |r| r.opened),
                state: ChestState::Unread,
                hidden: false,
            });
        }
        out
    }

    /// The spawns of type-0x18 objects (FUN_1403df930 → FUN_14041b010), each
    /// on its `15jigsaw.bin` row (world, area, entity arg1; FUN_14041b1a0).
    pub(super) fn pieces(
        &mut self,
        world: u8,
        area: u8,
        spawns: &[Spawn],
    ) -> Vec<crate::pieces::FieldPiece> {
        use crate::pieces::{FieldPiece, OBJECT_TYPE, PieceKind, PieceState};
        let mut kinds: HashMap<u32, Arc<PieceKind>> = HashMap::new();
        let mut out = Vec::new();
        for s in spawns {
            let id = s.entity.object;
            let Some(&oi) = self.object_index.get(&id) else {
                continue;
            };
            if self.objects[oi].object_type != OBJECT_TYPE {
                continue;
            }
            let kind = match kinds.get(&id) {
                Some(k) => k.clone(),
                None => {
                    let object = self.objects[oi].clone();
                    match PieceKind::load(&self.source, &mut self.library, &object) {
                        Ok(k) => {
                            let k = Arc::new(k);
                            kinds.insert(id, k.clone());
                            k
                        }
                        Err(e) => {
                            eprintln!("Puzzle piece {id} not loaded: {e}");
                            continue;
                        }
                    }
                }
            };
            let record =
                crate::pieces::record(&self.pieces, world, area, s.entity.arg1 as u8).copied();
            let [x, y, z] = s.entity.position;
            out.push(FieldPiece {
                kind,
                object: id,
                position: Vec3::new(x, -y, -z),
                yaw: s.yaw,
                record,
                state: PieceState::Unread,
            });
        }
        out
    }

    /// The spawns of crowd objects (FUN_1403df930 case 0x16 → FUN_1404129d0,
    /// sub types 2 and 3), each adding its members to its objentry's one
    /// pool (FUN_14041f7c0). [I] The members' generator starts from the
    /// engine's default seed here; the game's is wherever play left it.
    pub(super) fn crowds(
        &mut self,
        spawns: &[Spawn],
        map: &collision::World,
    ) -> Vec<crate::crowds::Crowd> {
        use enemy::crowd;
        crate::crowds::forget();
        let floor = crate::crowds::MapFloor(map);
        let mut rng = enemy::world::Lcg::default();
        let mut out: Vec<crate::crowds::Crowd> = Vec::new();
        for s in spawns {
            let id = s.entity.object;
            let Some(&oi) = self.object_index.get(&id) else {
                continue;
            };
            let o = &self.objects[oi];
            if o.object_type != crowd::OBJECT_TYPE
                || !matches!(o.sub_type, crowd::SUB_M_EX660 | crowd::SUB_M_EX760)
            {
                continue;
            }
            let k = match out.iter().position(|c| c.object == id) {
                Some(k) => k,
                None => {
                    let object = o.clone();
                    let dpd = crate::crowds::crowd_dpd(&mut self.library, &object);
                    out.push(crate::crowds::Crowd::new(id, object.sub_type, dpd));
                    out.len() - 1
                }
            };
            out[k].add_spawn(
                &mut rng,
                s.entity.position,
                [s.entity.arg1 as i32, s.entity.arg2 as i32],
                &floor,
            );
        }
        out
    }

    pub(super) fn save_entrances(&self, spawns: &[Spawn]) -> Vec<u8> {
        spawns
            .iter()
            .filter(|s| self.is_save_point(s.entity.object))
            .map(|s| s.entity.arg1 as u8)
            .collect()
    }

    pub(super) fn save_points(
        &mut self,
        spawns: &[Spawn],
    ) -> Vec<(Vec3, data::object_collision::Entry)> {
        let points: Vec<Vec3> = spawns
            .iter()
            .filter(|s| self.is_save_point(s.entity.object))
            .map(|s| {
                let [x, y, z] = s.entity.position;
                Vec3::new(x, -y, -z)
            })
            .collect();
        if points.is_empty() {
            return Vec::new();
        }
        let shape = self
            .library
            .read("obj/SAVE_POINT.mdlx")
            .ok()
            .and_then(|b| {
                let table = data::bar::read_bar(&b).ok()?;
                let e = table.entries.iter().find(|e| e.entry_type == 23)?;
                let bytes = b.get(e.offset as usize..e.offset as usize + e.size as usize)?;
                data::object_collision::read(bytes).ok()
            })
            .and_then(|c| {
                c.into_iter()
                    .find(|e| e.kind == data::object_collision::REACTION)
            });
        match shape {
            Some(e) => points.into_iter().map(|p| (p, e)).collect(),
            None => Vec::new(),
        }
    }

    /// The type-8 objects whose reaction raises a signal the area answers
    /// with a jump: FUN_140407de0 offers the shape's command (0x83 names the
    /// placement's own, entity +0x2c); FUN_1403a8b10's execute 0x1e runs the
    /// placement's talk script (FUN_140400cd0, whose libretto op 3 raises the
    /// signal) and execute 0x7f raises the command's argument. A talk
    /// whose script raises no signal the area answers (a choice, or text
    /// alone) is a `TalkPoint` instead: the talk window runs it. A
    /// townsperson (type 15) whose command is execute 0x7f raises its
    /// argument the same way (Hollow Bastion's N_HB010 offers 157, signal
    /// 9); [I] the gate stays at its spawn point. The shops' signals are
    /// `shops`'.
    pub(super) fn gates(
        &mut self,
        code: &str,
        spawns: &[Spawn],
        events: &[EventEntry],
    ) -> (Vec<Gate>, Vec<TalkPoint>) {
        let mut out = Vec::new();
        let mut talks = Vec::new();
        for s in spawns {
            let Some(&i) = self.object_index.get(&s.entity.object) else {
                continue;
            };
            let o = &self.objects[i];
            let townsperson = o.object_type == 15;
            if o.object_type != 8 && !townsperson {
                continue;
            }
            let name = String::from_utf8_lossy(&o.model_name)
                .trim_end_matches('\0')
                .to_owned();
            let (shapes, groups) = self
                .library
                .read(&format!("obj/{name}.mdlx"))
                .ok()
                .and_then(|b| {
                    let table = bar::read_bar(&b).ok()?;
                    let e = table.entries.iter().find(|e| e.entry_type == 23)?;
                    let bytes = b.get(e.offset as usize..e.offset as usize + e.size as usize)?;
                    Some((
                        data::object_collision::read(bytes).ok()?,
                        data::object_collision::default_groups(bytes).ok()?,
                    ))
                })
                .unwrap_or_default();
            for &shape in shapes
                .iter()
                .filter(|e| e.kind == data::object_collision::REACTION)
            {
                // The marker's shape (FUN_1403be0f0).
                let mark = data::object_collision::target_for(&shapes, groups, shape.group);
                let command = match shape.argument as u16 {
                    0x83 => s.entity.reaction,
                    c => c,
                };
                let exec = self.commands.get(&command).map(|&(e, _)| e);
                if townsperson
                    && !matches!(self.commands.get(&command), Some(&(0x7f, a))
                        if !matches!(a, 0x13 | 0x66..=0x75 | 0x83..=0x85 | 0x8a))
                {
                    continue;
                }
                let signal = match self.commands.get(&command).copied() {
                    Some((0x1e | 0x1f, _)) => self.talk_signal(code, s.entity.talk),
                    Some((0x7f, argument)) => Some(i32::from(argument)),
                    _ => None,
                };
                // Reaction commands on F_TR010 and F_EX000 raise a world
                // screen's signal (FUN_1403aabe0 → FUN_1402e4570, table
                // 0x1405ba140): the screen answers, not an event entry.
                let answered = signal.is_some_and(|signal| {
                    visual::world_menu::for_signal(signal).is_some()
                        || self.signal_jump(events, signal).is_some()
                });
                if !answered && matches!(exec, Some(0x1e | 0x1f)) && s.entity.talk != 0 {
                    let [x, y, z] = s.entity.position;
                    talks.push(TalkPoint {
                        position: Vec3::new(x, -y, -z),
                        yaw: s.entity.rotation[1],
                        shape,
                        mark,
                        command,
                        talk: s.entity.talk,
                    });
                    continue;
                }
                if let Some(signal) = signal.filter(|_| answered) {
                    let [x, y, z] = s.entity.position;
                    out.push(Gate {
                        position: Vec3::new(x, -y, -z),
                        shape,
                        mark,
                        command,
                        signal,
                    });
                }
            }
        }
        (out, talks)
    }

    /// The shopkeepers (type 15) and SHOP_POINTs (0x14): their REACTION shape's
    /// command raises one of FUN_1403aabe0's shop signals. These don't go to
    /// `signal_jump`: the signal goes no further than the shop.
    pub(super) fn shops(&mut self, placed: &[ard::Entity]) -> Vec<Gate> {
        let mut out = Vec::new();
        for entity in placed {
            let Some(&i) = self.object_index.get(&entity.object) else {
                continue;
            };
            let o = &self.objects[i];
            if !matches!(o.object_type, 15 | 0x14) {
                continue;
            }
            let name = String::from_utf8_lossy(&o.model_name)
                .trim_end_matches('\0')
                .to_owned();
            let (shapes, groups) = self
                .library
                .read(&format!("obj/{name}.mdlx"))
                .ok()
                .and_then(|b| {
                    let table = bar::read_bar(&b).ok()?;
                    let e = table.entries.iter().find(|e| e.entry_type == 23)?;
                    let bytes = b.get(e.offset as usize..e.offset as usize + e.size as usize)?;
                    Some((
                        data::object_collision::read(bytes).ok()?,
                        data::object_collision::default_groups(bytes).ok()?,
                    ))
                })
                .unwrap_or_default();
            for &shape in shapes
                .iter()
                .filter(|e| e.kind == data::object_collision::REACTION)
            {
                // The marker's shape (FUN_1403be0f0).
                let mark = data::object_collision::target_for(&shapes, groups, shape.group);
                let command = match shape.argument as u16 {
                    0x83 => entity.reaction,
                    c => c,
                };
                let Some((0x7f, argument)) = self.commands.get(&command).copied() else {
                    continue;
                };
                let signal = i32::from(argument);
                if matches!(signal, 0x13 | 0x66..=0x75 | 0x83..=0x85 | 0x8a) {
                    let [x, y, z] = entity.position;
                    out.push(Gate {
                        position: Vec3::new(x, -y, -z),
                        shape,
                        mark,
                        command,
                        signal,
                    });
                }
            }
        }
        out
    }

    /// Who the party is here: FUN_1403e2eb0's objects for the place, indexed
    /// by the world's member bytes after the area's ARD op 0x0f
    /// (FUN_1403e31f0). The bytes live in the save, world by world; with no
    /// op in this area's programs and no save at hand they take preset 1
    /// (Donald and Goofy) [I].
    pub fn members(&self, world: u8, area: u8, party_set: &[u32]) -> Members {
        let variant = self.command_variant(world, area);
        // (A made world's friend is the friend of the world its recipe
        // names: of that world's rows only the world's friend, member 3,
        // so Sora, Donald and Goofy stay as they are everywhere and do not
        // take that world's shapes. Without a friend nobody stands there:
        // the rows of every world would give Riku. Its rooms that set no
        // party take the world's own setting.)
        const WORLD_FRIEND: usize = 3;
        let mut objects = self
            .members
            .objects(world, variant, |flag| self.progress.test(flag));
        if !data::worlds::of_game(world) {
            objects[WORLD_FRIEND] = data::worlds::friend(world).map_or(0, |theirs| {
                self.members
                    .objects(theirs, variant, |flag| self.progress.test(flag))[WORLD_FRIEND]
            });
        }
        let own_party: Vec<u32> = data::worlds::party(world)
            .map(u32::from)
            .into_iter()
            .collect();
        let party_set = if party_set.is_empty() {
            own_party.as_slice()
        } else {
            party_set
        };
        let mut record = member_table::NEW_RECORD;
        let presets: Vec<u32> = if party_set.is_empty() {
            self.members.presets.get(1).copied().into_iter().collect()
        } else {
            party_set
                .iter()
                .filter_map(|&p| self.members.presets.get(p as usize).copied())
                .collect()
        };
        for &preset in &presets {
            record = member_table::apply_preset(record, preset);
        }
        let object = |byte: u8| objects.get((byte & 0x1f) as usize).copied().unwrap_or(0);
        Members {
            objects: objects.to_vec(),
            record: (!party_set.is_empty()).then_some(record),
            presets,
            player: object(record[0]),
            friends: record[1..]
                .iter()
                .filter(|b| *b & 0x1f != member_table::NO_MEMBER)
                .map(|&b| object(b))
                .filter(|&o| o != 0)
                .collect(),
        }
    }

    /// A member preset of `memt`'s tail (sub-op 4's value).
    pub fn member_preset(&self, index: usize) -> Option<u32> {
        self.members.presets.get(index).copied()
    }

    /// An object's model name.
    pub fn model_name(&self, object: u32) -> Option<String> {
        let &i = self.object_index.get(&object)?;
        Some(
            String::from_utf8_lossy(&self.objects[i].model_name)
                .trim_end_matches('\0')
                .to_owned(),
        )
    }

    /// The signal a talk script raises (libretto op 3), if any.
    pub(super) fn talk_signal(&mut self, code: &str, talk: u16) -> Option<i32> {
        if talk == 0 {
            return None;
        }
        let bytes = self.library.read(&format!("libretto-{code}.bar")).ok()?;
        let table = bar::read_bar(&bytes).ok()?;
        // (Every talk entry: a made world's file has one for each room.)
        table
            .entries
            .iter()
            .filter(|e| e.entry_type == 2)
            .find_map(|e| {
                let entry = bytes.get(e.offset as usize..e.offset as usize + e.size as usize)?;
                let count = i32::from_le_bytes(entry.get(4..8)?.try_into().ok()?).max(0) as usize;
                (0..count).find_map(|r| {
                    let rec = entry.get(8 + r * 8..16 + r * 8)?;
                    if u16::from_le_bytes([rec[0], rec[1]]) != talk {
                        return None;
                    }
                    let at = u32::from_le_bytes(rec[4..8].try_into().ok()?) as usize;
                    dialogue::read_script(entry.get(at..)?)
                        .into_iter()
                        .find_map(|op| match op {
                            Op::Signal(n) => Some(n as i32),
                            _ => None,
                        })
                })
            })
    }

    pub fn signal_jump(&self, events: &[EventEntry], signal: i32) -> Option<SignalJump> {
        self.redirect(self.world_map_place(signal_jump(events, &self.program_areas, signal)))
    }

    /// FUN_14039fbc0(program, world): the place a battle program belongs
    /// to, entered at `entrance` (a Coliseum cup's Yes, FUN_14030a3b0).
    pub fn program_jump(&self, world: u8, program: u16, entrance: u8) -> Option<SignalJump> {
        let t = world_state::resolve_program(&self.program_areas, world, program)?;
        Some(SignalJump::Field {
            world: t.world,
            area: t.area,
            entrance,
            programs: [program as i16; 3],
        })
    }

    /// FUN_1403a46e0's kind 4: when 0x1071 is set, 0x1072 clear and one of
    /// 0x140f, 0x1822, 0x200b set, Hollow Bastion area 0 entrance 0 in place
    /// of the world map (0x1403a47cd: the place's word is 4 and its entrance
    /// R15B, 0; the decompiler's CONCAT53 hid the area and entrance);
    /// otherwise, with 0x8cd clear and 0x3834 or 0x1c1c set, program 0x40 of
    /// world 0x12. [U] The exe also keeps the jump's world in DAT_142a0ffc0
    /// for the next kind-4 jump's map; the rewrite does not.
    pub(super) fn world_map_place(&self, jump: Option<SignalJump>) -> Option<SignalJump> {
        let Some(SignalJump::WorldMap(_)) = jump else {
            return jump;
        };
        match self.progress.world_map_redirect() {
            None => jump,
            Some(progress::MapRedirect::HollowBastion) => Some(SignalJump::Field {
                world: 4,
                area: 0,
                entrance: 0,
                programs: [-1; 3],
            }),
            Some(progress::MapRedirect::Program { world, program }) => {
                let t = world_state::resolve_program(&self.program_areas, world, program)?;
                Some(SignalJump::Field {
                    world: t.world,
                    area: t.area,
                    entrance: t.entrance,
                    programs: [program as i16; 3],
                })
            }
        }
    }

    pub fn entry_jump(&self, entry: &EventEntry) -> Option<SignalJump> {
        self.redirect(self.world_map_place(entry_jump(entry, &self.program_areas)))
    }

    /// FUN_1403a46e0 (`Progress::wonders_redirect`): a jump to a place lands
    /// on world 2's program 0x7a while every wonder is done.
    pub fn redirect(&self, jump: Option<SignalJump>) -> Option<SignalJump> {
        match jump {
            Some(SignalJump::Field { .. }) if self.progress.wonders_redirect() => {
                redirect_target(&self.program_areas).or(jump)
            }
            _ => jump,
        }
    }

    /// FUN_1403f61a0: the entry's flag, if unset, with its script; the menu
    /// flag; the entry is used up.
    pub fn fire_entry(&mut self, events: &mut [EventEntry], index: usize) -> Fired {
        let entry = &mut events[index];
        entry.signal = -1;
        let flag = entry.flag.filter(|&f| f >= 0);
        if let Some(f) = flag
            && !self.progress.test(f as u32)
        {
            self.progress.set(f as u32);
        }
        if let Some(f) = entry.e0c.filter(|&f| f >= 0) {
            self.progress.set_menu_flag(f as u32);
        }
        // FUN_1403a1a60: each gift is the event-gift row (kind 1) of its id.
        let gifts = entry
            .gifts
            .iter()
            .filter_map(|&id| {
                self.treasures
                    .iter()
                    .find(|t| t.kind == 1 && u32::from(t.id) == id)
                    .copied()
            })
            .collect();
        Fired {
            event: entry.event,
            flag,
            gifts,
        }
    }

    /// FUN_1403a5920: the room's command-layout digit, arif row byte +0x34
    /// (0 outside the table).
    pub fn command_variant(&self, world: u8, area: u8) -> u8 {
        command_variant(&self.arif, world, area)
    }

    /// FUN_1403a5a80: the room's glow, arif row flag bit 4.
    pub fn glow(&self, world: u8, area: u8) -> bool {
        glow_flag(&self.arif, world, area)
    }

    /// FUN_1403a5ad0: arif row flag bit 1, which moves the room's player
    /// camera to the second table row (follow_camera::area_row).
    pub fn camera_row_flag(&self, world: u8, area: u8) -> bool {
        arif_row(&self.arif, world, area).is_some_and(|row| row[0] >> 1 & 1 != 0)
    }

    /// FUN_140153ee0's file for a room: `<world><n>command.2dd`, or the
    /// world-independent `zz0command.2dd` when the Config's command menu
    /// is the default one (FUN_1402e5380: save config bit 6).
    pub fn command_layout(&self, world: u8, area: u8, language: &str, default: bool) -> String {
        // (A made world has the menu its recipe names: a world of the
        // game's, and which of its menus.)
        let (of, variant) =
            data::worlds::menu(world).unwrap_or_else(|| (world, self.command_variant(world, area)));
        command_layout(
            progress::world_code(of).unwrap_or("zz"),
            variant,
            language,
            default,
        )
    }

    /// The installed copy of `name`, and the source to read it from.
    pub fn find(&self, name: &str) -> Option<(data::path_lookup::Found, &ProbeSource)> {
        Some((self.library.find(name)?, &self.source))
    }

    /// The field track (BGM slot 0) playing as an event of `world`/`area`
    /// starts: the pair playing now when that is the area here, else the
    /// arif row's [I: without that area's ARD override]. None for silence.
    pub fn field_track(&self, world: u8, area: u8, here: (u8, u8)) -> Option<u16> {
        let pair = match self.last_pair {
            Some(p) if here == (world, area) => p,
            _ => self.bgm_pair(world, area, None),
        };
        (pair[0] != 0).then_some(pair[0])
    }

    /// The BGM pair of a room: the ARD override, else the arif row's pair
    /// for the world's set index (FUN_1403a5960; bgm-input §A4).
    pub(super) fn bgm_pair(&self, world: u8, area: u8, ard: Option<[u16; 2]>) -> [u16; 2] {
        if let Some(p) = ard {
            return p;
        }
        // (A made world's rooms that set no music play the world's own;
        // where the world sets none either, what plays goes on, as it
        // was when Sora came in. Where nothing plays yet, a save loaded
        // in such a room, they play the music of the world's first room.)
        if let Some(own) = data::worlds::music(world) {
            return own;
        }
        if let Some(made) = data::worlds::made(world) {
            return self.last_pair.unwrap_or_else(|| {
                if made.first.0 == area {
                    [0, 0]
                } else {
                    self.arif_pair(world, made.first.0)
                }
            });
        }
        self.arif_pair(world, area)
    }

    /// The pair of a room's arif row for the world's set index.
    fn arif_pair(&self, world: u8, area: u8) -> [u16; 2] {
        let word = |o: usize| {
            self.arif
                .get(o..o + 2)
                .map(|b| u16::from_le_bytes([b[0], b[1]]))
        };
        // (The table says how many worlds it holds: a made world has rows
        // only once a mod's room added them.)
        let worlds = self
            .arif
            .get(4..8)
            .map_or(0, |w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]));
        if u32::from(world) >= worlds {
            return [0, 0];
        }
        let (count, off) = (word(8 + world as usize * 4), word(10 + world as usize * 4));
        let (Some(count), Some(off)) = (count, off) else {
            return [0, 0];
        };
        if area as u16 >= count {
            return [0, 0];
        }
        let set = self
            .progress
            .arif_set
            .get(world as usize)
            .copied()
            .unwrap_or(0)
            .max(0) as usize;
        let at = off as usize + area as usize * 0x40 + 0x10 + set.min(7) * 4;
        match (word(at), word(at + 2)) {
            (Some(f), Some(b)) => [f, b],
            _ => [0, 0],
        }
    }

    pub(super) fn music_change(
        &mut self,
        world: u8,
        area: u8,
        ard: Option<[u16; 2]>,
    ) -> MusicChange {
        let pair = self.bgm_pair(world, area, ard);
        let mut change = MusicChange::default();
        for k in 0..2 {
            let before = self.last_pair.map(|p| p[k]);
            if before == Some(pair[k]) {
                continue;
            }
            change.slots[k] = Some(if pair[k] == 0 {
                None
            } else {
                self.library
                    .read(&format!("bgm/music{:03}.win32.scd", pair[k]))
                    .ok()
            });
        }
        self.last_pair = Some(pair);
        change.pair = pair;
        change
    }

    /// The place name of an area (place.bin of its world).
    pub fn place_name(&self, world: u8, area: u8) -> Option<&Vec<u8>> {
        self.place_names.get(&(world, area))
    }

    /// FUN_1403f0560: destinations currently story-blocked ('dsa').
    pub fn blocked_destinations(&self) -> Vec<(u8, u8)> {
        self.progress.blocked_destinations()
    }

    /// Whether one of the game's story flags is set, for a made world's
    /// rule that waits on it (`data::made_story`).
    pub fn story_flag(&self, flag: u32) -> bool {
        self.progress.test(flag)
    }

    /// FUN_1403f0470 → FUN_1403ad9a0: the disable-reason message of a
    /// blocked destination; a word with no message falls back to sys 0xadc.
    pub fn blocked_text(&mut self, world: u8, area: u8) -> Option<Vec<u8>> {
        let word = self.progress.blocked(world, area)?;
        if let Some(t) = self.reasons.get(&word) {
            return Some(t.clone());
        }
        let sys = self.library.find("msg/us/sys.bar")?;
        let texts = hud::load_messages_optional(
            &self.source,
            sys.index,
            sys.ordinal,
            sys.name_hash,
            &[word as u32, 0xadc],
        )
        .ok()?;
        let text = texts.into_iter().flatten().next()?;
        self.reasons.insert(word, text.clone());
        Some(text)
    }

    /// The (index, ordinal, hash) of an installed file for the HUD loaders.
    pub fn locate(&self, name: &str) -> Option<(String, usize, [u8; 16])> {
        self.library
            .find(name)
            .map(|f| (f.index.to_owned(), f.ordinal, f.name_hash))
    }
}
