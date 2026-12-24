# T572 — King Mickey's Pearl: the orb, its homing and bounces, MP at the trigger

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-11, requested by burba in the project thread ("work through more issues on the github"),
briefed by the coordinator. Issue #187. Gate: development of the test room's Mickey turn; no final gate is inferred.
Prerequisites: T480–T483, T501 (Mickey's roll, prompt, HP/MP, deck). Build identity: local `main` after `9aa794dd`,
package 0.1.2. Source: the selected Steam KH2FM build (Steam build 15194255), validated each run; the install was
only read.

Private evidence (outside the checkout): `%LOCALAPPDATA%\KH2FinalRewrite\research\issues-pass-20261111\pearl-spec.md`,
`pearl\out` (decompiles, Mickey's BDX program listing, motion-trigger dumps) and `pearl\data` (plain Ghidra 12.1.4
headless, read-only project copy t4, no MCP). Runs: `%USERPROFILE%\kh2-issues-out\issues-pass-20261111\pearl1..3`.

## What the executable does

- The press (FUN_140415500) only stores Pearl's cost in obj+0xd58. Motion 0xc2's frame trigger 1 with argument 1
  (frame 40) starts element 1 at the weapon tip (bone 0x4003) and sends event 0x10 to Mickey's own BDX program
  `mickey` (P_EX200 'mick'); its handler spends the cost (trap 1:276, FUN_14042be40 -> FUN_1403d7e90) and starts a
  spawner thread that fires one orb.
- The orb: element 2 carried by a script ATTACK_MAGIC of ATKP 1151 (Magic stat; power 200, then 1 for later hits in a
  row; interval 6), sphere radius 80. It leaves from element 1's position, 20° off Mickey's facing and 10° up, at the
  lock-on target or else the nearest enemy within 2000 (height ignored). Speed 0, +1 a frame to 120; straight for 10
  frames, then homing with a rate growing 0.2° a frame to 30°. Hitting its own target ends that attack: a new one
  starts at speed 0 toward the nearest unvisited enemy within 2000 of Mickey (ten remembered), rising tan 5°. One life
  budget of 150 frames across all bounces, then a 16-frame fade during which it still hits. Map contact kills it; a
  reflect ends it.
- Side finding: FUN_1403dd510 (called by 0x1c8's press) only frees Mickey's lock-on record. Sora's revive is the same
  program's handler for motion 0xc0's trigger argument 6 at frame 138: 30 frames later element 7 goes on Sora and
  `obj_recov_holylight` (FUN_140416100) hands the controls back.

## Changes

- `player::pearl`: the orb (`Pearl::launch`, `step`, `bounce`, `nearest`) with unit tests.
- `test_room::mickey`: the press stores the cost (the MP is no longer taken at the press); `pearl_tick`, after the
  magic tick beside the Wisdom shots, fires an orb when Mickey's Pearl motion passes trigger argument 1, spends the
  cost there, flies the orbs, gives each an ATKP 1151 volume, bounces an orb whose hit touches its own target, and
  starts / fades / ends element 2 on Mickey's PAX (`drive_fx` follows it through `Anchor::Bullet`).
- `player::mickey`: the Pearl command's doc.
- `test_room::mickey`: 0x1c8's press now only plays motion 0xc0; its frame trigger argument 6 (frame 138) starts
  the 30-frame wait, then the hand-back (`revive`), as Mickey's program and FUN_140416100 do.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` | PASS |
| `pearl` unit tests (first frame still, straight then homing, speed/life/fade counts, bounce to the nearest unvisited, lock-on first) | PASS |
| al03 Volcanic/Blizzard Lord tour (`pearl3`: `mickey-al03.json`, `--boss-fight`, `KH2RW_TOUR_DEFEAT=240`, `KH2RW_TOUR_MICKEY=1`, `KH2RW_ENEMY_BOSSES=1`) | PASS: Pearl presses fire orbs 45 ticks later with 18 MP spent then; ATKP 1151 hits the lords (10, then 1 on repeat hits, as rows 0/1); orbs bounce to another target (`pearl_bounce`) |
| Revive in the same tour (`revive2`, 4200 frames) | PASS: motion 0xc0's trigger at tick 2683, Sora back at 2713 |
| The orb's look against the game; map contact; reflect | NOT RUN / not built |

## Uncertainty and what is not built

- Whether a hit was on the orb's own target is judged by the orb touching that target's sphere [I]; the exe compares
  the struck object (obj_cmp). The rewrite's hit feedback carries keys, not victims.
- Map contact (attack_is_hit_bg) and reflects don't end the orb yet; it flies on until its life ends.
- Damage uses the body's stats: Mickey's Magic stat (his level row) is not modelled.
- Thread start delay (0–2 frames), `effect_fadeout`'s mode 0 vs the fade used, the deck greying Pearl without MP,
  and the voice of trigger 14 are [U].
- The revive's element 7 on Sora and Sora's stand-up motion (Mickey's slot 0xfd) are not played.

## Verdict

PASS for the change: Pearl fires, homes, hits and bounces in a boss tour, with its MP spent at the trigger; no hand
play and no side-by-side with the game.

## Next

Element 7 on Sora at the revive; map contact for the orb.
