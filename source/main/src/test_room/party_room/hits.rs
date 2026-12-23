//! Members being hit and healed: taking a hit, the blow, the prize rates,
//! heals and the claw probe.

use super::*;
use crate::test_room::room_effects::HitVictim;
use player::combat;

/// What a hit did to a member, for the log.
pub(super) struct Taken {
    pub(super) damage: i32,
    pub(super) counted: bool,
    pub(super) reaction: Option<u16>,
    pub(super) ko: bool,
    /// Voices the hit calls for: 9 when HP first falls to a quarter
    /// (FUN_1403c34d0), 2 at the KO (FUN_1403d5dc0).
    pub(super) voices: Vec<i16>,
}

/// The enemy side of a hit on a member, from the attack's own tables.
pub(super) struct Blow<'a> {
    pub(super) rows: &'a [data::battle_tables::Attack],
    pub(super) aid: u8,
    pub(super) group: i32,
    pub(super) atkp: u16,
    /// The sphere struck: centre, radius and its flinch height.
    pub(super) body: (Vec3, f32, bool),
    /// The attack sphere's centre.
    pub(super) claw: Vec3,
    /// The attacker's origin (the hit travels away from it).
    pub(super) from: Vec3,
    /// A script attack's own direction rule; `None` for the attacker's
    /// motion window (ClawSample::strike).
    pub(super) strike: Option<combat::StrikeFrom>,
}

impl Blow<'_> {
    /// FUN_1403ce740 on the member at `at` facing `yaw`: the claw's rule,
    /// or a motion window's (`YS::ATTACK_OBJ` from the attacker's place).
    /// [I] An enemy row of team 1 (Sora's side) would measure from Sora;
    /// such a row cannot reach a member, so it is not looked for.
    pub(super) fn direction(
        &self,
        row: &data::battle_tables::Attack,
        at: [f32; 3],
        yaw: f32,
    ) -> Vec3 {
        let from = self.strike.unwrap_or(combat::StrikeFrom::Object {
            source: Some(self.from.to_array()),
            owner: self.from.to_array(),
        });
        Vec3::from_array(combat::strike_direction(
            from,
            row.reaction,
            at,
            [yaw.sin(), 0., yaw.cos()],
        ))
    }
}

/// `FUN_1401b0290` → `FUN_1403d60c0` for a member: the record, the HP
/// change (`FUN_1403d3ba0`), the KO (`FUN_1403c33d0`) and the reaction
/// (`FUN_1403d2fe0`).
pub(super) fn take_hit<W: player::World>(
    src: &Source,
    m: &mut MemberRt,
    blow: &Blow,
    world: &W,
) -> (Taken, usize) {
    let rows = blow.rows;
    let cure = matches!(rows[0].kind, 5 | 6);
    let (counted, row) = m.record.hit(blow.aid, blow.group, cure, |count| {
        let r = data::battle_tables::step_index(rows, count);
        (r, rows[r].interval)
    });
    if counted {
        m.attacker = Some(src.key);
    }
    if !counted {
        return (
            Taken {
                damage: 0,
                counted,
                reaction: None,
                ko: false,
                voices: Vec::new(),
            },
            row,
        );
    }
    let attack = params_of(&rows[row]);
    let state = combat::TargetState {
        hp: m.hp,
        player_type: true,
        // FUN_1403c12f0 reads the target's own status: the member's Defender
        // (+0x204) and Damage Control (+0x248), as Sora's.
        defender: m.abilities.defender as i32,
        damage_control: m.abilities.damage_control,
        damage_control_ratio: 50,
        difficulty: src.difficulty,
        antiform: false,
        leader: false,
        battle_scale: crate::test_room::boss::battle_scale(),
    };
    let damage = combat::damage_with(src.attacker, &attack, &m.target(), &state);
    // [Rewrite debug] The debug menu's enemy damage rate (100 % by default).
    let damage = player::debug_config::scale(damage, &player::debug_config::ENEMY_DAMAGE);
    // [rewrite design] A code mod's rate (`damage_scale`).
    let damage = player::mod_rules::scale(damage, &player::mod_rules::PARTY_TAKES);
    let before = m.hp;
    // FUN_1403d5e50, before the HP change: MP Rage. Damage taken outside MP
    // Charge gives MP by its share of the maximum HP times the member's own
    // value (status +0x22c), through FUN_1403d3cf0.
    if damage > 0 && !m.mp.charging() && m.abilities.mp_rage > 0. {
        let gain = (damage as f32 / m.max_hp.max(1) as f32 * m.abilities.mp_rage) as i32;
        if gain > 0 {
            m.mp.add(gain);
        }
    }
    // FUN_1401b0260 → FUN_1403d6670: the member's own Second Chance and Once
    // More, read before this hit's reaction.
    let veto = combat::kill_veto(
        m.abilities.has(127),
        m.abilities.has(128),
        m.hp,
        0,
        party_hit::motion::is_damage(m.follower.motion()),
    );
    m.hp = combat::apply_damage(m.hp, 0, m.max_hp, damage, veto);
    // FUN_1403d2eb0: HP 0 runs vt+0xb0 (FUN_1403c33d0): the dead bit and
    // the revive timer, PRTY word 6.
    let ko = before > 0 && m.hp == 0;
    if ko {
        m.knock_out();
    }
    // FUN_1403c1d30: HP at or under a quarter of the maximum.
    let quarter = |hp: i32| hp <= m.max_hp / 4;
    let mut voices = Vec::new();
    if !quarter(before) && quarter(m.hp) {
        voices.push(9);
    }
    if ko {
        voices.push(2);
    }
    m.event = gauge_event(m.hp == 0, attack.reaction, damage);
    let away = blow.direction(&rows[row], m.follower.position, m.follower.yaw);
    let hit = player::Hit {
        reaction: attack.reaction,
        original: attack.reaction,
        direction: [away.x, away.z],
        high: blow.body.2,
        knockback: attack.knockback,
    };
    let kind = m.kind.clone();
    let reaction = m.follower.react(&hit, &kind.sstm, world, &|mo| {
        kind.motions.contains_key(&mo)
    });
    (
        Taken {
            damage,
            counted,
            reaction,
            ko,
            voices,
        },
        row,
    )
}

/// One enemy's attack spheres against one member: Goofy's shield first
/// (the attack-versus-attack clash runs before the body pass), then the HIT
/// spheres. One hit per member per tick. `guard_row` finds the ATKP row of
/// the member's own guard windows. Returns the attacker's reflect when a
/// claw was guarded.
#[allow(clippy::too_many_arguments)]
pub fn receive<W: player::World>(
    src: &Source,
    guard_row: &dyn Fn(u16) -> Option<data::battle_tables::Attack>,
    m: &mut MemberRt,
    index: usize,
    world: &W,
    tick: u64,
    effect_queue: &mut Vec<EffectRequest>,
    log: &mut Option<File>,
) -> Option<Reflect> {
    // FUN_1403d65a0: no hit while the guard frames (+0xd70) run.
    if m.stored || m.guard_frames > 0. {
        return None;
    }
    let bodies = m.bodies();
    let guards = m.guards(guard_row);
    let mut retired: Vec<u64> = Vec::new();
    // FUN_1403d1f40: a guard with a ReflectRange R only clashes with an
    // attacker within R degrees of the owner's facing (ReflectAngle turns the
    // facing by twice its value). ATKP 139 has R = 45. The claws' own cone
    // (0 for the Shadow's) needs the attacker's facing and is taken as met.
    let owner = Vec3::from_array(m.follower.position);
    let toward = ((owner - src.from) * Vec3::new(1., 0., 1.)).normalize_or_zero();
    let facing = Vec3::new(m.follower.yaw.sin(), 0., m.follower.yaw.cos());
    let cone = |row: &data::battle_tables::Attack| {
        row.reflect_range == 0
            || toward
                .dot(Quat::from_rotation_y((row.reflect_angle as f32 * 2.).to_radians()) * facing)
                < -(row.reflect_range as f32).to_radians().cos()
    };
    for claw in src.samples {
        if m.record.has(claw.aid) || claw.rows.is_empty() || claw.only.is_some_and(|i| i != index) {
            continue;
        }
        let rows = &claw.rows;
        // FUN_1403d08e0: the clash table pairs 0-0, 0-2, 0-3 and 1-3 against
        // a guard of the other team; ATKP 139 and the claws have no cone.
        let clashed = guards.iter().find(|(g, gr, gatkp)| {
            guard_row(*gatkp).is_some_and(|g_row| {
                let pair = (g_row.kind.min(rows[0].kind), g_row.kind.max(rows[0].kind));
                matches!(pair, (0, 0) | (0, 2) | (0, 3) | (1, 3)) && cone(&g_row)
            }) && claw
                .points
                .iter()
                .any(|c| combat::spheres_overlap(*c, claw.radius, g.to_array(), *gr))
        });
        if let Some(&(g, gr, gatkp)) = clashed {
            // clash(guard, claw): the claw joins the member's record, so it
            // can no longer hurt it; clash(claw, guard): the attacker's
            // FUN_140411060 plays its ReflectMotion and starts mode_revenge.
            m.record.mark(claw.aid);
            retired.push(claw.instance);
            let guarding = guard_row(gatkp)?;
            let contact = g + (claw.centre - g).normalize_or_zero() * gr;
            // FUN_1403d61d0: a refact field of 2 passes with effect 13. On
            // the ground with a refact field the member takes the recoil and
            // effect 12 (11 is the player character's); otherwise effect 13
            // and the bounce.
            let (s, t) = (guarding.refact_self, rows[0].refact_other);
            let kind = m.kind.clone();
            let sstm = kind.sstm;
            let has = |mo: u16| kind.motions.contains_key(&mo);
            let recoil = s != 2 && t != 2 && (s != 0 || t != 0) && !m.follower.airborne(world);
            // FUN_1403d10c0, both ways: the attacker's own spark when its
            // container has one, and the member's guard row in its own
            // container; else (or with RefactSelf 2 on both) the system
            // element.
            effect_queue.push(EffectRequest::ClashSpark {
                object: claw.object,
                effect: rows[0].hit_effect,
                own: rows[0].refact_self == 2,
                guard: Some((guarding.hit_effect, guarding.refact_self == 2)),
                member: kind.pax.clone().map(|pax| {
                    (
                        pax,
                        crate::test_room::room_effects::MEMBER_VICTIM_OWNER
                            .wrapping_add(index as u8),
                    )
                }),
                element: if recoil { 12 } else { 13 },
                at: contact,
            });
            if recoil {
                m.follower.guard_recoil([-toward.x, -toward.z], &sstm, &has);
            } else if s != 2 && t != 2 {
                m.follower.bounce(&sstm, world, &has);
            }
            log_event(
                log,
                serde_json::json!({"event":"party_guard","tick":tick,"member":m.kind.name,
                "atkp":claw.atkp,"guard_atkp":gatkp,"reaction":m.follower.reaction.map(|r| r.motion)}),
            );
            // (FUN_1403d2140: only an attack of the owner's motion tells it.)
            return claw.strike.is_none().then_some(Reflect {
                row: rows[0],
                guard: gatkp,
            });
        }
    }
    if m.down() {
        // FUN_1403d60c0: a dead member only takes the cure types.
        return None;
    }
    for claw in src.samples.iter().filter(|c| c.only == Some(index)) {
        if !m.record.has(claw.aid) && !retired.contains(&claw.instance) && bodies.is_empty() {
            log_event(
                log,
                serde_json::json!({"event":"party_probe_unplaced","tick":tick,"member":m.kind.name,
                "guards":guards.len(),"bodies":bodies.len(),"motion":m.follower.motion()}),
            );
        }
    }
    for claw in src.samples {
        if retired.contains(&claw.instance)
            || m.record.has(claw.aid)
            || claw.rows.is_empty()
            || claw.only.is_some_and(|i| i != index)
        {
            continue;
        }
        let Some(&body) = bodies.iter().find(|(b, r, _)| {
            claw.points
                .iter()
                .any(|c| combat::spheres_overlap(*c, claw.radius, b.to_array(), *r))
        }) else {
            continue;
        };
        let blow = Blow {
            rows: &claw.rows,
            aid: claw.aid,
            group: claw.group,
            atkp: claw.atkp,
            body,
            claw: claw.centre,
            from: src.from,
            strike: claw.strike,
        };
        let was_casting = m.cast.is_some();
        let (taken, row) = take_hit(src, m, &blow, world);
        if !taken.counted {
            return None;
        }
        // [Rewrite] The code mods' HIT event (host API 1.3).
        crate::mods::code::note_hit(crate::mods::code::HitNote {
            damage: taken.damage,
            target: code_mods::frame::event::who::PARTY - index as i32,
            attacker: if src.key == SHADOW_KEY {
                crate::test_room::mod_hooks::OWN_SHADOW as i32
            } else {
                src.key.wrapping_sub(1) as u32 as i32
            },
            at: blow.claw.to_array(),
            guarded: false,
        });
        for n in &taken.voices {
            m.say(*n);
        }
        let rows = &claw.rows;
        if rows[row].hit_sound >= 0 {
            // The hit sound plays at the struck target (FUN_1403dadf0).
            m.sounds_out
                .push((rows[row].hit_sound as u32, "party_hit_taken"));
        }
        // The attacker's spark on the member's hit shape (FUN_1403d1b40; a
        // sphere, so height = radius).
        if rows[row].hit_effect != 0 {
            let v = blow.claw - body.0;
            let y = v.y.clamp(-body.1, body.1);
            let across = Vec3::new(v.x, 0., v.z).normalize_or_zero()
                * body.1
                * (1. - (y / body.1).powi(2)).max(0.).sqrt();
            effect_queue.push(EffectRequest::EnemyHit {
                object: src.object,
                effect: rows[row].hit_effect,
                random: rows[row].hit_effect_random,
                contact: body.0 + across + Vec3::Y * y,
                // The damage record's direction (FUN_1403ce740).
                direction: blow.direction(&rows[row], m.follower.position, m.follower.yaw),
                victim: HitVictim::Member(index),
                context: 1,
            });
        }
        log_event(
            log,
            serde_json::json!({"event":"party_hit_taken","tick":tick,"member":m.kind.name,
            "index":index,"atkp":blow.atkp,"step":row,"damage":taken.damage,"hp":m.hp,
            "mp":m.mp.cur,"reaction":taken.reaction,"ko":taken.ko,"high":body.2,"interrupted_cast":was_casting}),
        );
        if taken.ko {
            log_event(
                log,
                serde_json::json!({"event":"party_ko","tick":tick,"member":m.kind.name,
                "timer":m.follower.down}),
            );
        }
        return None;
    }
    None
}

/// The prize rates of Sora and the members on the field (FUN_1403aba40,
/// FUN_1403dc170): each member's Jackpot, Lucky Lucky and Drive Converter
/// count with Sora's. The Jackpot sum starts from the ratio a script set
/// (`DAT_142a11418`, 1:249). [I] A member stored by a Drive form is taken as
/// withdrawn (`+0x120 & 0x10080000`, FUN_1403ba720).
pub fn prize_rates(
    sora: &player::abilities::Abilities,
    party: &[MemberRt],
) -> player::enemy_prizes::PartyRates {
    let mut rates = player::enemy_prizes::PartyRates::of(
        std::iter::once(sora).chain(party.iter().filter(|m| !m.stored).map(|m| &m.abilities)),
    );
    rates.jackpot += enemy::world::prize_ratio() - 1.;
    rates
}

/// A heal on a member (`FUN_1403d2eb0` with a positive amount): a dead
/// member is revived first (`FUN_1403c3c30`) and keeps SSTM+0x54 of the
/// amount, then HP is clamped to the maximum. Returns whether it revived.
pub fn heal_member(m: &mut MemberRt, amount: i32) -> bool {
    if amount <= 0 {
        return false;
    }
    let mut amount = amount;
    let was_down = m.down();
    if was_down {
        // FUN_1403c3c30: all of it with the member's Hyper Healing bit
        // (status +0x1e0 bit 3), else SSTM+0x54 of it.
        let hyper = m.abilities.has(player::abilities::bit::HYPER_HEALING);
        amount = m.kind.rates.revive_heal(amount, hyper);
        m.follower.revive(&m.kind.sstm);
    }
    m.hp = (m.hp + amount).min(m.max_hp);
    // FUN_1403d2eb0: a heal posts the gauge's refresh event.
    m.event = 4;
    was_down
}

/// The party-hit tour's synthetic enemy attack: one claw sphere of ATKP
/// `atkp` put on the member's first HIT sphere (or, with `shield`, on its
/// first guard sphere), taken by the next tick like the Shadow's own.
pub fn probe_claw(game: &mut Game, member: usize, atkp: u16, shield: bool) -> bool {
    let Game { party, enemy, .. } = game;
    let (Some(m), Some(rt)) = (party.get(member), enemy.as_mut()) else {
        return false;
    };
    if !ensure_attack_rows(rt, atkp, 0) {
        return false;
    }
    for id in m.window_atkps() {
        ensure_attack_rows(rt, id, 0);
    }
    let row = |id: u16| rt.steps.get(&(id, 0)).map(|v| v[0]);
    let spheres: Vec<Vec3> = if shield {
        m.guards(&row).iter().map(|g| g.0).collect()
    } else {
        m.bodies().iter().map(|b| b.0).collect()
    };
    let Some(&centre) = spheres.first() else {
        return false;
    };
    let rows = rt.steps[&(atkp, 0)].clone();
    let aid = rt.ids.allocate();
    let group = combat::allocate_group(&mut rt.next_group);
    let instance = (1u64 << 62) | aid as u64;
    rt.claws_now.push(ClawSample {
        instance,
        object: 0,
        atkp,
        aid,
        group,
        radius: 20.,
        centre,
        points: vec![centre.to_array()],
        rows,
        only: Some(member),
        strike: None,
    });
    true
}
