# T1508: A mission's hold on the battle state ends with the mission and with the area (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1508 |
| **Gate** | P11 story progression (#221, item 2: steps played instead of stood in) |
| **Owner** | Claude for burba (story thread, worktree story-221a) |
| **Prerequisites** | T1497 (the drive takes talks and gates by play), T1507 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); the exe read with plain headless Ghidra (private, outside the checkout); KH2RW from local main at fe3b49c6 plus this change (test build `binW`) |

## Fault

Thirty steps of the walk had a talk or gate that the story drive asked for by play and lost, so
its stand-in raised the signal. At two of them nothing was ever offered: Atlantica's first talk
(step 401) and the Sandlot's notice (step 1029). A player in those rooms got no command either.

## Cause

Two faults of the game.

- A mission whose record has bit 0 set holds the battle state for as long as it runs. [O] The
  rewrite kept that hold in `battle_style` and never let go of it: after the mission's end the
  state stayed on until the room was left for another program. A command whose row has flag bit
  4 clear is not offered in a battle [O, traced before], so the notices' "Examine" and any
  other field-only command stayed away. [I] The battle music reads the same state.
- The reactions' search took the battle state as on whenever the test room's own Shadow existed,
  switched off or not. A loaded game has it switched off, so every story room counted as a
  battle for that search.

What the exe does [read here]:

- The mission's start sets the state to 2 when the record's bit 0 is set (two start routines).
- A mission routine [I: its end; it clears the mission's running bit and is reached only through
  the mission's function table] calls the routine that sets the state to 0 and lets the enemies
  decide it again.
- The routine that starts an area [I: by the routines it calls] sets the state to 0.
- A script's command cage sets the state to 2 by the same routine as the record's bit.

## Change

- `boss.rs`: the mission's end sets `battle_style` to 0 and drops the script's command cage; the
  cage is read from the script only while the mission has not ended.
- `room_area.rs`: an area load does the same.
- `reaction_command.rs`: the search's battle input counts the room's Shadow only while it is
  switched on.

## Steps and evidence

Logs are private, outside the checkout.

- A log of the battle state's parts at the two steps (builds `binU`, `binV`): no enemy, no party
  attack, no limit, no cage; `battle_style` 2, left by the mission before it.
- Chain runs on `binW` with the test room's Shadow kept out, as a loaded game has it: `sm1` from
  step 1028 (the notice's "Examine" offered, taken by the drive, the talk raised the signal) and
  `sm2` from step 400 (Atlantica's "Talk" offered and taken).

## Checks

| Check | Verdict |
| --- | --- |
| Step 1029's notice is offered and taken after the mission before it | PASS (`sm1`) |
| Step 401's talk is offered and taken after the mission before it | PASS (`sm2`) |
| The exe's routines: start sets 2 on bit 0, the reset at an area's start | PASS (decompiled) |
| That the routine releasing the state is the mission's end | NOT RUN (its callers are a table; read as the end by what it clears) |
| Field music after a flagged mission ends | NOT RUN |
| The whole walk on this change | NOT RUN (the unbroken runs `ung14`, `ung15` are on builds before it) |
| `rustfmt --check` on the files | PASS |
| `cargo clippy -p main` | PASS for these files (9 older warnings elsewhere) |
| Tests | NOT RUN (owner's rule: covering tests only; no kept test covers this path) |
| The rooms watched in the installed game | NOT RUN |

## Uncertainty

- The moment the exe lets go: the rewrite does it when the end code comes; the exe's routine may
  run a few frames later, at the mission's removal.
- A mission that ends and starts again at once (a cup's rounds) takes the hold again at its
  start; not watched here.
- My short test runs start their first room without a loaded game, so the test room's Shadow is
  in it. Those runs need `KH2RW_NO_TEST_SHADOW=1` to show what a loaded game shows.

## Verdict

PASS at the level of runs `sm1` and `sm2`.

## Next

T1509 (a gate object's own command), T1510 (the drive's walk round a talk or gate).
