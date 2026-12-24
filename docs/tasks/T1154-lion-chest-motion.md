# T1154 — Chests: lion Sora opens a Pride Lands chest with his own motion (#164)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: the field chests in the test room only; no gate moves. Prerequisites: T334-T339 (chests), T346 (the box window),
T1021 (the big chest's carry). Build identity: local `main` at `1ddd857c` plus this change, Rust 1.99.0 Windows MSVC,
a `perf-diag` release build in a target folder outside the checkout (another thread's uncommitted edits were in the
working tree; this change touches none of their files). Source: the selected Steam KH2FM build, validated at each
run; the install was only read.

Private evidence (outside the checkout):
- a plain-Ghidra headless pass on a read-only project copy (`research\issues-pass-20261202\out\ops5` .. `ops8`):
  - FUN_1403c64a0 and FUN_1403b5c10 (which captured motion a victim plays);
  - FUN_1403db2f0, FUN_1403abdc0, FUN_1403ad270, FUN_1403ad2d0, FUN_1403ac350, FUN_1403acf00 (an object's event and
    its start fade);
- a listing of the four chest motion sets' capture entries, made with a local, uncommitted change to the `bar_list`
  example;
- a count of the chest objects placed in each area (`gimmick_census F_EX0*`);
- the runs `%USERPROFILE%\kh2-issues-out\pass-20261202\runs\lc1` .. `lc4` (`area-lk05-chest.json`: lk05, map
  program 0, `--chest-tour`). `lc4` used a local build without the `open` change; that build is deleted.

## What was left

#164's chest line: "a form's or the lion's chest motion", and "op 0x10's fade-in".

## What the game does

- A capture plays the captor's motion-set slot whose first entry names the victim's rig, `"%03d0"` of its class
  (objentry +7). Base Sora and his forms are class 1 (`0010`); lion Sora is class 20 (`0200`). The two sub-objects
  that follow take the next names (`0011`, `0012`) (FUN_1403c64a0).
- The chests' slot 252:

  | Set | Placed in | Rigs |
  |---|---|---|
  | F_EX030 (small), F_EX040 (big) | Hollow Bastion; each world has its own copy | `0010` to `0012` |
  | F_EX050 (small), F_EX060 (big) | Pride Lands only (lk00, lk03, lk05 to lk09) | `0200`, `0201` |

- So a form opens a chest with base Sora's motion. The forms' own line was not a gap.
- The lion opens a Pride Lands chest with the `0200` motion of that chest's own set.
- **Op 0x10's fade-in (not built, nothing to build):**
  - A chest's event is an object event of kind 0xb (FUN_1403db2f0 → FUN_1403abdc0).
  - The event start fade (FUN_1403acf00) is set only by the event kind's `evtp` record (byte +1 of 1 to 3).
  - Kind 0xb's record has no fade, so the Start record's fade-in of 20 is not played for a chest.

## Changes

- `boss::chest_objects` also registers F_EX050 and F_EX060, so their captures (lion Sora's) are read with the
  others. The generic chests stay first.
- `chest::open` plays the chest's own set's slot when that set was read. Otherwise it plays the generic chest's, as
  before.
- Tour aid `KH2RW_TOUR_CHEST_AT=<tick>`: the chest tour presses at that tick, for a room whose body is put on late
  (the lion goes on at about tick 175 in lk05).

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main --all-targets --locked -- -D warnings`; `rustfmt` on the touched files | PASS |
| `perf-diag` release build | PASS |
| lk05, first chest (F_EX050), lion Sora, with the change (`lc3`, press at 280) | PASS: `chest_open` `capture: true`, and the lion plays clip 29004 from frame 0 on |
| The same without the change (`lc4`) | `capture: false`: the generic chest's clip is made for base Sora's skeleton, the lion's kit leaves it out, and he only stands |
| A Hollow Bastion chest (generic set, base Sora) after the change | NOT RUN; the generic path is unchanged |
| Seen on screen | NOT RUN: the tour's fixed captures are taken before the press |
| A big Pride Lands chest (F_EX060) | NOT RUN |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- [I] The F_EX060 big chest's own event and carry follow the generic big chest's code; they were not run.
- The world freeze under the window is still open.

## Verdict

PASS for the change: lion Sora opens a Pride Lands chest with his own motion. The chest fade-in needs nothing.

## Next task

#164: the world freeze under the box window.
