# T638 — Commands from the ledge hang, the mission starting after the area's spawns (Port Royal's medal counts), a Scan tour aid

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-13, briefed by the coordinator for burba's issue pass. Issue #53 (the hang's other commands,
a Scan run on a secondary HP pool, the CA01_MS204 medal counts, T615's small leftovers). Gate: development of the
test room's movement, missions and HUD; no final gate is inferred. Prerequisites: T594 (the ledge hang), T615
(mission readouts, Port Royal's scatter), T428 (Scan pools), T321 (medals), T317/T318 (missions in the script VM).
Build identity: detached worktree from local `main` `34b42026`, package 0.1.2. Source: the selected Steam KH2FM build
(Steam build 15194255), validated each run; the install was only read. Plain Ghidra 12.1.4 headless on the
read-only project copy `ghidra-kh2-t593`, no MCP.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261113\t638\`
(`t638-notes.md`; runner `gh.cmd`; decompiles `out\d1`..`out\d12`, data `out\f1.txt`, `out\f2.txt`, references
`out\r1.txt`..`out\r4.txt`; logs `logs\`). Runs and check logs: `%USERPROFILE%\kh2-issues-out\issues-pass-20261113\t638\`
(`h1`..`h4` hang runs, `dbg1`, `dbg2` (a temporary trap trace of the mission script, since removed), `m1` the
harbor after the fix, `w1`, `w2` Lingering Will with Scan; each with its `.jsonl`, `.err`, `.out` and captures;
`run.ps1`, `run-combat.ps1`, `objentry-all.txt`, `collision-enemies.txt` (partial), `collision-bosses.txt`,
`collision-bosses2.txt`, `fmt.txt`, `clippy.txt`, `cargo-test.txt`, `build-*.txt`). Config added to
`.local\test-room`: `t638-dc07-will.json`.

## What the executable does

- **The hang's action flags.** The action table (0x140750d30) holds static action objects: the ground action
  (id 0) has flags 0x180, the jump (id 1) 0x181 and `YS::ACTION_HANG` (id 2) 0x105. Bit 0 makes FUN_1403ba9a0
  read the object as airborne, so the hang counts as in the air. The hang's slots +0x18 (FUN_140409ad0:
  FUN_1403cbb00 and action 1) and +0x20 (FUN_140409b00: FUN_1403cbc30 and action 1) are the same as the ground's
  and the jump's.
- **The dispatch while hanging.** FUN_1403a89a0 first asks YS::PLAYER slot 37 (FUN_1403a8fa0) for the move
  request, which action 2 zeroes except the climb's "stick up", then FUN_1403d6fc0: a Jump under a range 0–2
  lets go (the action's slot +0x48) and the dispatch goes on; FUN_1403d6d50 needs action flag bit 6 (none here);
  Square goes to slot +0x100 (FUN_1403a81f0); then the command by kind. None of these looks at the action id.
  - **Attack** (kind 1): FUN_1403d6ca0 (a range 0–2 starts a new combo), then slot +0xf8 (FUN_1403a8690): the PTYA
    chooser reads the hang as airborne, so an air record; every air record of Sora's set hops, so FUN_1403d78d0
    calls the action's slot +0x18 and the attack leaves the hang into the jump action.
  - **Magic** (kind 2): FUN_1403a9dd0 → FUN_1403c5170: airborne, so the action's slot +0x20 and the air cast.
  - **Items** (kind 3) carry command flag bit 1 (0x33), which FUN_1403ba070 refuses while airborne and the menu
    colours 5 (FUN_1403b6cf0): no item from the hang.
  - **Square**: the Glide (growth slot 3, action flag bit 1 clear, airborne, FUN_1403bfb30, high enough), standing
    (action 0x11) since the move request is zero; the guard record is a ground record and is refused airborne.
- **The mission starts after the area's spawns.** The field's enter (FUN_140152cd0 / FUN_140152f40) runs
  FUN_14039ca10, which ends in FUN_1403a4e10 → FUN_1403ff550 (the area's registered spawn sets are made), and only
  then FUN_1403a3140 (the mission's script and widgets). So a mission's first steps find the area's objects.
- **CA01_MS204's count loop.** Its trigger 3 starts a thread that searches the objects of entries 1740
  (F_CA690_BTL, the medallion chest, objentry type 8) and 1543 (B_CA050, the Grim Reaper) once, then every frame
  sets count 0 to the player's medals, count 1 to the chest's and count 2 to the Grim Reaper's (1:266, 4:5).
  `trap_obj_get_medal` (FUN_14042e140) reads +0xd1c of the bound object without a null test, so the executable
  relies on both objects being there.
- **Secondary HP pools on target shapes.** Of the boss models (objentry type 3) only B_EX420 (Lingering Will,
  dc07) has a TARGET shape naming pool 1 (entry 56, group 23), at the same bone and size as its pool-0 shape
  (entry 47, group 22); both groups are in its default mask. The type-12 B_AL020 (the carpet run in al05) names
  pools 1–3. Which of the two Lingering Will shapes the lock prefers, and when his script switches the groups,
  was not traced.
- **T615's leftovers, traced only.** The sitting medal's update (FUN_140413a80) counts +0x41 down and at 0 runs a
  still solve of the prize's body (FUN_140413590 → FUN_14016fec0); on "no floor" (CB+0x74 bit 0) it switches to
  the falling update (FUN_140413240) and resets the count to 30. The readouts' exit (FUN_14018d140) marks the
  dk::TIMER closing (+0x1ea8 = 1) and plays group 5 on the frame and 0xb on the label; FUN_14018d830 then only
  waits for those groups. Neither is ported.

## Changes

- `player::hang_command` (new): `Player::hang_command`, Square then Attack while hanging (or just let go), the
  hang left when one starts. `player`: `tick_hang` takes the Params; a Jump under a range 0–2 lets go and the
  dispatch goes on; Square and Attack are tried before the hold.
- `test_room::area_enemies::spawns_ready` (with the pure `ready`): this area load's spawns placed, nothing being
  made or armed, every placed fighter asked for its AI. `boss::mission_tick` loads the area's mission only then
  (when the area's enemies are on; otherwise at once as before).
- `test_room::enemy_target::tour_scan` [tour aid]: `KH2RW_TOUR_SCAN=<tick>` equips Scan and presses the lock-on
  then (`tour_scan` event), hooked in `area_enemies::tick`.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo test --locked --no-fail-fast` | PASS (see `cargo-test.txt`) |
| New unit tests: Attack from the hang hops into an air attack (and with Jump in the same frame); Square glides only with the Glide; a spell is the air cast and an item is refused; the mission waits for this load's spawns | PASS |
| hb08 hang, autoplay Attack 49 frames into the hang (`h1`) | PASS: hang at 351, `AirAttack` (PTYA 9, motion 181) at 400, camera mode 6 off; the swing hits the wall and plays the air wall recoil at 417. Capture 00 (hanging) shows Items and Drive dimmed |
| hb08 hang, Jump 9 frames in (`h2`) | Not taken (motion 7's range 0–2 has not begun), as the gate says; Attack at frame 24 left the hang |
| hb08 hang, Jump 34 frames in (`h4`) | PASS: lets go into FALL at 560; an air attack at 575 while falling |
| CA01_MS204 before the fix (`dbg1`, `dbg2`) | The thread's searches at tick 1 find nothing (the area's objects come at tick 30, and without `KH2RW_ENEMY_BOSSES` the chest is never made, so B_CA050 also faults in its init) and the loop stops: counts 0 |
| CA01_MS204 after the fix (`m1`, `KH2RW_AREA_ENEMIES=1 KH2RW_ENEMY_BOSSES=1`) | PASS: the mission starts at 31 once B_CA050 and F_CA690_BTL are armed; both searches find them; counts at 300 are SORA 54 (Sora's 54), chest 652, BOSS 107 (652 + 107 + the sea's 123 = 882, count 1's maximum); capture 01 shows SORA 054 and BOSS 107 |
| Lingering Will with Scan (`w2`, `KH2RW_TOUR_SCAN=90`) | The Scan gauge shows pool 0 (3400/3400) on shape 47 and stays on it for 1500 ticks (Sora's hits do 1 or 2): the switch to pool 1 was NOT seen |
| By hand, or side by side with the installed game | NOT RUN |

## Uncertainty

- Square from the hang is unit-tested only: the room's Sora has no Glide. Drive, summons, limits and reaction
  commands from the hang go through the class's slot +0x138 and were not followed [U].
- The mission's start is held for the room's 30-tick warm-up and the fighters' arming (a few ticks); in the
  executable it follows the spawns within the same field enter. Without `KH2RW_ENEMY_BOSSES` (and outside
  `--boss-fight`) type-8 objects such as the chest are not fighters, so B_CA050's init and this count loop still
  fail there (pre-existing).
- Count 1 (the chest) is drawn at the top centre under the information window; its maximum's bit 30 (+0x18 bit 1)
  was not followed, so whether the executable shows it is [U].
- A run where the Scan gauge switches to a secondary pool is still missing: the only boss with one needs his
  script to turn group 22 off, and the lock's choice between two shapes at one point is [U].

## Verdict

PASS for the hang's commands (Attack, the Jump let-go in a run; Square, magic and items by unit tests) and for the
CA01_MS204 counts in the runs above. The secondary-pool Scan run is NOT RUN (no switch seen); the sitting medal's
floor re-check and the readouts' exit are traced but not ported.

## Next

#53: a Scan run on Lingering Will's pool-1 shape (his script's group switches, the lock's shape choice); the
sitting medal's 30-frame floor probe; the readouts' exit groups; count 1's hidden flag; mode 6's anchor shape and
gate (T641); dynamic camera-collision objects.
