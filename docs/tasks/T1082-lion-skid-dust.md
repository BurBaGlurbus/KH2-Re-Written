# T1082 — The lion's skid dust (#193)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-02, requested by burba through the project's coordinator ("work through github issues").
Gate: development of the test room only; no final gameplay acceptance is inferred. Prerequisites: T461 (the
lion's dash and skids, the dust named and not built), T1081 (the lion's limit rule, #193's other item). Build
identity: local `main` at `217d92cd` plus this change, Rust 1.99.0 Windows MSVC, release `KH2RW.exe` built in
the shared main folder (another thread's uncommitted made-cutscene edits were in the working tree; this change
touches none of their files). Source: the selected Steam KH2FM build, validated at each run; the install was only
read.

Private evidence (outside the checkout): the T461 decompile of FUN_1403a92c0
(`research\world-players-20261107\lion\d1\`) and the earlier note that FUN_140162530 is the map's container
(`research\party-1to1-20261023\form-effects-spec.md`), read again; the runs under
`%USERPROFILE%\kh2-issues-out\pass-20261202\runs\skid193*\` (`skid193d` is the passing one; `dust.png` crops it).

## What the executable does

FUN_1403a92c0, each tick of Sora's object: while his class kind (`+0xde0`) is 7 and his motion is 203 or 204 (the
skids), and his `+0xdf8` handle is empty, it takes the container FUN_140162530 returns (the area map's, not the
lion's own as #193 said), finds the first element of category 0x4000000000000 (FUN_1402c6730) and starts it
(FUN_1402c6b30 with 0x2711 as an argument). While the handle is held, the element's position is set to the
object's (FUN_1403b5b40) and its rotation to the object's (FUN_1403b56e0) every tick. Outside the skids the
handle is released (FUN_1402be8e0) and cleared.

## Changes

- `drive_fx::lion_skid`, run at the top of the effect tick: the rule above, the element started on the map's
  container (`fx_state.map_pax`) under owner `LION_SKID_OWNER` (0xd9) and released by that owner.
- `Running::root`: an element of that owner takes Sora's root matrix every tick, with only its own scale under
  it (the exe replaces the position and rotation, so the map element's own placement is not used).

## Checks

| Check | Result |
|---|---|
| `cargo check -p main --locked`; `cargo clippy -p main --all-targets --locked -- -D warnings` | PASS |
| `cargo build --locked --release -p main --bin KH2RW` | PASS |
| Release room run `KH2RW_WORLD_PLAYER_TOUR=10,5`, `area-lk05.json`, `--autoplay`, captures 626-690, `--frames 800` (exit 0, 18 s) | PASS: the lk05 map's element 0xe (category 0x800c000000000004) starts at tick 631 as the sharp turn's skid (204) begins and again at 680 for the release's skid; the captures at 640 and 648 show dust round the lion's feet, none at 626 before the skid |
| First runs (`skid193`, `skid193b`, `skid193c`) | FAIL, fixed: the dust was looked up in the lion's own container, then with the category written one hex digit short |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- [I] FUN_1402c6b30's 0x2711 argument is not used: the element is the category's.
- [I] A dust element that ends on its own while the skid goes on starts again the next tick; whether the
  exe's handle is cleared when its element ends was not traced.
- A map without such an element (another area) shows no dust, as FUN_1402c6730 would find none.

## Verdict

PASS at run level: the dust starts with each skid, follows the lion and is released when the skid ends.

## Next task

#193 has no item left; compare the dust with a capture of the installed game when one is taken.
