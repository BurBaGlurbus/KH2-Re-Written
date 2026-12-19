//! The flight's stage script and its enemies: zones that start by the
//! stage's distance (FUN_1401ee780), their spawn groups' generators
//! (FUN_1401ec470 -> gb::GENERATOR, FUN_1401ec330 -> gb::SUB_GENERATOR,
//! FUN_1401eecf0), each enemy placed by the group's formation
//! (FUN_1401ea880) and made with its `enemyparam.bin` HP (FUN_140212f80:
//! obj+0x450 from the record's +0x20), and the damage a shot does
//! (FUN_140214190).

/// A zone (script table 0), as the stage file holds it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    pub group: u16,
    pub distance: f32,
    pub chained: bool,
}

/// A spawn group (script table 1), as the stage file holds it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Group {
    pub zone: u16,
    pub delay: u16,
    pub position: [f32; 3],
    pub rail_relative: bool,
    pub wave_pause: u8,
    pub waves: u8,
    pub difficulty: [u8; 2],
    pub held: bool,
    pub formation: u8,
    pub interval: u8,
    /// +6: the path its enemies follow, -1 for none.
    pub path: i16,
    pub slots: [(i32, u8); 3],
    /// Each slot's obj+0x200 block (`data::gummi_stage::SpawnGroup::params`).
    pub params: [[u8; 32]; 3],
}

impl Group {
    fn wave_size(&self) -> u32 {
        self.slots.iter().map(|s| u32::from(s.1)).sum()
    }

    fn object(&self, mut n: u32) -> Option<(i32, usize)> {
        for (k, &(object, count)) in self.slots.iter().enumerate() {
            if n < u32::from(count) {
                return Some((object, k));
            }
            n -= u32::from(count);
        }
        None
    }
}

/// FUN_1401ea880's spacing (DAT_140623be4) and its negative
/// (DAT_1405b22e8).
pub const SPACING: f32 = 100.;

/// FUN_1401ea880: the `index`th enemy's offset from the group's place in a
/// wave of `count`. Kinds 0-3, 6 and 7 are the fixed formations; 4, 5 (a
/// helper, FUN_1401ea7b0) and 8 (random) are [U] and stand at the place.
pub fn formation(kind: u8, index: u32, count: u32) -> [f32; 3] {
    if index == 0 {
        return [0.; 3];
    }
    // Every other one to each side: 1 -> -1, 2 -> +1, 3 -> -2 ...
    let half = index.div_ceil(2) as f32;
    let side = if index & 1 != 0 { -half } else { half };
    match kind {
        1 => [side * SPACING, 0., 0.],
        // 2: the side's offset and the same distance back; 3: forward.
        2 => [side * SPACING, 0., -half * SPACING],
        3 => [side * SPACING, 0., half * SPACING],
        6 => {
            let step = std::f32::consts::TAU / (count.saturating_sub(1).max(1)) as f32;
            let a = step * (index - 1) as f32;
            [a.sin() * SPACING, a.cos() * SPACING, 0.]
        }
        7 => {
            let ring = ((index - 1) >> 2) as f32 + 1.;
            match (index - 1) & 3 {
                0 => [ring * SPACING, 0., 0.],
                1 => [0., ring * SPACING, 0.],
                2 => [-ring * SPACING, 0., 0.],
                _ => [0., -ring * SPACING, 0.],
            }
        }
        _ => [0.; 3],
    }
}

/// One enemy made by a generator.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Enemy {
    pub object: i32,
    pub position: [f32; 3],
    /// obj+0x450: -1 once destroyed; 0 never takes damage.
    pub hp: i32,
    pub scale: f32,
    /// FUN_140214190: the hit flash (obj+0x454 = 8 frames).
    pub flash: f32,
    /// obj+0x200: the slot's parameters (the script reads them).
    pub params: [u8; 32],
    /// FUN_1401e7040 (obj+0x1fc bit 1): the enemy fades out and goes.
    pub gone: bool,
    /// obj+0x460: the path it is on.
    pub follower: Option<crate::path::Follower>,
}

impl Enemy {
    /// FUN_1402142d0 / FUN_140214190: a hit of `damage`. True when it
    /// destroyed the enemy.
    pub fn hit(&mut self, damage: i32) -> bool {
        if self.hp < 0 {
            return false;
        }
        self.flash = 8.;
        if self.hp == 0 {
            return false;
        }
        self.hp -= damage;
        if self.hp < 1 {
            self.hp = -1;
            return true;
        }
        false
    }

    pub fn destroyed(&self) -> bool {
        self.hp < 0
    }
}

/// A running generator: one group's waves.
#[derive(Clone, Debug)]
struct Generator {
    group: usize,
    /// Frames since the zone started.
    clock: f32,
    /// Frames to the next enemy, or to the next wave between waves.
    wait: f32,
    started: bool,
    wave: u8,
    in_wave: u32,
    done: bool,
}

/// Which script table a zone cue comes from (`data::gummi_stage::Cue`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CueTable {
    /// Table 3, gb::CAMERAC: a scripted view turn.
    Camera,
    /// Table 4, gb::ALERT: the HUD's warning of a view turn.
    Alert,
    /// Table 5, gb::FADEC: a screen fade.
    Fade,
    /// Table 6, gb::EX: an effect at the ship and a sound.
    Ex,
}

/// A zone cue, as the stage file holds it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    pub table: CueTable,
    pub zone: u16,
    pub kind: u8,
    pub sub: u8,
    pub levels: [u8; 2],
    pub value: u32,
}

/// What a tick of the script did, for the host's log.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Zone {
        index: usize,
        group: u16,
    },
    /// FUN_1401ec470 made a cue's object as its zone started; FUN_1401ee780
    /// runs each kind's list once, later in the same frame, and frees it.
    Cue(Cue),
    Spawn {
        enemy: usize,
        group: usize,
        object: i32,
        position: [f32; 3],
        hp: i32,
    },
}

/// The stage script at run time.
#[derive(Clone, Debug, Default)]
pub struct Script {
    zones: Vec<Zone>,
    groups: Vec<Group>,
    /// Script tables 3 to 6.
    pub cues: Vec<Cue>,
    /// The next zone (in table order, sorted by distance) to test.
    next_zone: usize,
    generators: Vec<Generator>,
    /// Script table 2.
    pub paths: Vec<crate::path::Path>,
    /// Each path's id.
    pub path_ids: Vec<u16>,
    pub enemies: Vec<Enemy>,
    pub destroyed: u32,
}

impl Script {
    pub fn new(zones: Vec<Zone>, groups: Vec<Group>) -> Self {
        Script {
            zones,
            groups,
            ..Default::default()
        }
    }

    /// One frame at stage distance `distance` and difficulty `difficulty`
    /// (FUN_140151ae0). `param` gives an object's HP and scale; `place`
    /// turns a rail-relative group's place into the stage's (FUN_1401eae80);
    /// `pathed` says whether an object takes its group's path (FUN_1401e7000:
    /// its entry's type 3, 4, 8 or 13).
    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        distance: f32,
        difficulty: u8,
        param: impl Fn(i32) -> Option<(i32, f32)>,
        pathed: impl Fn(i32) -> bool,
        place: impl Fn([f32; 3]) -> [f32; 3],
        dt: f32,
    ) -> Vec<Event> {
        let mut out = Vec::new();
        // FUN_1401ee780: the zones whose distance is reached, in order; a
        // chained one only another zone's end starts ([U] not modelled).
        while let Some(z) = self.zones.get(self.next_zone).copied() {
            if distance < z.distance {
                break;
            }
            if !z.chained {
                out.push(Event::Zone {
                    index: self.next_zone,
                    group: z.group,
                });
                // FUN_1401ec470: a generator for each group of the zone in
                // the difficulty range.
                for (g, group) in self.groups.iter().enumerate() {
                    if group.zone == z.group
                        && group.difficulty[0] <= difficulty
                        && difficulty <= group.difficulty[1]
                    {
                        self.generators.push(Generator {
                            group: g,
                            clock: 0.,
                            wait: 0.,
                            started: false,
                            wave: 0,
                            in_wave: 0,
                            done: false,
                        });
                    }
                }
                // Then the zone's cues: the camera turns and alerts within
                // the level range, every fade and EX cue.
                for c in &self.cues {
                    let ranged = matches!(c.table, CueTable::Camera | CueTable::Alert);
                    if c.zone == z.group
                        && (!ranged || (c.levels[0] <= difficulty && difficulty <= c.levels[1]))
                    {
                        out.push(Event::Cue(*c));
                    }
                }
            }
            self.next_zone += 1;
        }
        for g in &mut self.generators {
            if g.done {
                continue;
            }
            let group = self.groups[g.group];
            g.clock += dt;
            if !g.started {
                if g.clock < f32::from(group.delay) || group.held {
                    continue;
                }
                g.started = true;
            }
            // FUN_1401eecf0: one enemy each `interval` frames, the wave's
            // pause between waves, `waves` waves.
            g.wait -= dt;
            while g.wait <= 0. && !g.done {
                let count = group.wave_size();
                if count == 0 {
                    g.done = true;
                    break;
                }
                let n = g.in_wave;
                if let Some((object, slot)) = group.object(n) {
                    let o = formation(group.formation, n, count);
                    let at = std::array::from_fn(|k| group.position[k] + o[k]);
                    let at = if group.rail_relative { place(at) } else { at };
                    let (hp, scale) = param(object).unwrap_or((0, 1.));
                    // FUN_1401ec330: the first path of the group's id;
                    // FUN_1402157e0 keeps the formation offset.
                    let follower = (group.path != -1 && pathed(object))
                        .then(|| self.path_ids.iter().position(|&id| id as i16 == group.path))
                        .flatten()
                        .map(|p| crate::path::Follower::new(p, o));
                    self.enemies.push(Enemy {
                        object,
                        position: at,
                        hp,
                        scale,
                        flash: 0.,
                        params: group.params[slot],
                        gone: false,
                        follower,
                    });
                    out.push(Event::Spawn {
                        enemy: self.enemies.len() - 1,
                        group: g.group,
                        object,
                        position: at,
                        hp,
                    });
                }
                g.in_wave += 1;
                if g.in_wave >= count {
                    g.in_wave = 0;
                    g.wave += 1;
                    if g.wave >= group.waves.max(1) {
                        g.done = true;
                    }
                    g.wait += f32::from(group.wave_pause);
                } else {
                    g.wait += f32::from(group.interval.max(1));
                }
            }
        }
        for e in &mut self.enemies {
            e.flash = (e.flash - dt).max(0.);
        }
        out
    }

    /// A shot at `at` (stage space) against the live enemies within
    /// `radius` times their scale: the first one it reaches takes the hit.
    /// Returns (enemy, destroyed) when it struck one.
    /// FUN_140218a60: whether a standing enemy is within `radius` of `at`.
    pub fn touches(&self, at: [f32; 3], radius: f32) -> bool {
        self.enemies.iter().any(|e| {
            !e.destroyed() && !e.gone && {
                let d: f32 = (0..3).map(|k| (e.position[k] - at[k]).powi(2)).sum();
                d.sqrt() <= radius * e.scale.max(0.1)
            }
        })
    }

    /// FUN_140218900: every standing enemy within `radius` of `at` takes
    /// `damage` (FUN_140214190). Each hit and whether it destroyed.
    pub fn blast(&mut self, at: [f32; 3], radius: f32, damage: i32) -> Vec<(usize, bool)> {
        let mut out = Vec::new();
        for (i, e) in self.enemies.iter_mut().enumerate() {
            if e.destroyed() || e.gone {
                continue;
            }
            let d: f32 = (0..3).map(|k| (e.position[k] - at[k]).powi(2)).sum();
            if d.sqrt() > radius * e.scale.max(0.1) {
                continue;
            }
            let destroyed = e.hit(damage);
            if destroyed {
                self.destroyed += 1;
            }
            out.push((i, destroyed));
        }
        out
    }

    /// Enemy `i` taking a shot within `radius` (times its scale) of `at`,
    /// as a missile hits only the lock-on's target (FUN_14021a000):
    /// whether it was destroyed; `None` out of reach, destroyed or gone.
    pub fn shot_at(&mut self, i: usize, at: [f32; 3], radius: f32, damage: i32) -> Option<bool> {
        let e = self.enemies.get_mut(i)?;
        if e.destroyed() || e.gone {
            return None;
        }
        let d: f32 = (0..3).map(|k| (e.position[k] - at[k]).powi(2)).sum();
        if d.sqrt() > radius * e.scale.max(0.1) {
            return None;
        }
        let destroyed = e.hit(damage);
        if destroyed {
            self.destroyed += 1;
        }
        Some(destroyed)
    }

    pub fn shot(&mut self, at: [f32; 3], radius: f32, damage: i32) -> Option<(usize, bool)> {
        let (i, e) = self.enemies.iter_mut().enumerate().find(|(_, e)| {
            !e.destroyed() && !e.gone && {
                let d: f32 = (0..3).map(|k| (e.position[k] - at[k]).powi(2)).sum();
                d.sqrt() <= radius * e.scale.max(0.1)
            }
        })?;
        let destroyed = e.hit(damage);
        if destroyed {
            self.destroyed += 1;
        }
        Some((i, destroyed))
    }
}
