# T1152 — Party limits: weapon slot 1's frame trigger 1 starts its elements; Mushu's effects in Mulan's limit (#191)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: the party limits in the test room only; no gate moves. Prerequisites: T1135 (Mulan's second weapon object, Mushu),
T1151 (weapon slot 1's frame triggers kept per clip). Build identity: local `main` at `9615b358` plus this change, Rust
1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside the checkout (another thread's uncommitted
edits were in the working tree; this change touches none of their files). Source: the selected Steam KH2FM build,
validated at each run; the install was only read.

Private evidence (outside the checkout):
- the plain-Ghidra pass of T1151 (`research\issues-pass-20261202\out\mf1` .. `mf6`): FUN_14040dd70's case 1;
- a listing of Mulan's limit container's elements, made in that pass;
- the runs `%USERPROFILE%\kh2-issues-out\pass-20261202\runs\mx1` .. `mx4` (`limits-area-mu.json`,
  `KH2RW_GUEST_LIMIT_TOUR=1 KH2RW_TOUR_SORA_HP=999`). `mx3` was a debug build that printed Mushu's vertex bounds and
  bone 39 each frame; that print is not in the change.

## What was left

T1151: "Mushu's frame triggers 1 (his effects) are not started."

## What the game does

- An object's frame trigger 1 starts an element of its controller's container, bound to that object (FUN_14040dd70
  case 1, FUN_1402c6b30).
- Mushu's clips in Mulan's limit file have these triggers:

  | Clip | Frames | Elements |
  |---|---|---|
  | A941 | 122 to 152 | 9 to 16 |
  | A942 | 12 | 0 |
  | A943 | 60 | 5 |

- In the limit's container:
  - elements 9 to 16 are effect 0 on bone 39, Mushu's bone;
  - elements 0 and 5 are on 0x4000, the bound object's root.

## Changes

`party_limit`:
- Each tick of a limit, weapon slot 1's object is registered as a battle actor, keyed per member. The registration
  holds:
  - its place, which is the member's place, because the slot is carried on the owner's object matrix (0x4002);
  - its bones at the clip's frame;
  - its motion key, which counts the clips it has started.
- A frame trigger 1 that the clip has passed starts that element of the limit's container, bound to the object.
- The object is removed when the limit ends.
- The log gains `party_limit_second_effect`.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched file | PASS |
| `perf-diag` release build | PASS |
| Mulan's limit in mu00 (`mx4`, 1,750 frames) | PASS. The limit starts at 1001. <br>• Elements 9 to 16 start from 1124 to 1154 on bone 39, two to four metres above Mulan. <br>• Element 0 starts at 1213, 1249, 1285, 1321 and 1357, with the repeated line. <br>• Element 5 starts at 1440 and ends when its clip ends (1521). |
| Bone 39 against Mushu's drawn vertices (`mx3`, debug print) | PASS. At every sampled frame, the bone lies inside the bounds of the vertices drawn for Mushu |
| Seen on screen (`mx2` captures at 1118 to 1158) | NOT RUN. The limit camera's collision puts it inside the bamboo, so neither Mulan nor Mushu is in view |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- [I] The controller's container is taken to be the limit's.
- [I] Only a slot carried on the owner's object matrix is placed. A slot held in a hand bone starts nothing here.
- The object's body-centre codes (0x4001, 0x4009) read as its root, because no centres are registered.
- Mulan's limit camera looking into the bamboo in mu00 was not looked into.

## Verdict

PASS for the change: Mushu's frame-trigger elements start on him during Mulan's limit.

## Next task

#191: the limit camera's collision in mu00, and the room's test enemy, which isn't pushed.
