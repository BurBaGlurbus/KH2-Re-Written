# T724 — Phone controls: Easy and Emulator layouts, taps in menus, camera speeds, phone-only settings

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-15. burba asked in the project thread to "make the mobile ui and controls way more adept and
better, make use of touch for certain things like clicking on things, ez layout or emulator layout, camera speed
settings, make sure these settings are only on mobile"; the coordinator briefed the details. Gate: none advanced; no
game rule changes. Prerequisites: T604-T606 (the Android port and its touch controls). Build identity: worktree
branch `mobile-touch-ui` from local `main` at `ba315345`, package 0.1.2, Rust 1.99.0, NDK r28c. Source: the selected
Steam KH2FM build, read only by the desktop preview runs below, each validated as usual.

Private evidence, outside Git: preview captures and logs in `%USERPROFILE%\kh2-mobile-out\` (`easy-field`,
`emu-field`, `easy-camp`, `settings`), copies of the captures in `.local\mobile-touch\` of the main checkout, and the
build and check logs there.

## Changes

- `visual::touch_settings` (new): the phone's settings and the one copy the process uses.
  - Touch Controls (Auto / On / Off, moved here from `touch_controls`), Touch Layout (Easy / Emulator), Button Size
    (60-150%), Button Opacity (20-100%), Touch Camera (Drag / Stick), Drag Speed, Drag Vertical Speed, Stick Camera
    Speed (25-500%), Invert Camera X and Y.
  - Every field defaults through serde, so older `launcher.json` files read unchanged. They are saved there, beside
    Touch Controls; a change on the camp's Settings screen is written there too (`touch_controls::save_from_menu`).
  - `available()`: Android, or the desktop with `KH2RW_TOUCH_PREVIEW=1`. Only then do the rows appear, in the
    launcher's settings and on the camp's Settings > Controls page (after Keyboard Setup, `settings::TOUCH_ROWS`).
    Desktop settings files and pages are unchanged.
- `touch_controls` (rewritten around the T606 pad):
  - **Easy layout** (the default): a floating stick resting above the command deck; a big Attack (Cross) in the
    corner with Jump (Circle), Action (Triangle) and Guard (Square) round it; Lock (R1), Magic (L1), Menu (Start).
    Buttons carry words.
  - **Emulator layout**: the T606 pad (D-pad, face buttons, L1/L2/R1/R2, Select, Start), with its stick moved above
    the deck.
  - Both scale with Button Size from the corners and fade with Button Opacity. Both keep inside `SAFE`: Android's
    content rectangle plus 2% at the sides and 1% at the bottom (`android::safe_area`).
  - **Menus**: a part's touch code calls `hold_menu` while a menu has the screen. The next frame shows only OK
    (Cross), Back (Circle), Menu (Start) and Prev / Next (L2 / R2, the Settings pages), and a swipe steps the D-pad
    once per 7% of the height: up and down, or across. Taps (up within 0.5 s, moved under 4%) are handed to the part.
    `zone` marks rectangles where a finger is a tap and not the stick. `press` makes short presses through the
    virtual pad: 45 ms down, 40 ms up, at most one at a time.
  - **Camera**:
    - Drag: in the field, it feeds the PC version's mouse-look (`CameraRig::mouse_counts`, about 12 counts per 1% of
      the height, times the Drag speeds), so a fast drag turns fast. Elsewhere it moves the right stick.
    - Stick: a floating right stick at the Stick Camera Speed.
    - Invert X/Y apply to both.
    - On Android, the Stick Camera Speed and inversion also scale a Bluetooth pad's right stick.
  - **Resize fix**: the controls' camera now sits out a frame whose size disagrees with the window's other 2D
    cameras. Bevy 0.19 shares one depth buffer among a window's 2D cameras (`prepare_core_2d_depth_textures` keys it
    by target alone) and sizes it by the first. After a resize the menus' camera took the new size a frame before
    the controls' camera, and wgpu stopped the app ("Attachments have differing sizes"). This showed on a 1280x720
    window set to 2560x1080. A phone's window changes size when it turns.
- `test_room::room_touch` (new), the field's taps:
  - Command deck rows and submenu rows: a tap moves the cursor, and a tap on the cursor's row decides
    (`attack_queued`). A tap on the deck while a submenu is open goes back.
  - The reaction slot: a tap is Triangle (`rc_queued`).
  - Talk: a tap anywhere goes on (`advance_queued`).
  - The camp's lists: `Camp::touch_list` gives each row's anchor, the cursor, its step keys, and whether it is a
    Config/Settings list. A tap picks the row nearest in height; the cursor walks there one press at a time through
    the menu's own input, so sounds, scrolling and help follow. A tap on the cursor's row decides. On a Settings row,
    a tap steps the value Left or Right by the side tapped.
  - The Game Settings overlay gets the menu buttons and swipes.
  - The deck's tap bands are `CommandMenu::touch_rows`, measured on the drawn rows: from 35 units left of a row's
    base to 85 right, and from 10 above to 12 below.
- `title`: while its rows take input, the menu buttons and swipes. A tap on a row label moves the cursor, and a tap
  on the cursor's row decides. The rows come from the label quads, grouped by height. If the groups do not match
  the row count, taps are ignored and the swipe and OK still work.
- `android::touch_as_pointer` (launcher):
  - A tap clicks on release.
  - A drag scrolls like the mouse wheel, one row per 7% of the height.
  - On a phone the first tap picks a row and a second tap decides, so a stray tap never starts the game or quits.
- Launcher: the phone rows (sentence case, values in the gold tag). Confirm or Right steps a value forward, Left
  steps it back. `Item::tag` is now a `String`.
- Desktop preview aids: `KH2RW_TOUCH_LAYOUT=emulator` and `KH2RW_TOUCH_ZONES=1` (draws the tap zones).

Not done:
- Tapping an enemy to lock on.
- Taps on rows in the Game Settings overlay, the shop, the world map's menus and the journal. These keep the menu
  buttons, or the whole pad where no touch code marks a menu.
- A real Android cutout query (NativeActivity's content rectangle only; the manifest's fullscreen theme keeps the
  window out of a landscape cutout by default).

## Checks

Per the project's instruction, the full suite was not run; two small tests were added.

| Check | Result |
| --- | --- |
| `cargo fmt --all --check` | PASS |
| `cargo clippy -p main -p visual --all-targets --locked -- -D warnings` | PASS |
| `cargo clippy -p android -p main --lib --target aarch64-linux-android --release --locked -- -D warnings` | PASS |
| `cargo test --release --locked -p visual --lib touch_settings` (an old file reads with defaults; settings round-trip; clamping) | PASS (1 test) |
| `cargo test --release --locked -p main --lib touch_controls` (both layouts at every size and every set fit a 2340x1080 phone at 2.625x, keep apart, and hit their own buttons) | PASS (1 test) |
| `tools/Build-Android.ps1` | PASS: `target\android\KH2RW-debug.apk`, 75.0 MiB, copied to the desktop |
| Desktop preview, `--autoplay` field captures at 2560x1080 (`KH2RW_SETTINGS_FILE` window size 3), Easy and Emulator, tap zones drawn | PASS: both layouts draw; the deck's zones cover its four rows after calibration (first run: half a row high) |
| Desktop preview, `--badge-tour` camp | PASS: only Menu, Back and OK over the camp |
| Desktop preview, `--party-camp-tour` with `KH2RW_TOUR_KEYS` to Settings > Controls | PASS: the ten phone rows show with their values and help; row anchors of rows scrolled away are dropped |
| The same 2560x1080 run before the resize fix | FAIL then PASS: wgpu "Attachments have differing sizes" stopped the app until `follow_window` |
| Real taps, swipes and drags (preview runs are unattended) | NOT RUN |
| Anything on the phone | NOT RUN: waiting for burba |
| `cargo test --locked` (full), `cargo build --locked`, smoke run | NOT RUN by the project's instruction (one or two tests only); the release build of `main` passed |

## Uncertainty

- No tap was made by hand. The row maths were checked against captures and logged anchors, not by pressing. The
  camp's row match assumes each light sits 8.5 units above its row's middle, and that Settings choices start at x 146
  with their middle at x 319. These were measured on the top page and the Settings pages. Other camp lists (items,
  equipment, abilities) were not measured.
- The title's row grouping was not seen in a capture.
- The mouse-look scale (12 counts per 1%), the swipe step (7%), the tap limits and the Easy positions are first
  guesses for a thumb; they need the phone.
- On a 21:9 window the Easy buttons overlap the party's faces and Sora's gauge at the bottom right. Button Size and
  Opacity are the remedy for now.

## Verdict

PASS for the build, the checks above and the desktop previews. NOT RUN on the phone.

## Next

burba installs the APK and tries, in this order:
1. The launcher: tap to pick, tap again to decide, drag to scroll, and the new rows.
2. The Easy layout in the field, then the Emulator layout.
3. Tapping the command deck, a reaction command and talk.
4. The camp menu and Settings > Controls.
5. Camera drag and stick at a few speeds.

Then tune the numbers and add taps to the menus left out.
