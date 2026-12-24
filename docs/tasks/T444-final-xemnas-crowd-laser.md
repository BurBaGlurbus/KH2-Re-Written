# T444 — The final Xemnas's crowd of lasers, its camera event and Reflect

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-07, requested by burba through the project coordinator ("continue with per-boss work and longer runs": "final Xemnas Reflect (make the crowd laser actually catch Sora)"); follows T443. Gate: combat and HUD (P19/P20 work); no gameplay gate moves. Prerequisites: T211, T439–T442. Build: local `main` at `03e1f7d` plus this change, built in a private clone; package 0.1.2, Rust 1.99.0 Windows MSVC, release for the runs.

Source: the selected Steam KH2FM build 15194255, validated at each run; the install was only read. Plain headless Ghidra (FUN_140537f30, FUN_140538730, FUN_1405380c0, FUN_1405383a0, FUN_1405383d0, FUN_1405383f0, FUN_14053a3f0, FUN_1405393e0, FUN_140539700, FUN_140539ab0, FUN_1405387a0, FUN_14053a060, FUN_140538920, FUN_14042ca20, FUN_14042e070, FUN_14042e0d0, FUN_1403db2f0, FUN_1403ad2d0, FUN_140430630, FUN_1403ac220, references to DAT_142a11478, constant dumps); no Ghidra MCP.

Private evidence (outside the checkout): `%USERPROFILE%\kh2-rc-enemies\` (`out/x27`..`x40`,
`out/d15.txt`, `out/d16.txt`, `out/refs4.txt`, `out/refs5.txt`, `lst/B_EX170_LAST.lst`, runs
`eh20L1`..`eh20L6`).

## What the script and the executable do

The final Xemnas (B_EX170_LAST, eh20) runs his crowd of lasers in two acts:

- `atk_crowd_laser` waits until Sora is not invincible or captured and an object of character 13
  (Riku, P_EH000) exists, whitens in, warps both, starts `rc_crowd_laser` on himself and a
  thread that waits while an event is current (`event_is_exec`) and then calls
  `special_last_xemnus_laser_attack`.
- `rc_crowd_laser` starts the object camera, plays motion 226, waits 120 ticks and calls
  `special_last_xemnus_laser_start`; while Sora stays captured it offers Reflect 650 on record 0
  (the Attack row, chaining on itself) and Reflect 651 on record 1 while Riku is in range 4 or
  motion 0. 650 captures Sora into a reflect pose (254–256), 651 captures Riku into one.

The executable:

- **Object cameras.** `obj_camera_start` (1:157/1:219, FUN_14042e070) and
  `obj_camera_start_global` (1:164, FUN_14042e0d0) call FUN_1403db2f0(object, name, target):
  the object's camera (its archive's BAR type 22 entry named by the first four characters) is
  made an event of kind 0xb and becomes the current event DAT_142a11478 (FUN_1403ad2d0).
  `event_is_exec` (FUN_140430630) is FUN_1403ac220, DAT_142a11478 != 0. The cameras are event
  scripts; their EndFrame (opcode 8) ends them.
- **The crowd** (DAT_142b59250, 0xe28 bytes, FUN_1405380c0): 405 beams in 15 rings of 6 + 3k,
  built round the world origin facing (0, -100, 0) (FUN_14053a3f0). Its task FUN_1405383f0:
  state 0 builds; state 1 holds its clock at 25 until 140 ticks, then fades in one beam per 0.25
  ticks (last first); state 2 waits; `laser_attack` sets state 3, which turns to state 4 after 20
  ticks; state 4 (FUN_1405393e0) sends a shown beam at a target every `e18` ticks (from 10,
  lowered by 0.04 a tick to 0.5, to 0.15 after 900 ticks) and after 1560 ticks sends beams out
  at a rate that grows (`e1c` from 10, lowered 0.05 a tick, 0.01..10); `laser_end` sets state 7,
  which ends the task; a vanished owner ends it too. A beam (FUN_140539ab0) fades in by 10 to
  0x80, flies at 40 a tick for 60 ticks, then goes home and, while the crowd fires, fades in
  again.
- **Aim** (FUN_1405387a0): the partner (FUN_1403c3270(0)) when Sora's +0x180 is 270/271, Sora
  when the partner's is, else either on the sign of the shared random draw.
- **Contact** (FUN_140538920): a beam within 200 (sphere) of a target's OBJ shape whose +0x180 is
  254..256 and not played out is turned back (sound 0x5b531, 0x5b532 without +0x6c8 bit 7);
  else one within 50 makes attack 0x477 of the owner, applies it to the target (vt+0xc0) and
  hands it to the owner's OBJ_ATTACK (vt+0xe0), sound 0x5b51f. Either way the beam goes home.
  B_EX170_LAST's OBJ_ATTACK captures the target into 270/271 for 0x477.
- **`obj_hook`** (FUN_14042ca20) gives the hook thread the object's engine handle and, when the
  third argument is an address, that slot as it is (B_EX170_LAST's thread 8874 reads a block).

## Changes

| Change | Where |
|---|---|
| The crowd of lasers: traps 8:3..8:5 run it in the script's world; the boss host steps it each frame after the scripts, with Sora and the first party member as targets; a strike on Sora makes attack 0x477, which hits him (the direct-strike path) and reaches Xemnas's OBJ_ATTACK; contacts play their sounds and are logged (`enemy_laser`) | `game/enemy/src/traps/laser.rs` (new), `traps/service.rs`, `traps/mod.rs`, `world.rs`, `test_room/enemy_script.rs`, `enemy_battle.rs`, `summon.rs` |
| Object cameras make an event until their EndFrame; `event_is_exec` reports it; `obj_camera_start_global`'s second argument is its camera name, not an object | `traps/service.rs`, `traps/object.rs`, `world.rs`, `env.rs`, `enemy_script.rs` (cameras read from `obj/<model>.a.us`) |
| The host's first party member is reached by a search for its character (`obj_search_by_part`): a stand-in object placed where the member stands | `env.rs`, `world.rs`, `traps/state.rs`, `enemy_script.rs`, `enemy_battle.rs` |
| `obj_hook` passes its third argument as the script gave it | `traps/state.rs` |
| Tour aids `KH2RW_TOUR_ACT_ACTOR=<id>` (the act sweep starts acts on that actor only) and `KH2RW_TOUR_TAP_ATTACK=<n>` (Attack every n ticks whatever shows) [tour setup] | `enemy_battle_tour.rs` |
| `obj_weapon` (1:234, FUN_140431310: the object's +0xd60 slot) gives Sora and the party member's stand-in weapon stand-ins, which the script scissors after the crowd (6:65) | `traps/weapon.rs`, `world.rs` |
| Unit tests: the rings, strikes, Reflect, an owner gone; Sora's weapon stand-in | `traps/laser.rs`, `traps/weapon/tests.rs` |

## Runs

All on eh20 btl74 map 0, `KH2RW_TOUR_ACTS=atk_crowd_laser`, Triangle mashed.

| Run | Result |
|---|---|
| `eh20L1` | the act waited for ever: no object of character 13 in the script's world |
| `eh20L2` (Riku stand-in, both copies forced) | the act ran; a script fault at word 8878 (`obj_hook` dropped its block argument) and one in the second copy, a tour artifact |
| `eh20L3` (hook fixed, actor 1 only) | no faults; `laser_attack` ran at tick 328, 120 ticks before `laser_start`: the event wait passed at once |
| `eh20L4` (camera events) | camera event 328–808; crowd built at 448, firing from 808, ended at 2608; 438 strikes on Sora (41 hurt him, the rest during his invulnerability; captures 270–275), 3,550 on Riku while Sora was caught; only 651 taken (the tour held Attack) |
| `eh20L6` (`KH2RW_TOUR_TAP_ATTACK=6`) | Reflect 650 taken 300 times (captures 254/255): 4,823 beams reflected by Sora and none struck him; 2,205 struck Riku; a script fault at word 7494 at tick 2968, after the crowd ended: `obj_weapon` gave no weapon for Sora |
| `eh20L9` (weapon stand-ins, 4,200 ticks) | the same crowd, no fault: after `laser_optimize_end` (tick 2968) Xemnas goes on with motions 227 and 228 |

## Checks

| Check | Result |
|---|---|
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked` | PASS, 1,343 tests |
| `cargo build --locked --release -p main` | PASS |
| `python tools/progress.py` and its tests | PASS |

## Uncertainty

- Nothing was compared with the installed game running.
- The crowd is not drawn, its hum (0x5b518) is not played, and its random stream starts at 1
  (the executable's DAT_140783ca0 is shared with other code) [U].
- The order of the crowd's task against the scripts in a frame is not traced; it runs after them
  [I]. Its ring turn's sign (FUN_1401aad20) is taken as a turn about +Y [I].
- Riku is a stand-in: what the script does to him (warps, motions, hooks, attaching) does not
  reach the party member; his Reflect (651) turned no beam back in the runs (why was not traced);
  strikes on him do not hurt him or reach Xemnas [U]. Sora's +0x6c8 bit 7 is
  taken as set for the reflect sound [I].
- The camera's view is not played; only its length is kept. The US archive is read [I].
- Sora's and Riku's weapons are stand-ins: scissoring or moving them does not reach the drawn
  weapons; other scripts that ask for Sora's weapon now get the stand-in instead of nothing [U].

## Verdict

PARTIAL. The crowd of lasers runs from the executable's routines: it catches Sora with attack
0x477 and Xemnas's capture, and Reflect turns the beams back. Riku's side is open.

Next: Xigbar's return shots (T442's open item).
