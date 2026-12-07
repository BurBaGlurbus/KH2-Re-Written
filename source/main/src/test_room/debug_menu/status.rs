//! STATUS, CONFIG and SYSTEM, after the original debug menu's pages of
//! those names: Sora's numbers and place, the EDIT settings, and the game
//! speed and play time.
use super::super::camp_menu::CampRes;
use super::super::room_area::AreaRes;
use super::super::room_state::Game;
use super::config::Setting;
use super::*;

/// Game speeds SYSTEM offers, as `Time<Virtual>` relative speeds.
pub const SPEEDS: [f32; 8] = [0.1, 0.25, 0.5, 0.75, 1., 1.5, 2., 3.];
/// The normal speed's place in `SPEEDS`.
pub const NORMAL_SPEED: usize = 4;
/// Play times SYSTEM offers, in hours and minutes.
const PLAY_TIMES: [(u32, u32); 5] = [(0, 0), (1, 0), (10, 0), (50, 0), (99, 59)];

fn info(label: &str, value: String) -> Row {
    Row {
        label: text(label),
        value: text(&value),
        action: Action::Info,
        enabled: true,
    }
}

fn row(label: &str, action: Action, enabled: bool) -> Row {
    Row {
        label: text(label),
        value: Vec::new(),
        action,
        enabled,
    }
}

pub(super) fn status_rows(menu: &DebugMenu, game: &Game, area: Option<&AreaRes>) -> Vec<Row> {
    let battle = game.enemy.as_ref();
    let v = &game.sora.vitals;
    let p = &game.sora.player;
    let drive = game.drive.as_ref();
    let form = drive
        .filter(|d| d.active)
        .and_then(|d| FORMS.iter().find(|&&(f, _)| f == d.form))
        .map_or("None", |&(_, name)| name);
    let motion = p.motion_id(&game.clips);
    let motion = match crate::dev_names::motion(motion) {
        Some(name) => format!("{motion} {name}"),
        None => motion.to_string(),
    };
    let [x, y, z] = p.position;
    let mut list = vec![
        section("Sora"),
        info("HP", format!("{} / {}", v.hp, v.target.max_hp)),
        info("MP", format!("{} / {}", p.mp.cur, p.mp.max)),
        info(
            "Drive",
            format!("{}.{:02} / {}", p.drive.level, p.drive.partial, p.drive.max),
        ),
        info("Level", v.level.to_string()),
        info("Form", form.into()),
        info("Motion", motion),
        info("Position", format!("{x:.0}, {y:.0}, {z:.0}")),
    ];
    if let Some(a) = area {
        let (w, n) = (a.current.world, a.current.area);
        let code = ::area::progress::WORLDS[w as usize];
        let [map, btl, evt] = a.current.programs;
        list.extend([
            section("Place"),
            info("Area", format!("{code}{n:02}")),
            info("Programs", format!("map {map}  btl {btl}  evt {evt}")),
            info(
                "Event jump",
                crate::dev_names::jump(w, n, evt)
                    .or_else(|| crate::dev_names::jump(w, n, btl))
                    .unwrap_or("-")
                    .into(),
            ),
        ]);
    }
    list.push(info(
        "Memory",
        menu.memory
            .map_or_else(|| "-".into(), |m| format!("{m:.2} GiB")),
    ));
    let level = battle.map(|b| (v.level, (v.level as usize) < b.sora_levels.len()));
    list.extend([
        section("Do"),
        row("Restore HP, MP and Drive", Action::Restore, true),
        Row {
            value: level.map_or_else(Vec::new, |(l, _)| text(&format!("Lv {l}"))),
            ..row("Level up", Action::LevelUp, level.is_some_and(|l| l.1))
        },
        Row {
            value: next_bonus(game).map_or_else(Vec::new, |id| text(&format!("No. {id}"))),
            ..row(
                "Bonus level",
                Action::BonusLevel,
                next_bonus(game).is_some(),
            )
        },
        row("Knock Sora out", Action::KnockOut, battle.is_some()),
        Row {
            value: if drive.is_some() {
                text(form)
            } else {
                Vec::new()
            },
            ..row("Drive form", Action::Page(Page::Forms), drive.is_some())
        },
        section("Display"),
        Row {
            value: on_off(game.unattended.perf_overlay),
            ..row("Performance overlay", Action::TogglePerfOverlay, true)
        },
        Row {
            value: on_off(game.unattended.show_collision),
            ..row("Collision overlay", Action::ToggleCollisionOverlay, true)
        },
    ]);
    list
}

pub(super) fn config_rows(game: &Game, camp: Option<&CampRes>) -> Vec<Row> {
    let battle = game.enemy.as_ref();
    let mut list = vec![section("EDIT")];
    list.extend(Setting::ALL.iter().map(|&s| Row {
        value: text(&s.value()),
        ..row(s.label(), Action::Setting(s), true)
    }));
    list.extend([
        Row {
            value: on_off(game.unattended.cheats.enemy_frozen),
            ..row("Enemy AI off", Action::ToggleFreezeBattleTarget, true)
        },
        row("Free ability", Action::FreeAbility, true),
        row("Reset EDIT", Action::ResetConfig, true),
        section("Cheats"),
        Row {
            value: on_off(game.unattended.cheats.invincible),
            ..row("Invincible", Action::ToggleInvincible, battle.is_some())
        },
        Row {
            value: on_off(game.sora.player.abilities.has(enemy_target::SCAN_BIT)),
            ..row(
                "Scan",
                Action::ToggleScan,
                game.sora_record
                    .ability_slots
                    .iter()
                    .any(|s| s & 0x7fff == enemy_target::SCAN_ITEM),
            )
        },
        row(
            "Give all puzzle pieces",
            Action::PuzzlePieces,
            camp.is_some(),
        ),
        row(
            "Unlock everything",
            Action::UnlockAll,
            game.party_state.party_reload.is_some(),
        ),
    ]);
    list.extend(extension_rows(game));
    list
}

pub(super) fn system_rows(menu: &DebugMenu, game: &Game) -> Vec<Row> {
    let frames = game.save.play_frames(game.tick);
    let minutes = frames / 3600;
    vec![
        section("SYSTEM"),
        Row {
            value: text(&format!("{}x", SPEEDS[menu.game_speed])),
            ..row("Game speed", Action::GameSpeed, true)
        },
        Row {
            value: text(&format!("{}:{:02}", minutes / 60, minutes % 60)),
            ..row("Play time", Action::PlayTime, true)
        },
    ]
}

/// SYSTEM's Left/Right.
pub(super) fn system_act(action: Action, step: i32, menu: &mut DebugMenu, game: &mut Game) {
    match action {
        Action::GameSpeed => {
            let at = (menu.game_speed as i32 + step).clamp(0, SPEEDS.len() as i32 - 1);
            menu.game_speed = at as usize;
        }
        Action::PlayTime => {
            let now = game.save.play_frames(game.tick) / 3600;
            let minutes = |i: usize| PLAY_TIMES[i].0 * 60 + PLAY_TIMES[i].1;
            let at = (0..PLAY_TIMES.len())
                .rev()
                .find(|&i| minutes(i) <= now)
                .unwrap_or(0) as i32;
            // Between two presets, Left lands on the lower one.
            let next = if step < 0 && minutes(at as usize) != now {
                at
            } else {
                at + step.signum()
            };
            let want = minutes(next.clamp(0, PLAY_TIMES.len() as i32 - 1) as usize) * 3600;
            // play_frames = play_start + tick - clock_held.
            let (want, ran) = (
                u64::from(want),
                game.tick.saturating_sub(game.save.clock_held),
            );
            if want >= ran {
                game.save.play_start = (want - ran) as u32;
            } else {
                game.save.play_start = 0;
                game.save.clock_held = game.tick - want;
            }
        }
        _ => {}
    }
}

/// Free ability: the growth abilities at their top level, equipped.
pub(super) fn free_ability(game: &mut Game, camp: Option<&mut CampRes>) -> String {
    let record = &mut game.sora_record;
    let mut given = 0;
    for tiers in &record.ability_source.inventory.growth {
        let Some(&top) = tiers.last() else { continue };
        if let Some(slot) = record
            .ability_slots
            .iter_mut()
            .find(|s| tiers.contains(&(**s & 0x7fff)))
        {
            *slot = 0x8000 | top;
            given += 1;
        }
    }
    if let Some(camp) = camp {
        camp.ability_slots
            .clone_from(&game.sora_record.ability_slots);
    }
    drive_room::rebuild_abilities(game, None);
    format!("{given} growth abilities at their top level, equipped")
}
