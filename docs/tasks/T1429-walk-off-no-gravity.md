# T1429: No walking off a ledge in a no-gravity range; the Poster Duty leap over a ledge (#189)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1429 |
| **Gate** | P11 story progression (#189), T1426's open item |
| **Owner** | Claude for burba (story thread, worktree story-189c) |
| **Prerequisites** | T1426 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW from local main at 19c554c9 plus this change, worktree `story-189c` |

## Question

T1426: a Poster Duty leap whose lerp carries Sora past a ledge is cut into Fall in the rewrite.
What does the exe do?

## What the executable does

Traced with plain Ghidra (headless `DecompAt`, read-only project copy):

- The poster's 1:29 is FUN_14042d160 → FUN_1403c6cc0. It plays the captor's motion on Sora and
  stores the slot (+0x180). It changes neither Sora's mode nor his action.
- Every tick the ground solver FUN_1403b9090 tests the leave (walk-off) branch. It runs only when
  all of these hold:
  - the mode's flags (+0xc) have bits 0 and 1 clear;
  - obj+0x18c has none of 0x1000020;
  - obj+0x18c bit 6 is clear.
  It then leaves when the body is off the floor (+0x744 bit 0) with obj+0x18c bit 23 clear: mode
  slot +0x28, object slot +0x50, trigger 0xd.
- The no-gravity bits are the ones ANB ranges 3, 24 and 30 set (FUN_14040d810). The rewrite already
  skips the land test for them, but its walk-off check ignored them.
- `motion_triggers` on P_EX100: slot 252 (the leap) has ranges 28, 14, 50 and 23 only, and slot
  253 is empty. No no-gravity range.

So in the exe, too, a leap that carries Sora off the floor reaches the leave branch, and Sora
falls. What follows (the script's lerp still moving him, the queued FALL) was not traced.
T1426's runs avoid it by standing Sora before each poster's face.

## Change

`player::controller::tick`: walking off a ledge waits while a no-gravity range holds (the same
`frozen` test the land check uses), as FUN_1403b9090's leave branch does.

## Checks

| Check | Result |
| --- | --- |
| `rustfmt --edition 2024 --check` on the changed files | PASS |
| `cargo clippy -p area -p player --no-deps --all-targets --locked -- -D warnings` | PASS |
| `cargo test -p player --locked` (the crate's 7 kept tests, jump arc included) | PASS |
| A no-gravity move carried off a ledge, run in the game | NOT RUN |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

- obj+0x18c bit 23 and the mode-flag bits are not kept by the rewrite.
- `frozen` also holds for the rewrite's own `move_hover` (a created attack's held height). That one
  has no exe counterpart.

## Verdict

PASS for the exe's leave conditions read and the rewrite matched on the no-gravity ranges. The
Poster leap falls off a ledge in both. What happens after the fall is NOT RUN.

## Next

None for the Poster aid.
