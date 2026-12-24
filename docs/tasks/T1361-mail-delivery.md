# T1361: Mail Delivery runs on the native skateboard (#189)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #189 story progression, Day 2 jobs (T1278's first resume item). |
| **Owner** | issues pass 2026-12-16, round 2. |
| **Prerequisites** | T1278, T1359 (`obj_reaction_callback`), the native skateboard (`skateboard_room`, `player::skateboard`). |
| **Build/source identity** | local main after T1359 (fd86dc2e); installed Steam KH2FM PC exe, selected source validated at each run. |

## What the executable does

- TT06_WORK_LETTER's start searches part id 0x13cb (1:210), which is the board F_TT010's objentry +0x4c.
  If it finds the board, it calls 1:325(board, player, 327, board). That runs the board's trigger 11 Hop On, so
  Roxas starts the job on the board.
- Deliver (command 450) is on a REACTION shape of the skaters (N_EX690/650/680/740 `*_SKATE_RTN`, group 1, on by
  default). Its row: chain 327 with the Require flag, and flags 0x3d51.
- FUN_1403b6a10 (the form check of FUN_140408080) bars 0x400 for class 1 and 0x800 for class 0xe (Roxas). It
  does not do this while the player's +0x6cb bit 0 is set and +0xe14 is not 0. In that state only 0x8000 bars a
  command.
  - +0x6cb bit 0 is set on every player object by its constructor, FUN_140405030.
  - The skateboard modes write 1, 2 or 3 to +0xe14 (FUN_14053d430, FUN_14053d580 and FUN_14053d4f0, through
    FUN_140405a50).
  - So Deliver is barred for Roxas on foot and offered while he rides. Hop On (0xb313, which has 0x8000) is not
    offered while riding.
- The skater's trigger-11 case for 450 does three things:
  - it raises mission signal 82 (1:41);
  - it plays rider motion 264 with 252 queued (6:33, 6:34);
  - it scores 40 points in 60 (6:48).

## What changed

- `enemy::world`: host objects (`set_host_objects` / `host_object`) and their stand-ins (`World::host_stand_in`).
  - 1:210 (`search_by_part`) finds a native board through its stand-in.
  - 1:325 on a stand-in queues `request_host_reaction`.
- `skateboard_room`:
  - It lists the boards with their part ids every tick.
  - A host reaction of Hop On mounts the board.
  - A capture asked for while the area's captures were still loading is played once it can be.
  - Queued board motions (`queued: true`) now wait behind the current motion. Before, they replaced it at once,
    which also cut every trick short.
- `reaction_command`:
  - The skaters' Deliver shapes join the search (`TOWNSPERSON` owners).
  - Taking Deliver raises signal 82 and runs the board's 450 trick.
  - `Sora::limit` is also set while `Boards::skate_state() != 0`.
- [Tour aid] `KH2RW_BOARD_DELIVER=<tick>`: from that tick, every 100 ticks (eight times), the rider stands in
  front of the next skater and Triangle is held for 10 ticks.

## Runs

- ml4/ml5: `KH2RW_STORY_STEP=30` on `story-tt05-img.json`. TT06_WORK_LETTER starts and the board's 327 call
  arrives (`board_reaction_call` part 5067). Roxas mounts at tick 34, and the riding pose plays at tick 214 once
  the capture kit has loaded.
- ml7/ml8, the same with `KH2RW_BOARD_DELIVER=1200`:
  - Deliver is offered and taken at the first skater.
  - Each take raises signal 82 and plays 264, with 252 queued behind it.
  - The count reached 5 and the mission ended (code 7, arg 1) at tick 1210.

## Checks

- `cargo build --release -p main --bin KH2RW --locked`: PASS.
- `cargo clippy -p enemy -p main --lib --no-deps --locked`: no findings in the changed code.
- `rustfmt --check` on the changed files: PASS.
- Five deliveries to five different skaters: FAIL. All five went to the same skater within 10 ticks, because the
  aid holds Triangle and Deliver was offered again at once. Something keeps motion 264 from holding: the rider
  plays 252 on the next tick. Range 26 on 264 starts at frame 35, so if 264 held, Deliver would not be offered
  again so soon.

## Uncertainty

- [U] Whether the real game lets one skater take more than one letter. The skater script switches no reaction
  group off, so the guard may only be 264's range timing.
- The stand-in board is a bare script object. Scripts that do more than search it and call 1:325 on it get
  nothing.

## Verdict

PASS for the job's start and for Deliver being offered and counted. FAIL for one delivery per press (the rider
replays 252 straight over 264). Stopped here by the owner's order (2026-12-16 21:09Z).

## Next

- Find why the rider plays 252 the tick after the 450 trick (the rider's mode re-entry?), so 264 holds.
- Then check one delivery per skater, the job's munny and the END flag.
