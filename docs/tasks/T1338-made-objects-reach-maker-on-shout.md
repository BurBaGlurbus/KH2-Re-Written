# T1338: Made objects reach their maker while its shouts are delivered

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | enemies and bosses 1:1 (Space Paranoids tr09: F_TR050 and the F_TR150s it makes). |
| **Owner** | enemies 1:1 thread 2026-12-15. |
| **Prerequisites** | T1336 (attach routine in the attaching script; the roster sweep recorded there). |
| **Build/source identity** | local main after T1337; installed Steam KH2FM PC exe. |

## Found

The roster sweep listed F_TR050 with the unsupported service `object_elsewhere`; it does so in its own room too (tr09,
program 59). F_TR050 makes 24 F_TR150s and calls `obj_act_shout`. The shout starts each F_TR150's `battle_start`, which
reads its maker's place (`obj_pos` on the handle it keeps). The rewrite delivers the shouts after the made objects'
tick (`World::deliver_shouts`), with the maker passed beside the list, so the made objects' lookups could not find it
and got a stand-in marked gone: the effect `battle_start` aims at its maker was aimed from a wrong place.

## Changes [Rewrite]

The engine has one object list. While the shouts reach the made objects, the host's own object now stands in
`World::held`, as it does while they tick (`tick_made`), and is put back after.

## Runs

| Run | Result |
|---|---|
| `tr09` before (1800 ticks, bosses on) | F_TR050 `unsupported: ["object_elsewhere"]`; a debug build named the missing object as F_TR050 itself (fighter id 3), looked up by F_TR150s (entry 0x603) after `obj_pos`. |
| `tr09e` after | No `object_elsewhere`; F_TR050, B_TR020 and N_TR010_BTL_L with no fault and no unsupported service. |

## Checks

- cargo build --release -p main --locked: PASS. rustfmt on the changed file: PASS. cargo clippy -p enemy --no-deps --
  -D warnings: PASS.
- Compared with the installed game: NOT RUN.

## Uncertainty

- The other paths that pass the maker beside the list (`follow_attachments`) look it up themselves; others may still
  miss it.

## Verdict

PASS at run level.

## Next

Roster failures left: those whose partners only their own rooms place (B_CA050, B_EX180), load refusals for objects
with no collision or script (B_EX200, B_EX350, B_LK130, M_EX860, the N_HB5x0_BOSS objects), and Merge (B_EX400, with
the issues thread).
