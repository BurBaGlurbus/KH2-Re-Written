# T1526: A mission's script knows who hit Sora (#221)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1526 |
| **Gate** | P11 story progression (#221) |
| **Owner** | Claude for burba (story thread) |
| **Prerequisites** | T1525 (the full story run whose logs show the fault) |
| **Build/source identity** | KH2RW from local main at 3943e5ab plus this change (and other threads' uncommitted work in the same checkout); the supported Steam KH2 Final Mix exe for the reading |

## Fault

A mission's OBJ_DAMAGE handler reads the damage record the game gives it (`FUN_1403ce740`):
+0x14 is the struck object and +0x10 the attacker. For hits on Sora the rewrite answered 0 for
the attacker. Three of the Land of Dragons' missions ask that object's type (trap 1:213), which
faults on 0, and the script then stopped with `script fault ... Memory(0)` on every later tick:

| Step | Mission | Faults in the full run `ung20` |
| --- | --- | --- |
| 302 | MU02_MS103B | 2245 |
| 310 | MU03_MS104 | 887 |
| 327 | MU09_MS108 | 888 |

The mission ends still came (another of its threads raises them), so the story went on. What
stopped is the handler's own work: the mission's answer to Sora being hit.

## Change

The hit's attacker (its object in the scripts' list) goes with the amount and the attack type
from the hit to the mission. It stays 0 for an attacker that is not in the list (another
player's hand-over).

## Checks

| Check | Result |
| --- | --- |
| Step 302 played (`fa2`) | PASS: 21 hits on Sora, no fault; the mission ends with 7 |
| Step 310 played (`fa3`) | PASS: 17 hits on Sora, no fault |
| `rustfmt --check`, `cargo check -p main` | PASS for the touched code |
| `cargo clippy -p main` | NOT RUN by itself (it runs with T1527) |
| Played by hand | NOT RUN |
| Test suite | NOT RUN (project rule) |

Evidence: private run folders `ung20`, `fa2`, `fa3`.

## Uncertainty

- What the handler does with the type (it looks like the morale the hit costs) was not compared
  with the original beside it.

## Verdict

PASS at run level. Next: T1527, the fights one by one.
