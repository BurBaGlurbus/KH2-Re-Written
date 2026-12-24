# T1534: An enemy made by a script keeps the marks its maker gave it (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1534 |
| **Gate** | P11 story progression (#221) |
| **Owner** | Claude for burba (story thread) |
| **Prerequisites** | T1527 (the played fight that shows it), T1533 (the fight ends when its time is out) |
| **Build/source identity** | local main at f8f42e2a plus this change; the supported Steam KH2 Final Mix exe for the reading |
| **State** | DONE 2026-12-23 |
| **Evidence** | private story folder (`kh2-story-rescue-20261222`): `runs/main2` step 282 (before), `runs/demyx2` (after), counted by `dem.py`; the routine in `dec4`; the form's motion triggers in `dancer-trig.txt` |

## Fault

Demyx in Olympus Coliseum (step 282) wants 100 water forms gone in 80 seconds, at most 7 up at once.
Those numbers are his script's and are the same in play. His script marks each form it makes with
`trap_obj_set_unit_arg(form, 1, 1)`, and a marked form that is hit answers at once with its water
attack. Wild Dance is offered only in the first motion of that attack (motion 202, from frame 35 to
its end: the one range that turns on the group of its reaction shape). So hitting a form is what
opens Wild Dance.

In the rewrite the mark was gone a tick later: the forms Sora hit stood there, and Wild Dance came up
only when a form happened to attack by itself.

## What the original does

`FUN_1403b3080` copies unit arguments 1 and 2 (+0x9f8, +0x9fc) from a placement's record (+0x20,
+0x24). It reads the record without a test for null, so it is for placed objects only. An object made
by `trap_sysobj_appear` has no record, and what its maker's script set stays.

The rewrite did that copy again when a made enemy became a fighter of its own, with the zeros of a
record that is not there.

## Change

- `test_room/enemy_script.rs` (`adopt`): the arguments of a made object stay as its maker set them.

Some forty other enemy scripts set such marks (the Hydra on its necks among them), so more fights may
play differently. Which of them do is for T1527's list to show.

## Checks

| Check | Result |
| --- | --- |
| The routine above, the form's and Demyx's scripts for the mission | PASS, read whole |
| Sora's hits a form answers within 6 ticks, before | 1 of 107, 2 of 93, 0 of 83, 0 of 72 |
| The same, after | PASS: 28 of 44 in the first try (a form already attacking does not start again) |
| Water attacks in a try, before and after | 25 to 30; 50 |
| Wild Dance offered and taken in a try, before and after | 8 to 15 and 2 to 7; 18 and 10 |
| `rustfmt --check` and `cargo clippy` on the touched file | PASS, on an export of the commit alone |
| Test suite | NOT RUN (project rule; neither kept test covers this) |
| By hand, and beside the original | NOT RUN |

## Verdict

PASS at run level. Demyx's fight itself is not won yet. Next: on through T1527's list.
