# T1440: Final Xemnas, Riku's side: the mode-12 deck, Attack and Dark Aura taken (#190)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #190 (boss reaction commands traced but never taken in a fight). |
| **Owner** | #190 thread 2026-12-19, through the project's coordinator. |
| **Prerequisites** | T1400 (Riku's side traced, blocked), T444 / T1060 (the laser crowd, Riku's Reflect 651). |
| **Build/source identity** | local main at 245af239 (worktree `wt/xemnas-riku-deck`); the installed Steam KH2FM PC packages, selected source validated at each run. The install was only read. |

## Question

T1400 left Riku's side BLOCKED: the room built no sheet-mode-12 deck, `obj_set_special_command` was a stub, and the
script's Riku was a stand-in the script could not drive. Can the room offer the deck and carry Attack (652) and Dark
Aura (653) through to Riku and Sora?

## What the exe and the script say (decompiled privately)

- `obj_set_special_command(W688, 12)` (10:6, FUN_140536540 -> FUN_1403db140(obj, 12)) names XEMNAS, not Riku as
  T1400 read it: W688+0 is copied from the caller's own object (L922 -> L1039). FUN_1403db140 takes that object's
  archive `comd` art (types 0x18 / 0x19), builds the deck (FUN_1403b2a90, FUN_140408b90) and sets +0x124 bit 11;
  10:7 (FUN_1403db100) ends it while that bit is set.
- FUN_1404060e0 case 0xc: target = that object, rows from the exe table 0x1405cc4d8 (read from the installed exe):
  Jump 454 on selector 1, Dark Aura 653 on 3, Attack 652 on 4, each through FUN_1403b19b0. FUN_1403b1590: row 0x1c6
  sets the deck's jump flag; the others go to FUN_1403b21d0, which runs a row whose mode (FUN_140401d60) is below 4
  and plays sound 5 for modes 5 / 6.
- A taken row runs FUN_1403d6fc0 -> FUN_1403a8b10's default branch -> FUN_1403b5fa0(target): trigger 11 on Xemnas's
  script. TR11 sends 652 / 653 to L9348, which sets Riku's controller (hook 1670, W448+228) to state 2 with motion
  197 / 198 when L9370 passes (Riku on the ground and cancelable or in motion 0..2, or in motion 3 / 4).
- Hook 1670 state 0 walks Riku by `player_get_movement` (1:113); `obj_motion_hook(Riku, 251)` (L1484) switches him to
  a hook table of his own set. Riku's set, P_EH000_LAST, is a player type: four variants per motion (slot = id * 4 +
  variant), so motion 197 and hook 251 name ids (hook 251 is set slot 1004; its own entries are 788 and 792).

## Changes

- `object_deck.rs` (new): the mode-12 deck: rows, Xemnas's `comd` art on the command menu, the row taken sent through
  the reaction command's `rc::mode` gate and `carry_out` to the deck's object (TR11). `enemy_script.rs` reports 10:6 /
  10:7; `boss.rs` sets and keeps the deck; `room_simulate.rs`, `room_hud.rs`, `reaction_command.rs` show and take it.
- The partner's stand-in, while a script's thread is hooked on it, is led by the script and the drawn member follows
  it (`boss.rs::lead_partner`, through the member's `Scripted` hold as a party limit does); a hooked object keeps its
  move request for its own physics (`object.rs`, FUN_1403d7280 steps the hook inside the object's update).
- The stand-in wears the member's own set keyed by motion id (`enemy_battle::load_member_part`, the first present
  variant in the battle order of `data::motion::motion_set_index`), so 197 / 198 and hook 251 resolve.
- `obj_motion_hook` checks the named object's own set, not the host's (`env.rs`, `state.rs`, `enemy_script.rs`).
- Boss scripts read the stick (`player_get_movement`) as the summons do (`enemy_battle.rs`).
- Sora and the member a script holds no longer body-push each other ([I]: the attachment moves them; in the room the
  push walked the pair 26.7 units a tick for 570 ticks).
- Tour aids: `KH2RW_TOUR_DECK_PICK=<command>[:<every>]` presses the deck's row; with it, the stick walks the held
  stand-in toward the script's object.

## Runs

Area-enemies combat tour, private eh20 config (programs 0 / 74), `KH2RW_TOUR_ACT_ACTOR=1 KH2RW_TOUR_ACT_SWEEP=400
KH2RW_TOUR_ACTS=atk_dark KH2RW_TOUR_SORA_HP=999`. Logs and captures in the private rc190 run folder.

| Run | Aids | What happened |
|---|---|---|
| rk1 | `DECK_PICK=652` | deck set at 998, Xemnas's art worn, 652 taken every 20 ticks and TR11 reached; Riku and Sora pushed each other 26.7/tick to x 17000, then fell with no floor |
| rk2 | same, push fix, stick | the pair stays put; after "riku detach" Riku drops from y 0 to a floor at y -1000 and walks; 652 starts nothing |
| rk5 / rk6 | `KH2RW_PARTY=P_EH000_LAST` | the stand-in's set holds slots 0..782 and hook slot 1004: 197 and hook 251 named ids, so nothing played |
| rk7 | id-keyed set, `DECK_PICK=652` | Riku plays 197 from tick 1002 and Sora's hold follows into capture 265 (784 ticks of 265) |
| rk8 | `DECK_PICK=652:400` | 197 at 1202 and 1602, 265 follows; after each, Riku stays in motion 4 and stops walking |
| rk9 | `DECK_PICK=653:400` | Dark Aura: 198 at 1202 and 1602, Sora in 266 (180 ticks) |

## Checks

- `cargo fmt --all --check`: my files clean; `source/main/src/test_room/summon.rs:1329` is reported from the base
  (not touched here).
- `cargo clippy --all-targets --locked -- -D warnings`: FAIL in code this task does not touch, the same on local main
  (`source/data/src/worlds.rs:308` and `:342`, `source/main/src/test_room/boss.rs:59`,
  `source/main/src/test_room/reaction_command.rs:570`, `source/main/src/world_map/made.rs:222`); with `-p enemy -p
  main --no-deps` nothing else is reported, so the changed lines add no lint.
- `cargo build --release --locked -p main`: PASS (the tour binary).
- Tests: no existing test covers the enemy host, the deck or member sets, and the project keeps the suite small, so
  none was added or run; the tours above are the evidence. NOT RUN.
- Compared with the installed game running: NOT RUN.

## Uncertainty

- After 197 / 198 the script pushes motion 4 (Riku's fall). In the room Riku stays on the ground, so the fall never
  lands and he loops it: state 0 then refuses the stick (L1937), so he stops walking. The exe's way out (a lift from
  the attack's root motion, or a ground mode change) is not traced.
- After "riku detach" Riku drops from y 0 near Xemnas to a floor at y -1000 and the rest happens there; whether the
  room's floor there is really that low, or the drop is the room's, is not checked.
- Rescue (654: Sora in state 657 inside Xemnas's group-7 shape) was not reached: Riku never got near Xemnas.
- The drawn Riku plays only the motions its member kind loaded: 197 / 198 come from a hook table the member loader
  does not read, so he stands in his idle while the stand-in attacks.
- Without story flags the place's party gives P_EH000, whose set lacks hook 251; the runs set
  `KH2RW_PARTY=P_EH000_LAST`. Which `memt` row gives P_EH000_LAST in the real fight is not checked.
- The variant order for the stand-in is the battle stance with the weapon out [I].

The task index (`docs/tasks/README.md`) is left alone: another thread has uncommitted edits to it in the shared
checkout.

## Verdict

PASS for the deck offered and taken, and Attack / Dark Aura reaching Riku (197 / 198) and Sora's hold (265 / 266) in
the room's tours. BLOCKED for Rescue and for Riku walking again after a swing. #190 stays open.

## Next

Trace what ends Riku's queued fall after 197 / 198 in the exe; load the hook table's motions into the drawn member;
check the eh20 floor under the dark phase and which `memt` row gives P_EH000_LAST; then walk Riku to Xemnas and take
Rescue.
