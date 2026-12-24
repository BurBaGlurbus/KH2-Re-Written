# T1245: How Beast's Castle's servants climb the BB12 steps to lamp 3 (research)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

| | |
|---|---|
| **ID** | T1245 |
| **Gate** | P11 story progression (#189) |
| **Owner** | Claude for burba |
| **Prerequisites** | T1215 |
| **Build/source identity** | KH2FM Steam PC, the validated install (source manifest 02); local main at 0790a943 |

## Question

T1215 brought BB12_GIMMICK through with a tour aid (`KH2RW_TOUR_UNSTICK`)
that lifts Lumière (N_BB060_BTL) and Mrs. Potts (N_BB070_BTL) up the two
steps before lamp 3. The question here is how the game itself gets them up.

## Findings

1. The collision, read straight from bb12's COCT (type 6), has two sheer
   steps between x 1100 and 2100:
   - Each is one wall polygon, attribute 0x1f2, in mesh group 0. The walls
     are at z 450 (floor 300 to 430) and z 160 (430 to 560).
   - Each floor is attribute 0x3f1.
   - The COCT has seven attributes in all. No polygon there takes one
     class and not another, and nothing ramps between the floors.
2. The servants' map body is the collision table's first kind-0 entry:
   radius 90, height 90, offset 115, mode 0. That is Sora's body. Type 9
   clears the class bits (class 0).
   - Under the ported solver (FUN_1403b9090), a grounded body steps up
     about as high as its offset (115). Its sphere centre sits 115 above
     the feet, and a wall whose top is below the centre becomes an edge
     the sphere rides over.
   - Airborne, the sphere has to clear the step edge by its radius. The
     feet would have to rise about 105 above the lower floor.
3. Lumière's `move_pass` hops when the next path node is more than 350
   away horizontally. The hop is 1:55 with height 42 and speed 11.
   - In the air it steers at speed 11 (1:111).
   - The hop's height path is FUN_1403cb100 / FUN_1403cb360: sin(sin)
     up to +0xfc above +0xf8, the take-off height (FUN_1403cbd30). The
     apex is 42.
   - Otherwise he walks (`move_hosei`). His script has no other climb.
4. Mrs. Potts has an act `help_jump`. `move_help` picks it when her zone tag
   (1:145, `touch_zone`) is 174 or 175:
   - Zone 174 covers the top floor. Zone 175 covers the floors at 300 and 430
     up to x 1259, so the west end of the steps.
   - The act is a 42-high hop with speed 1. It sets one move request at
     take-off: 1:111 at speed 130, toward the next point of her path 111,
     unnormalised in height.
   - The request lasts one tick (FUN_1403b4980). In the rewrite it gives
     a velocity of about 13 that then decays, as a run with a temporary
     trace showed (`JUMP ... spd=130 vel≈13`).
5. Under the ported jump and solver, neither servant can get up a
   130-unit step. Lumière's hop clears 42, and Mrs. Potts' help hop adds
   only horizontal speed.

## What is left open

- [U] What the game does at these steps. The candidates:
  - The exe's air step keeps the 130 request longer than one tick (the
    per-tick clear may not apply in the jump mode).
  - A climb in the solver's airborne floor probe that the port lacks.
  - The game never needing them up the steps, by a route the scripts
    choose.
- Watching the installed game at this mission would settle it: NOT RUN.
  The scripts do not settle it.
- The T1215 tour aid stays. It is a test aid, not game behaviour.

## Evidence

- bb12's map read with a private script; positions and attributes as
  above. The map file stays in private storage.
- Runs t204j (no lift aid; Lumière hops at x 1630, z 540, floor 300, at
  the foot of the first step until the run ends) and t204k (the T1215
  aids, `KH2RW_JUMP_PUTS` trace in a private build only). The logs are
  private.
- Disassembly of N_BB060_BTL and N_BB070_BTL (acts `move_pass`,
  `move_hosei`, `help_jump`, `move_help`). Decompilations FUN_1403cbb00,
  FUN_1403cb100, FUN_1403cb360, FUN_1403cbd30, FUN_1403b87e0 and
  FUN_14042fae0, made with headless Ghidra. All are private.

## Checks

- No code change. `cargo` checks: NOT RUN (not needed).
- Comparison with the installed game: NOT RUN.

## Verdict

BLOCKED: the scripts and the traced physics do not show how the servants
climb. It needs an observation of the installed game, or a trace of the
exe's jump mode with the move request.

## Next

Light Cycle and the parked Port Royal CA03 and Disney Castle Minnie escort
missions, as the brief allows.
