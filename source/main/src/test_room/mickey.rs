//! King Mickey's turn in the field (`player::mickey`): the roll at Sora's
//! fall (FUN_1403fc7a0 mode 0), the prompt the game over opens for it (pause
//! definition 10, `game_over.rs`), Mickey made beside him and given the
//! controls (FUN_1404158c0, here Sora's body worn as Mickey's object), the
//! friends leaving the field (FUN_140400a30), his own HP (his party record,
//! FUN_1403c0620 -> FUN_1403c1d90), his deck's record 1 (FUN_140414eb0), the
//! commands his own handler takes (FUN_140415500), and the hand-back when
//! the revive lands. Mickey's own fall goes on to the game over
//! (FUN_1404150e0 -> command 0x22a).
//!
//! [Not built] Sora's body lying in Mickey's slot 0xfc while Mickey plays
//! (the room has one player body, worn as Mickey's), Mickey's own strength
//! and defence (his level row), the light's effects and messages, and the HP
//! Sora gets back (full here).
use super::*;
use player::mickey::{self, Requests, Turn};

/// The reaction search's owner for Mickey's offers.
pub const OWNER: u32 = 0xffff_0003;
/// Mickey's objentry character (+0x4c): P_EX200 and P_EX220.
pub const CHARACTER: u16 = 4;
/// [I] The blend of Mickey's own motions (DAT_140623bac, as FUN_140415500).
const BLEND: f32 = 8.;
/// The spell-effect key of the system element started on Sora as Mickey
/// comes (FUN_1404158c0: 00effect element 0x11).
const ARRIVAL_FX: u64 = 0x4d43_4b59_0000_0011;
/// The system element FUN_1404158c0 starts on Sora.
const ARRIVAL_ELEMENT: u16 = 0x11;
/// FUN_140414eb0: the elements of Mickey's own container started once his
/// light is full (FUN_1403b6670 for 10 up to, not including, 0x16).
const LIGHT_ELEMENTS: std::ops::Range<u16> = 10..0x16;

/// The turn under way.
pub struct MickeyTurn {
    pub turn: Turn,
    /// Where Sora fell and his yaw: the revive's target and where he stands up.
    pub sora_at: [f32; 3],
    pub sora_yaw: f32,
    /// SSTM +0xd4: frames to a point of light.
    pub point_frames: f32,
    /// Mickey fell: the game over runs, and no new roll comes until Sora
    /// is up again.
    pub fell: bool,
    /// Sora's own numbers while Mickey's stand in their place.
    pub sora_vitals: fighter::Vitals,
    pub sora_mp: player::magic::Mp,
    /// The friends FUN_140400a30 took off the field.
    pub left: Vec<usize>,
    /// Pearl's cost the press stored (obj+0xd58), spent at the motion's
    /// trigger (FUN_1403d7e90).
    pub pearl_cost: i32,
    /// Pearl's orbs in flight (`player::pearl`) and the serial of their
    /// attack and effect keys.
    pub pearls: Vec<player::pearl::Pearl>,
    pub pearl_serial: u64,
    /// Orb effects to fade (Some(frames)) or end (None) this tick, by effect
    /// key; `drive_fx` acts on them.
    pub pearl_ends: Vec<(u64, Option<f32>)>,
    /// 0x1c8 was taken: motion 0xc0 runs toward its revive trigger.
    pub reviving: bool,
    /// The tick the revive lands (the trigger's thread waits 30 frames).
    pub revive_at: Option<u64>,
}

/// Motion 0xc0's frame trigger 1 argument that starts the revive thread
/// (TR16 n = 6, frame 138), and the thread's wait before
/// `obj_recov_holylight` (FUN_140416100).
const REVIVE_TRIGGER: i16 = 6;
const REVIVE_WAIT: u64 = 30;

/// Pearl's attack and effect keys (beside the Wisdom bullets' 1 << 60).
pub const PEARL_KEYS: u64 = 1 << 59;

/// SSTM words (DAT_142ae5760): +0xd4 light step, +0xd8 base, +0xdc least.
fn sstm(game: &Game, offset: usize) -> Option<f32> {
    game.drive.as_ref()?.src.sstm_f32(offset)
}

/// FUN_1403fc7a0's roll, when Sora has fallen: true when Mickey may come.
/// The game over then opens its prompt (definition 10) in place of its list,
/// and [`arrive`] runs when result 9 is picked.
pub fn roll(game: &mut Game, area: Option<&AreaRes>) -> bool {
    if game.mickey.is_some() || game.versus {
        return false;
    }
    let mission = game.mission.as_ref().map(|m| m.flags);
    let friend_standing = game
        .party
        .iter()
        .any(|m| !m.stored && m.follower.down.is_none());
    let appearances = game.save.base.u16_at(mickey::SAVE_APPEARANCES);
    let (Some(base), Some(least)) = (sstm(game, 0xd8), sstm(game, 0xdc)) else {
        return false;
    };
    let roll = game.mickey_rng.step();
    let tick = game.tick;
    // [I] With no Mickey object for the place (memt's slot 10, which
    // FUN_140415880 loads) there is nothing to make, so no prompt.
    let comes = mickey::comes(mission, friend_standing, appearances, base, least, roll)
        && mickey_object(area).is_some();
    game.event(
        serde_json::json!({"event":"mickey_roll","tick":tick,"mission":mission,
        "friend_standing":friend_standing,"appearances":appearances,"base":base,
        "least":least,"comes":comes}),
    );
    comes
}

/// memt's member slot 10 for the place (FUN_1403e2e40 + 0x24).
fn mickey_object(area: Option<&AreaRes>) -> Option<u16> {
    area.and_then(|a| a.current.members.objects.get(mickey::MEMBER_SLOT).copied())
        .filter(|&o| o != 0)
}

/// Mickey's HP from his party record (FUN_1403c0620 -> FUN_1403c04e0 ->
/// FUN_1403a14e0: record `character - 1`; FUN_1403c1d90: HP is the lesser of
/// +4 and +5, the maximum +5). [I] A save with no numbers in that record (a
/// room started without a story save) leaves him Sora's maximum.
fn mickey_hp(game: &Game) -> Option<(i32, i32)> {
    let r = save::state::Record::read(&game.save.base, usize::from(CHARACTER) - 1);
    (r.max_hp != 0).then(|| (i32::from(r.hp.min(r.max_hp)), i32::from(r.max_hp)))
}

/// Mickey's MP: his record's maximum (+7), filled at once by FUN_1403c2040.
/// [I] An empty record leaves him Sora's MP.
fn mickey_mp(game: &Game) -> Option<i32> {
    let r = save::state::Record::read(&game.save.base, usize::from(CHARACTER) - 1);
    (r.max_mp != 0).then_some(i32::from(r.max_mp))
}

/// FUN_1404158c0 (step 7 of the game over, after result 9): Mickey is made
/// beside Sora and takes the controls; the appearances count up.
pub fn arrive(game: &mut Game, area: Option<&AreaRes>) -> bool {
    let Some(object) = mickey_object(area) else {
        return false;
    };
    let Some(step) = sstm(game, 0xd4) else {
        return false;
    };
    let tick = game.tick;
    let appearances = game.save.base.u16_at(mickey::SAVE_APPEARANCES);
    let n = mickey::counted(appearances);
    game.save.base.set_u16(mickey::SAVE_APPEARANCES, n);
    let readout = game.save.base.u16_at(mickey::SAVE_APPEAR_READOUT);
    game.save
        .base
        .set_u16(mickey::SAVE_APPEAR_READOUT, mickey::counted(readout));
    // FUN_140400a30(0) (step 4): each friend still listed fades off the field.
    let mut left = Vec::new();
    for (i, m) in game.party.iter_mut().enumerate() {
        if !m.stored {
            m.stored = true;
            m.follower.attack = None;
            left.push(i);
        }
    }
    let sora_at = game.sora.player.position;
    let sora_yaw = game.sora.player.yaw;
    // FUN_1404158c0: Mickey round Sora (FUN_1403f3fa0, 200 out), facing him.
    let front = Vec3::new(sora_yaw.sin(), 0., sora_yaw.cos());
    let at = Vec3::from_array(sora_at) + front * mickey::ARRIVE_RADIUS;
    let sora_vitals = game.sora.vitals.clone();
    let sora_mp = game.sora.player.mp;
    if let Some(mp) = mickey_mp(game) {
        game.sora.player.mp = player::magic::Mp::new(mp);
        game.sora.player.mp_charging = false;
    }
    game.sora.player.position = at.to_array();
    game.sora.player.yaw = (-front.x).atan2(-front.z);
    game.sora.player.revive();
    let sora_max = game.sora.vitals.target.max_hp;
    let (hp, max) = mickey_hp(game).unwrap_or((sora_max, sora_max));
    game.sora.vitals.target.max_hp = max;
    game.sora.vitals.hp = hp;
    game.sora.vitals.ko_ticks = 0;
    drive_room::set_outfit(game, Some(u32::from(object)));
    // FUN_1404158c0: system element 0x11 plays on Sora where he lies. [I]
    // The one body here is Mickey's, so it stands at Sora's place, and it
    // ends when Sora gets up.
    let system_pax = game.drive.as_ref().and_then(|d| d.src.system_pax.clone());
    game.fx_calls.push(spell_fx::Call {
        pax: system_pax,
        fx: player::magic::Fx::Start {
            key: ARRIVAL_FX,
            id: ARRIVAL_ELEMENT,
            bound: None,
            at: Some(sora_at),
        },
    });
    game.mickey = Some(MickeyTurn {
        turn: Turn::default(),
        sora_at,
        sora_yaw,
        point_frames: step,
        fell: false,
        sora_vitals,
        sora_mp,
        left,
        pearl_cost: 0,
        pearls: Vec::new(),
        pearl_serial: 0,
        pearl_ends: Vec::new(),
        reviving: false,
        revive_at: None,
    });
    game.event(
        serde_json::json!({"event":"mickey_comes","tick":tick,"object":object,
        "appearances":n,"at":at.to_array(),"hp":hp,"max_hp":max}),
    );
    true
}

/// Sora's own numbers back, and the friends Mickey's arrival took away.
fn hand_back(game: &mut Game, m: &MickeyTurn) {
    let hp = game.sora.vitals.hp;
    game.sora.vitals = m.sora_vitals.clone();
    game.sora.vitals.hp = hp;
    game.sora.player.mp = m.sora_mp;
    for &i in &m.left {
        if let Some(member) = game.party.get_mut(i) {
            member.stored = false;
        }
    }
}

/// One frame of Mickey's turn (FUN_140414eb0) and his fall.
pub fn tick(mut game: ResMut<Game>) {
    let tick = game.tick;
    // [Tour aid] With `KH2RW_TOUR_MICKEY=1`, the party is knocked out five
    // ticks before `KH2RW_TOUR_DEFEAT`'s fall, so Mickey's roll can pass.
    let tour = std::env::var("KH2RW_TOUR_MICKEY").is_ok_and(|v| v == "1");
    if tour
        && std::env::var("KH2RW_TOUR_DEFEAT")
            .ok()
            .and_then(|t| t.parse::<u64>().ok())
            .is_some_and(|t| tick + 5 == t)
    {
        for member in &mut game.party {
            member.follower.ko(3600.);
        }
    }
    let Some(mut m) = game.mickey.take() else {
        return;
    };
    if m.fell {
        // The game over's reload stands Sora up: the next fall rolls again.
        if game.sora.vitals.hp > 0 && !game.sora.player.dead() {
            return;
        }
        game.mickey = Some(m);
        return;
    }
    // FUN_1404150e0: Mickey falls; the game over follows (the task's own
    // check sees the player down again; Sora's body is worn back for it).
    if game.sora.vitals.hp == 0 {
        game.event(serde_json::json!({"event":"mickey_falls","tick":tick}));
        drive_room::set_outfit(&mut game, None);
        hand_back(&mut game, &m);
        game.sora.vitals.hp = 0;
        m.fell = true;
        game.mickey = Some(m);
        return;
    }
    // [Tour aid] `KH2RW_TOUR_MICKEY=1`: Triangle every 20 ticks of his turn,
    // and Square (Pearl) at ticks 10 and 70 of each 300.
    if tour && tick.is_multiple_of(20) && !(0..120).contains(&(tick % 300)) {
        game.rc_queued = true;
    }
    if tour && matches!(tick % 300, 10 | 70) {
        game.face_queued |= mickey::PEARL_FACE_BIT;
    }
    // [I] FUN_1403c7e70 (a motion of his runs) is taken to hold while the
    // light motion's time runs.
    // Motion 0xc0's trigger 6 (frame 138) starts the revive thread, which
    // waits 30 frames and hands the controls back.
    if m.reviving && m.revive_at.is_none() {
        let player = &game.sora.player;
        let clip = player.clip(&game.clips);
        if player.action == Action::Scripted(mickey::motion::REVIVE as u16)
            && clip
                .effects
                .iter()
                .any(|&(f, n)| n == REVIVE_TRIGGER && player.passed(f))
        {
            m.revive_at = Some(tick + REVIVE_WAIT);
            game.event(serde_json::json!({"event":"mickey_revive_trigger","tick":tick}));
        }
    }
    if m.revive_at.is_some_and(|t| tick >= t) {
        revive(&mut game, &m);
        return;
    }
    let r = m.turn.tick(m.turn.gathering > 0., m.point_frames);
    apply(&mut game, &r);
    if r.lit {
        // FUN_140414eb0 (+0xe10 still 0): his own elements 10..0x15, bound
        // to him (FUN_1403b6670), the first time the light is full.
        let mut started = Vec::new();
        if let Some(d) = game.drive.as_mut()
            && let Some(pax) = d.paxes.get(&d.shown).cloned()
        {
            for id in LIGHT_ELEMENTS {
                if pax.by_id(id).is_some() {
                    started.push(id);
                }
                d.fx_requests.push(drive_fx::FxRequest {
                    pax: pax.clone(),
                    id,
                    owner: d.shown,
                });
            }
        }
        game.event(serde_json::json!({"event":"mickey_light_full","tick":tick,"elements":started}));
    }
    game.mickey = Some(m);
}

/// FUN_140415500: a command taken from Mickey's record 1.
pub fn press(game: &mut Game, command: u16) {
    let Some(mut m) = game.mickey.take_if(|m| !m.fell) else {
        return;
    };
    let tick = game.tick;
    // FUN_140415500 (vtable +0x138) stores Pearl's cost (the command's +0x1c,
    // 18) in obj+0xd58; the motion's trigger spends it (`pearl`). [I] Without
    // the MP the command is not taken.
    if command == mickey::command::PEARL {
        let cost = game
            .second_deck
            .as_ref()
            .and_then(|d| d.commands.get(&command))
            .map_or(18, |c| i32::from(c.cost));
        if game.sora.player.mp.cur < cost || game.sora.player.mp_charging {
            game.event(
                serde_json::json!({"event":"mickey_pearl_refused","tick":tick,
                "mp":game.sora.player.mp.cur,"cost":cost}),
            );
            game.mickey = Some(m);
            return;
        }
        m.pearl_cost = cost;
    }
    let r = m.turn.press(command);
    game.event(
        serde_json::json!({"event":"mickey_command","tick":tick,"command":command,
        "light":[m.turn.light.lights, m.turn.light.points]}),
    );
    let revive = r.as_ref().is_some_and(|r| r.revive);
    if let Some(r) = r {
        apply(game, &r);
    }
    // 0x1c8's press frees Mickey's lock-on record (FUN_1403dd510) and plays
    // motion 0xc0; the revive itself comes from its frame trigger (`tick`).
    m.reviving |= revive;
    game.mickey = Some(m);
}

/// The revive lands (Mickey's program, TR16 n = 6 + 30 frames ->
/// FUN_140416100): the hand-back, Sora standing where he fell.
fn revive(game: &mut Game, m: &MickeyTurn) {
    let tick = game.tick;
    {
        drive_room::set_outfit(game, None);
        hand_back(game, m);
        game.sora.player.position = m.sora_at;
        game.sora.player.yaw = m.sora_yaw;
        game.sora.vitals.hp = game.sora.vitals.target.max_hp;
        game.fx_calls.push(spell_fx::Call {
            pax: None,
            fx: player::magic::Fx::Kill(ARRIVAL_FX),
        });
        game.event(serde_json::json!({"event":"mickey_revives_sora","tick":tick}));
    }
}

fn apply(game: &mut Game, r: &Requests) {
    let Game { sora, clips, .. } = game;
    let Some(slot) = r.motion else {
        return;
    };
    let started = sora.player.capture_motion(slot as u16, BLEND, clips);
    if started {
        if let Some(next) = r.then {
            sora.player.queue_motion(next as u16, BLEND);
        }
        game.action_started = game.tick;
    }
    let tick = game.tick;
    game.event(
        serde_json::json!({"event":"mickey_motion","tick":tick,"slot":slot,
        "started":started}),
    );
}

/// The enemies Pearl may aim at: the room's enemy and the battle actors.
fn pearl_candidates(game: &Game) -> Vec<(player::pearl::Candidate, f32)> {
    let mut out = Vec::new();
    if let Some(rt) = game.enemy.as_ref().filter(|rt| rt.enemy.targetable())
        && let Some(t) = enemy_targets(rt).first()
    {
        out.push((
            player::pearl::Candidate {
                key: u64::MAX,
                centre: t.centre,
            },
            t.radius,
        ));
    }
    for g in &game.gallery_targets {
        out.push((
            player::pearl::Candidate {
                key: g.key,
                centre: g.centre.to_array(),
            },
            g.radius,
        ));
    }
    out
}

/// Pearl in the field (Mickey's `mickey` program, `player::pearl`): motion
/// 0xc2's frame trigger 1 with argument 1 (frame 40) spends the stored cost
/// (trap 1:276, FUN_1403d7e90) and fires one orb from the weapon tip (where
/// element 1 starts, bone 0x4003). Each orb is element 2 on Mickey's PAX
/// carrying an ATKP 1151 volume; hitting its own target bounces it on.
pub fn pearl_tick(game: &mut Game) {
    let Some(mut m) = game.mickey.take() else {
        return;
    };
    if !m.fell {
        pearl(game, &mut m);
    }
    game.mickey = Some(m);
}

fn pearl(game: &mut Game, m: &mut MickeyTurn) {
    use player::pearl::{self, Pearl};
    let tick = game.tick;
    let candidates = pearl_candidates(game);
    let list: Vec<pearl::Candidate> = candidates.iter().map(|c| c.0).collect();
    let mickey_at = game.sora.player.position;
    // Orbs whose attack struck this tick: on their own target they bounce.
    let hits = game
        .magic
        .as_ref()
        .map(|mg| mg.last_hits.clone())
        .unwrap_or_default();
    for p in &mut m.pearls {
        if !hits.contains(&p.key) {
            continue;
        }
        // [I] The hit callback compares the struck object with the orb's
        // target (obj_cmp); here the hit counts as its target's when the orb
        // touches that target's sphere.
        let own = p
            .target
            .and_then(|k| candidates.iter().find(|c| c.0.key == k));
        let on_target = own.is_some_and(|(c, r)| {
            let d = [0, 1, 2].map(|k| c.centre[k] - p.pos[k]);
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() <= pearl::RADIUS + r
        });
        if on_target {
            m.pearl_serial += 1;
            let key = PEARL_KEYS | m.pearl_serial;
            p.bounce(key, mickey_at, &list);
            game.event(serde_json::json!({"event":"pearl_bounce","tick":tick,
                "key":key,"target":p.target}));
        }
    }
    // The trigger: TR16 n = 1 at frame 40 of motion 0xc2.
    let clip = game.sora.player.clip(&game.clips);
    let fired = game.sora.player.action == Action::Scripted(mickey::motion::PEARL as u16)
        && clip
            .effects
            .iter()
            .any(|&(f, n)| n == pearl::TRIGGER && game.sora.player.passed(f));
    if fired {
        let cost = std::mem::take(&mut m.pearl_cost);
        game.sora
            .player
            .mp
            .change(-cost, player::magic::CHARGE_LENGTH);
        game.sora.player.mp_charging = game.sora.player.mp.charging();
        let p = game.sora.player.position;
        let muzzle =
            drive_fx::blade_tip(game, 0).map_or([p[0], p[1] + 100., p[2]], |t| t.to_array());
        let lock = game
            .selected_target
            .filter(|_| game.target_locked)
            .and_then(|at| {
                list.iter()
                    .min_by(|a, b| {
                        let d = |c: &pearl::Candidate| {
                            (0..3).map(|k| (c.centre[k] - at[k]).powi(2)).sum::<f32>()
                        };
                        d(a).total_cmp(&d(b))
                    })
                    .map(|c| c.key)
            });
        m.pearl_serial += 1;
        let key = PEARL_KEYS | m.pearl_serial;
        let orb = Pearl::launch(key, muzzle, game.sora.player.yaw, mickey_at, lock, &list);
        game.event(
            serde_json::json!({"event":"pearl_fired","tick":tick,"key":key,
            "cost":cost,"mp":game.sora.player.mp.cur,"target":orb.target,"at":muzzle}),
        );
        if let Some(d) = game.drive.as_ref()
            && let Some(pax) = d.paxes.get(&d.shown).cloned()
        {
            let owner = d.shown;
            game.fx_queue.push(drive_fx::Placed {
                req: drive_fx::FxRequest {
                    pax,
                    id: pearl::ORB_ELEMENT,
                    owner,
                },
                anchor: drive_fx::Anchor::Bullet(orb.fx),
            });
        }
        m.pearls.push(orb);
    }
    // The flight, then each orb's volume for the hit pass.
    let ends = &mut m.pearl_ends;
    m.pearls.retain_mut(|p| {
        let target = p
            .target
            .and_then(|k| list.iter().find(|c| c.key == k))
            .map(|c| c.centre);
        let was_fading = p.fading();
        let live = p.step(target);
        if !was_fading && p.fading() {
            ends.push((p.fx, Some(pearl::FADE)));
        }
        if !live {
            ends.push((p.fx, None));
        }
        live
    });
    if let Some(mg) = game.magic.as_mut() {
        for p in m.pearls.iter().filter(|p| p.speed > 0.) {
            mg.volumes.push(player::magic::Volume {
                key: p.key,
                atkp: pearl::ATKP,
                sub: 0,
                centre: p.pos,
                radius: pearl::RADIUS,
                height: pearl::RADIUS,
                previous: p.previous(),
                moving: Some(p.dir),
                role: player::magic::Role::Damage,
            });
        }
    }
}

/// Record 1's offer while Mickey plays: his light, or the revive on Sora.
pub fn offer(game: &Game) -> Option<u16> {
    game.mickey
        .as_ref()
        .filter(|m| !m.fell)
        .map(|m| m.turn.command())
}

/// The motions Mickey's kit loads for his own commands.
pub fn scripted() -> Vec<u16> {
    use player::mickey::motion;
    [
        motion::PEARL,
        motion::PEARL_NEXT,
        motion::LIGHT,
        motion::REVIVE,
        motion::LIGHT_DONE,
    ]
    .iter()
    .map(|&m| m as u16)
    .collect()
}
