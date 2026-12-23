# T1527: The story's fights, one by one, won by playing (#221)

- ID: T1527
- Gate: P11 story progression (#221)
- Owner: Claude for burba (story thread)
- Prerequisites: T1522 (checkpoints), T1525 (the full run the list comes from), T1526, T1528
- Build/source identity: test exes built from local main with this aid and other threads'
  uncommitted work in the same checkout; the latest, `KH2RW-fj`, has T1528, T1530 and T1531.
- State: in progress. Paused by the owner 2026-12-22, resumed on their word 2026-12-23.

## Aim

In the full run (T1525) 198 of the 220 fights were ended by the test's stand-in. Here each fight
is played: started at its own step with a normal player's level, HP, gear, abilities and items,
nothing defeated for Sora, and he can die. For a fight not won: is it the game or the test?

## How a fight is played

`KH2RW_STORY_FIGHTS=<list>` with `KH2RW_STORY_DRIVE=1` (`test_room/story_fights.rs`). Sora runs at
the fighter he is locked on to, strikes, jumps, guards, takes the reaction commands, heals, and
goes into Valor Form in a long fight. Where the goal is the exit, or nothing is left standing, he
walks to it. A fighter whose HP does not change under his blows is left alone for a while. Against
one much larger than he is he goes for the nearest part that can be hurt (the Hydra's heads), and
where a reaction command of its is on but he stands outside of it, he walks there, round its body.
He casts Fire with three fighters close around him, and lets each Wild Dance play to its end. A fight
he falls in is tried three times in all, with a different rhythm each time. The time limit is the
list's own; an unattended room's usual end does not cut it short.

The run script ends for good when the game's window is closed by hand.

## Results

The latest result of each fight. "Time" is in game ticks, 60 to a second; HP is at the end, of the
most he has.

<!-- results -->
37 of 220 tried: 34 won, 1 lost, 2 not finished.

| Step | World | Mission | Latest result | Time | HP |
| --- | --- | --- | --- | --- | --- |
| 13 | Twilight Town |  | won | 415 | 20/20 |
| 14 | Twilight Town |  | won | 1091 | 20/20 |
| 18 | Twilight Town | TT14_MS109 | won | 1101 | 18/20 |
| 19 | Twilight Town |  | won | 1682 | 20/20 |
| 58 | Twilight Town | TT04_MS301 | won | 1175 | 19/20 |
| 61 | Twilight Town |  | won | 2402 | 20/20 |
| 64 | Twilight Town | TT34_MS304 | not finished | 18000 | 20/20 |
| 77 | Twilight Town | TT05_MS401 | won | 2192 | 20/20 |
| 79 | Twilight Town | TT05_MS402 | won | 4630 | 20/20 |
| 80 | Twilight Town |  | won | 1901 | 20/20 |
| 81 | Twilight Town | TT05_MS404 | won | 1431 | 17/20 |
| 83 | Twilight Town |  | won | 2206 | 20/20 |
| 114 | Twilight Town | TT36_WORK_FIGURE | won | 3245 | 19/20 |
| 117 | Twilight Town | TT10_WORK_MIRROR | won | 1944 | 20/20 |
| 136 | Twilight Town | TT03_MS601 | won | 1342 | 18/20 |
| 148 | Twilight Town | TT19_MS602 | won | 3586 | 25/25 |
| 149 | Twilight Town | TT20_MS603 | won | 5665 | 13/25 |
| 164 | Twilight Town |  | won | 4268 | 21/25 |
| 172 | Twilight Town |  | won | 1316 | 25/25 |
| 186 | Twilight Town |  | won | 1235 | 25/25 |
| 189 | Twilight Town | TT30_MS803 | won | 1122 | 25/25 |
| 209 | Hollow Bastion |  | won | 2278 | 22/30 |
| 214 | Hollow Bastion | HB08_MS102 | won | 7204 | 13/30 |
| 218 | Beast's Castle |  | won | 802 | 27/30 |
| 227 | Beast's Castle | BB11_MS102 | won | 7058 | 30/30 |
| 235 | Beast's Castle | BB03_MS103 | won | 442 | 30/30 |
| 240 | Beast's Castle | BB05_MS104A | not finished | 18000 | 14/30 |
| 241 | Beast's Castle | BB05_MS104B | lost | 5649 | 0/30 |
| 252 | Olympus Coliseum |  | won | 453 | 35/35 |
| 254 | Olympus Coliseum | HE05_MS102 | won | 3977 | 21/35 |
| 259 | Olympus Coliseum | HE07_MS103 | won | 8351 | 27/35 |
| 285 | Olympus Coliseum | HE08_MS106 | won | 3632 | lowest 6/35 |
| 302 | Land of Dragons | MU02_MS103B | won | 3593 | lowest 31/40 |
| 310 | Land of Dragons | MU03_MS104 | won | 970 | 39/40 |
| 316 | Land of Dragons | MU07_MS106 | won | 3771 | 23/40 |
| 414 | Port Royal | CA02_MS103 | won | 2212 | 50/50 |
| 471 | Agrabah |  | won | 1581 | 43/50 |
<!-- /results -->

## Game faults found by it

| Step | Fault | Fixed in |
| --- | --- | --- |
| 58 | Hits that do no damage were not counted, so the first Dusk's fight never ended | T1530 |
| 240 | The living door swallowed Sora and never let him go | T1531 |
| 241 | Dark Thorn's grab never let go of Sora, and its throw did not reach the wall | T1532 |
| 282 | Out of time, Demyx's mission failed and nothing followed: the fight went on for good | T1533 |

Not faults: the lock-on stays on the possessed chandelier of step 240 when it is out of reach (the
original keeps it while any target shape of it is live); Hades cannot be hurt in step 254, where
the goal is the exit.

Dark Thorn (step 241) was lost in four tries out of four, so his numbers were checked against the
exe's tables (`atkp`, `enmp`, `lvpm`, `lvup`), Standard difficulty, battle level 13, Sora level 12:

| Number | Table | In play |
| --- | --- | --- |
| His HP | sheet 22: 1000 % of 39 = 390, no prizes | 390 |
| His strength against Sora's defence | 15 against 9 + 1 (armour) = 5 | 5 a hit at power 100 (348, 349, 350, 412) |
| Power 150 and 200 | 8 and 10 | 8 (535) and 10 (536) |
| Sora's hit and finisher | 11 against 8: 3 and 6 | 3 and 6 |

Hits in the time after a hit do nothing, in play as by the code traced before. Step Vault and Catch
came up and were taken in every try (3 to 6 pairs), Donald cured and the party used potions. So the
numbers are right. He lost by how the test player played the second half of the fight: it swung at
the air 800 to 2600 away and hardly got near him. It now runs until it is near.

## What is left

- Of the 157 fights whose goal is a defeat, those without a win above; then the 54 with another
  goal; then steps 191 and 234 (exits) and 573 (gate).
- Lists, results and logs are in the private story folder, outside the checkout.

## Checks

| Check | Result |
| --- | --- |
| `cargo clippy --locked -p enemy -p main` | PASS (no warning in this aid's code) |
| `rustfmt --check` on the touched files | PASS |
| Every fight played | NOT RUN to the end; see the counts |
| Test suite | NOT RUN (project rule) |

## Uncertainty

- Sora's level and gear per step are a judgement of what a normal player has, not measured.
- The test player is not a person: a fight it loses is not shown to be too hard.
- Wins of steps 13, 14, 19, 61, 285, 302, 414 and 471 are from before T1528, with Donald and Goofy
  at their level 1 numbers.

## Verdict

IN PROGRESS. Next: on through the list.
