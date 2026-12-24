# T402 — The attack ray reports its polygon to scripts

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba in the project thread ("fix issues on github until there's no issues"). Issue #156 (the map hit record item, its attack-ray part). Gate: development of the enemy script engine in the test room; no final gate is inferred.
Prerequisites: T222. Build identity: branch `issue-156-ray` from local `main` at `01968ba` plus T401 and this change, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only read.

Private evidence (outside the checkout): none new; T222's map hit record notes.

## The problem

A script's map-line query (FUN_14040c2b0) with mask bit 16 takes the attack ray (FUN_140171090), and the hit record keeps the polygon it crossed, which `bghit_is_hit` and the normal and surface queries read. The rewrite's attack ray found the polygon but dropped it, and the record got polygon 0 in its place, so a script asking for that polygon's normal or surface read polygon 0's.

## Changes

- `collision::AttackHit::polygon`: the polygon the attack ray crossed.
- The script brain (`enemy_script`) and the free-point search (`area_enemies`) put it in the record, as the other classes already did.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, `cargo build --locked` | PASS |
| `attack_ray_hits_only_class_four_polygons` now also checks the polygon (generated collision) | PASS |
| A script reading the polygon after an attack-ray query, in a run | NOT RUN: no tour logs that record |
| Against the installed game | NOT RUN |

## Uncertainty

- Dynamic colliders (record +0x18) are still not modelled; that is the larger half of #156's map hit item.

## Verdict

PASS for the record's polygon.

## Next

The rest of #156: opcode 0x41 and the tags, the start overlay and map-effect tint, the strike direction, dynamic colliders, tracked boss effects.
