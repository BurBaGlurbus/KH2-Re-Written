# T981 — Cutscenes: event sound records keep slots, stop their sounds, and read ids over 1000 (#177, #182)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T981 |
| **Gate** | G-EVENT, no gate advanced |
| **Owner** | Claude (cutscenes and sound thread, 2026-11-27) |
| **Prerequisites** | T980 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `wt/cutscenes-sound` |

Private evidence (outside the checkout):
- `%LOCALAPPDATA%\KH2FinalRewrite\research\cutsound-t980\out\d7\1402d8be0_FUN_1402d8be0.c` (the 0x2B handler);
- `...\out\d8\` (FUN_1402ce6d0 reads the i32 at +8; FUN_1401dde80 makes a kind-3 request).

Census: `%USERPROFILE%\kh2-issues-out\cutsound-t980\list-2b.txt` (`event_census --list 2b`; 7258 records). Runs: `se-al00`, `se-lk02` in the same folder (`run-amb.sh`).

## What the exe does (FUN_1402d8be0)

A 0x2B record is laid out as `@4 put (slot)`, `@6 kind`, `@8 i32 number`, `@0xc frame`. The rewrite's `field_0a` name is really +0xe.

- **Kind 0 starts a sound** in the slot. A number up to 1000 is in the bank of the last SeData (`DAT_140b65c90 * 1000 + number`). A larger number is the id less 1000. FUN_1401dde80 makes a kind-3 request (no 3D, freed when it ends) and stores its handle in `DAT_140b65230[put]`. An id of 0 or below plays nothing.
- **Any other kind stops the slot's sound:** FUN_1401de500(handle, 0xf0), a 1 s fade.
- **Census:** 7125 starts and 62 stops, in 20 events (al00 106/108/212, lk00 203/208, lk01 205, al15 202 and others). 31 starts use a number over 1000: 1010 (18 records) and 1037 (13, for example lk02 204a).

## What was wrong

- The rewrite ignored every stop. A looped event sound played on to the event's end.
- It took every number as `bank * 1000 + number`, so 1010 and 1037 asked for sounds that don't exist instead of se000's 10 (the treasure window) and 37.
- All event sounds shared one mixer key, so one could not be stopped alone.

## Changes

- `cutscene::sound_cues`: the records in frame order, with the slot, the start id (both number rules) or a stop.
- `cutscene` tick:
  - each start gets its own key and takes its slot;
  - a stop fades the slot's last sound over 1 s;
  - starts and stops are logged (`sound`, `sound_stop`);
  - the pause menu holds every started key and Skip Scene stops them.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all`, `cargo clippy -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main --locked` | PASS |
| `se-al00` (al:00:108, skipped at 340) | PASS: six starts found (bank 1708), stops at 243 (slot 1) and 326 (slot 3) each found the slot's sound |
| `se-lk02` (lk:02:204a) | PASS: number 1037 played id 37, found in se000 |
| Listening check against the installed game | NOT RUN |

## Uncertainty

- A start over a slot that still plays leaves the old sound running and keeps only the new handle, as the exe does. No installed event was checked for this case.

## Verdict

PASS at build and unattended-run level.

## Next

- The remaining #177 kinds (T980 Next).
