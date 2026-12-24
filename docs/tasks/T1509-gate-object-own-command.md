# T1509: A gate object's own command raises the gate's signal (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1509 |
| **Gate** | P11 story progression (#221, item 2: steps played instead of stood in) |
| **Owner** | Claude for burba (story thread, worktree story-221a) |
| **Prerequisites** | T1497, T1506 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); the exe's dispatcher as decompiled for T1506 (private, outside the checkout); KH2RW from local main at fe3b49c6 plus T1508 and this change (test build `binW`) |

## Fault

Space Paranoids, the Game Grid's terminal (step 894): "Go To The Tournament" was offered, the
drive pressed it, and nothing came of it; the press was taken again every ten ticks until the
stand-in raised the signal. A player pressing Triangle there got the same.

## Cause

A fault of the game. The area lists the terminal as a gate, and the object has a script, so the
room makes it as an actor too. The actor's own shape won the command slot from the gate's. The
press then went the way of an enemy's command, to the actor's script, which does nothing with
it.

The exe's dispatcher [O, read for T1506] decides by the command's row: a row that executes
0x7f raises the signal of the target's record and does nothing else, whatever the target is.

## Change

- `reaction_command.rs`: a taken command whose row executes 0x7f, owned by an actor, asks for
  the gate with that command nearest the actor (within 100 units).
- `room_simulate.rs`, `room_state.rs`, `room_launch.rs`: that request is answered as a gate's
  own (its signal, the world screen when the signal opens one).

## Steps and evidence

Logs are private, outside the checkout.

- Chain runs from step 892 (`sg1` on `binR`, `sn3` on `binW`): the command was taken once, the
  world screen 87 opened, its row was chosen, the answer's signal was raised; the next two gates
  of the walk (895, 896) went by play as before.

## Checks

| Check | Verdict |
| --- | --- |
| Step 894's terminal opens its screen on one press | PASS (`sg1`, `sn3`) |
| Other gates that are actors too | NOT RUN (not listed) |
| `rustfmt --check` on the files | PASS |
| `cargo clippy -p main` | PASS for these files (9 older warnings elsewhere) |
| Tests | NOT RUN (owner's rule: covering tests only; no kept test covers this path) |
| The terminal watched in the installed game | NOT RUN |

## Uncertainty

- The exe takes the signal from the target object's own record. The rewrite looks the gate up by
  command and place; two gates with one command within 100 units of one actor would take the
  nearer.
- An actor with a 0x7f command and no gate by it now does nothing on a press (before: its script
  got the press).

## Verdict

PASS at the level of runs `sg1` and `sn3`.

## Next

T1510.
