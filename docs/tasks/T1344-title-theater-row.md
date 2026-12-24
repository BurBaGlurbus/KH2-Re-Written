# T1344: The sandbox title's Cutscenes row reads THEATER

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **Gate** | none (rewrite design; the sandbox title's fourth row is the rewrite's own) |
| **Owner** | burba (asked 2026-12-16: "instead of cutscenes make it Theater") |
| **Prerequisites** | T983 (the Cutscenes row and screen) |
| **Build/source identity** | local main after `1871752b`; the selected install validated by the launcher at start, as every run |

## What changed

- `source/visual/src/title.rs` (`continue_row`): the fourth row of the
  sandbox title, BACK's place on the four-row layout, drew CUTSCENES spelled
  from letters cut out of other labels. It now draws the title art's own
  THEATER label: the whole THEATER band of title.2ld image 8 (texel rows
  81..101) over BACK's quad, so the letters, spacing and colours are the
  original label's. Lit and dim rows both use it, and the lit row's echo is
  the layout's own, as on the other rows.
- `source/main/src/cutscene_menu.rs`: the screen the row opens has the
  heading THEATER. Its two choices keep their names ("In-engine
  cutscenes", "Video cutscenes"); module, event, setting and path names stay
  as they were.

## Evidence

Private, outside the checkout:
the private `steam-save-import\theater-row.png` (title
rows, THEATER lit) and `theater-screen.png` (the screen's heading), from an
unattended release run (`KH2RW_TITLE_PRESSES` / `KH2RW_TITLE_CAPTURES`,
no real input) on a copy of test saves.

## Checks

| Check | Verdict |
|---|---|
| rustfmt on the two files | PASS |
| `cargo clippy -p visual --no-deps -D warnings` | PASS |
| Release launcher build (`tools/Build-Launcher.ps1`) | PASS |
| Unattended title run: rows, THEATER lit, the screen opened | PASS |
| A test for the row label | NOT RUN (none exists; the suite is trimmed) |

## Uncertainty

None about the label: it is the art's own THEATER. The row still opens the
rewrite's Cutscenes screen (choice of in-engine Theater or movies), not the
game's Theater list directly.

## Verdict

PASS.

## Next task

None.
