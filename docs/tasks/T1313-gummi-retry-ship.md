# T1313: Gummi Retry flies the ship that was chosen (#142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #142 (Gummi Ship game mode), follows T1256. |
| **Owner** | issues pass 2026-12-15. |
| **Prerequisites** | T1199, T1256. |
| **Build/source identity** | local main after 59c9415b; installed Steam KH2FM PC exe, selected source validated at every run (source manifest 02). |

## Why

T1256 left "Retry after a flight flies the default ship". The flight is its own part: it hands its result back to a
new world-map part with `--gummi-result`. The chosen plan (`--plan`) was not in that hand-back, so the new world
map's `ship_plans` was empty. The pause menu's Retry and the after-clear / game-over lists' retry then started the
flight with no plan, which flies the default ship.

## What the executable does

The retries (FUN_1401e1630 from the pause menu, FUN_1401e17d0 / FUN_1401e21f0 from the lists) start the same mission
again with the ship already chosen; nothing asks for a ship again.

## Changes [Rewrite]

- `gummi_flight`: the flight keeps the plan it flew and hands it back as `--gummi-plan <id>` with the result.
- `world_map::launch`: `--gummi-plan` is read (and not passed on with the launch arguments); it becomes the world
  map's `ship_plans`, which `start_flight` passes as `--plan`.
- `gummi_pause_return` logs the plans.

## Runs

Private: `kh2-issues-out/pass-20261215/runs`.

| Run | Arguments | Result |
|---|---|---|
| `rt2` | `wm.sh rt2 --gummi-result 1:1:0:0:0:0:0:0:2 --gummi-plan 37` | `gummi_pause_return` choice 2 (Retry) with plans `[37, -1, -1]`, so the flight it queues gets `--plan 37` |

## Checks

- rustfmt --check on the three files: PASS.
- cargo build --release -p main --locked: PASS.
- Tests: none cover this; the run is the check.

## Uncertainty

- An unattended world map does not start the queued flight, so the second flight itself was not run.
- Teeny ships are not handed back (the plans' slots 1 and 2 stay -1); the rewrite has no Teeny ships yet.

## Verdict

PASS at build and unattended-run level for the hand-back; the retried flight NOT RUN.

## Next

The rest of #142: the parts' motions (propellers, guns), custom ships' plans, the ship pictures and the 3D preview.
