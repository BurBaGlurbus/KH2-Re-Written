# T1101 — The Land of Dragons missions screen's model (#196)

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-12-03, requested by burba through the project's coordinator ("keep working on issues").
Gate: menus (P19 work) in the test room only; no gameplay gate moves. Prerequisites: T453 (the world screens), the
journal's and the shop's model target (`journal_model`). Build identity: local `main` at `1ab42c58` plus this
change, Rust 1.99.0 Windows MSVC, a `perf-diag` release build in a target folder outside the checkout (another
thread's uncommitted made-cutscene and player edits were in the working tree; this change touches none of their
files). Source: the selected Steam KH2FM build, validated at each run; the install was only read.

Private evidence (outside the checkout): a plain-Ghidra headless pass on a read-only project copy
(`research\issues-pass-20261202\out\g196q\` .. `g196x\`: FUN_14030e040, FUN_1402feb20, FUN_1402ff480,
FUN_1402ff890, FUN_1402ff8b0, FUN_1402ff940, FUN_1402ffa30, FUN_1402ffa50, FUN_1402ff970, FUN_1402a17f0,
FUN_1403001b0, and the floats at 0x1405bb364, 0x140623bac, 0x1405b1a00, 0x140623bc8, 0x1405b84c0, 0x1405b3a48);
a throwaway listing of the shop table's model rows, not committed (`%USERPROFILE%\kh2-issues-out\pass-20261202\
shoprows_tmp.rs`); the runs `runs\mu1` .. `mu4` with their captures.

## What the game does

FUN_14030e040 (the `mu_mi.2ld` screen's build) adds a Tz::MenuObj model:

- The paste is at priority 0x7538 (FUN_1402ffba0).
- FUN_1402feb20 makes slot 0 with:
  - object 0x43f (flag 0x20000000);
  - motion 0x86, variant 2;
  - projection offset (0xb8, 0x1b9).
- The slot's angles and depth:
  - +0x858 = -345.0 (FUN_1402ffa50);
  - +0x840 = 8.0 (FUN_1402ff890);
  - +0x844 = 32.0 (FUN_1402ff8b0).
- FUN_1402ff940 ties the model to the info window's layout task. FUN_1403001b0 removes the model once that task is
  gone.
- FUN_1402ff480 sets 0x87 as the slot's second motion.

FUN_1402feb20 clears the slot's angle vector (+0x840..) and its translation (+0x850.., w 1). FUN_1403001b0 builds the
model's matrix:

- the angles times a degrees-to-radians constant, as Euler angles (FUN_1401aae60);
- then the translation (+0x850: x, y = the shop's drop, z = the depth);
- then the scale (+0x860).

The shop's own call (FUN_1402a17f0) confirms what each field is. It sets 0 at +0x840, 20 at +0x844 (the rewrite's
shop turn) and -40 / 80 at +0x854 (the shop's drop). It sets its row's height at +0x858, which is the depth the
rewrite already uses. Shop rows place their models at offsets such as (138, 301) with depths around -600, so the
soldier's (184, 441) at depth -345 is in the same range.

While FUN_1403001b0 runs the slot:

- the first motion loops;
- after a random 10 to 29 time units, the second motion plays once, then the first motion again.

## Changes

- `world_menu::RowMenu` asks for the model on `mu_mi` (object 0x43f, motion 0x86).
  - Its `model_view` gives the offset, the turn 32, the tilt 8 and the depth -345.
  - The view takes the info window's alpha.
  - The screen draws the model target's quad after the info texts and before the rows. `Sheet::Model` maps to the
    journal's model sheet.
- `journal_model::update` poses a world screen's model as it poses the journal's and the shop's.
- `journal::ModelView::tilt` (the +0x840 angle) turns the model about X after its turn. The journal's pages and the
  shop pass 0.

## Checks

| Check | Result |
|---|---|
| `cargo clippy -p visual -p main --all-targets --locked -- -D warnings`; `rustfmt --check` on the touched files | PASS |
| `perf-diag` release build | PASS |
| mu00 (`area-mu00-n.json`): the missions screen opened at 200 (`KH2RW_TOUR_WORLD_MENU=200:4f`, `KH2RW_TOUR_MENU_FLAGS=2`), Down at 400, Cancel at 500 (`--party-camp-tour` keys) | PASS, run `mu4`. The model (Shang) stands at the bottom right over the help scroll from 330 on, facing left, with the three missions listed. Down moves the cursor with the model still in place, and the screen closes at 531 |
| The first build (`mu1`) | Showed no model: the screen's request was dropped once its load had started. The host now keeps asking while the screen has a model (`mu3`, `mu4`) |
| Compared with the installed game | NOT RUN |
| Full test suite | NOT RUN (project rule: only the checks a change needs) |

## Uncertainty

- The angles' order (X before Y) and the tilt's sign are inferred (marked in the code); 8 degrees makes little
  difference to the picture.
- The second motion (0x87) is not played: the model loops 0x86 only. The game plays 0x87 now and then at random.
- The model keeps full alpha while the screen's layout slides out, and is gone when the screen ends. The game's model
  goes when the info window's layout task ends; whether it fades with that window was not read.
- No capture of the original screen was compared.

## Verdict

PASS for the change: the missions screen shows its model.

## Next task

Other world screens that place menu models in the same way (callers of FUN_1402ff940: FUN_140308c10, FUN_14030a2a0,
FUN_14030bca0) were not looked at.
