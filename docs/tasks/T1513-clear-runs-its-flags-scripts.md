# T1513: The ending's clear sets its flags as every story flag is set (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1513 |
| **Gate** | P11 story progression (#221: one unbroken run from New Game to the walk's last step) |
| **Owner** | Claude for burba (story thread, worktree story-221a) |
| **Prerequisites** | the ending screen and its clear save; `Progress::set` (FUN_14039afc0 with the flag scripts and tail); T1507 to T1512 |
| **Build/source identity** | the Steam build the session validates; KH2RW from local main at ece52e82 plus this change (test build `binE2`) |

## Fault

Run `ung15` (New Game, one process, build through T1507) went through the ending, the Ending
save, the title's load of the clear save and the after-game to step 1222 of the walk's 1239,
then stood in the last fight's rematch until the room's unattended time ran out (exit 1). The
walk's steps 1223 to 1239 are the last fights played again from the clear save's place; the
drive found no step left, because every one of their flags was still set in the run's save.

The walk (`story_chain`) sets the clear's two flags with `Progress::set`, and the second one's
own script clears the last fights' flags and itself, which is why the walk has those fights
again. The live ending (`ending::write_clear`) wrote the two bits into the image and ran no
script.

## Evidence from the exe

FUN_14039ac40 (decompiled with plain Ghidra, kept privately) is two calls of FUN_14039afc0, one
for each clear flag, then the place's three bytes. FUN_14039afc0 is the story flag setter
`Progress::set` already translates: the bit, the flag's own script, then its tail. Nothing in
the routine writes a bit by itself.

## Change

- `area/loading.rs`: `story_progress(library)` is the part of `AreaSource::open` that builds a
  progress with the installed flag scripts and tables, taken out so the ending can use it;
  `open` calls it. No behaviour of `open` changes.
- `ending.rs`: `write_clear(progress, image)` reads the image's story state into that progress
  (`game_save::apply_progress`), sets the two flags with `Progress::set`, and writes the state
  back (`game_save::story_image`), then the place. The bit-only helper is gone. One line on
  stderr says how many flags the scripts cleared.
- `story_drive.rs` (test aid): a cleared game is told by either clear flag, since the second
  clears itself.

## Steps and evidence

Logs and saves are private, outside the checkout.

1. Run `sy1`: a chain run from step 971 on `binE2` through the last fight, the ending, the
   Ending save and the title's load, with the test room's Shadow kept out, 540 s.
2. The run's stderr: the scripts cleared 12 story flags; the clear flags stand set and clear.
3. The clear save's flag block read with a script: the eleven flags of walk steps 1223 to 1237
   are clear and the first clear flag is set. In `ung15`'s clear save (before the change) all
   of them are set.
4. The after-game went on from the title's load: steps 986 to 993 passed in the same run.

## Checks

| Check | Verdict |
| --- | --- |
| The exe's clear routine calls the full setter for both flags | PASS (decompile, private) |
| The clear save has the last fights' flags clear and the clear mark set | PASS (`sy1`, step 3) |
| Ending save, title load and the after-game's first steps still pass | PASS (`sy1`) |
| The last fights are played again from the clear save (steps 1223 to 1239) in an unbroken run | PASS (T1525, runs `pieceA` and `ung20`) |
| The Theater opens on a clear file (first clear flag) | NOT RUN (the flag is set as before) |
| Installed game compared | NOT RUN |
| `rustfmt --check` on the files | PASS |
| `cargo clippy -p main` | PASS for these files (9 older warnings elsewhere) |
| Tests | NOT RUN (owner's rule: covering tests only; no kept test covers the ending) |

## Uncertainty

- The image's item stock is not read into the progress for the two sets; the setter's tail
  looks at it only for the Torn Pages and Atlantica's chain, which the clear's flags do not
  touch.
- What else the two scripts write beside the flags (room programs, world map records) goes into
  the image through the same state write as any story flag's; it was not listed one by one.
- A clear save written before this change keeps the last fights' flags set.

## Verdict

PASS for the clear save's flags and the run through the title; the replay of the last fights in
one unbroken run is NOT RUN.

## Next

Run `ung19` to step 1239: the unbroken run's record.
