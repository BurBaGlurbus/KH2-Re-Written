# T992 — Characters in rooms blink, and Sora's motions set his face (#177 follow-up)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T992 (with T993, the same pass in the event player) |
| **Gate** | G-FIELD presentation, no gate advanced |
| **Owner** | Claude (cutscenes and sound thread, 2026-11-28) |
| **Prerequisites** | T987, T990 |
| **Build/source identity** | Steam KH2FM, build 15194255, source manifest 02; rewrite at branch `wt/cutscene-rest` off local main f5d23d4f |

burba (2026-11-28): "continue" (the four items T990 left). This is the fourth: no texture animation ran on a room's characters, so nobody blinked.

Evidence: the exe facts are T987's (FUN_1401c0310, FUN_1401bfe60, FUN_1401a8a20, FUN_1401c0580; `%LOCALAPPDATA%\KH2FinalRewrite\research\cutsound-t980\out\`). Model facts by `face_pages` (new `data` example, sizes and counts only): P_EX100's face page binds a 1024x1024 replacement, four times the original, and each node's images are a strip replacement at the same multiple (384x3648 for the 96x48 eyes with 19 images); its idle eye list is image 4 for 2 ticks, image 5 for 6, no image for 30..240, jump back.

Runs: `%USERPROFILE%\kh2-issues-out\cutsound-t980\`: `rest-room.out`, `rest-go.out`, `rest-camp\` with `rest-camp-faces.jpg`, `rest-dc06` with `rest-face-compare.png`.

## Changes

- `test_room::face_animation` (new):
  - `spawn_parts` notes each page with animated nodes and its materials; `FacePage` on one of its parts plays every node (records, jumps, stops, a random length in each record's range);
  - a page in a state is the remaster's page with each node's strip image over its rectangle (the original page and images when the remaster's do not fit), made when first shown and shared by every model of the same textures (at most 96 kept); the page's materials take it as their texture, so tints and fades on them stay;
  - `FaceAsks` on a model's root carries the numbers its motion asks for (range trigger 0x17); a node plays the last one it holds from its top and returns to idle when nothing asks;
  - `sora_asks` fills Sora's from his shown clip (`ClipPoses::faces`).
  - a picture whose node image has holes is cut out on a part that was drawn solid (alpha mask). The crown page idles on its empty image, so a model the crown rule does not dress (the camp's Sora) no longer wears the copper crown of the page's own pixels.
  - Test aids: `KH2RW_FACE_ASK=<number>` asks every model for one number all the time; `KH2RW_FACE_LOG=1` prints each page change.
- T993, `cutscene`: an animated page is the remaster's when its strips fit (`remaster_page`), painted from the strips (`Patch::paint_strip`, `copy_texture_at`, `restore_at`); each start of an animation draws its record lengths from their ranges (`Patch::shown_at_seeded`), where every actor used the midpoints and so blinked in step.

## Checks

| Check | Result |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy -p data -p main --all-targets --locked -- -D warnings`, `cargo build --release -p main --locked` | PASS |
| `rest-room.out` (tt07, 600 frames, face log) | PASS: 79 page changes on six models: image 4, image 5, own pixels, at varying times |
| `rest-go.out` (game-over tour, face log) | PASS: Sora's page shows mouth image 7 and the pair 16 and 22 during his hurt and fall motions, and blinks on between; Donald and Goofy blink |
| `rest-camp` with `KH2RW_FACE_ASK=37` | PASS: Sora's eyes change in the camp's model, in place on the page; Donald and Goofy, who have no 37, do not |
| `rest-camp3` against `rest-camp0` (the build before) | PASS: the camp's Sora has no crown; before he wore the copper one with no Proof held |
| `rest-dc06` (dc06 102) against `open-dc06` | PASS: Sora's face page is the sharp one (`rest-face-compare.png`); 106 texture changes, no rejection |
| Blink seen in a room capture | NOT RUN (a blink lasts 8 ticks; the log shows them) |
| Compared with the installed game | NOT RUN |

## Uncertainty

- [I] Lengths are drawn from a generator of the rewrite's; the exe's come from the CRT `rand`.
- [rewrite design] Shared page pictures stand for the exe's patch at each object's draw.
- Only Sora's motions ask for faces. Donald's, Goofy's, the townspeople's and the enemies' do not yet (their presenters would fill `FaceAsks`).
- A model whose parts get another material after the spawn (the crown page) keeps that material; the page's player then changes one no part wears.
- The systems run in the room. The world map and the menus that spawn models outside it do not run them.

## Verdict

PASS at build and run level.

## Next

`FaceAsks` from the members', townspeople's and enemies' motions.
