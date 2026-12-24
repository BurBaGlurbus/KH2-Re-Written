# T1551: a motion that turns its root turns the object

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1551 |
| **Gate** | story fights one by one (T1527), issue #221 |
| **Owner** | story-fights thread |
| **Prerequisites** | T1548, T1549 |
| **Build identity** | Steam KH2 Final Mix PC (validated source), rewrite on local main after 755afe2f |
| **State** | built; the fight that shows it is won |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/boatC` (before), `runs/boatE` (after), step 389; routines in `dec8`; the census of root turns in `turns.tsv` |

## What was wrong

Some motions spin their object with the motion's root and not with a bone. The boat of Pete's river
fight whirls round two and a half times when he loses control of it, and faces the other way after.
The rewrite moved an enemy by its motion's root and never turned it, so the boat went back to its old
heading with the next motion. Its crane then stood on the wrong side, and Sora hung some 900 units from
the only spot of the boat that can be hurt.

## What the original does

- FUN_1403c8520 reads the root at the clock: its place and its heading (the angle of its third axis on
  the ground). It adds the difference to the last reading to the step of this frame (+0xfc to +0x108).
  A blend reads nothing, and a motion switch clears the last reading, so the heading a motion starts
  with counts as a turn.
- FUN_1403b7ca0 adds that turn to the object's heading and to the heading it wishes for (+0x7a8). The
  root's steps are laid along the object's heading without the turn made so far. A carried object
  takes none of it.
- FUN_1403ccb90 draws the object without its motion's root: neither its place nor its turn. A carried
  object faces along its holder's bone and the root's turn.
- FUN_1403c73c0 takes the root's place and turn out of the pose a blend starts from.

## Change

- `motion_eval::Local::heading` and `Skinning::unturned_matrices` (`source/data`): the root's heading,
  and a pose without it.
- `Clips::root_yaw`, `Clips::root_turn` and `Sysobj::take_root_turn` (`source/game/enemy`): the object
  turns, and its root steps go along the heading without that turn.
- The pose drawn, its hit shapes, its bones for effects and the pose a blend starts from go without
  the turn (`enemy_battle.rs`, `enemy_combat.rs`, `enemy_gallery.rs`, `summon.rs`).

## Checks

| Check | Result |
| --- | --- |
| Census of the installed motion sets | 85 sets hold 194 motions with a root turn, bosses among them |
| Step 389 (`boatF`, all of T1549, T1551 and T1553) | PASS: the boat faces the other way after its whirl, the crane is in reach, and the fight is won on the first try with 45 of 45 HP, tick 7967 |
| `rustfmt --check` and `cargo clippy` on the touched files | PASS (one older unformatted line of `world.rs` left alone) |
| Full test suite | NOT RUN (owner's rule) |

## Uncertainty

- Sora's, the party's and the summons' own motions go other ways and are not changed here. The census
  lists some of theirs too; whether they already turn is not checked.
- A motion stored as raw matrices is read without a heading.
- Of the other enemies with such motions none was compared beside the original.

## Verdict

PASS for the change and for step 389. The other motion sets it touches were not played. Not compared by hand beside the original.

## Next task

T1552: scripts that switch the room's map.
