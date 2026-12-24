# T1195 — Stop requests take their flags from the battle file's stop table, with their timers

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-07, requested by burba through the project's coordinator (two items from the OpenKH report:
find what the 00battle.bin blocks "stop" and "0A" do on the PC exe, port what is missing, and add the PS2-decomp rule
to AGENTS.md). Gate: development of enemy and script combat; no gate moves. Prerequisites: T700 (enemy script
services). Build identity: local `main` at `8a98f3f1` plus this change, Rust 1.99.0 Windows MSVC.
Source: the selected Steam KH2FM build; the exe was read in plain headless Ghidra 12.1.4 on a read-only project copy,
and the install was only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\battle-stop-20261207\` (`notes.md`,
runner `gh.cmd`, `scripts\StrRefs.java`, decompiles `d1`..`d6`, searches in `out\`, logs `f*.log`). The block bytes
were read from an earlier private dump of 00battle.bin.

## Findings

- The battle file's load (FUN_1403f4c30) keeps the `stop` block's address (FUN_1403eed50). The block is a u32 version,
  a u32 count and 4-byte rows {u16 id, u16 flags} sorted by id; FUN_1403eed10 finds a row with bsearch.
- Each object holds up to four stop requests at +0x64c, each an id and a time, plus a flags word: every change ORs the
  table flags of the ids held (FUN_14040a9a0). Setting an id already held takes the new time; otherwise the last free
  slot is used (FUN_14040a920). Ending one frees its slot (FUN_14040a770); the dead mark frees all
  (FUN_14040a7e0 from FUN_1403d2e80 and FUN_1403d4a40). A time above 0 counts down by the frame time on each of the
  object's updates and ends the request at 0 (FUN_14040a830, from FUN_1403bfd30); 0 lasts until ended.
- Three readers: bit 0 stops the object (FUN_14040a910, FUN_1403baad0), bit 1 skips the hit reaction
  (FUN_14040a8e0, FUN_1403d2fe0), bit 2 makes it impossible to damage (FUN_14040a900, FUN_1403d3570). Nothing in the
  PC exe reads bit 3 (OpenKH's "Disable Draw").
- The rewrite kept the ids and tested the id's own bits as the flags. That was right only by chance for id 0x11; the
  summon entrance's id 2 (flags 7) and ids 4, 5 and 6 came out wrong. The scripts' time word was dropped, and traps
  6:7 (`obj_restart`, end one object's request), 6:50 (`obj_stop_start`, by objentry type mask) and 10:11
  (`obj_set_stop_timer`) had no handler.
- The three "0a" blocks (type 22) are the event scripts `re_gameover-0a`, `re_mscomp2-0a` and `re_deadboss2-0a`
  (FUN_1403f4b10(0..2)). All three already play (game over, mission clear, dead boss). Nothing to port.

## Changes

- `data::battle_tables::stop_rows` reads the block.
- New `enemy::stop`: the table (one for the whole game, as the exe keeps it) and `Requests`, the four slots with the
  set, end, clear, tick and flags routines above. `Sysobj::stop` replaces `stop_requests`.
- `invulnerable`, the hit reaction and the carried object's let-go read the table flags; `obj_is_stop` and the
  host's `stopped` read bit 0.
- `obj_stop` (6:6, now also 10:11) and `obj_rc_stop_all` keep the time; `obj_restart` (6:7) and `obj_stop_start`
  (6:50) are new; the setters skip a dead-marked object as FUN_1403b6730 does; the dead mark clears the requests;
  `Object::tick` counts the timers down before the rest of the update.
- The host gives the table to the enemy crate when it reads 00battle.bin for a fighter (`keep_stop_table`).
- AGENTS.md: the zcroker PS2 decomp is a reading aid only; for the systems the remaster's 1.02 to 1.04 patches
  changed for 60 fps, the PC exe is the source of truth.

## Checks

- `cargo check -p enemy -p data --locked`: PASS.
- `cargo clippy -p enemy --all-targets --locked -- -D warnings`: PASS. `-p data` fails in another thread's
  uncommitted `debug_names.rs` (`chunks_exact_to_as_chunks`), not this change.
- `cargo check -p main --locked`: one error, in another thread's uncommitted debug menu (`debug_menu.rs:494`,
  non-exhaustive match); none in this change's files.
- `rustfmt --check` on the changed files: PASS.
- A throwaway unit test on the installed block's 15 rows (set, timer run-out, end, unknown id, clear): PASS; removed
  before the commit, as the suite is kept to two tests.
- Full `cargo test` / `cargo build`, the smoke run and a game run: NOT RUN (short runs only; no change is seen in
  the opening).

## Uncertainty and open items

- The host still does not skip a stopped script object's update; bit 0 feeds the sounds, effects, `obj_is_stop` and
  the summon pause only. Each enemy runs in its own script world (#163, paused), so a stop request from one enemy's
  script does not reach the others.
- The summon entrance's stop (id 2: also no reaction and no damage) is still the host's pause flag, not a request.
- `obj_rc_stop_all` gives the request to every object; the exe gives it to a class-bit-6 object only while the object
  at its +0xbf8 is stopped.
- [I] A full slot table or an id missing from the table crash the exe; here nothing is kept or the flags are 0.

## Verdict

PASS at build and check level for the trace and the port; game run NOT RUN.

## Next

Skip a stopped object's update in the host once the shared object list (#163) is unpaused.
