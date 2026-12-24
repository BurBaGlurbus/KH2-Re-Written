# T1172 — The Gummi flight's music (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-04, requested by burba through the project's coordinator ("dont stop working on github issues
keep going until there's no more issues"). Gate: the Gummi flight (#142); no gate moves. Prerequisites: T1170, the
goal (T901, T1149). Build identity: local `main` at `58704ba2` plus this change, Rust 1.99.0 Windows MSVC, a release
build (another thread's uncommitted edits were in the working tree; this change touches none of their files). Source:
the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout):
- plain-Ghidra decompiles (read-only project copy): FUN_14020ff40, FUN_140212060, FUN_140211fd0, FUN_140212020,
  FUN_140212450, FUN_1405373e0, FUN_14013ac90, FUN_140151b20, FUN_140394690, FUN_1402098e0, FUN_140209710,
  FUN_140210730, FUN_140211160, FUN_140211280, FUN_1401e1630; the string table at 0x14072d470 and the floats at
  0x140623b9c, 0x140623bec, 0x140623be4 and 0x1405a9cb8;
- the runs `%USERPROFILE%\kh2-issues-out\pass-20261204\runs\gm1`, `gm9` and `gmg` (`gummi.sh`).

## What was left

The flight played its sound effects but no music. T1170 left the failure's music fade out.

## What the game does

- The flight's opening (FUN_14020ff40 state 6) starts a stream through FUN_140212060. It reads the name from a table
  of ten at 0x14072d470, by the route 0..8 (FUN_140151b20, the result block's route), held to 0..9:
  - routes 1 and 2: `vagstream/GM1_Asteroid.win32.scd`;
  - routes 3 and 4: `GM2_Highway`;
  - routes 5 and 6: `GM3_Cloud`;
  - routes 7 and 8: `GM4_Floating`;
  - route 9: `GM5_Senkan`.
  The tenth row is an empty name. The stream plays at 0x3fff, as the title's and the ending's do.
- FUN_140212020(x) fades the stream once, over x × 100 (DAT_140623be4) of the engine's units:
  - the goal (FUN_140210730 state 0): 180, so 18000;
  - the destroyed ship (FUN_140211160 state 1): 6, so 600;
  - leaving for a retry (FUN_1401e1630): 3, so 300.
- The flight's end (FUN_140211fd0) stops the stream.

## Changes

- `gummi_flight`: the route's stream is decoded in the background as the flight loads and starts once it is ready.
  The goal fades it over 18 s and the destroyed ship over 0.6 s. The fade's units are taken as milliseconds, as T076
  took them for the title. The logs are `gummi_music` and `gummi_music_fade`.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p main --locked -- -D warnings`; `rustfmt` on the touched file | PASS |
| release build | PASS |
| `gm1`: route 1-1, `KH2RW_GUMMI_DESTROY=1000` | PASS. `gummi_music` played at tick 1; the fade (0.6 s) at 1061 with the white-out |
| `gm9`: route 9-1, the same | PASS. GM5_Senkan decoded and played at tick 1; the fade at 1061 |
| `gmg`: route 1-1 to the goal | PASS. The fade (18 s) at 8817 with the goal's start |
| Heard against the installed game | NOT RUN |

## Uncertainty

- The game starts the stream after its opening (FUN_14020ff40 states 0..5: the launch sounds 0xf36ae and 0xf36b0,
  then a fade). The rewrite has no opening, so the stream starts as the flight does.
- The fade's units (milliseconds) are inferred, as in T076.
- The music volume setting is not applied to the flight; the flight does not read the settings.

## Verdict

PASS at run level; not heard against the game.

## Next

#142: the flight's opening (FUN_14020ff40); the sound 0x1e0's change; state 5's return.
