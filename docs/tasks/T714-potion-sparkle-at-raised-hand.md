# T714 — The item-use sparkle starts at Sora's raised hand

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-14, burba: potions did not appear above Sora's head as in the original; they appeared in the
middle, and the effect was not 1:1. Goal: place and play the item-use effects by the original's routine. Gate:
presentation of item use (the heal rules are unchanged). Prerequisites: the battle item use in the test room
(items-abilities research, `item_room.rs`). Build identity: local `main` after `773d326b`. Source: the selected
Steam KH2FM build, validated by each run; the install was only read.

Evidence, private and outside the checkout: the earlier items research (A.5, the queue and delay), fresh headless
Ghidra decompiles of FUN_1403f6b30, FUN_1402c6b30, FUN_1402be970 and FUN_1401a8e60, the existing ones of
FUN_1403b5650, FUN_1403c9c00 and FUN_1403b50f0, a one-off dump of 00effect's elements 0 to 6 and of the player
models' kind 1/8/9 collision entries, and one `--party-items-tour` run (its log figures are quoted below; the
capture folder was removed after review).

## What the original does

- At the use trigger (motion 9 frame trigger 6) the item is queued with a 30-update delay. On the queue's first
  update FUN_1403f6b30 starts 00effect element 0 **unbound** (no object), then overwrites its translation with
  the centre of the user's first kind-8 collision entry whose group is on (FUN_1403b5650(user, 8, -1) then
  FUN_1403c9c00), or with the user's position when there is none. The element keeps its own rotation and scale
  and stays where it started.
- FUN_1403c9c00's centre is the entry's offset through its bone (FUN_1403b50f0), with the entry's height
  subtracted from the y-down y. Sora's kind-8 entry is on his hand bone (bone 85, offset 10 along it, height 0);
  Donald's and Goofy's are on their own hand bones. In the use motion the hand is raised above the head.
- Thirty updates later the item's own element (1 to 4: bone 0x4009, flags 5, scale about 1.2 to 1.3) starts bound
  to the target. 0x4009 is the kind-9 centre (105 above Sora's origin); flag 4 binds the position only.

## Cause

`item_room::tick` started element 0 on Sora's own object. Element 0 has bone 0 and translation 0 and is unbound,
so it sat at his origin and never moved to his hand. The heal element's placement already matched.

## Change

- `CharacterKit::item_point`: the first kind-8 entry whose group is on by default; `Game::sora_item_point` holds the
  shown kit's and is swapped with the Drive form kits as the body shapes are.
- `drive_fx::sora_item_point`: FUN_1403c9c00's centre for it this frame (the full skeleton's bone, the y and z
  columns negated, plus the height), shared bone lookup with `sora_bone`.
- At the trigger, element 0 starts as a world element at that point (Sora's position without an entry), and an
  `item_use_fx` log record gives the point.
- `--party-items-tour` captures each use 22 ticks in as well (the sparkle).

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p main --all-targets --locked -- -D warnings`, release build | PASS |
| `--party-items-tour`: the three uses log the sparkle at 180.6 above Sora's origin (his feet at y 0), about 35 in front of him and 10 to the side; the capture after shows the sparkles rising above his head | PASS |
| Side-by-side with the installed game's own use | NOT RUN |
| Donald's and Goofy's own item use (their element 0 still starts at their root: the members' skeletons are not sampled) | NOT RUN, open |
| Unit tests | NOT RUN: none of the remaining tests cover effects |

Verdict: PASS for Sora's item use. Uncertainty: a plain-bone entry also needs obj+0x9b8 bit 10 in FUN_1403c9c00,
taken as set for a posed player; a rival Sora shares the room Sora's entry. Next: the members' item point once
their skeletons are posed for effects.
