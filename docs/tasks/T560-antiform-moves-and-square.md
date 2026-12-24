# T560 — Antiform's moves, combos and Square action against the executable

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-10, requested by burba in the project chat ("antiform doesn't move like the original nor does it
do any of its combos, and physics and hits, its square button action doesn't move like the original use ghidra to
make it 1:1"). Gate: development of the test room's combat; no final gate is inferred. Prerequisites: T108 (Drive
forms), T259 (form probes, Antiform damage and prizes), T260 (body push, Antiform weight 25), T261 (range 41, root
motion in the air), T296. Build identity: local `main` after `b4aebcaf`, package 0.1.2, release launcher with the
`skate3` feature. Source: the selected Steam KH2FM build, validated each run; the install was only read. Ghidra
12.1.4 headless (plain `analyzeHeadless`, no MCP) on a private read-only project copy.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\anti-form-20261110\` (`notes.md`;
fresh decompiles `g\` of FUN_1403a81f0, FUN_1403a9c70, FUN_1403a9950, FUN_1403d74e0, FUN_1403d78d0, FUN_140402750,
FUN_1403bfb30, identical to the earlier dump `research\drive-magic-20261026\g\range\`; the Antiform kit dump and the
probe log before the change). Probe outputs: `%USERPROFILE%\kh2-anti-out\` (`a0` / `a2` before, `a1` / `a3` after; `summ.py` prints the table below).

## Method

1. The census of obj+0xde0 from T259 (83 sites; 8 test form 6) was re-read: all eight Antiform branches are already
   in the rewrite (damage ×1.5, HP prizes, drive drain, voices, dimmed reaction command, Revert greyed, Limit row,
   area reset). Everything else Antiform does comes from its own data, so the work was to check that the rewrite
   reads that data the way the executable does.
2. The unattended form probe `room … --magic-tour --magic-form 6 --form-moves-chain` (run, walk, jump, mashed
   ground and air combos on the Shadow, Square while running, then the same with the stick held) logged Antiform's
   kit (its PTYA set, PRTY record, motion triggers) and a `move_probe` every tick.
3. The kit was compared with the executable's routines named below, and with the move list of the published wiki
   (only as a name list: which record is which attack).

## What the executable does with Antiform

- **Movement.** The form's object entry (+0x4e = 6) names PRTY record 6: walk 2, run 16 (base Sora 8), jump 185,
  turn 15° a tick, words 10/11 = 0 (FUN_14040a480). Mode 0 (FUN_140422350) moves along the stick at that speed. No
  executable branch on form 6 changes movement, gravity or the jump.
- **The combo.** The attack command picks from PTYA set 6 (FUN_140402d20 → FUN_1404029f0 / FUN_140402c50,
  FUN_140402750) with the limits of FUN_1403d7850 / FUN_1403d7780 (stats +0x200 / +0x201, 3 each, FUN_1404016b0;
  Antiform equips no abilities). Ground: 151 (always; Scratch), 153 (the current target 240–500 away; Kick-Up), 152
  (any enemy within 240 that is not straight ahead; Dance Kick), finishers 155 (always; Wild Dance) and 154 (any
  enemy within 300 off the line; Ground Flash). Air: 181 (always; Air Giant Wheel), 182 (the target; Air Dance Kick),
  finishers 183 (always; Air Wild Dance) and 184 (any enemy off the line; Midair Doom). Each air record hops 14 up
  (clamped 14..114 / 164) at ±8 a tick toward the target (FUN_1403d78d0's hop branch).
- **Square.** FUN_1403a81f0 tries, in order, the lion dash, Glide, the Square records 0x25 / 0x0c / 0x26
  (FUN_1403a9950: inside a combo window 11 or finisher window 50, not at the limit), then — standing — the guard
  command FUN_1403a9c70, then Dodge Roll / Quick Run, then FUN_1403a9c70 again. FUN_1403a9c70 plays PTYA record
  0x0b through FUN_1403d78d0 when FUN_140402750 allows it, and FUN_140402750 tests only **the record's own ability
  word (+0x40)**, the ground/air flag and the combo gates. Sora's record 0x0b is Guard (motion 173, ability 1).
  Antiform's record 0x0b is its own motion 173 with **no ability**: Anti Glide (root 1252 forward, no gravity 2–108,
  turns 360° to the target on its first tick, commands again from 92). Its record 0x0c is motion 161 with no ability:
  Side Spin, the Square press inside a ground combo.

## What the rewrite did

- Square's guard step required the Guard ability bit (Sora's rule, `can_guard`) and always played the room's Guard
  action (locked, no root motion, no hits). Antiform has no Guard bit, so Square did nothing in Antiform, standing or
  running (probe `a0`: Run 1583 → Idle 1640 with Square pressed).
- Everything else above was already read from Antiform's own data and matched the routines: run 16 a tick from the
  first tick, turn 15° a tick, jump 185 (probe `a0`), ground 151 → 153 → finisher 155 and air 181 → 182 → finisher
  183 against the one Shadow ahead, which is what the chooser gives for one target straight ahead (152 / 154 / 184
  need an enemy off the line).

## Changes

- `player::Player::guard_record` (FUN_1403a9c70 with FUN_140402750): the guard step finds PTYA record 0x0b and gates
  it by `ptya::allowed` — the record's own ability, ground/air, combo limit — instead of the Guard bit. A kit with no
  attack table keeps Sora's old rule (the test kits).
- `start_guard_record`: Sora's Guard keeps the room's guard model (the Keyblade motion's guard volumes, the recoil);
  a kit without a guard model plays record 0x0b as a PTYA attack (`execute`, FUN_1403d78d0), which gives Anti Glide
  its root motion, its turn to the target, its lift and its hit volumes.
- `character_kit`: the guard model (`Clips::guard`) exists only when the kit has a weapon motion set, since Sora's
  guard volumes (ATKP 161/162) live in the Keyblade's motions. Antiform's wmst row is empty, so it has none.
- The Square press inside an attack passes the attack's own range 0–2 to the guard step (FUN_1403bfb30), so Anti
  Glide can follow Anti Glide from its tail (92–108).
- `magic_tour::guard`: the probe's ground Square repeats every 6 ticks over its window.
- Tests: `anti_glide_plays_the_guard_record_as_an_attack`, `the_guard_record_needs_its_own_ability_and_the_ground`;
  the synthetic kit of the player tests gains Sora's record 0x0b (ability 1).

## Checks

Probe `room … --magic-tour --magic-form 6 --form-moves` with the Shadow ahead (scratch log `a3`, after the change;
`a0` / `a1` with `--form-moves-chain`; Antiform entered by the roll on a Valor request, the same
`drive_room::start_change(…, 6)` the F3 menu's Antiform row calls):

| Item | Logged in the room | Executable / data | Result |
| --- | --- | --- | --- |
| Run | 16.0 a tick from the first tick, stops at once; turn 15° a tick | PRTY 6: run 16 (base Sora 8, T259), words 10/11 = 0 | PASS (matches the routines on the data) |
| Standing jump | peak 185.0, rise 29 ticks | PRTY 6 jump 185, gravity 0.408 | PASS |
| Ground string, mashed | 151 (step 1, 27 ticks, 1 hit) → 153 (step 2, 27–121 ticks, 1–3 hits, 150–360 moved) → finisher 155 (step 3, 91 ticks, 6–8 hits, rises to 156) | chooser: 151, then 151's alternate 153 (151 would repeat), finisher 155 at the limit 3 | PASS (four strings in `a3`, the same in `a0`) |
| Air string, mashed | 181 from the jump (no hit from 124 up), fall, 181 again (3 hits), 182 (10 hits); with Combo Master (`a0`) 181 → 182 → finisher 183 | 181 always, 182 its alternate, finisher 183 at 3 | PASS for the order; the miss from 124 up is unchecked against the game |
| Square standing / running | Anti Glide 173: back about 480 and up to 96, then forward; 1253 moved over 107 ticks, turned to the target, invulnerable over its first ticks, then the fall and landing (`a3` 1576–1700) | FUN_1403a81f0 → FUN_1403a9c70: record 0x0b, root 1252 | PASS after the change (before, `a0` / `a2`: nothing) |
| Square inside a ground combo (Side Spin, 0x0c) | not pressed by the probe | FUN_1403a9950 | NOT RUN in the room; unit-tested path |
| Square in the air | nothing | no air record among 0x0b / 0x0c / 0x25 / 0x26, no growth | PASS |
| New unit tests (two) and the existing guard test | | | PASS |
| `cargo fmt --all --check` | | | PASS |
| `cargo clippy --all-targets --locked -- -D warnings` | | | PASS |
| `cargo test --locked` | | | PASS |
| `cargo build --locked`, smoke `cargo run -p main --locked -- --frames 180` | | | PASS |
| Release launcher `cargo build -p main --bin KH2RW --features skate3 --release --locked` | | | PASS |
| Side-by-side with the installed game | | | NOT RUN (no save with Drive forms on this PC) |

The probe's ground Square now repeats every 6 ticks over its window (`magic_tour::guard`): the single press fell in
Antiform's landing frames after its air string, before they take commands. Captures: `.local\drive-fx-review\anti-t560\`
(ignored).

## Uncertainty

- Nothing here was compared side by side with the installed game (no save with Drive forms on this PC, T232). The
  movement, jump and combo strings are the executable's routines run on Antiform's installed data, not observed.
- Combos were mashed against one Shadow standing ahead; Dance Kick, Ground Flash and Midair Doom need other enemies
  off the line and did not come up. Side Spin (record 0x0c in a combo window) is covered by the shared Square-record
  path and its unit tests, not by a room run.
- The air string hovers about 120 above the grounded Shadow (the hop is clamped to at least 14 up); 182's kick hit,
  181's and 183's did not in this run. Whether their volumes reach a Shadow from that height in the original was not
  observed.
- The room's guard model (Sora's Action::Guard) is a room construct; the executable plays the guard record like any
  other PTYA record.

## Verdict

PASS for the change: Antiform's Square now plays Anti Glide as the executable's guard command does, and the room's
Antiform movement, jump and combo strings were measured and agree with the executable's routines on Antiform's
installed data. No final gate: nothing was compared side by side with the installed game, and the parts listed
under Uncertainty were not seen.

## Next

A side-by-side check of Antiform (moves, both combos, Anti Glide) once a save with Drive forms exists; a probe with
several enemies around Sora for Dance Kick, Ground Flash and Midair Doom.
