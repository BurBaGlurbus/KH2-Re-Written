# T1290: the captures of the areas next door, read ahead (#208)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #208 (reaction prompt held back), follows T1255. |
| **Owner** | issues pass 2026-12-14. |
| **Prerequisites** | T1214, T1255. |
| **Build/source identity** | installed Steam KH2FM PC build, selected-source validated at each run (source manifest 02). Local `main` at `d57d4428` plus this change. |

## Why

T1255 holds the reaction search while Sora's kit is rebuilt with the
captures of an area's new captors (a capture taken before the swap left the
captor's script without him). The rebuild takes a few seconds, so a prompt
could show late in an area with new captors. The installed game plays the
captor's own motion slot at once (FUN_1403c65e0) and never waits; the wait
is the rewrite's.

## What changed [Rewrite]

- `AreaSource::area_objects` (area/loading.rs): the objects an area's
  scripts place under the save table's programs for the story state now
  (spawns and points' entities), from the scripts alone; the script random
  is left as it was.
- `boss::area_captures`: on entering an area, a thread reads the objects of
  the areas its exits lead to (a fork of the area source); once this area's
  own rebuild is in, their captors are registered and the kit is rebuilt in
  the background, while Sora is still here. Arriving next door, the kit
  already holds them and nothing waits. The door still adds what the
  programs it chooses place. `KH2RW_NO_CAPTURE_AHEAD=1` turns the read-ahead
  off for before/after runs.
- `boss::captures_loading` holds the search only for the captures of
  objects in the area Sora is in (and those summoned into it), so a
  rebuild for the areas next door holds nothing here.
- The `capture_kit` log event says why (`here` or `next_door`).

## Evidence

- Run `push1` (private, `kh2-issues-out/pass-20261214/runs`), story step
  196, `KH2RW_TOUR_RC_SHAPE=53 KH2RW_RC_PRESS=*`, 2400 frames. Step 196 now
  lands in TT area 27 (the story chain changed since T1255):
  - `capture_kit` here (object 2236) at 31, kit swapped at 221;
  - `capture_kit` next_door (objects 2235, 301) at 222, kit swapped at 406;
  - no panic. No push captor in this area, so no presses were taken.

## Checks

- rustfmt --check on boss.rs and loading.rs: PASS.
- cargo build --release -p main --locked: PASS.
- Tests: none cover this; the run is the check.

## Uncertainty / left

- The arrival itself (walking into the area next door and seeing the
  prompt at once) was not run: the unattended run stays in its area.
- A door that chooses programs other than the save table's (an entrance's
  own) can still place captors not read ahead; those wait as before.
- Each area entry can now start a second background rebuild.

## Verdict

PASS at build and unattended-run level for the read-ahead; the arrival NOT
RUN.

## Next

Hand check on entering an area with a captor (BB08's servant from BB07).
