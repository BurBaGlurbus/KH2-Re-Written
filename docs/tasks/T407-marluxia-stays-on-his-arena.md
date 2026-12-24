# T407 — Marluxia and Sora stay on Marluxia's arena; the fight clears

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba in the project thread (through the coordinator: "fix the boss fight bug for Marluxia in room hb38"). Gate: development of boss fights in the field; no final gate is inferred. Prerequisites: T260 (body push), T383, T404, T405 (the tour's placement by a boss), T415. Build identity: branch `t405-marluxia-floor` rebased on local `main` at `b9fee60` plus this change, package 0.1.2, release. Source: the selected Steam KH2FM build, validated each run; the install was only read. Plain Ghidra output from T260's private decompilation; no new Ghidra run.

Private evidence (outside the checkout): T404's tours `mar-e150`, `s-marluxia` under `%USERPROFILE%\kh2-1.0-out\runs\`; this task's tours `m1` to `m4` under `%USERPROFILE%\kh2-marluxia-out\runs\`; Marluxia's script listing `N_CM000_BTL.lst` in `research\enemy-1to1-20261027\runs-20261031\tools\lst`; FUN_1403b9090 and FUN_1403ba970 in `research\drive-magic-20261026\g\range\`. A throwaway probe, not kept, printed the root curves of N_CM000_BTL.mset slots 232, 252, 253 and 254.

## What was wrong

T404 read the fall as a missing floor. The map is whole (floors from −1167 to 1167 on x and z). Marluxia and Sora leave it, in three places.

- **The opening.** `battle_start` captures Sora into slot 254, then attaches Marluxia to him (`obj_attach(self, player, 0x4002, 0, 0, 0)`) until the event ends. Slot 254 has no root curve, so Sora should stand still. In the rewrite, the body push (T260) still ran between Sora and the actor carried on him. Each tick it pushed Sora back 66.7 and Marluxia 13.3, and then the attachment put Marluxia back on Sora. In 39 ticks Sora was 2600 units out along x, and Marluxia fell from there once he was let go (`mar-e150`: body pushes at ticks 171 to 209, Sora at x −2622, Marluxia at −2542 falling).
- **Lob Scythe** (reaction 669). The handler (TR11, words 480 to 581) captures Sora into slot 252, faces him along (1, 0, 1) (`obj_set_dir`), and puts him at (0, 0, 0) (`obj_reset_pos`) before the capture's root motion plays (it starts at z −325). The rewrite wrote both onto Sora's stand-in, which takes Sora's real position again on its next read. Sora played the capture from wherever he stood and went over the edge (`m1`: from x −648 to −1363 by tick 1200, then both fell).
- **Aerial Spin** (reaction 670, words 1034 to 1123). The handler captures slot 253, moves Sora with `obj_move_to_space(player, 500)`, and faces him by his new position, all lost the same way. After the killing blow Sora flew off the arena (`m3`, from tick 4200).

## What the executable does

- FUN_1403b9090 pushes an object against another (FUN_14040ad70) only when both pass FUN_1403ba970 (+0x120 bit 1 clear, +0x9b8 bit 12 clear, kind-1 shapes present) and neither one's +0x6a0 holder is the other.
- `obj_set_pos` 1:148, `obj_reset_pos` 1:153 (FUN_1403b6100), `obj_move_to_space` 1:220 and `obj_set_dir` 1:79 (FUN_1403b6420) act on the player's object like any other.

## Changes

- `Sysobj::pushes_against`: the pair test above, without the +0x9b8 bit 12 term. The test room no longer pushes Sora and a battle actor apart while the actor is carried by him, or while its +0x120 bit 1 is set (`Brain::pushes_sora`).
- Those four traps on Sora outside a limit scene are kept on the world (`World::place_player` / `face_player`, `player_placed`, `player_faced`). Until the tick ends, his stand-in keeps them instead of reading the host's position again, so a later read in the same script sees the move. The script brain hands them over with its other requests on Sora, and the room carries them out after the tick's captures (`boss::requests`, logged as `boss_sora_placed`).
- Unit tests with synthetic objects: a carried object does not push its holder, and another object or no attachment does, while +0x120 bit 1 stops the push. A move of Sora is kept for the host, but not of another object and not in a limit scene.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, `cargo build --locked` on `b9fee60` plus this change | PASS (1282 tests). The first full run failed one real-time test, `frame_limit::locked_frames_run_one_tick_each_and_stay_on_real_time` (58 ticks in 62.3 tick times, a crate this change does not touch, while other builds loaded the PC). `cargo test --locked --no-fail-fast` then passed everything |
| Marluxia, hb38 programs 150/145, 1-HP tour from tick 1500, 4800 ticks, opening fix only (`m1`, on `370495b`) | PASS for the opening: no runaway push, and he lands on the arena and fights (`atk_renkiri`, `atk_yokokiri`, `walk`). FAIL at Lob Scythe (tick 1001): both fall |
| The same with the Lob Scythe placement (`m2`, on `370495b`) | PASS for staying on the arena: Lob Scythe ran 5 times, each from (0, 0, 0), and neither fell. The fight did not end: from tick 1500 every hit did 0 at 1 HP |
| The same on `363802e` (`m3`) | The fight clears: Aerial Spin's hit kills him at 4295 (`mission_dead_boss` 4296, `mission_clear` 4483). FAIL after it: Sora and the dead Marluxia fall from x −1046 |
| All three fixes on `363802e` (`m4`) | PASS: Lob Scythe 3 times from (0, 0, 0), then Aerial Spin moves Sora to (−178, 0, −258). Its 80-damage hit kills Marluxia at 4481 (`mission_dead_boss` 4482, `mission_clear` 4669). In every logged state (each 60 ticks for Sora, each 300 for Marluxia) Sora is within 1050 of the centre on x and z and never below y −10. Marluxia is within 933 and on the floor at every checkpoint; no script fault |
| The same on `3acdb1a` (T416, T420) and on `b9fee60` (T417) (`m5`, `m6`, the same result) | PASS: Marluxia dies at 1738 and the mission clears at 1925. Sora stays within 946 of the centre, never below y −10; Marluxia within 725; no fault |
| Against the installed game | NOT RUN |

## Uncertainty

- FUN_1403ba970's +0x9b8 bit 12 (set by `obj_set_pos_trans`) is not applied, because what clears it is not traced. The enemy-to-enemy push of T415 does not use the pair test yet; no fight was seen to need it.
- Sora is placed without resetting his motion state (`obj_reset_pos` also stops interpolation, a step the rewrite's player does not have).
- The attach point is Sora's origin, not his bone 2 (0x4002), so while carried Marluxia stands on Sora's origin.
- The 1-HP tour keeps Sora up, so Marluxia's hits on Sora did 0 in these runs. Damage to Sora, and the fight at full HP, were not checked.

## Verdict

PASS: the fight runs on its arena and clears in the unattended 1-HP tour. That is not the same as a played fight against the installed game.

## Next

Data Marluxia and the other captures that move Sora, against the installed game when a capture is available. Xemnas and the 1-HP finishers of Lexaeus and data Xaldin stay as T404 lists them.
