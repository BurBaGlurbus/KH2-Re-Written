# T574 — Donald's and Goofy's own support abilities in battle; the party's prize rates; Goofy's gauge slide

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-11, requested by burba through the project's coordinator ("make Donald and Goofy's
combat match the original 1:1"). Gate: development of the test room only; no final gameplay acceptance is
inferred. Prerequisites: T186 (members hit, KO, revive), T215 (the members' character records and ability
blocks), T221, T247. Build identity: local `main` after T573 plus this change, package 0.1.2. Source: the
selected Steam KH2FM build, validated at each run; the install was only read. Plain Ghidra 12.1.4 headless on
a read-only project copy (no Ghidra MCP).

Private evidence (outside the checkout): `research\party-combat-20261111\` (runner, `out\d1`..`d13`
decompiles, `refs*.txt`, `data*.txt`) and the runs under `%USERPROFILE%\kh2-party-combat\runs\`
(`hit1`, `sup1`, `limit1`, `wis1`, each with its `.jsonl` log).

## Survey

What already existed for Donald and Goofy (T107, T136, T186, T201, T203, T207, T215, T221, T247, T314, T336,
T403, T416, T429): following, ground and air attacks, Donald's four spells and his heals, Goofy's Tornado,
Bash and Turbo, items from their own slots by the 45% rule with Customize frequencies, hit reactions, blows,
KO, the revive timer, Cure revives, the shield's guard, interrupted casts, the friend HUD gauges, MP Charge,
the five party limits on the script engine, Second Chance and Once More. No open GitHub issue covers party
combat (only #187, King Mickey, which another thread holds), so no issue was taken.

The gaps this task found: a member's own ability block was read for its attacks but not when it was hit,
knocked out, revived or charging MP; the prize rates counted Sora alone; Goofy's gauge did not slide when
Donald leaves.

## What the executable does

- The member's status is `obj+0x5c0`, its ability block `status+0x1d0` (`FUN_1403d7470`); every routine below
  reads the struck or acting object's own block, so a member's equipped abilities apply to it as Sora's do to
  him.
- `FUN_1403c12f0` (damage): the target's Defender `status+0x204` below a quarter of HP and Damage Control
  `status+0x248`, as for Sora.
- `FUN_1403d5e50` (the HP change of a hit): MP Rage — with `obj+0x5c0` and no MP Charge running
  (`FUN_1403c1d10`), `(int)(damage / maxHP × status+0x22c)` MP through `FUN_1403d3cf0`, before the HP
  change.
- `FUN_1403d68b0` (a member's tick): MP Charge runs at `1.0 × status+0x20c` (`FUN_1403c0de0`, with
  `DAT_140717480` = 1.0 and the sign constant `DAT_140623eb0`): the member's own MP Haste terms.
- `FUN_1403c33d0` (KO): the timer `obj+0xdc0` = PRTY word 6 × `block+0x60` (the Hyper Healing factor). Bit 2 of
  `block+0x10` (ability 130) starts the KO's party change (`FUN_1403e8f30`, `FUN_1403c3950`, `FUN_1403e8f80`).
- `FUN_1403c3c30` (a heal on a dead member): the amount × `DAT_140623a80` (1.0) with `block+0x10` bit 3
  (ability 131, Hyper Healing), else × SSTM+0x54.
- `FUN_1403dc170` (a kill's prizes) with `FUN_1403aba40`: Jackpot = `DAT_142a11418` (1.0, `FUN_1403abab0`) +
  each counted member's `block+0x68`; Lucky Lucky = 1.0 + each one's `+0x6c`; Drive Converter = the product of
  each one's `+0x74`. The members are the three party slots (`FUN_1403d5c50`) that `FUN_1403ba720` counts
  (present, `+0x120 & 0x10080000` clear; a KO'd member still counts).
- Draw stays Sora's: the orb pickups (`FUN_1403f7df0`, `FUN_1403f8400`) call `FUN_1403dc500` with the lead
  player (`DAT_142a105d0`).
- Friend gauges (vtable 0x1405b2158): when party slot 1's owner is set or cleared (`FUN_140168850`,
  `FUN_140168970` flag the slot; `FUN_14017ee60` calls vt+0x28 = `FUN_140182400`), the first gauge sets its
  +0x1700. The second gauge (`+0x38 == 1`) reads it in `FUN_140182730` (also `FUN_140182610`): with slot 1
  empty (`FUN_1401689a0(1)` null) and not yet moved, the root plays group 0x49 with its offset cleared
  (`FUN_14016b330(root, 0, 0)`) and +0x1701 set; with slot 1 filled again after a move, group 0x4a with the
  offset one pitch (`FUN_140192e00`) and +0x1701 cleared. Either queues the state's loop group (0x48 / 0x43).
- The shadow ring: `FUN_140182530` (hit) and `FUN_140182360` (heal) set +0x2c/+0x30, and `FUN_140182730`
  draws +0x2c as it is. There is no per-frame chase; T186's open item is withdrawn.

## Changes

- `party_room::take_hit`: the member's own Defender and Damage Control; MP Rage before the HP change.
- `party_room::MemberRt::knock_out`: the KO timer × the member's Hyper Healing factor (also used by the hit).
- `party_room::heal_member`: a revive keeps all of the heal with Hyper Healing (`abilities::bit::HYPER_HEALING`).
- The members' MP Charge runs at their own MP Haste rate.
- `enemy_prizes::PartyRates` and `party_room::prize_rates`: Sora's and the members' Jackpot, Lucky Lucky and
  Drive Converter, used by the Shadow's kill (`prize_room`) and the gallery enemies' (`enemy_battle_hits`).
- `visual::gauge::FriendGauge::partner_changed` and the slide; the room tells the second gauge when party
  slot 1 is stored or comes back.
- `party_hit_tour`: a `Supports` case ([Tour setup]: Hyper Healing, MP Rage and Defender put in Donald's
  record), `KH2RW_PARTY_TOUR_FROM=supports`; `party_hit_taken` logs the member's MP.

## Checks

- PASS `cargo fmt --all --check`, PASS `cargo clippy -p main -p player -p visual --all-targets --locked -- -D
  warnings`, PASS `cargo test --locked -p player -p visual` (348 + 209; new: the party's prize rates, the
  second gauge's slide up and back), PASS `cargo build --locked --release -p main` — all in a private export of
  HEAD plus this change (the shared folder held another thread's unfinished edit that did not compile).
- PASS release `--party-hit-tour` (`hit1`, exit 0, 163 s): the earlier cases as before (Donald's KO timer 3600,
  revived after 450 ticks with 4 HP; Goofy's 2700 and Cure; the other cases unchanged); the new case: Donald with Hyper
  Healing (factor 0.75), MP Rage (75) and Defender (3) at 1 HP took 1 damage instead of 2, KO timer 2700,
  revived by the timer 338 ticks later with 9 HP (all of 18 × 0.5).
- PASS release `--party-hit-tour` from `supports` (`sup1`): MP 10 → 14 from that hit (1/18 × 75). In `hit1` the
  same case showed no gain because Donald's Cure had started an MP Charge, which refuses MP Rage as the
  executable does; the tour now clears the charge first.
- PASS release `--party-limit-tour` (`limit1`, exit 0): Goofy's two limits, Donald's two and Trinity Limit
  start and end with 0 faults and no missing traps.
- PASS release `--magic-form 2 --form-moves --magic-tour` (`wis1`, exit 0): in Wisdom Form only Goofy's gauge
  shows, in the place Donald's takes beside Sora's gauge (compared with `hit1`'s two-gauge captures).
- NOT RUN: the prize rates in a run with a member's Jackpot or Lucky Lucky (unit-tested only); the gauge's
  return slide in a run (the tour keeps the form; unit-tested); MP Haste on a member's charge in a run.
- NOT RUN: comparison with the installed game's frames or timings; owner playtest.

## Uncertainty

- [I] Hyper Healing's ability bit 131 is read off the support items' pattern (item − 0x120: Second Chance 127,
  Once More 128, Auto Limit 129, No Experience 116); the item table's row was not dumped.
- [I] A member stored by a Drive form is taken as not counted by `FUN_1403ba720` for the prize rates.
- [I] The second gauge only hears of a change while it exists; the executable keeps the first gauge's flag
  until the second reads it. With the Drive forms (both members leave and return together, or one alone)
  the result is the same.
- `hit1`'s shield case placed no guard sphere (`placed: false`): Goofy's shield is put away outside combat
  since T314/T315, and that case runs with the Shadow off. Not changed here.
- Not built: ability 130's KO party change (needs a reserve member on the field); the blow modes 8 / 0x21 /
  0x15 / 0x2d of `FUN_140409d30` and the `patn` overrides of `FUN_1403ee9b0` (special area or attack flags);
  the limit command slots' state sprites (T203).

## Verdict

PASS for the changes above in the room's runs and tests. PARTIAL against the installed game: nothing was
compared frame by frame.

## Next

Ability 130's party change at a KO with a guest in reserve; `FUN_140409d30`'s other blow modes.
