# T620 — Crowds: how Triangle takes Sparkle Ray, the crowd's frame cost, and when mu09 118's townspeople stand

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-13, briefed by the coordinator for burba's issue pass. Issue #186. Gate: battle and events
(P19/P23 work); no gameplay gate moves. Prerequisites: T353 (the grab and the partner command), T596 and T603 (the
crowd tours, the sweep). Build identity: detached worktree from local `main` `045a597d`, package 0.1.2. Source: the
selected Steam KH2FM build (Steam build 15194255), validated each run; the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261113\t620\`
(`t620-notes.md`; searches `out\f1.txt`, `out\f2.txt` made by the one-pass script `scripts\FindMulti.java`; data
`out\dd1.txt`; decompiles `out\d1\`; logs `logs\`). Older decompiles read again:
`research\drive-magic-20261026\g\range\`. Plain Ghidra 12.1.4 headless on T596's read-only project copy
(`ghidra-kh2-t596`), no MCP. Runs and dumps: `%USERPROFILE%\kh2-issues-out\issues-pass-20261113\t620\`
(`m_ex770-triggers.txt`; `hb17-sweep-a`, `hb17-sweep-b`, each with `.jsonl`, `.out`, `.err` (GPU pass times) and
`-cpu.csv` (process CPU time each second); `mu09-118-dump.txt`; `mu09-118-nobg` with `mu09-nobg.out`; `cargo-*.txt`).

## What the executable does

- **Sparkle Ray is taken from record 1, not from the partner slot.** M_EX770's capture slots are BARs holding one
  motion per victim rig. Sora's rig of capture 253 carries range 25 `[28]`, and that of capture 254 range 20
  `[28, 0]` over the whole motion. Snag's routine plays 253, attaches Sora, jumps him and sets his land motion to
  254 (`obj_set_land_motion`).
  - In the air, 253's range 25 shows Sparkle Ray at 0xcc in mode 7 (FUN_1404081c0). Triangle does not take mode 7
    (FUN_1403b2340), as T603 read it. Nothing else reads +0x18c bit 20 (one-pass search).
  - On landing, FUN_1403cb940 plays the land motion through FUN_1403c7190. While a capture holds Sora, obj+0x2b8
    (the captor's motion set, written by FUN_1403c6cc0) supplies the slot, so 254 is the robot's.
  - FUN_14040d810 case 0x14 offers range 20's command on Sora's manager record 1 every tick (FUN_1403b25c0,
    record priority 1). It also sets +0x18c bit 17 with +0x638, which FUN_1403ba070 accepts as "the motion takes
    this command". For the leader with +0x18c bit 14 (a captured motion), the target is the partner (+0x2b0, the
    robot); group 0 unless the range has a second parameter.
  - The search shows record 1 at 0xcb in a mode below 4. Triangle takes it (FUN_1403b22d0 → FUN_1403d7f30), and the
    request reaches the robot's trigger 11 for 28 (FUN_1403aa370 → FUN_1403b5fa0), which plays motion 243, the
    sweep.
- **mu09 118 shows its townspeople in eleven shots, by design.** The event has eleven SeqMob records for the crowd's
  actor, each on a camera cut (696, 1042, 1566, 1755, 1984, 2781, 3186, 3847, 4205, 4657, 6422), and a SeqLeave on
  that actor at the next cut after each (758, 1124, 1686, 1849, 2562, 2933, 3317, 4084, 4345, 4809, 6566). Because
  FUN_1402d23b0 makes the object only while the actor has none, every SeqMob after a SeqLeave makes a new crowd.
  Every one of those shots looks toward −z in the room's frame, toward the crowd (z −7100 to −18600, 1800 below).
  The tag 200 wave's band also runs over −z from −6850. In the room the palace wall and doors stand between camera
  and crowd. The map is hidden only at 5452–6187 (groups 0 and 1), which are not crowd shots.
  - The crowd's draw (FUN_1404d7ed0, program 203) sets draw-state bits 0x800 and 0x400 from the program's
    +0x80 and +0x81 bytes. Those are the "b80/b81" depth-state bytes the model draw also leaves unported. What they
    do on the PC was not traced, so whether the original draws the townspeople over the wall is open [U].

## Changes

- `test_room::sora_capture` (new): a captor's land motion plays from the captor's set when Sora touches down
  while a capture holds him. A captured motion's range 20 offers its command on record 1, aimed at the captor, and
  makes Sora's "takes" state for that command. Hooks: `boss::requests` (the land motion), the Sora tick
  (`after_tick`), `reaction_command` (the record-1 chain, `sora_actor`).
- `player::Player::offered_command`: range 20 of the current motion (beside `partner_command`).
- `reaction_command`: T603's forced partner press (`reaction_partner_forced`) is removed. The sweep tour aid now
  presses Triangle on the real record-1 offer. `crowd::sweep_aid`'s note says so.
- `cutscene::crowd_shots` (new): an event crowd stands from each SeqMob to the next SeqLeave on its actor. A crowd
  made again starts with its members' first look (the wave's turned groups reset) [I: the exe draws fresh cells;
  here the places repeat]. `load::EventCrowd` keeps the spans; `fx` draws and waves only standing crowds. The
  first-show log line also gives the frame it was made and the span count.
- `data` example `motion_triggers`: also prints the triggers of each rig inside a capture slot.

## Frame cost (hb17, the 1000 Heartless crowd)

Two unattended sweep tours, 1500 and 1800 ticks, a 1280×720 window behind others, RTX 2070 SUPER, `KH2RW_AREA_ENEMIES=1`,
`KH2RW_GPU_PASSES=1`. Run `b`:

| Measure | Value |
| --- | --- |
| Crowd members (records) | 648 every tick |
| Crowd update (`crowd_tick`) | 17.6 µs a tick on average, 47 µs at the 99th percentile, 311 µs at most |
| Crowd draw build (`crowd_draw`, up to 626 quads) | 134 µs on average, 255 µs at the 99th percentile, 344 µs at most |
| Process CPU after the first frame (all threads) | 18.6 s over 30.3 s and 1800 ticks: about 10.3 ms a tick, 0.6 of a core |
| GPU, all passes (every 300 frames) | 0.8–1.4 ms a frame; the see-through 3D pass, where the crowd draws, 0.07–0.66 ms |
| Frame times (600-frame windows) | 55, 58.5 and 59.7 FPS; p99 48, 29 and 22 ms |

The crowd's own CPU is about 0.15 ms of about 10 ms a tick (under 2%). Its GPU cost is within the see-through pass's
0.7 ms. Nothing is out of line, so nothing was changed for cost. Run `a` had slower frames (41–51 FPS, p99 78–181 ms)
with the same crowd numbers (25 µs update, 170 µs draw build). The two runs differ in when enemies were made and
hitches came, not in the crowd. Not compared with the original, and no run without GPU pass timing.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked --no-fail-fast` | PASS (36 binaries ran, none failed); new: Sparkle Ray in mode 7 ignored and on record 1 taken for the captor, the land slot after a capture only, the crowd's stand spans |
| `cargo build --locked --release -p main` | PASS |
| hb17 sweep `a` (1500 ticks, before the captor fix) | Capture 254 played on landing (`capture_land` at 1442), but the record-1 offer did not show: the search reads the captor from the reaction state, which is held apart while it runs. Fixed by passing it |
| hb17 sweep `b` (1800 ticks, final code but for `crowd_shots`) | PASS: Snag 1412, capture 253 at 1419 (28 shown, Partner, mode 7, presses ignored), landing 1459 plays capture 254 and the robot motion 242, 28 taken from `Offered` at 1460 (the real press path), robot motion 243 and capture 255 at 1460–1461, ATKP 68 live 1474–1569 (96 ticks); 1 member thrown and struck (few stood in the strip) |
| mu09 118, map hidden (`--bg-mask 0`), captures 700 / 800 / 2130 / 2600 | PASS: the townspeople stand behind the party at 700 (shot 5) and 2130 (the wave's shot), and are gone at 800 (the high shot after the leave at 758) and at 2600 (after the leave at 2562) |
| By hand, or against the installed game | NOT RUN |

## Uncertainty

- After the land motion the exe queues motion 0 (FUN_1403c8310); whose set it plays from was not read, so the room
  queues nothing and 254 plays out [I]. In `b` the robot released Sora (motion 244, capture 256) 26 ticks after
  the landing when not pressed, which matches 254's length.
- Which of several record-1 writers wins in one tick is not traced; the captured motion's offer is taken when no
  other offers. Range 20 on Sora's own motions (Limit Form's sets have some) is still not read; only captured
  motions are.
- The room does not attach Sora to the robot (`obj_attach`) or carry out `obj_sysjump` on him; he lands from
  Snag's jump arc.
- Whether the original draws the townspeople over the palace wall (the depth-state bytes) is open.

## Verdict

PASS for the trace and the change: Triangle takes Sparkle Ray the game's way, and the tour presses it like a
player. The crowd's cost is measured and small. The event crowd stands only in its shots. Whether mu09 118's
townspeople are visible in the original stays open.

## Next

#186: trace the PC meaning of the program 203 depth-state bytes (+0x80, +0x81 → 0x800, 0x400 in FUN_1404d7ed0) to
settle whether mu09 118's townspeople draw over the wall; compare the sweep's length with the game.
