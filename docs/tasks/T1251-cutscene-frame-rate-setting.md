# T1251: A Cutscene Frame Rate row on the Graphics page

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

- ID: T1251
- Gate: the event player's presentation and the settings file; no gate moves
- Owner: Claude for burba, 2026-12-10 ("do the cutscnee framerate option lowk", after T1250's report offered it)
- Prerequisites: T1250
- Build/source identity: local `main` at `32e70931` plus this change, built over the working tree's uncommitted
  cutscene work (other threads'); the release `KH2RW.exe` built from it on 2026-12-10; the selected Steam KH2FM
  build, validated at each run; the install was only read
- Private evidence (outside the checkout): runs and settings copies in `%USERPROFILE%\kh2-cutscene-out\opt\`

## Built

- `visual::settings`: `Settings::cutscene_rate` (saved in `kh2fm-settings.json`; a file without it, or with a value
  not offered, reads as Monitor) and the Graphics page's "Cutscene Frame Rate" row after Motion Smoothing:
  - Monitor (the default): T1250's rule, the refresh rate of the window's monitor on an even beat;
  - Frame Rate: the Frame Rate setting's cap, as in the field (V-Sync and Unlimited set no cap);
  - 30, 60, 120, 144 or 240 FPS.

  Graphics API moves one row down (`GRAPHICS_API_ROW` 13). It is Mythril Studio's "Cutscene frame rate" (display,
  30, 60 or a typed rate), with the Frame Rate choice added.
- `cutscene::pacing::rate` reads the settings file the rooms keep (`KH2RW_SETTINGS_FILE` first, else the data
  folder's) and reads it again within half a second of a change. An unattended run reads none unless
  `KH2RW_SETTINGS_FILE` names one, and keeps 60. `KH2RW_EVENT_RATE` still overrides. `KH2RW_EVENT_FPS` (the picture
  hold) is unchanged.

[rewrite design] The original has no such setting.

## Checks

| Check | Result |
|---|---|
| `rustfmt --check` on the touched files; `cargo clippy -p main` shows no warning in them | PASS |
| `cargo build -p main --bin KH2RW --release --locked` over the working tree | PASS |
| tt19 613 unattended with a copy of the owner's settings and the row at 30: the cap 30, frames about 33.7 ms | PASS at the log |
| The same at Frame Rate (the owner's custom cap 60): the cap 60 | PASS at the log |
| The same at Monitor: even_rate's cap (60 here: the unattended window presents at about 60, T1250) | PASS at the log |
| The file changed from 30 to Frame Rate during a scene: the cap went from 30 to 60 at event frame 168.6 | PASS at the log |
| The row seen and stepped in the camp's Config page by a person | NOT RUN |
| Unit tests | none added (the suite is kept small by the owner's rule) |

## Uncertainty

- The row was not looked at in the camp menu; the page builds its rows from `Settings::rows`, which scrolls a long
  page, so the extra row should show and step like the others.
- Rates above 60 are still unseen (T1250).

## Verdict

PASS at build and unattended-run level; the menu by a person NOT RUN.

## Next

- burba sets the row in the camp's Config > Graphics and plays a scene from the CUTSCENES row.
