# T1341: the world map hands over once; save files are written whole

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | owner report 2026-12-15 (landing on Disney Castle stops with "handoff.sav: a save is 69568 bytes, this one 0"). |
| **Owner** | Steam save import thread, 2026-12-15. |
| **Prerequisites** | T433 (one window host), T727 (landing decoded ahead). |
| **Build/source identity** | local main after 237d99e8; installed Steam KH2FM PC files. |

## Cause

The host takes a part's exit, starts decoding the next part on a worker thread at once (`host::start_ahead`) and
fades the leaving part out over 30 frames, still running its systems. The world map's `finish` system saw its jump
on every one of those frames, so every frame it wrote `saves/handoff.sav` (and the landing config) again with
`fs::write`, which empties the file before writing it. The room's loader read the file on its worker while one of
those writes had just emptied it, and refused the empty image. It is not particular to Disney Castle; any landing
could hit it, depending on timing.

## What changed

- `world_map::finish` hands over once (`handed_over` local): the jump, flight or re-entry and its file writes happen
  on the first exit frame only.
- `save_files::write_atomic`: the hand-over images (`handoff.sav`, `handoff-ahead.sav`), the new slot files
  (T1342) and `write_image` write a new file beside the target and rename it over the target, so a reader sees the
  old file or the new one, never a partly written one.
- `game_save::read_image` reads a short file again for up to about 0.3 s before refusing it (a file an older build
  is still writing).
- `launcher::install::data_dir` joins `.local` and `test-room` separately (the path no longer mixes `/` and `\`;
  Windows read both the same, so this changed nothing else).

## Evidence

- Private run folder `%USERPROFILE%\kh2-issues-out\steam-save-import\dc-repro\` (`run.ps1`, a copy of the owner's
  Disney Castle hand-over image, runs `before1` and `after*`).
- Before (build of 16:44, `before1`): one unattended landing (KH2RW_WM_AUTOPLAY_LAND, KH2RW_CHAIN) printed the
  `jump` / `field_start` pair 30 times, once per fade frame; that run's read happened to be whole.
- After (`after1`, the new build): the same landing printed one `jump` / `field_start` pair and the room decoded.

## Checks

- cargo build -p main and the release launcher build: PASS. rustfmt on the changed files: PASS. Clippy
  -p save -p visual -p main --no-deps: no finding in the changed files (four in files other threads have open).
- Unattended Disney Castle landing before/after: PASS (above). Landing by a person at the pad: NOT RUN.

## Uncertainty

- The owner's exact empty read was not reproduced (it depends on timing); the repeated writes that cause it were.

## Verdict

PASS at build level and in an unattended landing (one hand-over, the room loads).

## Next

Other parts' exit blocks that run during the fade (the event player's `then_map` start) only ask for the next part
again and do not write files; they were left as they are.
