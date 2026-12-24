# T448 — Traces: Sidecar's Megalaser, B_EX400's Merge, B_EX420's deck

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-07, requested by burba through the project coordinator ("then trace
Sidecar, B_EX400, B_EX420"); follows T447. Gate: combat and HUD (P19/P20 work); no gameplay gate
moves; no code change. Build: local `main` at `e80bf68`, built in a private clone, release.
Source: the selected Steam KH2FM build 15194255, validated at each run; the install was only
read. The script listings, `object_dump` and T440's motion inventory; no Ghidra MCP.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\rc-enemies-20261107\`
(`lst/B_EX270_SIDECAR.lst`, `lst/EH_G_EX290.lst`, `lst/B_EX400.lst`, `lst/B_EX420.lst`,
`out/inventory3.txt`, runs `eh22G`, `hb33G`, `dc07G`).

## Sidecar (B_EX270_SIDECAR, objentry 2113, type 9), eh22 btl72

- Megalaser (655) is offered on record 1 by a thread of the Sidecar's script (L2550) when
  mission gauge 0's ratio reaches 1.0 (`mission_get_gauge_ratio(0)`) and its block's +44 is set
  (set at init and after each shot).
- The gauge is filled by the area's gimmick objects: EH_G_EX290's `attack` act adds 5.0
  (`mission_add_gauge`), and EH_G_EX250, EH_G_EX320, F_EH070 and F_EH080 add to it too.
- The Sidecar is type 9, the vehicle Sora rides in this fight (with P_EX100_SIDECAR). The room
  spawns the gimmicks (EH_G_EX120/250/290/320) and the dragon B_EX330 as actors (`eh22G`) but
  neither the vehicle nor its script [U]. Megalaser cannot come up until that ride runs.

## B_EX400 (objentry 2402, type 3), hb33 btl148

- Merge (682) is a REACTION shape in group 5 (radius 800), on for the whole of motion slots 16,
  18, 20 and 21. His script starts none of those slots by number: they are taken to be motions
  the engine plays on him (damage reactions) [I]. His `test_rc` act also offers 682 directly
  (`command_override` on record 1).
- `hb33G` (3,000 ticks, Sora attacking): 45 hits, reactions 10..13 played, never 16..21; no
  offer. Which reaction plays slots 16..21 was not traced [U].

## B_EX420 (objentry 2415, type 3), dc07 btl73

- His deck rows come from `command_override_top` in a thread (L1706) that runs while W4 holds.
  W4 is set by the thread his frame-effect trigger (TR16) starts at word 1430, and TR16 is
  reached from the `atk_bike*`, `atk_option_*` and `revenge_option_*` acts. The four commands
  are read from a list in his block (+80). Reversal (680), Quick Slide (681) and Merge (682) are
  in the command table next to his; which ones the list holds was not read [U].
- `dc07G` (`atk_bike`, `atk_bike_a` and `atk_option_call` forced, 3,000 ticks): no deck and no
  offer. Whether the TR16 frame effect fired was not logged [U].

## Checks

No code change; no checks run.

## Verdict

PARTIAL (traces). Each command's source is named. Sidecar needs the ride mode; B_EX400 and
B_EX420 need the motions and frame effects named above found in a run.
