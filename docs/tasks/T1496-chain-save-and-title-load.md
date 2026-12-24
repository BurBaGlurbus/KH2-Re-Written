# T1496: [Test aid] The chain test saves the clear on the Ending screen and loads it from the title (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1496 |
| **Gate** | P11 story progression (#221, item 2: after-game save and load for real) |
| **Owner** | Claude for burba (story thread, worktree story-221a) |
| **Prerequisites** | T1466 (the chain's reload of the clear), T323-T329 (game saves), T500 (ending) |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); KH2RW from local main at 369a0211 plus T1495 and this change (test builds `binY`, `binZ`) |

## Question

After the staff roll the chain test kept the clear and started the field itself (T1466). Can the
run go the way a player does: Save on the Ending screen, to the title, LOAD, the saved file?

## Change

All of it is the test aid's; a played game is unchanged.

- `save_files.rs`: a chain test started on a room keeps that room's three paths, and
  `KH2RW_CHAIN_TITLE=<title config>` names the title's config. `chain_flow` answers the hand-overs a
  directly started part has no flow for: "Title" (the title part) and "Load" (the room on the saved
  file). `host.rs` asks it when no flow is set.
- `ending.rs`: with the title config set, the Ending screen's Save is answered by presses every
  40 ticks from tick 300: Decide, or Left first when the Overwrite question stands on No. Without
  the config T1466's reload stays.
- `title.rs`: `--autoplay-load <dir>`: presses by the title's state, not by fixed ticks (the rows
  become active only when the music has decoded): Down until the LOAD row, Decide, then Decide in
  the file list.

## Steps and evidence

Chain runs from step 972 (the last fight) with the story drive, a private save folder and
`KH2RW_CHAIN_TITLE`. Logs are private, outside the checkout (runs `sv1`, `sv2`).

- `sv1` (first build, title presses at fixed ticks): the clear was saved in slot 0 and the title
  showed the Theater row (the clear was read), but Down came before the rows were active, Decide
  opened NEW GAME's question, and the title ran to its end. Load failed. This is why the presses
  now go by state.
- `sv2`: Ending screen: Save list, "the clear saved in slot 0". Title: Down to LOAD, Decide, file 0
  loaded, the room started at the save's place (eh18). The drive then went back to the ending's
  world for the secret movies' steps (see Uncertainty), reached the Ending screen again, and saved
  over the file through the Overwrite question (Left, Decide). The second title load went on into
  the after-game (steps 985, 986).

## Checks

| Check | Verdict |
| --- | --- |
| Save on the Ending screen into an empty file | PASS (`sv1`, `sv2`) |
| Save over a file through the Overwrite question | PASS (`sv2`) |
| Title LOAD reads the file and starts the room at the save's place | PASS (`sv2`); FAIL in `sv1` before the presses went by state |
| Whole run from New Game through this path | NOT RUN here (the unbroken run's record) |
| `rustfmt --check` on the touched files | PASS |
| `cargo clippy` | NOT RUN |
| Tests | NOT RUN (owner's rule: covering tests only; no kept test covers these paths) |

## Uncertainty

- With a private save folder no Steam saves are imported, so the file list holds only the run's own
  file. A list with other files in it was not run.
- The ending was played twice in `sv2`: the drive took the secret movies' steps (977, 979) as still
  to do, because their flags are set only when the movies were earned. The earlier shortcut did the
  same. T1498 has the drive pass them once the clear is in the save.

## Verdict

PASS (test aid) at the level of run `sv2`.

## Next

T1497 (the drive plays talks, gates and lock-ons); T1498.
