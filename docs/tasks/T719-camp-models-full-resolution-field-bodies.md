# T719 — Camp models at the picture's resolution, on the field's bodies

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-14, requested by burba in the project chat: the camp's character models
look low resolution and do not follow Drive forms, party members or new party members. Gate:
development of the test room only; no final gameplay acceptance is inferred. Prerequisites:
T078/T245 (Tz::MenuObj and the member slots), T237 (HD textures), T707 (the HUD at window
size). Build identity: local `main` at `a6780dc9` plus this change (other threads' uncommitted
work was in the same tree for the run), package 0.1.2, the pinned toolchain, Windows MSVC.
Source: the selected Steam KH2FM build, validated each run; the install was only read.

Private evidence: `%LOCALAPPDATA%/KH2FinalRewrite/research/playable-room-20261008/camp-03/menuobj-spec.md`
§1.4 and §2, `dialogue-01/objentry.txt` (MENU_FRIEND rows), the decompiles
`issues-20261101/small/dec/1403dfeb0_FUN_1403dfeb0.c` and
`issues-20261102/g/p2/1403c3320_FUN_1403c3320.c`; the run in the private `kh2-issues-out/camp-models/`.

## What the executable does

- The model is drawn into render target 1 at the full render resolution and pasted 1:1
  (camp-03 §1.4).
- Slot 0 adds object 0x236, which `FUN_1403dfeb0` resolves to the current player object
  (`DAT_142a24fa0`, else `FUN_140405190(form)`): Sora's Drive form or outfit.
- MENU_FRIEND_1/2/3 (0x319, 0x31a, 0x3ee) are placeholder rows (objentry flag 1, model
  `MENU_FRIEND_n`). `FUN_1403dfeb0` sends them to `FUN_1403c3320(slot)`, which takes the world
  party row's member type in that slot and its world object (`FUN_1403e2e50`), the object the
  field shows for the slot (Jack Sparrow's low variant 0x81d included). The resolved row's
  model and motion set are used.

## What the room did

- Every slot drew into a fixed 1280x720 target that was stretched over the picture: half the
  pixels of a 2560x1440 window, a quarter at 200% Resolution, where the field draws 5120x2880.
- Donald and Goofy were read from the placeholder rows themselves (`obj/MENU_FRIEND_n.mdlx`, set
  `P_EX020_MEMO.mset`), not their field bodies; a world guest went through the area's member
  table, the reserve likewise.
- Sora's slot was built once from base Sora and stood still in a Drive form or outfit.

## Rewrite

- `menu_models::MenuTargets`: while the camp is open (and Sora's for the game-over list), each
  slot's target is the 16:9 picture's pixels at the Resolution setting, as the scene's
  (`scaled_target`); 1x1 when nothing can paste it. The paste UVs follow the target's size.
- `menu_friend`: members 1 and 2 show the field member's own body (`PartyKind::model`) on motion
  0x8b of its object's set; the reserve shows its object's model. A slot reloads when its body's
  model name changes (a swap, a replacement, a new member). The start loads each walk on the
  member's own load thread.
- `menu_friend::sync_sora`: after the field's kit changes (Drive form, revert, outfit, a new
  Keyblade's kit: the same `swap_kit` that sets `respawn`), Sora's slot is rebuilt from that
  kit's model on that kit's walk; posing waits while the field's rebuild is pending, and a pose
  shorter than the model's vertex lists is not applied.

## Checks

| Check | Result |
| --- | --- |
| `rustfmt --check` on the changed files | PASS |
| `cargo clippy -p main --all-targets --locked -- -D warnings` | PASS for this change; the tree's only error (`too_many_arguments` in `drive_room::present`) is another thread's uncommitted work |
| `cargo test`, full suite | NOT RUN (project rule: no full suite) |
| Release `--party-camp-tour` with `--outfit-tour`, full screen 2560x1440 at 200% (private `run1`) | PASS: exit 0, `party_camp_verdict` pass; capture 00 shows sharp Sora, Donald and Goofy on their field bodies; two body changes rebuilt the camp's Sora, capture 33 shows the outfit the field wore (Antiform's body) and the members in their swapped order |

## Uncertainty

- A real Drive (kit 1..) in the camp was not run; it goes through the same kit swap as the
  outfits that were.
- No side-by-side with the old build or the installed game.
- [I] The members' set is the resolved object's own (`P_EX020.mset`, not `P_EX020_MEMO.mset`).
- MSAA stays off for the menu cameras (a resolve over the clear colour would darken the edges
  once pasted); at 100% Resolution with anti-aliasing on, the models' edges are not smoothed.
- A guest with no motion 0x8b in its set keeps no camp model (as before).

Verdict: PASS for the change in the development room; PARTIAL against the installed game.
Next: an owner check of the camp in a Drive form and in a guest world.
