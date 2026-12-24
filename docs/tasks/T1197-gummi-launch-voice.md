# T1197 — The Gummi flight's launch plays a party voice line (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-07, requested by burba through the project's coordinator ("work on issues"). Gate: the Gummi
flight (#142); no gate moves. Prerequisites: T1173 (the opening). Build identity: local `main` at `a8077319` plus this
change, Rust 1.99.0 Windows MSVC, a release build (other threads' uncommitted edits were in the working tree; this
change touches none of their files). Source: the selected Steam KH2FM build, validated at each run; the install was
only read.

Private evidence (outside the checkout):
- plain-Ghidra decompiles (read-only project copy, `research\issues-20261207\out\v1` .. `v4`): FUN_14020ff40,
  FUN_140217c60, FUN_140212380, FUN_140212420, FUN_14007c540, FUN_1401e6ba0, FUN_1401fd150, the disassembly of
  FUN_140212380 and the strings at 0x1405b5818 / 0x1405b5840;
- the runs `%USERPROFILE%\kh2-issues-out\pass-20261207\runs\vo1` and `vo2` (`gummi.sh`, route 1-1).

## What was left

T1173 built the opening but not its party voice line ("the party voice line (the voice bank FUN_140212380 loads)").

## What the game does

- FUN_140212380 loads the flight's voice bank: `voice/us/gumibattle/gumi.win32.scd`, or the `jp` folder when
  FUN_1401501d0 gives 0 or 7.
- The opening's state 2 calls FUN_140217c60 both at the launch and when Decide skips it.
- FUN_140217c60 takes the ship's place (FUN_1401e6ba0 on the battle object), steps the shared generator
  (DAT_140783ca0 ×0x10dcd) once and divides it by 0x2aaaaaab. Picks 0..5 play lines 0, 1, 7, 8, 13 and 14 of the bank
  (FUN_140212420 → FUN_1401de230(bank, line, place, 0x708)).

## Changes

- `gummi::goal::party_voice`: FUN_140217c60's pick.
- `gummi_flight`:
  - the voice bank is read with the flight's banks and kept apart from them. It registers under its own number (5141).
  - the Launch and Skipped steps draw the pick from the generator the approach camera uses, and the line plays after
    the tick. The log is `gummi_voice`.
  - tour aid `KH2RW_GUMMI_SKIP=<tick>` presses Decide in the opening then.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p gummi -p main --no-deps --locked -- -D warnings`; `rustfmt --check` on the touched files | PASS (without `--no-deps`, another thread's uncommitted `creator` edits fail clippy) |
| release build | PASS |
| `vo1`: route 1-1 to tick 260 | PASS. Bank 5141 loaded; `Launch` at 243 and `gummi_voice` line 8, found and played, at 243 |
| `vo2`: the same with `KH2RW_GUMMI_SKIP=150` | PASS. `Skipped` at 150 with line 8 played, `FadeOut` 151, `Play` 191 |
| Heard against the installed game | NOT RUN |

## Uncertainty

- [I] The game places the line at the ship. The flight's other sounds play with no place here, and so does this one.
- [I] FUN_1401de230's last argument (0x708) is not read. The flight's 25-voice limit is not applied to the line.
- The generator's first value is the rewrite's 1, so a fresh flight picks line 8 every time. The game's value at that
  moment depends on everything that drew before it.

## Verdict

PASS at run level for the voice line at the launch and at the skip; listening NOT RUN.

## Next

#142: the text box the mission window opens (message 0x184b, which toggles the treasure list DAT_14072c7c0).
