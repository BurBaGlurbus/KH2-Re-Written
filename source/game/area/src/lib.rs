//! Field areas: progress-driven programs, the ARD spawn scripts, spawn
//! points and their zones (area-to-area exits), translated from the PC exe.
//! Positions are engine coordinates (Y down).
pub mod defeat_memory;
pub mod progress;
pub mod script;
pub mod story_chain;
pub mod world_state;
pub mod zone;

use data::ard::{Entity, SpawnPoint, SpawnSet};
use script::{AreaSetup, EventEntry};
use zone::Zone;

/// π and 2π as the exe stores them (DAT_140623b78, DAT_140623ba4).
pub const PI: f32 = std::f32::consts::PI;
pub const TWO_PI: f32 = std::f32::consts::TAU;

/// FUN_1403b6f20: an fmod wrap of an angle.
pub fn wrap(a: f32) -> f32 {
    if 0.0 < a {
        (a + PI) % TWO_PI - PI
    } else {
        PI - (PI - a) % TWO_PI
    }
}

/// FUN_14013fd20: `a - b`.
fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// FUN_1403b7470: yaw → forward (sin, 0, cos).
pub fn forward(yaw: f32) -> [f32; 3] {
    let a = wrap(yaw);
    [a.sin(), 0., a.cos()]
}

/// The objentry id that stands for the current party leader.
pub const PLAYER: u32 = 566;
pub const FRIEND_1: u32 = 567;
pub const FRIEND_2: u32 = 568;
/// The world map cursor (`WM_CURSOR`, objentry type 0x11 sub-kind 2).
pub const WORLD_MAP_CURSOR: u32 = 0x3a1;
/// P_EX100_TR_LIGHTCYCLE: tr02's Light Cycle spawn groups (`b_99`, `b_97`)
/// place it directly; it is objentry type 0, which FUN_1403df930 hands the
/// player factory (FUN_1403a7cb0, `YS::TRPLAYER`).
pub const LIGHT_CYCLE_RIDER: u32 = 0x5f5;

/// P_EX100_AL_CARPET: Agrabah's carpet body, Sora's spawn in al14's ride
/// programs (`e_50`..`e_55`, `m_00`; `test_room::carpet_room`), placed
/// as the player as the Light Cycle rider is.
pub const CARPET_RIDER: u32 = 0x4ff;

/// A spawn object (the 0x58-byte runtime record).
#[derive(Clone, Debug)]
pub struct SpawnObject {
    pub set: u32,
    pub point: SpawnPoint,
    /// bit0 disabled / fired, bit1 activated, bit3 zone hit this frame,
    /// bit4 guide shown this frame.
    pub flags: u32,
    pub deferred: bool,
    pub zones: Vec<Zone>,
    pub timer: f32,
    /// +0x0e "triggered" byte of the record.
    pub triggered: bool,
    /// +0x2c: a group point's wave (FUN_1403feb50); entities of spawn type 2
    /// come once it reaches their required count.
    pub wave: u8,
}

/// An entity the area creates, with the object yaw FUN_1403fe590 passes on.
#[derive(Clone, Debug)]
pub struct Spawn {
    pub set: u32,
    /// Index into `Area::objects` of the spawn point that holds it.
    pub point: usize,
    pub entity: Entity,
    /// `wrap(π − rotY)`.
    pub yaw: f32,
}

/// The player state the zone task reads.
#[derive(Clone, Copy, Debug, Default)]
pub struct PlayerProbe {
    pub position: [f32; 3],
    pub yaw: f32,
    /// Move direction (+0x10), unit or zero.
    pub move_direction: [f32; 3],
    /// +0x1c: 0 still, 2 walk, 8 run.
    pub move_speed: u32,
    /// FUN_1403bfb30: the player may act and move.
    pub can_move: bool,
}

/// What a zone hit asks the game to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    /// FUN_140152990 with the location `{world, area, entrance}` and
    /// programs −1; `world_changed` selects the fade presentation.
    Jump {
        world: u8,
        area: u8,
        entrance: u8,
        world_changed: bool,
        /// The exit point's id (record +2): FUN_1403ffb40 raises signal 1
        /// with it before the jump.
        point: u16,
    },
    /// FUN_140167fc0: show the destination's name this frame (opt 2
    /// appends sys 0x8add).
    Guide { world: u8, area: u8, suffix: bool },
    /// FUN_140167ef0 with FUN_1403f0470's message: the destination is
    /// story-blocked and the guide zone is faced (shown for 6 s).
    Blocked { world: u8, area: u8 },
    /// Type 3: raise signal `signal` with the point id.
    Signal { signal: u32, id: u16 },
    /// Type 8: switch background groups (0-based).
    BgGroups { on: Option<u8>, off: Option<u8> },
    /// Type 10: the player is in a rail point's zone; FUN_1403fe320 case 9
    /// keeps the point's id as the player's rail (+0xddc), the path a
    /// skateboard grinds along.
    Rail { id: u16 },
    /// Type 2: the player is in a group point's zone; the host runs
    /// [`Area::group_spawn`] for object `object`.
    Group { object: usize },
    /// Type 7 (FUN_1403fe320 case 6 -> FUN_14040c550): the player is in a
    /// Light Cycle turn zone. `mask` (the point's +0x1c word) names the
    /// sides offered (bit 0 left, bit 1 right); `show` is the zone's
    /// activator byte +0x28 bit 0: the arrows only show (request bit 0)
    /// instead of being offered for a turn (bit 1). Asked again every frame
    /// the player stays inside.
    CyclePrompt { mask: u32, show: bool },
    /// Type 9 (FUN_1403fe320 case 8 -> FUN_1404000a0): the player is in a
    /// streaming point's zone; the host runs [`Area::stream`] for object
    /// `object`.
    Stream { object: usize },
}

/// FUN_1404000a0's DAT_1405c9ef4: the least the facing may agree with the way
/// to an entity (the cosine of about 134 degrees) for it to be made, and the
/// most for a made one standing past [`STREAM_KEEP`] to go.
pub const STREAM_FACING: f32 = -0.7;
/// DAT_140623c08: a made entity this near (the larger of its x and z
/// distances) stays whichever way the player faces.
pub const STREAM_KEEP: f32 = 1000.;

/// What [`Area::stream`] asks for.
#[derive(Clone, Debug, Default)]
pub struct Stream {
    /// The entities to make (FUN_1403fe590).
    pub make: Vec<Spawn>,
    /// The serials of the made entities to take away (the object's vtable
    /// +0x38).
    pub remove: Vec<u16>,
}

/// Where FUN_1403fe6f0 makes a group entity (its spawn argument).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// At the record's position.
    Own,
    /// 1: a free place around the player (FUN_1403f3fa0 / FUN_1403f4080).
    NearPlayer,
    /// 2: a free place within the record's radius of its position.
    NearOwn(f32),
}

/// An entity a group point makes now.
#[derive(Clone, Debug)]
pub struct GroupSpawn {
    pub spawn: Spawn,
    pub place: Place,
}

/// The host's side of a group point.
pub trait Census {
    /// FUN_1403b41e0: an object with this spawn serial exists.
    fn alive(&self, serial: u16) -> bool;
    /// FUN_1403f5900 on DAT_142ae5e60: the serial is on the area's list of
    /// made objects (FUN_1403fe590 / FUN_1403fe650 add it when they make an
    /// object of objentry type 4, 13, 21 or 23; FUN_1403a2170 clears it at
    /// the area's load), so it is not made again once gone.
    fn listed(&self, serial: u16) -> bool;
    /// FUN_1403f5be0: put a made object's serial on the list.
    fn list(&mut self, object: u32, serial: u16);
    /// FUN_1403f5cd0: take the serial off the list.
    fn forget(&mut self, serial: u16);
    /// The objentry's +0x54 (what one living object counts).
    fn spawn_limit(&self, object: u32) -> u8;
}

pub struct Area {
    pub world: u8,
    pub area: u8,
    pub entrance: u8,
    pub setup: AreaSetup,
    pub objects: Vec<SpawnObject>,
    /// DAT_142a10500 bit 2: set when a jump was requested; zones stop.
    pub locked: bool,
}

impl Area {
    /// Registers every set the scripts named (FUN_1403a4e80), in order.
    /// `set(name)` returns the type-12 entry named `name`.
    pub fn new(
        world: u8,
        area: u8,
        entrance: u8,
        mut setup: AreaSetup,
        mut set: impl FnMut(u32) -> Option<SpawnSet>,
    ) -> Self {
        let mut objects: Vec<SpawnObject> = Vec::new();
        for r in &setup.spawns {
            let Some(s) = set(r.name) else { continue };
            for point in s.points {
                let mut flags = 0;
                // FUN_1403fdce0: type 5 or flags bit0 start disabled.
                if point.kind == 5 || point.flags & 1 != 0 {
                    flags |= 1;
                }
                let timer = if point.kind == 2 {
                    u16::from_le_bytes([point.header[0x1c], point.header[0x1d]]) as f32
                } else {
                    0.
                };
                objects.push(SpawnObject {
                    set: r.name,
                    point,
                    flags,
                    deferred: r.deferred,
                    zones: Vec::new(),
                    timer,
                    triggered: false,
                    wave: 0,
                });
            }
        }
        for o in &objects {
            register_signals(&mut setup.events, &o.point);
        }
        Self {
            world,
            area,
            entrance,
            setup,
            objects,
            locked: false,
        }
    }

    /// FUN_1403f61a0's point list for the entry a fired signal picked: kind
    /// 0 clears the point's disabled bit (FUN_1403fdf60), kind 1 sets it
    /// (FUN_1403fdf00), on the first registered object with that point id. A
    /// disabled type-2 point then runs its zone and waves like any other.
    pub fn apply_points(&mut self, points: &[(u16, u8)]) {
        for &(id, kind) in points {
            let Some(o) = self.objects.iter_mut().find(|o| o.point.id == id) else {
                continue;
            };
            match kind {
                0 => o.flags &= !1,
                1 => o.flags |= 1,
                _ => {}
            }
        }
    }

    /// The story-free half of FUN_1403f60d0 for a raised signal: the entry it
    /// picks switches its points and is used up (FUN_1403f61a0 sets its
    /// signal to -1). Its flags, events and jump are the story's. Returns the
    /// entry's index.
    pub fn raise_points(&mut self, signal: i32, arg: i32) -> Option<usize> {
        let index = script::find_entry(&self.setup.events, signal, arg)?;
        let points = std::mem::take(&mut self.setup.events[index].points);
        self.apply_points(&points);
        self.setup.events[index].signal = -1;
        Some(index)
    }

    /// FUN_1403a4e10 → FUN_1403ff550 for every non-deferred object: builds
    /// zones and returns the entities to create. `objentry(id)` is the
    /// 00objentry type and sub type bytes (+4, +5), `None` when the id has no
    /// record.
    pub fn activate(&mut self, objentry: impl Fn(u32) -> Option<(u8, u8)>) -> Vec<Spawn> {
        let mut out = Vec::new();
        for object in 0..self.objects.len() {
            if !self.objects[object].deferred {
                self.activate_object(object, &objentry, &mut out);
            }
        }
        out
    }

    /// `func_area_activate_unit` (1:45 FUN_14042ecb0 -> FUN_1403a4d90): every
    /// registered object of the set `name` (its first four characters
    /// packed) is no longer deferred (flag 2 cleared) and goes through
    /// FUN_1403ff550 now; returns the entities to create.
    pub fn activate_unit(
        &mut self,
        name: u32,
        objentry: impl Fn(u32) -> Option<(u8, u8)>,
    ) -> Vec<Spawn> {
        let mut out = Vec::new();
        for object in 0..self.objects.len() {
            if self.objects[object].set == name {
                self.objects[object].deferred = false;
                self.activate_object(object, &objentry, &mut out);
            }
        }
        out
    }

    /// The entities each deferred object would create were it activated
    /// now (what [`Area::activate_unit`] returns), for loading ahead.
    pub fn deferred_spawns(&self, objentry: impl Fn(u32) -> Option<(u8, u8)>) -> Vec<Spawn> {
        let mut out = Vec::new();
        for (object, o) in self.objects.iter().enumerate() {
            if o.deferred {
                self.object_spawns(object, &objentry, &mut out);
            }
        }
        out
    }

    /// FUN_1403ff550 for one object: its zones are built and its entities
    /// listed.
    fn activate_object(
        &mut self,
        object: usize,
        objentry: &impl Fn(u32) -> Option<(u8, u8)>,
        out: &mut Vec<Spawn>,
    ) {
        let o = &mut self.objects[object];
        o.flags |= 2;
        for (i, a) in o.point.activators.iter().enumerate() {
            if (o.point.kind == 6 || a.option.wrapping_sub(3) > 1)
                && let Some(z) = Zone::new(a, i)
            {
                o.zones.push(z);
            }
        }
        self.object_spawns(object, objentry, out);
    }

    fn object_spawns(
        &self,
        object: usize,
        objentry: &impl Fn(u32) -> Option<(u8, u8)>,
        out: &mut Vec<Spawn>,
    ) {
        let o = &self.objects[object];
        if o.point.kind == 9 {
            return;
        }
        for e in &o.point.entities {
            let Some((kind, sub_type)) = objentry(e.object) else {
                continue;
            };
            if e.spawn_type == 1 && e.spawn_arg != self.entrance {
                continue;
            }
            // A type-0x10 (MINIGAME) object is made only when
            // FUN_140551d20 says so.
            if kind == 0x10 && !minigame_made(e.object, sub_type) {
                continue;
            }
            // Spawn types 0, 1 and 3 create the entity unless the point
            // starts disabled; type 2 only counts (respawn points).
            if matches!(e.spawn_type, 0 | 1 | 3) && o.flags & 1 == 0 {
                out.push(Spawn {
                    set: o.set,
                    point: object,
                    entity: e.clone(),
                    yaw: wrap(PI - e.rotation[1]),
                });
            }
        }
    }

    /// `trap_unit_enable` / `trap_unit_disable` (FUN_140431000 /
    /// FUN_140430ff0): the first spawn object whose point id (record +2) is
    /// `id` has bit 0 of its status word (+4: disabled) cleared or set.
    /// Returns whether a point matched. [The exe writes past the table when
    /// none does; nothing happens here.]
    pub fn set_unit(&mut self, id: u32, enabled: bool) -> bool {
        let Some(o) = self
            .objects
            .iter_mut()
            .find(|o| u32::from(o.point.id) == id)
        else {
            return false;
        };
        if enabled {
            o.flags &= !1;
        } else {
            o.flags |= 1;
        }
        true
    }

    /// Entities of spawn type 2 (zone pop-in, FUN_1403fe320 case 5) of
    /// activated points, in file order. `point` is the object index.
    pub fn zone_spawns(&self, objentry_type: impl Fn(u32) -> Option<u8>) -> Vec<Spawn> {
        let mut out = Vec::new();
        for (object, o) in self.objects.iter().enumerate() {
            if o.deferred || o.flags & 2 == 0 {
                continue;
            }
            for e in &o.point.entities {
                if e.spawn_type == 2 && objentry_type(e.object).is_some() {
                    out.push(Spawn {
                        set: o.set,
                        point: object,
                        entity: e.clone(),
                        yaw: wrap(PI - e.rotation[1]),
                    });
                }
            }
        }
        out
    }

    /// FUN_1403fe6f0 for group point `index`: each entity of spawn type 2 that
    /// is neither alive nor on the made list and whose required count the wave has
    /// reached is made, the point's timer then waiting its respawn delay;
    /// with the timer run out the wave moves on (FUN_1403feb50) and the
    /// round repeats. What is made here counts as alive from then on.
    pub fn group_spawn(&mut self, index: usize, census: &mut dyn Census) -> Vec<GroupSpawn> {
        let mut made: Vec<u16> = Vec::new();
        let mut out = Vec::new();
        let Some(o) = self.objects.get_mut(index) else {
            return out;
        };
        loop {
            for e in &o.point.entities {
                if o.timer > 0. {
                    return out;
                }
                if e.spawn_type != 2
                    || made.contains(&e.serial)
                    || census.alive(e.serial)
                    || census.listed(e.serial)
                    || e.required_count > o.wave
                {
                    continue;
                }
                let place = match e.spawn_arg {
                    1 => Place::NearPlayer,
                    2 => Place::NearOwn(f32::from(e.radius)),
                    _ => Place::Own,
                };
                made.push(e.serial);
                census.list(e.object, e.serial);
                out.push(GroupSpawn {
                    spawn: Spawn {
                        set: o.set,
                        point: index,
                        entity: e.clone(),
                        yaw: wrap(PI - e.rotation[1]),
                    },
                    place,
                });
                o.timer = f32::from(e.respawn_delay);
            }
            if o.timer > 0. || !next_wave(o, census, &made) {
                return out;
            }
        }
    }

    /// `obj_levelup_unit` (1:291, FUN_14042dc10) on the unit at `index`,
    /// unless it is disabled (bit 0). FUN_1403ffe40: below 200 its wave
    /// (+0x2c) steps on by one; reaching the header's end (+0x23, when not
    /// 0) it goes back to the restart (+0x24), and each spawn-type-2 entity
    /// whose required count is at least the restart, listed and not alive,
    /// leaves the made list. Then FUN_1403fe320 acts for the unit with no
    /// zone object: a group point (case 1) makes its group, a streaming
    /// point (case 8) streams, both as their zones would ask.
    /// [U] The other kinds' cases (3's signal, 6's pop-in, 10's rail) are
    /// not built: `None` for them.
    pub fn level_up(&mut self, index: usize, census: &mut dyn Census) -> Option<Request> {
        let o = self.objects.get_mut(index)?;
        if o.flags & 1 != 0 {
            return None;
        }
        if o.wave < 200 {
            o.wave += 1;
            let (end, restart) = (o.point.header[0x23], o.point.header[0x24]);
            if end != 0 && end <= o.wave {
                for e in &o.point.entities {
                    if e.spawn_type == 2
                        && restart <= e.required_count
                        && census.listed(e.serial)
                        && !census.alive(e.serial)
                    {
                        census.forget(e.serial);
                    }
                }
                o.wave = restart;
            }
        }
        match o.point.kind {
            2 => {
                o.triggered = true;
                Some(Request::Group { object: index })
            }
            9 => {
                o.triggered = true;
                Some(Request::Stream { object: index })
            }
            _ => None,
        }
    }

    /// FUN_1404000a0 for streaming point `index` (type 9), the player at
    /// `player`. The point's +0x1c float is its reach: an entity is near when
    /// the larger of its x and z distances from the player is within it.
    /// - An entity not made (`position(serial)` is `None`) and not on the
    ///   made list is made when it is near (strictly) and the facing agrees
    ///   with the way to it (the normalized 3D difference) by more than
    ///   [`STREAM_FACING`].
    /// - A made one is taken away when it is not near, or when it is past
    ///   [`STREAM_KEEP`] with the facing agreeing by less than
    ///   [`STREAM_FACING`].
    pub fn stream(
        &self,
        index: usize,
        player: &PlayerProbe,
        position: impl Fn(u16) -> Option<[f32; 3]>,
        census: &dyn Census,
    ) -> Stream {
        let mut out = Stream::default();
        let Some(o) = self.objects.get(index) else {
            return out;
        };
        let reach = f32::from_bits(o.point.header_word());
        let facing = forward(player.yaw);
        let toward = |d: [f32; 3]| {
            let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if len > 0. {
                (d[0] * facing[0] + d[1] * facing[1] + d[2] * facing[2]) / len
            } else {
                0.
            }
        };
        for e in &o.point.entities {
            match position(e.serial) {
                None => {
                    if census.listed(e.serial) {
                        continue;
                    }
                    let d = sub(e.position, player.position);
                    if d[0].abs().max(d[2].abs()) < reach && toward(d) > STREAM_FACING {
                        out.make.push(Spawn {
                            set: o.set,
                            point: index,
                            entity: e.clone(),
                            yaw: wrap(PI - e.rotation[1]),
                        });
                    }
                }
                Some(at) => {
                    let d = sub(at, player.position);
                    let far = d[0].abs().max(d[2].abs());
                    if far > reach || (far > STREAM_KEEP && toward(d) < STREAM_FACING) {
                        out.remove.push(e.serial);
                    }
                }
            }
        }
        out
    }

    /// The player entity this entrance uses, if any: the party leader, the
    /// Light Cycle's rider, or on the world map the cursor (FUN_140393f50
    /// sub-kind 2 creates it as the player-class worldmap::Player).
    pub fn player_spawn(spawns: &[Spawn]) -> Option<&Spawn> {
        spawns
            .iter()
            .find(|s| s.entity.object == PLAYER)
            .or_else(|| spawns.iter().find(|s| s.entity.object == LIGHT_CYCLE_RIDER))
            .or_else(|| spawns.iter().find(|s| s.entity.object == CARPET_RIDER))
            .or_else(|| spawns.iter().find(|s| s.entity.object == WORLD_MAP_CURSOR))
    }

    /// FUN_1403a4f90 / FUN_1403ff000 for one frame. `blocked(world, area)`
    /// is FUN_1403f0560 ('dsa'); `event_running` covers FUN_1403abc80's
    /// event and mission gates.
    pub fn tick(
        &mut self,
        player: &PlayerProbe,
        event_running: bool,
        blocked: impl Fn(u8, u8) -> bool,
    ) -> Vec<Request> {
        let mut out = Vec::new();
        if self.locked || event_running {
            for o in &mut self.objects {
                o.flags &= !0x18;
            }
            return out;
        }
        let current_world = self.world;
        let mut jumped = false;
        for (index, o) in self
            .objects
            .iter_mut()
            .enumerate()
            .filter(|(_, o)| o.flags & 2 != 0)
        {
            o.flags &= !0x18;
            if o.flags & 1 != 0 || jumped {
                continue;
            }
            if o.point.kind == 4 {
                // Zone-tag points tag every battle object and make no
                // request (FUN_1403ff000 type 4): see `zone_tag`.
                continue;
            }
            if o.timer > 0. {
                o.timer -= 1.0;
            }
            for zi in 0..o.zones.len() {
                let z = &o.zones[zi];
                if o.point.kind == 6 && z_option(&o.point, z) != 1 {
                    continue;
                }
                if !z.contains(player.position) {
                    continue;
                }
                o.flags |= 8;
                // Type 2 (FUN_1403fe320 case 1): the group spawns
                // (FUN_1403fe6f0); the host has the objects it needs.
                if o.point.kind == 2 {
                    o.triggered = true;
                    out.push(Request::Group { object: index });
                    break;
                }
                // Type 6 (case 5) makes its spawn-type-2 entities with no
                // living object and returns 1. Every such entity in the
                // installed areas is a townsperson (objentry type 15): the
                // host pops them in and out (`zone_spawns`, `field_npcs`).
                if o.point.kind == 6 {
                    break;
                }
                // Type 9 (case 8) streams its entities (FUN_1404000a0) and
                // returns 1.
                if o.point.kind == 9 {
                    o.triggered = true;
                    out.push(Request::Stream { object: index });
                    break;
                }
                let (stop, req) = hit(o, zi, player, current_world, &blocked);
                if let Some(r) = req {
                    if matches!(r, Request::Jump { .. }) {
                        jumped = true;
                    }
                    out.push(r);
                }
                if stop {
                    break;
                }
            }
        }
        if jumped {
            self.locked = true;
        }
        out
    }

    /// The group points (type 2) another player at `position` stands in, as
    /// [`Area::tick`] finds this one's: they come for him too. [rewrite
    /// design: the original has one player]
    pub fn groups_at(&mut self, position: [f32; 3]) -> Vec<usize> {
        if self.locked {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (index, o) in self.objects.iter_mut().enumerate() {
            let on = o.flags & 3 == 2 && o.point.kind == 2;
            if on && o.zones.iter().any(|z| z.contains(position)) {
                o.triggered = true;
                out.push(index);
            }
        }
        out
    }

    /// FUN_1403a4f90's pass over the zone-tag points (FUN_1403ff000 type 4)
    /// for one battle object at `position` whose tag (+0xcf4,
    /// `trap_obj_touch_zone`) was `previous`. Each activated, enabled type-4
    /// point with a zone holding the object writes its id (record +2); one
    /// whose id differs from the tag so far also posts the event signal of
    /// its +0x1c word (FUN_1403aabe0, the object's spawn serial as the
    /// argument). An object no point holds is tagged [`NO_ZONE`]. The pass
    /// runs whatever the event gate (FUN_1403abc80 guards the other types
    /// only). Returns the tag and the signal codes, in point order.
    pub fn zone_tag(&self, position: [f32; 3], previous: u32) -> (u32, Vec<u32>) {
        const PASS: u32 = 0x1_0000;
        let mut tag = previous | PASS;
        let mut signals = Vec::new();
        for o in &self.objects {
            if o.flags & 2 == 0 || o.flags & 1 != 0 || o.point.kind != 4 {
                continue;
            }
            if !o.zones.iter().any(|z| z.contains(position)) {
                continue;
            }
            let id = u32::from(o.point.id);
            if tag & !PASS != id {
                signals.push(o.point.header_word());
            }
            tag = id;
        }
        if tag & PASS != 0 {
            tag = NO_ZONE;
        }
        (tag, signals)
    }
}

/// FUN_1403fdce0's signal records: each `{id, arg, kind}` of a point adds the
/// point's id to the event entry keyed (id, arg) — any arg for signal 0x4a —
/// made when there is none (FUN_1403f5dc0), kind 0 to enable the point when
/// the entry fires (FUN_1403f6320), kind 1 to disable it (FUN_1403f62e0).
fn register_signals(events: &mut Vec<EventEntry>, point: &SpawnPoint) {
    for s in &point.signals {
        let signal = i32::from(s.id as i16);
        let arg = if s.id == 0x4a { -1 } else { i32::from(s.arg) };
        let index = match events
            .iter()
            .position(|e| e.signal == signal && e.spawn_id == arg)
        {
            Some(i) => i,
            None => {
                events.push(EventEntry {
                    signal,
                    spawn_id: arg,
                    ..Default::default()
                });
                events.len() - 1
            }
        };
        if s.kind <= 1 {
            events[index].points.push((point.id & 0x1fff, s.kind));
        }
    }
}

/// The zone tag of an object no type-4 point holds (the object constructor
/// FUN_1403d2da0 and FUN_1403a4f90 write 0xffffffff).
pub const NO_ZONE: u32 = u32::MAX;

/// FUN_1403feb50: once the living entities of the point weigh no more than
/// its limit (header +0x22), the wave steps on (header +0x23 sends it back to
/// +0x24, taking off the made list of the entities of the waves to come)
/// until a wave some type-2 entity waits for; false when none (or past 199).
fn next_wave(o: &mut SpawnObject, census: &mut dyn Census, made: &[u16]) -> bool {
    if o.wave >= 200 {
        return false;
    }
    let alive = |c: &dyn Census, s: u16| made.contains(&s) || c.alive(s);
    let mut weight = 0u32;
    for e in &o.point.entities {
        let counts = match e.spawn_type {
            0 | 3 => true,
            2 => e.required_count <= o.wave,
            _ => false,
        };
        if counts && (!census.listed(e.serial) || alive(census, e.serial)) {
            weight += u32::from(census.spawn_limit(e.object));
        }
    }
    if weight > u32::from(o.point.header[0x22]) {
        return false;
    }
    // [I] A restart wave no entity waits for would loop without end; the
    // steps are bounded here.
    for _ in 0..400 {
        o.wave += 1;
        let (end, restart) = (o.point.header[0x23], o.point.header[0x24]);
        if end != 0 && end <= o.wave {
            for e in &o.point.entities {
                if e.spawn_type == 2
                    && restart <= e.required_count
                    && census.listed(e.serial)
                    && !alive(census, e.serial)
                {
                    census.forget(e.serial);
                }
            }
            o.wave = restart;
        }
        if o.point
            .entities
            .iter()
            .any(|e| e.spawn_type == 2 && e.required_count == o.wave)
        {
            return true;
        }
        if o.wave >= 200 {
            return false;
        }
    }
    false
}

/// FUN_140551d20: an objentry of type 0x10 (`MINIGAME`) is made from a spawn
/// point when it is not object 0x61e and its sub type (+5) is one of these
/// (the Pooh games' players and friends, Agrabah's carpet game). Prizes and
/// the games' own pieces are left to the games.
pub fn minigame_made(object: u32, sub_type: u8) -> bool {
    object != 0x61e
        && matches!(
            sub_type,
            0 | 1 | 2 | 5 | 6 | 0xf | 0x10 | 0x11 | 0x19 | 0x1b | 200 | 0xc9
        )
}

/// Type 6 tests only zones whose u16 +0x2c is 1.
fn z_option(p: &SpawnPoint, z: &Zone) -> u16 {
    let raw = &p.activators[z.activator].raw;
    u16::from_le_bytes([raw[0x2c], raw[0x2d]])
}

/// FUN_1403fe320 for the spawn types that act on the player. Returns
/// (stop testing further zones of this object, request).
fn hit(
    o: &mut SpawnObject,
    zi: usize,
    player: &PlayerProbe,
    current_world: u8,
    blocked: &impl Fn(u8, u8) -> bool,
) -> (bool, Option<Request>) {
    match o.point.kind {
        1 => {
            o.triggered = true;
            (false, exit(o, zi, player, current_world, blocked))
        }
        3 => {
            o.triggered = true;
            o.flags |= 1;
            (
                true,
                Some(Request::Signal {
                    signal: o.point.header_word(),
                    id: o.point.id,
                }),
            )
        }
        8 => {
            let a = &o.point.activators[o.zones[zi].activator];
            let on = (a.group_on != 0).then(|| a.group_on - 1);
            let off = (a.group_off != 0).then(|| a.group_off - 1);
            (false, Some(Request::BgGroups { on, off }))
        }
        10 => (true, Some(Request::Rail { id: o.point.id })),
        // Case 6 returns 0: the object's other zones are still tested.
        7 => {
            let a = &o.point.activators[o.zones[zi].activator];
            (
                false,
                Some(Request::CyclePrompt {
                    mask: o.point.header_word(),
                    show: a.raw[0x28] & 1 != 0,
                }),
            )
        }
        // Types 2, 6 and 9 are handled before.
        _ => (true, None),
    }
}

/// FUN_1403ffb40.
fn exit(
    o: &mut SpawnObject,
    zi: usize,
    player: &PlayerProbe,
    current_world: u8,
    blocked: &impl Fn(u8, u8) -> bool,
) -> Option<Request> {
    let a = o.point.exit_area();
    let (world, area) = match a {
        100 => (0x12, 1),
        101 => (2, 40),
        _ => (current_world, a),
    };
    let entrance = o.point.exit_entrance();
    let is_blocked = blocked(world, area);
    let z = &o.zones[zi];
    match z.option {
        0 => {
            if o.flags & 1 == 0 && !is_blocked && direction_ok(z, o.point.exit_zone_arg(), player) {
                o.flags |= 1;
                return Some(Request::Jump {
                    world,
                    area,
                    entrance,
                    world_changed: world != current_world,
                    point: o.point.id,
                });
            }
            None
        }
        1 | 2 if o.flags & 0x10 == 0 => {
            let v = [
                z.center[0] - player.position[0],
                0.,
                z.center[2] - player.position[2],
            ];
            let len = (v[0] * v[0] + v[2] * v[2]).sqrt();
            let v = if len > 0. {
                [v[0] / len, 0., v[2] / len]
            } else {
                v
            };
            let f = forward(player.yaw);
            if v[0] * f[0] + v[1] * f[1] + v[2] * f[2] >= 0.0 {
                o.flags |= 0x10;
                return Some(if is_blocked {
                    Request::Blocked { world, area }
                } else {
                    Request::Guide {
                        world,
                        area,
                        suffix: z.option == 2,
                    }
                });
            }
            None
        }
        _ => None,
    }
}

/// FUN_140421330 / FUN_1403ba9e0.
fn direction_ok(z: &Zone, mode: u8, p: &PlayerProbe) -> bool {
    match mode {
        0 => true,
        1 | 2 => {
            if !p.can_move || p.move_speed == 0 {
                return false;
            }
            let dir = forward(-z.rot_y - 1.570_796_4);
            let f = forward(p.yaw);
            let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
            dot(dir, f) >= 0.7 && dot(dir, p.move_direction) >= 0.7
        }
        _ => false,
    }
}
