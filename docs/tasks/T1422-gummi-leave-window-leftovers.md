# T1422: Gummi leave window leftovers: the arrow's dropout and the text overlap (#164)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | #164 (Gummi menu leftovers), #142. |
| **Owner** | Gummi finish thread, 2026-12-19. |
| **Prerequisites** | T1157 (the leave window), T1168 (the map's re-entry at entrance 13). |
| **Build/source identity** | worktree branch `gummi-finish` (after 0034785c); installed Steam KH2FM PC exe, selected source validated at each run; the install was only read. |

Private evidence (outside the checkout):
- the runs `%USERPROFILE%\kh2-issues-out\gummi-finish\runs\lv4` .. `lv8` (`wm.sh`, the T1157 save `gummi-menu.sav`,
  `--all-worlds --at 5458,-5300 --decide`, `KH2RW_GUMMI_KEYS=450:20,470:20,490:4,600:40`). `lv4` .. `lv8` used
  temporary debug prints and a temporary capture-tick list; none of them is in the tree.

## What T1157 left

- The cursor arrow showed in some captures (560, 815) and not in the one at 700, though its quads were made every
  frame.
- The Yes/No plates overlapped the question's second line.

## Findings

- **The arrow.** The cursor (ALERT_CURSOR, layout group 0x23a) draws two quads every frame: a shadow and the arrow,
  plain blend, full alpha. Its group squashes the arrow's height and back, about every 58 ticks: 28 layout units
  tall at the widest, 4 at the thinnest. `lv8` took a capture every 4 ticks from 620 to 760 and counted the arrow's
  yellow pixels: they rise and fall smoothly (52 .. 334) and reach 0 only at 700 and 760, the thin moments. At 4 units
  the texture's middle rows are not sampled, so only the dark outline shows. T1157's capture at 700 fell on that
  moment. This is the layout's own animation, not a lost draw.
- On the way, `lv7` ordered the 2D layer's `present` before transform propagation, in case a slot's depth was a frame
  stale. Nothing changed (the run count was steady, about 29, while the window was up), so that change was dropped.
- **The overlap.** On the current tree the question's text ends at layout y 227 and the plates start at 241 (the
  window's draw list in `lv4`). The capture (`lv8` capture 12) shows both lines clear of the plates. A later text
  change on main fixed it. No code change was needed.
- **Re-entry at entrance 13.** T1168 already flew it (`re2`/`re3`: route 1's menu, World Map, Yes, the map again at
  entrance 13 with the hand-over save). This thread did not fly it again.

## Checks

| Check | Result |
|---|---|
| `lv8`: captures every 4 ticks through the window, arrow's pixels counted | PASS. A smooth squash cycle; 0 only at the thin moments (700, 760) |
| `lv8` capture 12: text and plates | PASS. No overlap |
| Routes 4..9's re-entry (entrances 16..21) | NOT RUN |
| Compared with the installed game | NOT RUN |
| Tests | NOT RUN (no code change) |

## Uncertainty

- [I] That the original also squashes the arrow to a few units: the group data say so, but the installed game was
  not captured.

## Verdict

PASS: both leave-window leftovers are explained or already fixed; no code change.

## Next task

Gummi EX prompt glyph (T1340).
