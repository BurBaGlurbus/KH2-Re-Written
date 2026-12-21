//! [rewrite design: the original has no mods] What code mods ask of Sora
//! and the battle with host API 1.16: his own commands started from code
//! (each taken where the player's own would be, with the game's own
//! checks), damage scaled and hits kept off for a time, his speed, jump
//! and abilities while a mod holds them, the field slowed or stopped, and
//! a mod's own rows in the command menu's Attack, Magic and Items places.
//! `mod_hooks::tick` gathers them each tick; the field's tick
//! (`room_simulate`) carries them out.

use code_mods::frame as f;

use super::room_state::Game;

/// One row a mod put in a list: the mod, the row's place among its own,
/// the label in the game's text.
pub type ModRow = (usize, usize, Vec<u8>);

pub struct ModActs {
    /// This tick's commands, the last mod's of each kind.
    pub acts: f::Acts,
    /// `deck_command` with what it is (1 summon, 2 party limit, 3
    /// Dismiss).
    pub deck: Option<(u8, u16)>,
    /// Abilities the mods hold on Sora, and the set his record was last
    /// built with.
    pub grants: Vec<u16>,
    built: Vec<u16>,
    /// Sora's speed, jump height and fastest fall as factors (1: the
    /// game's own).
    pub tune: [f32; 3],
    /// Each mod's `field_speed`: mod, factor, ticks left.
    speeds: Vec<(usize, f32, u16)>,
    /// The mods' rows after the Magic list's and the Items list's.
    pub rows: [Vec<ModRow>; 2],
    /// The rows of the list that is open, as it was opened.
    pub shown: [Vec<(usize, usize)>; 2],
    /// The label in the Attack row's place and its mod.
    pub attack: Option<(usize, Vec<u8>)>,
    /// The Attack row's own label while a mod's is on it, and the mod's.
    pub attack_kept: Option<(Vec<u8>, Vec<u8>)>,
    /// Enemies kept from harm: id, ticks left.
    untouchable: Vec<(u32, u16)>,
    /// Percent of the damage Sora, the party and the enemies take.
    damage: [f32; 3],
    /// `player_invulnerable`: the most ticks asked this tick.
    invulnerable: u16,
    /// The field's speed last written to the game's log.
    speed_told: f32,
}

impl Default for ModActs {
    fn default() -> Self {
        Self {
            acts: f::Acts::default(),
            deck: None,
            grants: Vec::new(),
            built: Vec::new(),
            tune: [1.; 3],
            speeds: Vec::new(),
            rows: Default::default(),
            shown: Default::default(),
            attack: None,
            attack_kept: None,
            untouchable: Vec::new(),
            damage: [100.; 3],
            invulnerable: 0,
            speed_told: 1.,
        }
    }
}

impl ModActs {
    /// The mods' tick begins: what they hold is gathered anew.
    pub fn begin(&mut self) {
        self.acts = f::Acts::default();
        self.deck = None;
        self.grants.clear();
        self.tune = [1.; 3];
        for r in &mut self.rows {
            r.clear();
        }
        self.attack = None;
        self.damage = [100.; 3];
        self.invulnerable = 0;
    }

    /// One mod's asks of this tick.
    pub fn take(&mut self, slot: usize, r: &mut f::Requests) {
        let a = r.acts;
        self.acts.attack = a.attack.or(self.acts.attack);
        self.acts.cast = a.cast.or(self.acts.cast);
        self.acts.item = a.item.or(self.acts.item);
        self.acts.drive = a.drive.or(self.acts.drive);
        self.acts.deck = a.deck.or(self.acts.deck);
        self.acts.reaction |= a.reaction;
        for &g in &r.grants {
            if !self.grants.contains(&g) {
                self.grants.push(g);
            }
        }
        for (k, &p) in r.tune.iter().enumerate() {
            if p != 0 {
                self.tune[k] *= f32::from(p) / 100.;
            }
        }
        if let Some((percent, ticks)) = r.speed.take() {
            self.speeds.retain(|s| s.0 != slot);
            self.speeds.push((slot, f32::from(percent) / 100., ticks));
        }
        for (list, rows) in r.deck_rows.iter().enumerate() {
            self.rows[list].extend(
                rows.iter()
                    .enumerate()
                    .map(|(k, row)| (slot, k, super::second_deck::mod_text(row))),
            );
        }
        if self.attack.is_none()
            && let Some(label) = r.deck_attack.as_ref()
        {
            self.attack = Some((slot, super::second_deck::mod_text(label)));
        }
        for (k, p) in r.damage.iter().enumerate() {
            if let Some(p) = p {
                self.damage[k] *= f32::from(*p) / 100.;
            }
        }
        self.invulnerable = self.invulnerable.max(std::mem::take(&mut r.invulnerable));
        for (id, ticks) in r.enemy_invulnerable.drain(..) {
            match self.untouchable.iter_mut().find(|u| u.0 == id) {
                Some(u) => u.1 = u.1.max(ticks),
                None => self.untouchable.push((id, ticks)),
            }
        }
    }

    /// The field's speed under the mods: the slowest any of them holds.
    pub fn speed(&self) -> f32 {
        self.speeds.iter().map(|s| s.1).fold(1., f32::min)
    }

    /// The mods' rows after a list's own (1 Magic, 2 Items), as menu
    /// items; what is shown is kept for the press.
    pub fn list_rows(&mut self, list: usize) -> Vec<visual::field_command_menu::Item> {
        let rows = &self.rows[list - 1];
        self.shown[list - 1] = rows.iter().map(|r| (r.0, r.1)).collect();
        rows.iter()
            .map(|r| visual::field_command_menu::Item {
                label: r.2.clone(),
                icon: 0,
                colour: 0,
            })
            .collect()
    }

    /// The Attack row of the command menu carries the mod's label while
    /// one holds it (true), and its own again after.
    pub fn attack_row(&mut self, row: &mut visual::field_command_menu::Item) -> bool {
        match self.attack.as_ref() {
            // (Only the game's own Attack, icon 1: a ride's or a limit's
            // row in its place is left alone.)
            Some((_, label)) if row.icon == 1 => {
                if row.label != *label {
                    let own = std::mem::replace(&mut row.label, label.clone());
                    self.attack_kept = Some((own, label.clone()));
                }
                true
            }
            _ => {
                if let Some((own, mods)) = self.attack_kept.take()
                    && row.label == mods
                {
                    row.label = own;
                }
                false
            }
        }
    }

    /// The press on the Attack row while a mod's label is on it goes to
    /// that mod.
    pub fn attack_press(&self) {
        if let Some((slot, _)) = self.attack.as_ref() {
            crate::mods::code::tell(*slot, f::event::DECK_LIST_ROW, 0, 0, 0);
        }
    }

    /// A press on row `index` of an open list with `own` rows of the
    /// game's: a mod's row is told to its mod (true).
    pub fn press(&self, list: usize, index: usize, own: usize) -> bool {
        let Some(&(slot, row)) = index
            .checked_sub(own)
            .and_then(|k| self.shown[list - 1].get(k))
        else {
            return false;
        };
        crate::mods::code::tell(slot, f::event::DECK_LIST_ROW, list as i32, row as i32, 0);
        true
    }
}

/// With no mod running: everything a mod held is let go.
pub fn stopped(game: &mut Game) {
    let held = !game.mod_ui.acts.built.is_empty();
    game.mod_ui.acts = ModActs::default();
    player::mod_rules::set([100; 3]);
    if let Some(rt) = game.enemy.as_mut() {
        rt.mod_untouchable.clear();
    }
    if held {
        super::drive_room::rebuild_abilities(game, None);
    }
}

/// After the mods' tick: the damage rates, the hits kept off, the
/// abilities held and the slowed field's clocks. `deck`: the second deck's
/// commands the mods were shown this tick.
pub fn end(game: &mut Game, deck: &[f::DeckCommand], running: bool) {
    let m = &mut game.mod_ui.acts;
    player::mod_rules::set(m.damage.map(|p| p.clamp(0., 1000.).round() as u32));
    m.deck = m.acts.deck.and_then(|c| {
        deck.iter()
            .find(|d| d.command == c && d.usable)
            .map(|d| (d.kind, c))
    });
    let invulnerable = f32::from(m.invulnerable);
    let ids: Vec<u64> = m.untouchable.iter().map(|u| u64::from(u.0)).collect();
    if running {
        // (The clocks run with the field's ticks, not under a menu.)
        for u in &mut m.untouchable {
            u.1 -= 1;
        }
        m.untouchable.retain(|u| u.1 > 0);
        for s in &mut m.speeds {
            s.2 -= 1;
        }
        m.speeds.retain(|s| s.2 > 0);
    }
    m.grants.sort_unstable();
    let rebuild = m.grants != m.built;
    if rebuild {
        m.built = m.grants.clone();
    }
    let speed = m.speed();
    let slowed = speed != m.speed_told;
    m.speed_told = speed;
    if invulnerable > game.sora.vitals.invulnerable {
        game.sora.vitals.invulnerable = invulnerable;
    }
    if let Some(rt) = game.enemy.as_mut() {
        rt.mod_untouchable = ids;
    }
    let tick = game.tick;
    if slowed {
        game.event(serde_json::json!({"event":"mod_field_speed","tick":tick,"speed":speed}));
    }
    if rebuild {
        super::drive_room::rebuild_abilities(game, None);
        let (held, growth) = (
            game.mod_ui.acts.built.clone(),
            game.sora.player.abilities.growth,
        );
        game.event(serde_json::json!({"event":"mod_abilities","tick":tick,
            "held":held,"growth":growth}));
    }
}

/// The abilities the mods hold, added to Sora's record as an equipped
/// slot's would be (`drive_room::rebuild_abilities`).
pub fn grant(game: &mut Game) {
    if game.mod_ui.acts.built.is_empty() {
        return;
    }
    let source = &game.sora_record.ability_source;
    let a = &mut game.sora.player.abilities;
    for &id in &game.mod_ui.acts.built {
        if let Some(&(bit, _)) = source.items.get(&id) {
            a.add(id, bit, &source.rates);
        }
    }
    for (family, bits) in player::abilities::GROWTH.iter().enumerate() {
        if let Some(level) = (0..5).rev().find(|&l| a.has(u16::from(bits[l]))) {
            a.growth[family] = a.growth[family].max(level as u8 + 1);
        }
    }
}

/// The second deck's commands as the game would show them now, for the
/// mods' snapshot: summons, party limits, and Dismiss while a summon is
/// out. Made again only when it changed.
pub fn deck(
    kept: &mut std::sync::Arc<Vec<f::DeckCommand>>,
    game: &Game,
    world: Option<u8>,
) -> std::sync::Arc<Vec<f::DeckCommand>> {
    let mut out = Vec::new();
    if let Some(sd) = game.limits.second_deck.as_ref() {
        let room = super::second_deck::room(game, world);
        let cost = |c: u16| sd.commands.get(&c).map_or(0, |r| r.cost);
        if super::summon::state_of(game) != 0 {
            out.push(f::DeckCommand {
                command: super::second_deck::DISMISS,
                kind: 3,
                usable: true,
                cost: 0,
            });
        } else {
            out.extend(
                sd.summon_list(&room)
                    .into_iter()
                    .map(|(command, colour)| f::DeckCommand {
                        command,
                        kind: 1,
                        usable: colour < 4,
                        cost: cost(command),
                    }),
            );
        }
        out.extend(
            sd.limit_list(&room)
                .into_iter()
                .map(|(command, colour)| f::DeckCommand {
                    command,
                    kind: 2,
                    usable: colour < 4,
                    cost: 0,
                }),
        );
    }
    if **kept != out {
        *kept = std::sync::Arc::new(out);
    }
    kept.clone()
}

/// The field's tick takes the mods' commands for Sora: a spell and an
/// item join the player's own (and pass the same checks after this), a
/// Drive, a summon, a party limit and Dismiss are asked for as the menu
/// asks. `held`: a hold or a block keeps commands from Sora.
pub fn commands(
    game: &mut Game,
    (mut cast, mut item): (Option<u8>, Option<usize>),
    held: bool,
) -> (Option<u8>, Option<usize>) {
    let acts = std::mem::take(&mut game.mod_ui.acts.acts);
    let deck = game.mod_ui.acts.deck.take();
    if !acts.any() || held {
        // (The attack waits for Sora's own step.)
        game.mod_ui.acts.acts.attack = acts.attack.filter(|_| !held);
        return (cast, item);
    }
    let tick = game.tick;
    game.mod_ui.acts.acts.attack = acts.attack;
    if cast.is_none()
        && let Some((magic, target)) = acts.cast
    {
        let target = usize::from(target);
        let there = target == 0
            || game
                .party
                .get(target - 1)
                .is_some_and(|m| !m.stored && m.hp > 0);
        if there {
            game.party_state.cure_target = target;
            cast = Some(magic);
        }
    }
    if item.is_none()
        && let Some(id) = acts.item
    {
        item = game
            .items
            .as_ref()
            .and_then(|it| it.slots.iter().position(|&s| s == id));
    }
    if let Some(form) = acts.drive
        && let Some(d) = game.drive.as_mut()
    {
        d.request = Some(form);
    }
    match deck {
        Some((1, command)) => game.summon_asks.summon_request = Some(command),
        Some((2, command)) => game.limits.limit_request = Some(command),
        Some((3, _)) => game.summon_asks.summon_dismiss = true,
        _ => {}
    }
    if acts.reaction {
        game.input_queues.rc_queued = true;
    }
    game.event(serde_json::json!({"event":"mod_command","tick":tick,
        "attack":acts.attack,"cast":acts.cast.map(|c| c.0),"item":acts.item,
        "drive":acts.drive,"deck":deck.map(|d| d.1),"reaction":acts.reaction}));
    (cast, item)
}

/// A mod's attack by its record, as the scripts' own call starts one
/// (`Player::attack_record`), where Sora could take a command.
pub fn attack(game: &mut Game, input: &player::Input, talking: bool) {
    let Some(record) = game.mod_ui.acts.acts.attack.take() else {
        return;
    };
    let tick = game.tick;
    let started = !talking
        && game.sora.player.can_command(&game.clips)
        && game
            .sora
            .player
            .attack_record(usize::from(record), input, &game.clips);
    game.event(serde_json::json!({"event":"mod_attack","tick":tick,
        "record":record,"started":started}));
}
