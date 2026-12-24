# T1070 — Two-skin enemy models load with their textures in battle

[Documentation](../README.md) · [All task records](README.md) · [Folder guide](../folder-guide.md)

Owner Claude, 2026-11-28, asked through the project coordinator on behalf of the cutscenes thread
(T990 made `read_textures` read texture containers whose first word is -1, two skins; the enemy
catalog still refused them). Gate: presentation of enemies (P19/P20 work); no gameplay gate
moves. Prerequisites: T990. Build: branch `wt/two-skin` (local `main` `4193e5be` + this change) in
the worktree `../KH2FinalRewrite-skin` with its own target directory; release for the runs.
Source: the selected Steam KH2FM build 15194255, validated at each run; the install was only read.

## Change

| Change | Where |
|---|---|
| `load_entry_kind` no longer marks a model whose single `tim_` starts with -1 as geometry-only; it loads textured through the reader T990 extended (first skin) | `main/src/test_room/enemy_catalog.rs` |

## Runs

Private run folder `%USERPROFILE%\kh2-issues-out\enemy-rc-t1060\` (`bossrun_png.sh`, captures
kept in `runs/<name>/`), `KH2RW_AREA_ENEMIES=1 KH2RW_ENEMY_BOSSES=1`, 900 ticks.

| Run | Build | Result |
|---|---|---|
| `skB-he` (he19 btl201, Hades B_HE030) | main `5a0a5b3d` | preview status "Source tim_ uses the disabled/custom -1 profile … geometry-only"; capture 05 shows Hades as a flat pale silhouette |
| `skA-he` | this change | no such status; capture 05 shows Hades textured (robe, skin); no script fault |
| `skB-bb` / `skA-bb` (bb11 btl72, B_BB100 and B_BB130) | before / after | neither flagged the -1 profile; one other actor there has no `tim_` at all (unchanged); no fault |

## Checks

- `cargo fmt --all --check`, `cargo clippy -p main --all-targets --locked -- -D warnings`: PASS.
- Tests: NOT RUN (the project keeps two tests; neither covers this).

## Uncertainty

- Nothing was compared with the installed game running; only the first skin is shown (when the
  game shows the second is T990's open item).
- The other two-skin models (M_EX500*, Hercules' battle models, F_AL070, F_TR020, the Dark Thorn's
  variants) were not looked at in a battle; the bb11 Dark Thorn model was not a -1 container.

## Verdict

PASS for the slice: Hades fights textured.
