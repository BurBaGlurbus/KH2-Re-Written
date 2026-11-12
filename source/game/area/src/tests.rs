use super::*;
use data::ard::Activator;

fn entity(object: u32, spawn_type: u8, spawn_arg: u8, rot_y: f32) -> Entity {
    Entity {
        object,
        position: [1., 2., 3.],
        rotation: [0., rot_y, 0.],
        spawn_type,
        spawn_arg,
        serial: 0,
        arg1: 0,
        arg2: 0,
        talk: 0,
        respawn_delay: 0,
        reaction: 0,
        radius: 0,
        required_count: 0,
        raw: [0; 0x40],
    }
}

fn point(kind: u8, entities: Vec<Entity>, activators: Vec<Activator>) -> SpawnPoint {
    let mut header = [0; 0x2c];
    header[0] = kind;
    header[0x1c] = 6;
    header[0x1d] = 3;
    SpawnPoint {
        kind,
        flags: 0,
        id: 40,
        header,
        entities,
        activators,
        walk_paths: vec![],
        return_params: vec![],
        signals: vec![],
    }
}

fn box_zone(option: u16) -> Activator {
    Activator {
        shape: 0,
        option,
        center: [0., 0., 100.],
        extent: [50., 50., 50.],
        rotation: [0.; 3],
        flags: 0,
        group_on: 0,
        group_off: 0,
        raw: [0; 0x40],
    }
}

fn area(points: Vec<SpawnPoint>, entrance: u8) -> Area {
    let mut setup = AreaSetup::default();
    setup.spawns.push(script::Registered {
        name: 1,
        deferred: false,
    });
    let mut points = Some(points);
    Area::new(2, 8, entrance, setup, |_| {
        Some(SpawnSet {
            version: 2,
            points: points.take()?,
        })
    })
}

struct Seen {
    alive: Vec<u16>,
    listed: Vec<u16>,
}
impl Census for Seen {
    fn alive(&self, s: u16) -> bool {
        self.alive.contains(&s)
    }
    fn listed(&self, s: u16) -> bool {
        self.listed.contains(&s)
    }
    fn list(&mut self, _: u32, s: u16) {
        self.listed.push(s);
    }
    fn forget(&mut self, s: u16) {
        self.listed.retain(|&d| d != s);
    }
    fn spawn_limit(&self, _: u32) -> u8 {
        1
    }
}

fn group(entities: Vec<Entity>) -> Area {
    let mut a = area(vec![point(2, entities, vec![box_zone(0)])], 0);
    a.objects[0].timer = 0.;
    a
}

#[test]
fn a_cleared_units_signal_enables_the_next_waves_point() {
    // As tt08's b_40: point 58 starts disabled and carries the record
    // {3, 57, kind 0}; point 57 clearing raises 3 with its id.
    let mut next = point(2, vec![], vec![box_zone(0)]);
    next.id = 58;
    next.flags = 1;
    next.signals.push(data::ard::Signal {
        id: 3,
        arg: 57,
        kind: 0,
        raw: [0; 8],
    });
    let mut first = point(2, vec![], vec![box_zone(0)]);
    first.id = 57;
    let mut a = area(vec![first, next], 0);
    assert_eq!(a.objects[1].flags & 1, 1);
    let e = script::find_entry(&a.setup.events, 3, 57).expect("registered entry");
    assert_eq!(a.setup.events[e].points, vec![(58, 0)]);
    // Another unit's signal leaves it.
    assert_eq!(a.raise_points(3, 12), None);
    assert_eq!(a.objects[1].flags & 1, 1);
    assert_eq!(a.raise_points(3, 57), Some(e));
    assert_eq!(a.objects[1].flags & 1, 0);
    // The entry is used up.
    assert_eq!(a.raise_points(3, 57), None);
    // Kind 1 disables, and 0x4a records match any argument.
    let mut gate = point(2, vec![], vec![]);
    gate.id = 9;
    gate.signals.push(data::ard::Signal {
        id: 0x4a,
        arg: 7,
        kind: 1,
        raw: [0; 8],
    });
    let mut a = area(vec![gate], 0);
    assert!(a.raise_points(0x4a, 1234).is_some());
    assert_eq!(a.objects[0].flags & 1, 1);
}

fn member(serial: u16, required_count: u8, respawn_delay: u16) -> Entity {
    Entity {
        serial,
        required_count,
        respawn_delay,
        ..entity(301, 2, 0, 0.)
    }
}

#[test]
fn a_group_makes_its_wave_then_the_next_once_the_first_is_down() {
    // FUN_1403fe6f0 / FUN_1403feb50 with a limit of 0 (header +0x22):
    // wave 0's entity comes (and goes on the made list); wave 1's waits
    // until it is gone.
    let mut a = group(vec![member(34, 0, 0), member(35, 1, 0)]);
    let mut seen = Seen {
        alive: vec![],
        listed: vec![],
    };
    let made = a.group_spawn(0, &mut seen);
    assert_eq!(
        made.iter()
            .map(|g| g.spawn.entity.serial)
            .collect::<Vec<_>>(),
        [34]
    );
    assert_eq!(made[0].place, Place::Own);
    seen.alive.push(34);
    assert!(a.group_spawn(0, &mut seen).is_empty(), "34 still stands");
    seen.alive.clear();
    let made = a.group_spawn(0, &mut seen);
    assert_eq!(
        made.iter()
            .map(|g| g.spawn.entity.serial)
            .collect::<Vec<_>>(),
        [35]
    );
    assert_eq!(a.objects[0].wave, 1);
}

#[test]
fn a_respawn_delay_holds_the_next_entity() {
    let mut a = group(vec![member(40, 0, 30), member(41, 0, 0)]);
    let mut seen = Seen {
        alive: vec![],
        listed: vec![],
    };
    assert_eq!(a.group_spawn(0, &mut seen).len(), 1);
    assert_eq!(a.objects[0].timer, 30.);
    assert!(a.group_spawn(0, &mut seen).is_empty());
    a.objects[0].timer = 0.;
    seen.alive.push(40);
    let made = a.group_spawn(0, &mut seen);
    assert_eq!(made[0].spawn.entity.serial, 41);
}
#[test]
fn a_zone_tag_point_tags_objects_inside_and_signals_on_entry() {
    // FUN_1403ff000 type 4 through FUN_1403a4f90: the point's id (40)
    // while inside, its +0x1c word (0x306) posted once on entry, and
    // 0xffffffff outside every point.
    let mut a = area(vec![point(4, vec![], vec![box_zone(0)])], 0);
    a.activate(|_| Some(1));
    assert_eq!(a.zone_tag([0., 0., 100.], NO_ZONE), (40, vec![0x306]));
    assert_eq!(a.zone_tag([0., 0., 100.], 40), (40, vec![]));
    assert_eq!(a.zone_tag([0., 0., 300.], 40), (NO_ZONE, vec![]));
    // A disabled point tags nothing.
    a.objects[0].flags |= 1;
    assert_eq!(a.zone_tag([0., 0., 100.], NO_ZONE), (NO_ZONE, vec![]));
}

#[test]
fn wrap_matches_the_fmod_form() {
    assert!((wrap(PI - 1.7802) - (PI - 1.7802)).abs() < 1e-6);
    assert!((wrap(4.0) - (4.0 - TWO_PI)).abs() < 1e-5);
    assert!((wrap(-4.0) - (TWO_PI - 4.0)).abs() < 1e-5);
}

#[test]
fn entrance_selects_the_player() {
    let mut a = area(
        vec![point(
            1,
            vec![
                entity(PLAYER, 1, 0, 0.),
                entity(PLAYER, 1, 1, 1.),
                entity(900, 0, 0, 0.),
            ],
            vec![],
        )],
        1,
    );
    let spawns = a.activate(|_| Some(1));
    assert_eq!(spawns.len(), 2);
    let p = Area::player_spawn(&spawns).unwrap();
    assert_eq!(p.entity.spawn_arg, 1);
    assert!((p.yaw - (PI - 1.)).abs() < 1e-6);
}

#[test]
fn exit_jumps_once_and_guide_needs_facing() {
    let mut a = area(vec![point(1, vec![], vec![box_zone(0), box_zone(1)])], 0);
    a.activate(|_| Some(1));
    let mut p = PlayerProbe {
        position: [0., 0., 100.],
        // Facing −Z, away from nothing: the guide centre is the player's
        // own position here, so the dot is 0 and the guide shows.
        yaw: PI,
        ..Default::default()
    };
    let r = a.tick(&p, false, |_, _| false);
    assert_eq!(
        r[0],
        Request::Jump {
            world: 2,
            area: 6,
            entrance: 3,
            world_changed: false,
            point: 40,
        }
    );
    assert!(a.locked);
    assert!(a.tick(&p, false, |_, _| false).is_empty());
    // Outside: nothing.
    let mut b = area(vec![point(1, vec![], vec![box_zone(0)])], 0);
    b.activate(|_| Some(1));
    p.position = [0., 0., 200.];
    assert!(b.tick(&p, false, |_, _| false).is_empty());
    // Blocked destination: no jump.
    p.position = [0., 0., 100.];
    assert!(b.tick(&p, false, |_, _| true).is_empty());
}
