# T383 — Boss fights page; mission gauges, OBJ_DAMAGE and signals to every fighter

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba in the project thread ("I want all organization 13 bosses working 1:1 and sephertoh and lingering will ai"). Gate: development of boss fights in the field; no final gate is inferred. Prerequisites: T317-T322, T381, T382. Build identity: branch `claude/project-thread-w5rya3` after `66ae5c9` plus this change, package 0.1.2. Source: the selected Steam KH2FM build; the install was only read. Ghidra 12.1.4 headless on a read-only project copy (plain Ghidra, no MCP).

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\sandbox-20261106\` (`traps12`, `traps4`, `d3`..`d7`); tours `hb01-seph`, `eh14-lux*`, `eh15-saix*`, `hb04-demyx` under `%USERPROFILE%\kh2-1.0-out\runs\`; mission sub-records printed by a private probe (EH14_MS103, HB32_FM_VEX, EH15_MS104, CA01_MS204).

## What the executable does

- A mission record's kind-6 sub-records (FUN_1403a31a0 case 5 -> FUN_1403fc230) make its gauges at mission +0x250 + 0x48 n: +4 the first value, +8 the maximum, +0xc the warning level, +0x13 the gauge's number. EH14 (Luxord) has two, 100 of 100 each; EH15 (Saix) one.
- `mission_set_gauge` 4:8, `mission_add_gauge` 4:9, `mission_set_gauge_ratio` 4:10 reach FUN_1403fa310: the value is held within 0 and the maximum; running out raises signal 0x88, filling raises 0x89. `mission_get_gauge_ratio` 4:12 is value / maximum (FUN_1403fb690).
- FUN_1403aabe0 posts a signal to the mission (FUN_1403f4980) and to every object on the list (FUN_1403b4270, vt+0x60), not only to the mission.
- `trap_damage_damage` 2:46 is the damage record's +0x28; `trap_damage_is_cure` 2:72 is attack type 5 or 6; `trap_sysobj_is_player` 1:309 is +0x6c8 bit 7.
- Luxord's mission (`ms_luxde`) takes Sora's and Luxord's hits through its OBJ_DAMAGE (trigger 6) and moves their gauges by 100 x damage / 4000 and / 3000; his own script drops its kill veto on 0x88 ("SIGNAL_GAUGEMIN").

## Changes

- `enemy::world::Teamwork`: the gauges and the signals their ends raise, shared by every script; traps 4:8, 4:9, 4:10, 4:12 in `traps::mission` (they were forwarded requests returning nothing). Traps 2:46, 2:72, 1:309 added. `Env::mission_gauge_ratio` is gone.
- `boss::Mission` reads the kind-6 gauges; the room posts gauge signals, passes each tick's hits on Sora (amount and type) and on fighters to the mission's OBJ_DAMAGE, and sends every mission signal to every fighter's UNIT_SIGNAL after the mission.
- `Sysobj` keeps the record's amount and a hit count; `peek_word`/`poke_word` read the move request at +0x10..+0x1c (Saix's claymores read Sora's).
- Area enemies place Sephiroth unless the room is the `--sephiroth` program.
- Debug menu: Warp / Boss fights lists Organization XIII, their data versions, the Absent Silhouettes, Lingering Will and Sephiroth; a row warps to the area with the battle (and map) program that places the boss (`crate::sandbox::BOSSES`).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` (1272 passed) | PASS |
| Unit test `a_gauge_holds_within_its_range_and_signals_its_ends` (generated data) | PASS |
| Sephiroth in hb01 with programs 75 from the area path (`hb01-seph`) | PASS: placed, sheet 140, 7 acts, captures and presentations, hits both ways |
| Luxord (`eh14-lux4`) | PASS for the path: both gauges fall with hits (Sora's 100 to 99.7, Luxord's to 97.8 in 2400 ticks); 14 acts against 5 before, card soldiers come. The gauge was not run to empty |
| Saix (`eh15-saix2`, 1-HP tour) | PASS: gauge signals 136 and 137 now reach the fight, clear at tick 3038, no fault (the claymore's fault at word 481 fixed) |
| Demyx (`hb04-demyx`, 1-HP tour) | PASS: still clears |
| The six fights that did not end in T322's sweep, 1-HP tour, 4800 ticks (`s-*`) | Lingering Will now clears (dead boss 3470, clear 3657). Axel (no hits either way), Xemnas in the skyscraper (hits do no damage), Lexaeus and data Xaldin (held at 1 HP; a finisher must land), Marluxia (still after his capture) do not end: FAIL for those five |
| The debug menu's new page on screen | NOT RUN (no input on the owner's desktop) |
| Against the installed game | NOT RUN |

## Uncertainty

- A gauge's signal flag and number (+0x18 bit 2, +0x1c) are taken as set for every recorded gauge; the gauges' HUD and warnings are not drawn.
- 4:9's slow-frame scaling for a few named missions is not carried over.
- The mission gets hits once per tick after its signals; the executable's exact hand-off point was not traced.
- Signals reach fighters' main objects, not the objects they made.
- The rest of the page's rows were not re-run after this change; Demyx and Saix were, and still clear.

## Verdict

PARTIAL: the page and the traced pieces work; not every fight is verified to its end.

## Next

Sweep every row of the page; performance and effects.
