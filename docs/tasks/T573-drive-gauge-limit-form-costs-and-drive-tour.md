# T573 — The Drive gauge from empty, Limit Form's limit costs, Strike Raid's Keyblade, and a Drive tour

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-11, requested by burba in the project thread (Drive forms 1:1), briefed by the coordinator.
Gate: development of the test room's Drive forms; no final gate is inferred. Prerequisites: T108, T113, T210, T259,
T260, T261, T296, T560. Build identity: local `main` at `f58a4f5b` plus this change, package 0.1.2, release launcher
with the `skate3` feature. Source: the selected Steam KH2FM build, validated each run; the install was only read.
Plain Ghidra 12.1.4 headless (`analyzeHeadless`, read-only project copy `ghidra-kh2-dm1`); the Ghidra MCP was not
used.

The shared checkout held other threads' uncommitted edits (some in the same files, and one that did not compile), so
this change was built and run from a private export of `HEAD` with only this change's hunks applied; the commit
takes only those hunks.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\drive-1to1-20261111\` (`g\` holds
the decompiles and disassembly named below; `logs\`). Runs, logs and captures: `%USERPROFILE%\kh2-drive-out\`
(`run.sh`, `tools\summ.py`). Selected screenshots: `.local\drive-fx-review\t573\` (ignored).

## What the executable does

### Filling the gauge

- FUN_1403a8800 (Sora's hit callback): DriveDrain (ATKP +0x29) counts only when the target has the ENEMY class bit
  (+0x6c8 bit 4). In Drive mode it goes to FUN_1403a9cf0, ×0.75 (SSTM +0x60) only when the target is a ZAKO (bit 11);
  a boss gives it in full. In a form it drains DriveDrain × 15 form time, ×0.2 on a ZAKO.
- FUN_1403a9cf0: in Drive mode the gain is ×2 × Drive Boost while MP charges, then × FUN_1403a3990 and truncated
  to whole points (CVTTSS2SI): a DriveDrain-1 hit on an ordinary enemy gives nothing, a 2 gives 1.
- FUN_1403a3990 is the running mission's +0x6a8 (1.0 without a mission). FUN_1403a31a0 (the mission's sub-records)
  writes it from record kind 11; kind 12 adds Drive points at the mission's load while the gauge is in Drive mode
  (FUN_1403c0ad0); kind 10 writes +0x6a4, which FUN_1403a39b0 hands party limits as their MP cost in place of the
  command's own when not 0. The same rate decides the party rule (FUN_140400740: above 1 no member is needed).
- The battle state DAT_142a11404 (FUN_1403ab6f0) is one value for the whole game: any enemy-class object of the enemy
  list that is a boss, or team 2 within 1200 (or one of ids 0x417..0x423), with 45 / 120-frame hysteresis. The form
  drain (×0.5 out of battle), the Antiform roll and the Antiform Revert lock all read it.

### Limit Form

- FUN_1403e8300: a limit record whose +2 is 0xc8..0xcc is Limit Form's.
- FUN_1403d88e0 (the Limit rows' colour): for Limit Form's limits it reads only the running limit (DAT_142a24cc0)
  and the form's time (stat +0x1b4): greyed when a limit runs or the time is 0. MP is read only for party limits
  (cost FUN_1403a39b0, orange when short, greyed while MP charges).
- FUN_1403d8b40 (a limit's start): for a Limit Form limit `MOVZX ECX, [RBP+0x1c]; NEG ECX; CVTDQ2PS XMM1` then
  `CALL FUN_1403a9cf0`: the command's cost comes off the form's time × 12 (SSTM +0x70). A party limit spends all MP
  through FUN_1403d3cf0.
- In a form, each hit Sora lands drains DriveDrain × 15 form time, ×0.2 only on a ZAKO (FUN_1403a8800): against a
  boss Limit Form's time empties after about two limits (seen on Dark Thorn).
- Strike Raid: `limitform` starts motion 235 on the thrown Keyblade (`motion_start(kb, 235, 0)`, T296's audit) once
  it lets it go.
- The held reaction command after a finisher: FUN_1404081c0 offers +0xdd8 again at 0xc9 (mode 8) whatever ran;
  FUN_140408bd0 clears +0xdd8 only for another source; FUN_1403a81c0 clears it from player-state callbacks (the KO
  handlers FUN_140404d60 / FUN_1404051e0, FUN_140403300, FUN_140403b00). The limit's ends (FUN_1403d8f40,
  FUN_1403d83e0) do not touch it. So "Finish" staying in the slot after a limit until Sora's next request is the
  executable's behaviour; it was left as it is.
- The afterimage task (FUN_14015f030) has one creator, FUN_140154f50, made once at start (FUN_140150770); the change
  is its only user found (as T113 built it).

## What the rewrite did

- Every hit on a battle enemy gained Drive as on a ZAKO (×0.75), bosses included; non-enemy objects counted too.
- The Drive system's battle state looked only at the test room's own Shadow: next to real area enemies a form
  drained at the field's half rate, Antiform could not be rolled, and Antiform's Revert was not locked.
- Missions' Drive rate, Drive grant and limit cost records were not read.
- Limit Form's limits were greyed and paid by MP like a party limit; the form's time was untouched.
- Strike Raid's Keyblade had no clip for motion 235, so the start failed silently and the blade kept the hand's pose.

## Changes

- `enemy_battle_hits`: the hit's Drive gain gates on the victim's ENEMY bit and passes its ZAKO bit
  (`Brain::class_flags`, `ScriptBrain::class_flags`; the hand-written brains are ENEMY | ZAKO).
- `test_room::battle_target`: FUN_1403ab6f0's target, shared by the music and `drive_room::tick` (which now takes it,
  or a forced battle style).
- `player::drive::Gauge::rate` (FUN_1403a3990): every Drive-mode gain is multiplied by it; `drive_room::tick` sets it
  from the mission each frame and hands it to the party rule. `boss::Mission` reads records 10, 11 and 12; kind 12 is
  added as the mission loads; `boss::limit_cost` gives party limits the mission's cost.
- `player::limit_form::form_colour` / `form_time_cost`; `DriveRt::limit_rows(form_time)`; `limit_tick` and the
  shortcut menu use them; `party_limit::start` takes a Limit Form limit's cost from the form time.
- `character_kit::ThrownMotion`: a Limit Form kit keeps motion 235 of its Keyblade set; the scene's Keyblade object
  gets a clip for it; `test_room::keyblade_pose` poses the flying Keyblade from it.
- `drive_tour` (`KH2RW_TOUR_DRIVE=<forms>` on the area run): the forms reached the way a pad reaches them, see below.
- `drive_room::tick`: the automatic revert at time 0 waits while a limit runs (a limit holds Sora: player +0x124 bit
  16 from its start until FUN_1403d83e0 clears it), so a limit that empties the time plays out first.
- `party_limit::start`: a Limit Form limit taken in a damage motion's command window starts from Idle, so only a hit
  taken during the limit ends it. [I: the start's first motion replaces the current one.]
- The old unattended schedule (refill and Limit Form at 7480) no longer runs in the Drive tour.
- Tests: `a_missions_drive_rate_scales_hits_and_truncates`, `limit_form_rows_follow_the_form_time_not_mp`.

## The Drive tour

`room … <config> --enemy-combat-tour <dir>` with `KH2RW_AREA_ENEMIES=1` and `KH2RW_TOUR_DRIVE=<forms>` (`test_room::drive_tour`). Sora fights with the area run's Attack presses. When the asked form's Drive row is selectable by the room's own rule (`DriveRt::menu`, FUN_140401d60) and Sora can take a command, the tour moves the deck's cursor to Drive, opens the forms list and decides on the form, every 8 ticks a press, as a pad would; after the change it brings the cursor back to Attack and fights for 900 ticks (Limit Form: each limit from the Magic slot's Limit list, their follow-ups by the autoplay's Triangle; a later Limit Form in the list goes on from the next limit), then decides on the deck's Revert row.

Antiform is asked for as a Valor request with Light & Darkness once the battle state is on, and cannot revert in battle. `KH2RW_TOUR_DRIVE_FILL=1` refills the first form's gauge too [tour setup, logged as `drive_tour_refill`]; later forms always start from a refill. Before each limit Sora is set to half HP [tour setup] so the drain shows. The old unattended schedule (refill and Limit Form at tick 7480) stays out of these runs.

### The gauge from empty (no refill)

| Run | Room | Result |
| --- | --- | --- |
| `v2` (first build) | hb08, the area's Heartless, party fighting | 0 → 85 points from Sora's 108 hits; no Drive orbs dropped; the area's enemies ran out. Ordinary enemies give DriveDrain × 0.75 truncated per hit, often 0 or 1 |
| `b1` (first build) | bb05 Dark Thorn (`--boss-fight`), party fighting | 0 → 2 bars by tick 7349 when the boss fell (that build still took the boss as ZAKO) |
| `f1` | bb05 Dark Thorn, party not fighting | 0 → 2 bars 7 by tick 7440 from Sora's 69 hits; Dark Thorn is class 0x412 (ENEMY, BOSS), its Shadows 0x812 (ZAKO). The old schedule's refill at 7480 then spoiled the rest (now excluded) |
| `s1` | mu08 Storm Rider | 3 hits: the boss flies out of reach. Not useful |

So the gauge fills from 0 through play by the executable's rules, and one fight did not reach Valor's 3 bars in
these rooms: Drive opened from 0 alone was NOT seen. Opening Drive from the deck with the gauge full enough was seen
for every form below (after the tour's refill).

### Each form from the command deck (`KH2RW_TOUR_DRIVE_FILL=1`, hb08, party fighting)

| Run | Form | Deck → in form | Fight | Out | Screenshots (in `.local\drive-fx-review\t573\`) |
| --- | --- | --- | --- | --- | --- |
| `m14` | Valor | Drive → Valor, 9 → 6 bars, in form at 200 (change 159 ticks with the kit's first load) | ATKP 177/178/201/202/227/228 on the area's Heartless; Goofy absorbed, Magic greyed | deck Revert at 1128 | `valor-arrival`, `valor-air-attack`, `valor-revert` |
| `m14` | Master | 9 → 5, change 45 ticks | ATKP 1059–1063, 1076/1077, 1366; both members absorbed | deck Revert | `master-arrival`, `master-swing` |
| `m25` | Wisdom | 9 → 6 | "Shoot", ATKP 859 shots ×14; Donald absorbed | deck Revert | `wisdom-arrival`, `wisdom-shoot` |
| `m25` | Final | 9 → 4 | ATKP 1277/1278, 1391–1413 ground and air | deck Revert | `final-air`, `final-swing`, `final-revert` |
| `l3b` | Limit | 9 → 5; members stay | Sonic Rave from the Limit list: 5 Raves + Finish, ATKP 1878 ×13, HP 10 → 20 by the drain, cost 60 → 720 form time; Last Arcanum: Bash ×5 + The End, ATKP 1883–1893, played to its end at 1371; the form reverted after it (time 0) | time | `limit-change-afterimage`, `limit-sonic-rave`, `limit-sonic-rave-2`, `limit-after-sonic-rave`, `limit-last-arcanum` |
| `a6b` | Antiform | Valor request in battle with Light & Darkness → Antiform, 9 → 0, 6 bars (3600) | ATKP 456–480, 531–556 (its own set); HP 20 → 14 | Revert greyed in battle (1059), then the deck's Revert once the area's battle ended (2816) | `anti-change`, `anti-attack-revert-greyed`, `anti-attack-2`, `anti-reverted` |

### Limit Form's other limits against a living target (bb05 Dark Thorn, `3,3`, party not fighting)

| Run | Limit | Result | Screenshots |
| --- | --- | --- | --- |
| `l33d` | Sonic Rave, Last Arcanum | Both played to their ends on the boss and its Shadows (ATKP 1878/1879; 1893–1895); the boss's full DriveDrain × 15 emptied the form after two limits | `limit-last-arcanum-boss` |
| `lsr3` (`KH2RW_TOUR_LIMIT_FROM=2`) | Strike Raid | 533–921: the Keyblade leaves the hand, flies at range in its rings and hits the boss (ATKP 1857–1861), "Judgment" is offered; an enemy hit then ended the limit (`party_limit_interrupted`) | `limit-strike-raid-throw`, `limit-strike-raid-throw-2`, `limit-strike-raid-judgment` |
| `lsr3` | Infinity | 1657–1864: shots and the Shoot follow-up; an enemy hit ended it. In hb08 (`l33`) it ran to its end with the comets | `limit-infinity-boss`, `limit-infinity`, `limit-infinity-start` |
| `lsr` (before the Hurt fix) | Strike Raid | Ended the tick after it started: the command was taken in a damage motion's window and the old Hurt counted as a hit. Fixed above | |

Hits that end a limit and Limit Form's HP drain are now both seen in runs. Motion 235 on the thrown Keyblade is
built but not confirmed in a capture or the log (a still does not show the blade's own motion).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` (private export of `HEAD` with only this change) | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` (same tree) | PASS |
| `cargo test --locked --no-fail-fast` (same tree, on `HEAD` `f58a4f5b`) | PASS, 1631. An earlier run on a loaded machine failed only `visual::frame_limit::tests::locked_frames_run_one_tick_each_and_stay_on_real_time` (wall clock, 58 ticks in 60.4), a crate this change does not touch |
| Smoke `cargo run -p main --locked -- --frames 180` (same tree) | PASS |
| `cargo build --release --locked -p main --bin KH2RW --features skate3` (same tree) | PASS |
| Drive tour runs listed above | PASS for what each row says; no faults, no missing traps in any limit |
| The gauge from 0 to an opened form through play alone | NOT RUN to the end: one fight gave at most 2.07 bars (Valor needs 3) |
| Side-by-side with the installed game | NOT RUN: no save with Drive forms on this PC |

## Uncertainty

- Nothing here was compared with the installed game; the screenshots were looked at, not compared.
- One fight did not fill 3 bars from 0 in the rooms tried (hb08's group 0.85 bar, Dark Thorn 2.07 bars). Whether a
  real first visit fills faster (Drive orbs from other enemies, MP Charge's ×2, Drive Boost) was not measured.
- The form time also drains 1 a frame while a limit runs in the room; whether FUN_1403a92c0 runs during a limit was
  not traced.
- `limitform` ends a limit with no target (trap 1:140): in hb08 after the area's enemies were gone, Strike Raid and
  Last Arcanum ended after 27 ticks. Whether the game lets a limit start then was not traced.
- The Limit row's "a party member that is not ready greys it" branch of FUN_1403d88e0 (command 0x2c3,
  FUN_1403c3950) is not ported.
- The held "Finish" after a limit is left as the executable keeps it (above); one player-state callback that clears
  it (the slot that the 8-byte thunks at 0x140404280 and others fill) was not identified.
- Thrown Keyblade: the motion's 15 frames loop from its return frame while the blade flies [I].

## Verdict

PARTIAL. The gauge's fill rules, the battle state, the mission records, Limit Form's limit costs and colours, the
revert during a limit and Strike Raid's Keyblade motion now follow the executable, and every form was entered from
the command deck, fought real enemies and left in an unattended run, with screenshots. Opening a form from an empty
gauge by play alone was not reached, and nothing was compared with the installed game.

## Next

A fill run that chains areas (the area run's exits) or a longer battle to reach 3 bars from 0; the Limit row's
party-member branch of FUN_1403d88e0; a side-by-side once a save with Drive forms exists.
