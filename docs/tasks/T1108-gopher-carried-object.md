# T1108 — The Hunny Slider gopher's carried object (#198)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: minigames (P19 work) in the test room only; no gameplay gate moves. Prerequisites: T490 (Pooh's minigames),
T1090 (the gopher's knocked motion). Build identity: local `main` at `1307af81` plus this change, Rust 1.99.0
Windows MSVC, a `perf-diag` release build in a target folder outside the checkout (another thread's uncommitted
made-cutscene and player edits were in the working tree; this change touches none of their files). Source: the
selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\g198a\` .. `g198c\`: every instruction with displacement 0xd80, the callers of
FUN_140561850, FUN_140552e10); the run `%USERPROFILE%\kh2-issues-out\pass-20261202\runs\gop3` with its captures and
the crop `runs\gop3_crop.png`.

## What T1090 left

The gopher's knock and destructor destroy the object it carries (+0xd80), and its constructor clears that slot. The
code that fills the slot was not found among the gopher class's own functions.

## What the game does

A scan of every instruction with displacement 0xd80 shows one plain store of a pointer in a tiny function,
FUN_140561850 (`+0xd80 = object`). Its only caller is FUN_140552e10, the minigame's spawn list:
- when an entry's timer runs out it makes the entry's object (FUN_140552240);
- when that object is objentry 0x65f (the gopher), it also makes objentry 0x662;
- it attaches 0x662 to the gopher at bone 0x4000, its origin (FUN_1403d9fe0);
- it stores 0x662 as the gopher's carried object (FUN_140561850);
- it sets bit 0x40 of +0xd48 on both.

So every gopher comes with a 0x662 on it, which the knock destroys.

## Changes

- `pooh_room`: while the gopher stands (not held, not knocked), object 0x662 (`SLIDE_GOPHER_CARRIED`) is drawn at its
  place, as the gopher itself is drawn. Once knocked, it is no longer drawn.

## Checks

| Check | Result |
|---|---|
| `rustfmt --check` on `pooh_room.rs`; `perf-diag` release build | PASS |
| po07 with the slide tour (`minigame-po07.json`, `KH2RW_POOH_TOUR=1`), `gop3`, captures at 3100 and 3190 | PASS. At 3190, before Sora grabs the gopher (3205), it sits on a red balloon, object 0x662, ahead of Sora on the course. Before this change, only the gopher was drawn |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- The balloon is drawn at the gopher's place with no turn, as the gopher is. It is not posed through bone 0x4000's
  matrix, and it plays no motion.
- While Sora holds the gopher, neither the gopher nor its balloon is drawn (the room's existing rule).
- What the +0xd48 bit 0x40 does was not read.

## Verdict

PASS for the change: the gopher's carried object is found and drawn.

## Next task

#198's others: Pooh's turn while held, which state turns PO06_PLAYER's attack groups on, and the knocked props'
pushes.
