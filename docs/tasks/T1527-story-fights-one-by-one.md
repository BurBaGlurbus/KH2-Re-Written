# T1527: The story's fights, one by one, won by playing (#221)

- ID: T1527
- Gate: P11 story progression (#221)
- Owner: Claude for burba (story thread)
- Prerequisites: T1522 (checkpoints), T1525 (the full run the list comes from), T1526, T1528
- Build/source identity: test exes built from local main with this aid and other threads'
  uncommitted work in the same checkout; the latest, `KH2RW-fcb`, has the fixes to T1559.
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
He casts Fire with three fighters close around him, or with one of Demyx's water forms beside him
(fire ends one at once, by their script; there he keeps his MP for it, neither healing by Cure nor
going into Valor Form, which has no magic), and at anyone near him while he has no Cure to keep the
MP for. He lets each Wild Dance play to its end. Shut in Zexion's book he takes the command that
leads out when a page has it, and turns the page when it has not. When something
stands between him and the fighter he looks for the way round over the room's floor
(`test_room/story_path.rs`). On the Light Cycle he takes every turn offered and rides beside the
rider he is after; the cycle waits for one who has fallen behind (a test aid, no button of the game
does that). He walks to a computer of the Dataspace wherever its Freeze shows from. With no fighter near he leads Minnie: on to the end of her walk while
she is near, back to her when she is not, and he calls her. A fight
he falls in is tried four times in all, with a different rhythm each time; where the mission failed
on its clock or gauge he guards less from then on. The time limit is the
list's own; an unattended room's usual end does not cut it short.

The run script ends for good when the game's window is closed by hand.

## Results

The latest result of each fight. "Time" is in game ticks, 60 to a second; HP is at the end, of the
most he has.

<!-- results -->
86 of 220 tried: 81 won, 4 lost, 1 not finished.

| Step | World | Mission | Latest result | Time | HP |
| --- | --- | --- | --- | --- | --- |
| 13 | Twilight Town |  | won | 415 | 20/20 |
| 14 | Twilight Town |  | won | 1091 | 20/20 |
| 18 | Twilight Town | TT14_MS109 | won | 1101 | 18/20 |
| 19 | Twilight Town |  | won | 1682 | 20/20 |
| 58 | Twilight Town | TT04_MS301 | won | 1175 | 19/20 |
| 61 | Twilight Town |  | won | 2402 | 20/20 |
| 64 | Twilight Town | TT34_MS304 | won | 19283 | 19/20 |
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
| 240 | Beast's Castle | BB05_MS104A | won | 19907 | 20/30 |
| 241 | Beast's Castle | BB05_MS104B | lost | 22363 | 0/30 |
| 252 | Olympus Coliseum |  | won | 453 | 35/35 |
| 254 | Olympus Coliseum | HE05_MS102 | won | 3977 | 21/35 |
| 259 | Olympus Coliseum | HE07_MS103 | lost | 4099 | 0/35 |
| 282 | Olympus Coliseum | HE17_MS105 | lost | 920 | 0/35 |
| 285 | Olympus Coliseum | HE08_MS106 | won | 3632 | lowest 6/35 |
| 288 | Olympus Coliseum | HE08_MS107 | won | 4611 | 32/35 |
| 291 | Olympus Coliseum | HE18_MS108 | won | 22438 | 21/40 |
| 296 | Land of Dragons |  | won | 821 | 40/40 |
| 298 | Land of Dragons | MU02_MS103A | won | 1623 | 40/40 |
| 302 | Land of Dragons | MU02_MS103B | won | 3593 | lowest 31/40 |
| 307 | Land of Dragons | MU01_MS103C | won | 3743 | 39/40 |
| 310 | Land of Dragons | MU03_MS104 | won | 970 | 39/40 |
| 313 | Land of Dragons | MU05_MS105 | won | 4948 | 40/40 |
| 316 | Land of Dragons | MU07_MS106 | won | 3771 | 23/40 |
| 324 | Land of Dragons | MU08_MS107 | won | 7285 | 27/40 |
| 327 | Land of Dragons | MU09_MS108 | won | 3531 | 40/45 |
| 342 | Hollow Bastion |  | won | 1240 | 45/45 |
| 353 | Disney Castle | DC02_MS100 | won | 3872 | 45/45 |
| 356 | Disney Castle | DC00_MS101 | won | 4604 | 33/45 |
| 367 | Timeless River | WI01_MS101 | won | 2312 | 45/45 |
| 371 | Timeless River | WI04_MS102C | won | 3754 | 15/45 |
| 376 | Timeless River | WI05_MS102D | won | 3420 | 24/45 |
| 380 | Timeless River | WI06_MS102B | won | 5055 | 39/45 |
| 384 | Timeless River | WI07_MS102A | won | 2723 | 45/45 |
| 389 | Timeless River | WI02_MS103 | won | 7967 | 45/45 |
| 392 | Timeless River | WI03_MS104 | won | 11742 | 50/50 |
| 411 | Port Royal |  | won | 2092 | 38/50 |
| 414 | Port Royal | CA02_MS103 | won | 2212 | 50/50 |
| 420 | Port Royal | SHIP_BATTLE | won | 1430 | 49/50 |
| 421 | Port Royal | SHIP_BATTLE | won | 2843 | 50/50 |
| 426 | Port Royal | CA09_MS104 | won | 3772 | 38/50 |
| 429 | Port Royal | SHIP_BATTLE | won | 1792 | 29/50 |
| 433 | Port Royal | CA07_MS105 | won | 4788 | 47/50 |
| 437 | Port Royal | CA03_MS106 | won | 18317 | 50/50 |
| 441 | Hollow Bastion |  | won | 1488 | 80/90 |
| 464 | Hollow Bastion | HB34_FM_ZEX | won | 20352 | 56/90 |
| 468 | Port Royal | CA10_MS107 | won | 5475 | 21/50 |
| 471 | Agrabah |  | won | 1581 | 43/50 |
| 491 | Agrabah | AL10_MS102 | won | 4531 | 37/55 |
| 495 | Agrabah | AL03_MS103 | won | 14617 | 50/50 |
| 506 | Pride Lands | LK05_MS101 | won | 3531 | 55/55 |
| 523 | Pride Lands | LK02_MS102 | won | 10807 | 22/60 |
| 525 | Pride Lands | LK14_MS103 | won | 17233 | 55/55 |
| 532 | Halloween Town |  | won | 7650 | 55/55 |
| 539 | Halloween Town | NM06_MS102 | won | 4013 | 49/55 |
| 557 | Twilight Town | TT04_MS901 | won | 10780 | 55/55 |
| 560 | Hollow Bastion | HB33_FM_LEX | won | 8920 | 62/90 |
| 597 | Space Paranoids | TR02_MS102A | won | 4122 | 50/60 |
| 603 | Space Paranoids | TR03_MS103 | won | 6327 | 30/65 |
| 611 | Space Paranoids | TR04_MS104 | won | 25952 | 34/60 |
| 622 | Hollow Bastion | HB20_MS401 | won | 4626 | 60/60 |
| 626 | Hollow Bastion | HB07_MS402 | won | 8777 | 65/65 |
| 639 | Hollow Bastion | HB04_MS403 | lost | 2604 | 25/65 |
| 640 | Hollow Bastion | HB16_MS404A | won | 1760 | 65/65 |
| 648 | Hollow Bastion | HB17_MS405 | not finished | 30000 | 35/65 |
| 656 | Beast's Castle | BB04_MS201 | won | 5545 | 47/65 |
| 663 | Hollow Bastion | HB38_FM_MAR | won | 22381 | 60/90 |
| 683 | Space Paranoids | TR07_MS203 | won | 6334 | 70/70 |
<!-- /results -->

## Game faults found by it

| Step | Fault | Fixed in |
| --- | --- | --- |
| 58 | Hits that do no damage were not counted, so the first Dusk's fight never ended | T1530 |
| 240 | The living door swallowed Sora and never let him go | T1531 |
| 241 | Dark Thorn's grab never let go of Sora, and its throw did not reach the wall | T1532 |
| 282 | Out of time, Demyx's mission failed and nothing followed: the fight went on for good | T1533 |
| 389 | What Pete throws from his boat stood still, could not be struck and offered nothing | T1544, T1546 |
| 389 | A crate Sora parried did not come loose to be sent back at Pete | T1547 |
| 389 | The boat's crane never swung out | T1548 |
| 389 | Quick presses on the crane cut Sora's own swings short | T1550 |
| 389 | The boat kept its heading when its motion turned it, so the crane swung to the wrong place | T1549, T1551 |
| 389 | Pete was hit again while his script says he can't be, and the crane never let Sora go | T1553 |
| 353, 356 | A beaten enemy went on offering Finish after its script had taken its commands away | T1554 |
| 376 | The platform the fight is on fell to the room's floor instead of hanging on its cables | T1556 |
| 376 | Sora was not tossed into the air with the enemies after a cable is cut | T1555 |
| 376 | An enemy thrown off the platform and made again counted twice, so beating everybody ended nothing | T1557 |
| 392 | Hit in mid-throw, Pete stood in his shell for good | T1545 |
| 392 | The scenes never switched the room, and Sora and Pete fell out of the fourth, whose floor was missing | T1552 |
| 491 | No blow did any damage to a Silver Rock, so the fight could not be won | T1558 |
| 506 | Rodeo never put Sora on the enemy, and neither came out of it again | T1559 |
| 603 | Freeze lay behind the computers, outside the arena, so the fight could not be won | T1560, T1561 |

Not faults: the lock-on stays on the possessed chandelier of step 240 when it is out of reach (the
original keeps it while any target shape of it is live); Hades cannot be hurt in step 254, where
the goal is the exit; Dark Thorn's chandelier (step 241) is a ride his script means Sora to take;
Zexion's book (step 464) replaces the commands by its own until Sora finds the way out.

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

Demyx's water forms (step 282) end at once by the blows their script names (fire, reaction commands,
another form's blow) and by no other: seen in play in every case, so no fault. The time runs out on
the test player, which left its MP unused. With the MP kept for Fire the best tries were 93 of 100
(step 282) and 41 of 50 (step 639).

Cerberus (step 259) was won before T1560 while he hung in his jump act from tick 1800 on, his HP
falling under blows he did not answer. Played again after it he jumps, turns, bites and breathes
through the whole fight, his three Evade commands (38, 39, 41) came up in a row and were taken, and
he beat the test player four times (best 155 of 436 HP left). No fault is seen in him; the test
player stands in his bites. The Grim Reaper (step 468) was won again.

The Solar Sailer (step 683) failed twice on its gauge, which fills faster the more the enemies on
board weigh together, by its script, and was won on the third try.

The Light Cycle race (step 597) was lost as long as the test player missed a turn: it hits the wall. It
was won on the first try with every turn taken.

The 1000 Heartless of step 648 were not finished in 30000 ticks: 202 were beaten and Sora never
fell. Whether the test player alone is that slow has not been looked into.

The morale of step 307 falls from 100 to nothing in a minute and the mission is cleared by the
defeats: the test player first lost to the tents in its way, then won in 3743 ticks.

Suspected, not shown: Shan Yu (step 327) stood in `mode_revenge_boss` from tick 1994 on, at his
least HP and unhurt by every blow, in one try; the next try was won. With `KH2RW_AREA_DEBUG` on, the
log now names what each scripted fighter's act waits for (`act_waits`), to catch it again.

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
