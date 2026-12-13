//! STATUS and SYSTEM, after the original debug menu's pages of those
//! names: Sora's numbers and place, and the game speed and play time.
use super::super::room_area::AreaRes;
use super::super::room_state::Game;
use super::*;

/// Game speeds SYSTEM offers, as `Time<Virtual>` relative speeds.
pub const SPEEDS: [f32; 8] = [0.1, 0.25, 0.5, 0.75, 1., 1.5, 2., 3.];
/// The normal speed's place in `SPEEDS`.
pub const NORMAL_SPEED: usize = 4;
/// Play times SYSTEM offers, in hours and minutes.
const PLAY_TIMES: [(u32, u32); 5] = [(0, 0), (1, 0), (10, 0), (50, 0), (99, 59)];

fn row(label: &str, action: Action, enabled: bool) -> Row {
    Row::new(label, action, enabled)
}

pub(super) fn status_rows(menu: &DebugMenu, game: &Game, area: Option<&AreaRes>) -> Vec<Row> {
    let v = &game.sora.vitals;
    let p = &game.sora.player;
    let drive = game.drive.as_ref();
    let form = drive
        .filter(|d| d.active)
        .and_then(|d| FORMS.iter().find(|&&(f, _)| f == d.form))
        .map_or("None", |&(_, name)| name);
    let motion = p.motion_id(&game.clips);
    let motion_name = crate::dev_names::motion(motion).map(str::to_owned);
    let [x, y, z] = p.position;
    let mut list = vec![
        section("Sora"),
        info("HP", &format!("{} / {}", v.hp, v.target.max_hp)),
        info("MP", &format!("{} / {}", p.mp.cur, p.mp.max)),
        info(
            "Drive",
            &format!("{}.{:02} / {}", p.drive.level, p.drive.partial, p.drive.max),
        ),
        info("Level", &v.level.to_string()),
        info("Form", form),
        info(
            "Animation",
            &motion_name.clone().unwrap_or_else(|| motion.to_string()),
        )
        .detail(format!("motion {motion}")),
        info("Position", &format!("{x:.0}, {y:.0}, {z:.0}")),
    ];
    if let Some(a) = area {
        let (w, n) = (a.current.world, a.current.area);
        let code = data::worlds::code_or_zz(w);
        let [map, btl, evt] = a.current.programs;
        let place = a
            .source
            .place_name(w, n)
            .map_or_else(|| format!("Room {n:02}"), |b| plain_name(b));
        list.extend([
            section("Place"),
            info("World", area::world_name(w)),
            info("Room", &place).detail(format!("{code}{n:02}")),
            info("Scripts", &format!("map {map}, battle {btl}, event {evt}")),
            info(
                "Event jump",
                crate::dev_names::jump(w, n, evt)
                    .or_else(|| crate::dev_names::jump(w, n, btl))
                    .unwrap_or("-"),
            ),
        ]);
    }
    list.extend([
        section("Program"),
        info(
            "Memory",
            &menu
                .memory
                .map_or_else(|| "-".into(), |m| format!("{m:.2} GiB")),
        ),
    ]);
    list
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

/// A bonus level's line: its id and OpenKH's GET BONUS event name.
pub(super) fn bonus_title(id: u8) -> String {
    match data::openkh_names::bonus_event(id) {
        Some(name) => format!("Bonus level {id}: {}", data::openkh_names::ascii(name)),
        None => format!("Bonus level {id}"),
    }
}

/// The Bonus Levels page: every id of 00battle `bons` with a row for Sora,
/// Donald or Goofy, named by its GET BONUS event; taken ones say so.
pub(super) fn bonus_rows(game: &Game) -> Vec<Row> {
    let (Some(battle), Some(drive)) = (game.enemy.as_ref(), game.drive.as_ref()) else {
        return vec![row("This room has no battle", Action::Info, false)];
    };
    let table = &drive.src.growth.bons;
    let count = table
        .get(4..8)
        .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let mut ids: Vec<u8> = (0..count)
        .filter_map(|k| table.get(8 + k * 16))
        .copied()
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids.into_iter()
        .map(|id| {
            let name = data::openkh_names::bonus_event(id)
                .map_or_else(|| format!("Bonus {id}"), data::openkh_names::ascii);
            row(&name, Action::Bonus(id), true)
                .value(if battle.bonus_taken.contains(&id) {
                    "Taken"
                } else {
                    ""
                })
                .detail(format!("bonus {id}"))
        })
        .collect()
}
