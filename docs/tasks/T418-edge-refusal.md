# T418 — Edge refusal: the floor-projected probe and type 0xf

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba in the project thread ("keep working on them", then "yes keep going"). Issue #155 (grounded edge refusal). Gate: development of enemy movement in the test room; no final gate is inferred.
Prerequisites: T264, T289. Build identity: branch `issue-155-edges` from local `main` at `b9fee60` plus this change, rebased onto `main`, package 0.1.2. Source: the selected Steam KH2FM build, validated each run; the install was only read.

Private evidence (outside the checkout): `research\boss-01\out\g1\1403b9090_FUN_1403b9090.c`, `research\drive-magic-20261026\g\range\` (FUN_1403bab20, FUN_1403b5dc0); runs `p2` (before) and `e1` (after) under `%USERPROFILE%\kh2-issues-out\i164\`.

## What the executable does

- FUN_1403b9090's grounded branch turns the tick's move into the floor plane keeping its length, and for an object that refuses edges (FUN_1403bab20) lengthens it by 0.2 × the body radius, adds the ride's displacement (FUN_14040a0a0) and tests it with a body solve (FUN_1403ba750). With no floor there only the ride's displacement is kept.
- FUN_1403bab20 refuses edges under range 0x1d, for an object carrying a rider whose flags allow it, for a battle object still knocked back, or when FUN_1403b5dc0 answers 0xf. FUN_1403b5dc0 is the objentry's type byte (+4) for anything but the leader (+0x6c8 bit 7), which answers 0.

The rewrite probed the horizontal move only, dropping its height and measuring its horizontal length, and left the type rule out.

## Changes

- `Sysobj::objentry_type`, kept by `set_class`; an object of type 0xf that isn't the leader refuses edges.
- The probe is the whole move lengthened by its full length; the body solve turns a grounded move into the floor plane as FUN_1403b9090 does, so the probe is the projected move.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked` | PASS |
| `cargo test --locked` | PASS on the rebased base. Before the rebase the wall-clock test `visual::frame_limit::tests::locked_frames_run_one_tick_each_and_stay_on_real_time` failed once in a full run under load and passed alone |
| Unit tests `an_objentry_type_0xf_refuses_edges_unless_it_leads`, `an_edge_refusing_object_does_not_step_where_the_probe_finds_no_floor` | PASS |
| Sandbox tt area 13 `--enemy-combat-tour`, 3000 ticks, release (`e1`) | PASS: exit 0, no script faults |
| Against the installed game | NOT RUN |

## Uncertainty

- The rider branch (FUN_1403bab20 with +0x9d8) needs riding platforms, which aren't built: nothing rides here.
- Which objentry rows have type 0xf wasn't listed.

## Verdict

PASS for the probe and the type rule.

## Next

#155: riding platforms, ranges at motion start.
