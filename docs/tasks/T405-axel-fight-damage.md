# T405 — Axel's fight in tt20: damage both ways

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-06, requested by burba through the coordinator ("fix the boss fight bug for Axel in room tt20", after T404). Gate: development of boss fights; no final gate is inferred. Prerequisites: T383, T404. Build identity: branch `t405-axel-damage` from local `main` at `14c3848`, release. Source: the selected Steam KH2FM build; the install was only read.

Private evidence (outside the checkout): tours `a1`, `a2`, `a3` under `%USERPROFILE%\kh2-axel-out\runs\`; T404's `s-axel` under `%USERPROFILE%\kh2-1.0-out\runs\`; B_EX110's script listing in `research\enemy-1to1-20261027\runs-20261031\tools\lst`.

## What was wrong

The fight was not at fault: the unattended tour was. Every 120 ticks the area tour put Sora on the first reaction shape the boss offered, keeping Sora's own height. B_EX110's first offered shape is the origin-bound group 21, about 680 units out from Axel and 550 up. Sora stood there, out of every attack's reach, until Axel's turn carried the spot past the tt20 floor (z beyond 1000 at tick 480). From then on Sora fell for the rest of the run (y −18486 by tick 4500), and each move kept the falling height.

- The only hits Sora took in T404's run were attack 503. That is the zero-power push ring the script makes every 60 frames (`trap_attack_new 503`, radius 100 and 500). Its ATKP row has power 0, so damage 0 is correct.
- Axel's body, target and attack shapes sit on him at every checkpoint (`a1`), so nothing was wrong with how his shapes are placed.

## Change

- `area_enemies`: the tour uses a boss's offered reaction shape only when it stands within `TOUR_REACTION_REACH` (400) of the boss and has floor under it. Sora is put on that floor, not at his own height. Otherwise he walks up to the nearest boss as before.
- `enemy_battle_tour`: the area checkpoint now logs Sora's position and each actor's body, target, reaction and attack shape centres, with their groups.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy --all-targets --locked -- -D warnings`, `cargo build --locked` | PASS |
| `cargo test --locked --no-fail-fast` | 1273 passed, 2 failed: the two real-time `visual::frame_limit` tests (59 ticks in 61.3 tick times) while other threads' builds loaded the machine. Rerun alone, all 4 `frame_limit` tests PASS. This change does not touch `visual` |
| Axel, 1800 ticks (`a2`) | PASS: 29 of Sora's hits land, Axel 300 to 216 HP; Axel's slice (ATKP 429) takes 3 HP from Sora; Sora stays on the floor |
| Axel, 1-HP tour from tick 600 (`a3`, 2400 ticks) | PASS: Axel defeated at tick 711, mission TT20_MS603 clears at 898 |
| Against the installed game | NOT RUN |
| By hand | NOT RUN |

## Uncertainty

- Whether the game offers group 21's reaction command at that point was not traced. The tour only stops using it.
- Most of Axel's repeat contacts on Sora are not counted (his hit record); the intervals were not compared with the game.
- The other bosses' tours that relied on a far reaction shape were not re-run. B_BB100's is 150 from the boss, inside the reach.

## Verdict

PASS for the tour fix and for damage both ways in Axel's fight. No game rule changed.

## Next

Marluxia's floor (T404).
