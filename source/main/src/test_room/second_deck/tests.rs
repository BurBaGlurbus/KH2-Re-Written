use super::*;

fn deck() -> SecondDeck {
    let command = |id: u16, icon: u8, cost: u8, flags: u32| {
        (
            id,
            Command {
                id,
                name: 0,
                execute: 0,
                argument: 0,
                submenu: -1,
                icon,
                flags,
                cost,
                time: 0,
                decider: 0,
                chain: 0,
                form_mask: 0,
                group: 0,
                reaction: Default::default(),
            },
        )
    };
    SecondDeck {
        summons: vec![
            SummonRow {
                command: 0x1bf,
                charm: 0x17f,
                ..SummonRow::default()
            },
            SummonRow {
                command: 0x59,
                charm: 0x9f,
                ..SummonRow::default()
            },
        ],
        limits: vec![
            // Timeless River's Goofy first, then the plain one.
            LimitRow {
                id: 3,
                members: [3, 1, 0],
                command: 0xff,
                ability: 0xc9,
                world: 13,
                file: [0; 32],
            },
            LimitRow {
                id: 3,
                members: [3, 1, 0],
                command: 0xfe,
                ability: 0xc9,
                world: 0,
                file: [0; 32],
            },
            LimitRow {
                id: 13,
                members: [1, 2, 3],
                command: 0x1e4,
                ability: 0xc6,
                world: 0,
                file: [0; 32],
            },
            LimitRow {
                id: 13,
                members: [1, 0, 0],
                command: 0x26c,
                ability: 0xc6,
                world: 0,
                file: [0; 32],
            },
            // A summon's limit and a Limit Form limit (no ability).
            LimitRow {
                id: 14,
                members: [1, 202, 0],
                command: 0x1d4,
                ability: 0xa0,
                world: 0,
                file: [0; 32],
            },
            LimitRow {
                id: 21,
                members: [1, 0, 0],
                command: 0x2ba,
                ability: 0,
                world: 0,
                file: [0; 32],
            },
        ],
        commands: HashMap::from([
            command(0x1bf, 5, 3, 0x112),
            command(0x59, 5, 3, 0x112),
            command(0x5c, 6, 0, 0x13),
            command(0x5d, 6, 0, 0x13),
            command(0xff, 0, 0xff, 0x110),
            command(0xfe, 0, 0xff, 0x112),
            command(0x1e4, 0, 0xff, 0x111),
            command(0x26c, 0, 0xff, 0x111),
            command(SUMMON, 5, 3, 0x113),
            command(PARTY, 6, 0, 0x13),
            command(LIMIT, 7, 0, 0x111),
            command(BLANK, 0, 0, 0x11),
        ]),
        names: HashMap::new(),
        ability_bits: HashMap::from([(0xc6, 40), (0xc9, 41)]),
        list: Vec::new(),
        list_kind: 0,
    }
}

fn field() -> Room {
    Room {
        members: vec![(2, true), (3, true)],
        battle: true,
        mp: 300,
        drive_level: 3,
        held_bits: vec![(1, 40), (3, 41)],
        ..Room::default()
    }
}

#[test]
fn reads_summon_and_limit_rows() {
    let mut sumn = vec![2, 0, 0, 0, 1, 0, 0, 0];
    let mut r = [0u8; 0x40];
    r[..0xe].copy_from_slice(&[0xbf, 1, 0x7f, 1, 0xc8, 6, 0, 0, 0xf4, 4, 0, 0, 0x11, 2]);
    sumn.extend(r);
    assert_eq!(
        read_summons(&sumn),
        vec![SummonRow {
            command: 0x1bf,
            charm: 0x17f,
            object: 0x6c8,
            extra: 0x4f4,
            limit: 0x211,
        }]
    );
    let mut limt = vec![2, 0, 0, 0, 1, 0, 0, 0];
    let mut r = [0u8; 0x40];
    r[..4].copy_from_slice(&[13, 1, 2, 3]);
    r[0x28..0x2d].copy_from_slice(&[0xe4, 1, 0xc6, 0, 0]);
    limt.extend(r);
    assert_eq!(
        read_limits(&limt),
        vec![LimitRow {
            id: 13,
            members: [1, 2, 3],
            command: 0x1e4,
            ability: 0xc6,
            world: 0,
            file: [0; 32],
        }]
    );
}

#[test]
fn the_deck_is_attack_summon_party_limit() {
    let d = deck();
    let attack = Item {
        label: vec![1],
        icon: 1,
        colour: 0,
    };
    // No charms: the Summon slot is the empty row.
    let (items, opens) = d.deck(&field(), &attack);
    assert_eq!(
        items.iter().map(|i| (i.icon, i.colour)).collect::<Vec<_>>(),
        [(1, 0), (0, 5), (6, 0), (7, 0)]
    );
    assert_eq!(opens, [None, None, Some(8), Some(9)]);
    // A charm brings Summon. In the air every summon and member entry
    // is unusable (flag bit 1), so their rows read 1 (FUN_1403b0f20
    // overrides the row's own 5); a Limit entry without the flag keeps
    // the Limit row at 0.
    let mut room = field();
    room.charms = vec![0x9f];
    room.airborne = true;
    let (items, opens) = d.deck(&room, &attack);
    assert_eq!(opens[1], Some(7));
    assert_eq!(
        items.iter().map(|i| i.colour).collect::<Vec<_>>(),
        [0, 1, 1, 0]
    );
}

#[test]
fn the_party_list_follows_the_slots() {
    let d = deck();
    let mut room = field();
    assert_eq!(d.party_list(&room), [(0x5c, 0), (0x5d, 0)]);
    room.members[1].1 = false;
    room.limit_running = false;
    assert_eq!(d.party_list(&room), [(0x5c, 0), (0x5d, 5)]);
    room.limit_running = true;
    assert_eq!(d.party_list(&room), [(0x5c, 5), (0x5d, 5)]);
    // FUN_1403e8f30 without a reserve; FUN_1403c38f0 with Donald locked.
    let mut room = field();
    room.change_blocked = true;
    assert_eq!(d.party_list(&room), [(0x5c, 5), (0x5d, 5)]);
    room.change_blocked = false;
    room.change_locked = vec![2];
    assert_eq!(d.party_list(&room), [(0x5c, 5), (0x5d, 0)]);
}

#[test]
fn a_members_limit_needs_its_own_ability() {
    let d = deck();
    let mut room = field();
    // Goofy without his limit's ability keeps Trinity only.
    room.held_bits = vec![(1, 40)];
    assert_eq!(d.limit_list(&room), [(0x1e4, 0)]);
    // Sora holding Goofy's bit does not stand in for him.
    room.held_bits = vec![(1, 40), (1, 41)];
    assert_eq!(d.limit_list(&room), [(0x1e4, 0)]);
}

#[test]
fn limits_need_their_members_world_and_ability() {
    let d = deck();
    let mut room = field();
    // Goofy's plain row (world 0) and the full Trinity; no summon or
    // Limit Form row.
    assert_eq!(d.limit_list(&room), [(0xfe, 0), (0x1e4, 0)]);
    // Timeless River takes Goofy's own row.
    room.world = Some(13);
    assert_eq!(d.limit_list(&room)[0].0, 0xff);
    // Alone, Sora does the solo Trinity; without the ability, nothing.
    room.members.clear();
    room.world = None;
    assert_eq!(d.limit_list(&room), [(0x26c, 0)]);
    room.held_bits.clear();
    assert!(d.limit_list(&room).is_empty());
    // Outside a battle the entries are greyed and the row reads 1;
    // short MP is orange (2).
    let mut room = field();
    room.battle = false;
    assert!(d.limit_list(&room).iter().all(|e| e.1 == 5));
    room.battle = true;
    room.mp = 50;
    assert!(d.limit_list(&room).iter().all(|e| e.1 == 2));
}

#[test]
fn with_genie_out_row_two_lists_his_forms() {
    let d = deck();
    let mut room = field();
    room.summon_state = crate::test_room::summon::state::OUT;
    room.genie = true;
    room.forms_owned[1] = true;
    room.forms_owned[3] = true;
    room.forms_owned[5] = true;
    let attack = d.item(BLANK, 0);
    let (items, opens) = d.deck(&room, &attack);
    assert_eq!(items.len(), 4);
    assert_eq!(opens[2], Some(GENIE_LIST));
    // Anti Form (3) is never offered.
    assert_eq!(d.genie_list(&room), [(0x217, 0), (0x21a, 0)]);
    // Another summon keeps the Party row.
    room.genie = false;
    assert_eq!(d.deck(&room, &attack).1[2], Some(PARTY_LIST));
}
