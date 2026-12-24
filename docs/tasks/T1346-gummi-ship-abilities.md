# T1346: Gummi ship abilities: heal boost, prize trade, regen and auto-life (#209, #142)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #142 (Gummi Ship game mode); the ability-block items of #209. |
| **Owner** | issues pass 2026-12-16. |
| **Prerequisites** | T1337 (ability sums, attack and reach), T1345. |
| **Build/source identity** | local main after ac27f03a; installed Steam KH2FM PC exe, selected source validated at each run. |

## What the executable does

- FUN_1401fb8b0 walks the flown ship's ability blocks in order. Each block's `abilityparam` record (0x20 bytes, values
  from +8) fills numbers on the ship's HP object (ship +0x570). The flight already used +8/+0xa/+0xc (damage) and
  +0x12 (pick-up reach). This task adds four more:
  - +0x16 adds to the HP object's +0x30, the heal boost. A heal prize gives `(+0x30 / 100 + 1)` times playerparam
    +0x64 (FUN_140225ee0, FUN_1401ffc60).
  - +0x14 is the prize share at +0x3c. FUN_140225c30 sets it to 100. Each block whose value is above 0 makes it
    `int(value / 100 * share)` (FUN_140225d60).
  - +0x18 adds to +0x4c, the regen. With +0x4c above 0, FUN_1401fd1e0 case 2 counts +0x5f4 down from 0. When it runs
    out, the ship heals +0x4c (FUN_1402260d0 into FUN_1402265e0) and the count starts again from playerparam +0x58
    (FUN_1401fef40).
  - +0x1c adds to +0x40, the revive. On the ship's destruction, FUN_1401fe240 goes to state 5 instead of 4 when +0x40
    is above 0 and flag 0x80000 is clear. It sets that flag, so this happens once a flight. Case 5 counts +0x5fc up.
    - At 30 ticks (DAT_140623bcc) the destruction's effect is freed.
    - At 120 ticks (DAT_1405b5330) FUN_140200150 runs. It puts the parts back (FUN_1401fb740), clears flag 0x10 and
      sets 0x40000. It heals `int(+0x40 / 100 * max)` (FUN_1402260a0) and stops the dodge and roll (flags 0x7c80).
      It starts effect element 5 on the ship's matrix.
    - At 240 ticks (DAT_1405b4b20) the ship is back in state 2.
- FUN_140214570, an enemy's prizes: with the share below 100, the heals become `int(heals * share / 100)` and the
  medals become `medals - int((share / 100 - 1) * heals)`. Then, with FUN_140151ae0's difficulty below 2 and the ship's
  HP low (FUN_140226260), one more heal is added for each of the record's medals.
- FUN_1401ff340 and FUN_1401ff4f0 turn a hit away while flags 0x400020 or 0x40010 are set, so a hit does nothing in
  state 5. Both set the hit's invincibility (+0x5dc) from playerparam **+0x4c**. The rewrite read +0x6c; it now reads
  +0x4c, which is 90 ticks in the installed data.
- The abilityparam records (installed data):

| Ability | Record value | Ship number |
|---|---|---|
| 140 | +0x14 = 50 | +0x3c, prize share |
| 124 | +0x16 = 30 | +0x30, heal boost |
| 141 | +0x18 = 2 | +0x4c, regen |
| 128 | +0x1c = 50 | +0x40, revive |

- [Not built] Other parts of the record:
  - +0xe and +0x10 (abilities 145 and 147) feed the special gauge (ship +0x1308, FUN_140230bd0 and FUN_140231150).
  - +0x1a (ability 142) feeds the charge at +0xb90 (FUN_1401fe6c0).
  - Flags bit 0 and bit 1 (abilities 131 and 144) are the Teeny ships' formation and button (FUN_1401fe590).
  - The flight has none of those systems yet.

## What changed

- `gummi::ship`:
  - `PlayerParam` reads `hit_invincible` from +0x4c and the new `regen_time` from +0x58.
  - The new `AbilityNumbers` holds the heal boost, prize share, regen and revive, with `from_records`, `heal` and
    `prizes`.
  - `State::Revive` is new, with `Ship::try_revive`, `revive_tick` and `regen_tick`. A hit does nothing in `Revive`.
- `gummi::blueprint::Plan::ability_records`: each ability block's record values, in order.
- `gummi_flight.rs`:
  - The flight builds `AbilityNumbers` from the flown ship.
  - Each tick runs the regen. On destruction it tries the revive before the failure; the revive starts the
    destruction's effect and, on the way back, effect 5.
  - `queue_prizes` applies the share and the low-HP heals. A heal prize gives `AbilityNumbers::heal`.
- `gummi_flight/body.rs`: the ship is hidden in `Revive` until 120 ticks.

## Runs

Release build, private run folder outside the checkout, route 1 level 1, `KH2RW_GUMMI_DESTROY=<tick>` (a hit of the
whole HP).

| Run | Plan | Abilities (sums) | Result |
|---|---|---|---|
| ab36 | 36 | heal boost 30, regen 2, revive 50 | Regen +2 HP every 120 ticks from tick 615. Destroyed at 2000; back with 500 of 1001 HP at 2119, playing at 2239. The flight went on to the result, with 40 prizes picked up. |
| ab33 | 33 | prize share 50, heal boost 30 | Destroyed at 1500 with no revive: failure, orbit, fade and menu, as before. |
| ab36e | 36 | as ab36, after moving the revive count to the frame after the destruction | Destroyed at 2000, back at 2120 with 500 HP, playing at 2240; goal at tick 9430 and the result (score 23197). |

- On route 1-1 the enemies' records carry no heals, so the prize share changed nothing visible in ab33. Its arithmetic
  is FUN_140214570's as read.
- The ab36 pictures at 2010/2100/2130 are not clear evidence of the hiding: an enemy covers the ship's place there.

## Checks

- `cargo build --release -p main --bin KH2RW --locked`: PASS.
- `cargo clippy -p gummi -p main --lib --bins --no-deps --locked`: no findings in the changed files. Four warnings
  remain in other threads' uncommitted files.
- rustfmt on the changed files: PASS.
- Compared with the installed game: NOT RUN.

## Uncertainty

- [I] The exact frame on which case 5 first counts. It is taken as the frame after the destruction, because the ship's
  mode update runs before the hits.
- [I] FUN_140151ae0's difficulty is the flight's fixed `DIFFICULTY` (1) while no save is behind the flight, so the
  low-HP heals are always on.
- [Not built] Freeing the destruction's effect at 30 ticks. The effect plays to its own end instead.

## Verdict

PASS at build and run level; NOT RUN against the game.

## Next

- The special gauge (+0x1308) with abilities 145/147.
- The charge (+0xb90) with ability 142.
- The Teeny ships (131/144).
- A look in the installed game with an auto-life ship.
