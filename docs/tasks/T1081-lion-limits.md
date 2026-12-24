# T1081 — Pride Lands limits: Simba's limit loads on the lion, no Donald or Goofy limit for him (#191, #193)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-02, requested by burba through the project's coordinator ("work through github issues").
Gate: development of the test room only; no final gameplay acceptance is inferred. Prerequisites: T721 (guest
limits; Simba's left unloaded), T461 (the lion's dash; FUN_1403e7800's rule named, not built). Build identity:
local `main` at `a88d8a96` plus this change, Rust 1.99.0 Windows MSVC, release `KH2RW.exe` built in the shared
main folder (another thread's uncommitted made-cutscene edits were in the working tree; this change touches none
of their files). Source: the selected Steam KH2FM build, validated at the run; the install was only read.

Private evidence (outside the checkout): the decompiles of FUN_1403e81a0, FUN_1403e7800 and FUN_1403d88e0 in
`research\command-deck-20261020\out\d3..d5\`, read again; the run under
`%USERPROFILE%\kh2-issues-out\pass-20261202\runs\simba191\` (log, captures, `grid.png`).

## What the executable does

- A limit file's motions are named `"%03d0"` of the participant object's objentry +7 byte (T721). The lion
  Sora's object has 20, and Simba's file holds Sora's motions under that key only.
- FUN_1403e81a0 (a Limit list row's test) and FUN_1403e7800 (the row the start, FUN_1403d8b40, looks up for a
  command) both refuse a row with Donald (2) or Goofy (3) among its participants while Sora's class kind
  (`+0xde0`) is 7, the lion. Without a row FUN_1403d8b40 does not start the limit.

## Changes

- `party_limit::load`: Sora's keys are his room object's first, then his other bodies' (the lion's 20). A file
  holding Sora's motions under any of them is kept (before, a file without the room object's key was dropped,
  so Simba's never loaded). Each participant's trigger tables take the first key the file holds.
- `LimitSource::motions(1)` (base Sora's kit) keeps to the room object's key; `worn_motions(key)` gives a worn
  body's. `FormSources::worn_limits` holds them by key, and a kit built for a worn body (the lion at the place,
  `drive_room::wear_place`) takes its key's limit motions with its other external motions.
- `second_deck::Room::lion` and `lion_refuses`: the Limit list leaves out a row with Donald or Goofy while
  Sora's body is the lion (FUN_1403e81a0), and `party_limit::start` refuses one (FUN_1403e7800).

## Checks

| Check | Result |
|---|---|
| `cargo check -p main --locked`; `cargo clippy -p main --all-targets --locked -- -D warnings` | PASS |
| `cargo build --locked --release -p main --bin KH2RW` | PASS |
| Release room run `KH2RW_GUEST_LIMIT_TOUR=1`, `area-lk05.json`, `--autoplay --sandbox`, `--frames 1500` (exit 0, 28 s) | PASS: Simba joins the row and changes in for Donald (tick 700 to 729); at 1000 his limit starts from `simba.bar`, the lion Sora plays the limit's motions (16636, then 16637), its commands X-Claw and High Fang are offered and taken, the gauge and combo counter show, 0 faults and 0 missing traps through tick 1290 |
| The Limit list without Donald's and Goofy's rows on the lion | NOT RUN in a room: the rooms' saves don't hold Donald's or Goofy's limit abilities, so those rows were already left out by the ability gate |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- Donald's and Goofy's limit files still load in the Pride Lands (their members' motions are built and some
  are left out as not matching the bird's and turtle's skeletons); the rows are now never listed or started
  there, so nothing plays them.
- The run ended at tick 1500 while the limit's follow-ups were still being offered; its end was not reached.

## Verdict

PASS at run level for Simba's limit on the lion; the lion's Donald/Goofy rule is built from the decompile and
not exercised in a room.

## Next task

#191's other items: Mulan's limit in a room with Mulan, the props of Jack Sparrow's, Tron's and Riku's limits,
Tron's `SeqFocus` and effect sequence, FUN_1403b9ac0, and ops 0x31/0x46. #193's skid dust.
