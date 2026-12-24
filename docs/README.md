<h1 align="center">Documentation</h1>

<p align="center">
  <b>Every guide, reference and record in the project, by what you want to do.</b>
</p>

<p align="center">
  <a href="../README.md">README</a> ·
  <b>Documentation</b> ·
  <a href="folder-guide.md">Folder guide</a> ·
  <a href="CURRENT-STATE.md">Current state</a> ·
  <a href="milestones.md">Roadmap</a> ·
  <a href="controls.md">Controls</a> ·
  <a href="mods.md">Mods</a>
</p>

New here? Read [ARCHITECTURE.md](../ARCHITECTURE.md) for the layout of the repository, then the rules in [AGENTS.md](../AGENTS.md).

| I want to | Read |
|---|---|
| Play | [Controls](controls.md) · [Mods](mods.md) · [Linux](LINUX.md) · [Android](ANDROID.md) |
| Make a mod | [Modding: start here](modding/README.md) |
| Change the code | [Folder guide](folder-guide.md) · [Contributing](../CONTRIBUTING.md) |
| See what is done | [Current state](CURRENT-STATE.md) · [Roadmap](milestones.md) · [Task records](tasks/README.md) |

## Start here

[Folder guide](folder-guide.md): common edits, Rust terms, naming rules and old-to-new paths.

| File | Purpose |
|---|---|
| [CURRENT-STATE.md](CURRENT-STATE.md) | What each part of the game does and what is unfinished |
| [fidelity-contract.md](fidelity-contract.md) | Scope and what counts as established (P00) |
| [milestones.md](milestones.md) | Roadmap status and work queue |
| [progress/](progress/README.md) | The generated progress report |
| [unknowns.md](unknowns.md) | Open evidence and decisions |
| [rust-rewrite-priorities.md](rust-rewrite-priorities.md) | Which systems matter most, in order |
| [developer-tools.md](developer-tools.md) | Command line programs for inspecting the installed game |
| [supported-builds.md](research/supported-builds.md) | Builds that may be selected, with their identity |
| [source-and-release-policy.md](research/source-and-release-policy.md) | What may be read, stored and distributed (P01) |
| [source-manifest-schema.md](research/source-manifest-schema.md) | Schema v1 of the source manifest written by `source` |
| [environment.md](research/environment.md) | Measured development environment (P03) |
| [references.md](research/references.md) | Primary sources for public technical claims |
| [decisions/](decisions/) | Architecture decisions, one file per decision |

## Playing and modding

| File | Purpose |
|---|---|
| [controls.md](controls.md) | Keyboard and controller |
| [mods.md](mods.md) | Installing and making mods |
| [modding/](modding/README.md) | Code mods: tutorial, cookbook, API reference |
| [mod-template/](mod-template/README.md) | A folder to copy for a new mod |
| [LINUX.md](LINUX.md) | Building and running on Linux |
| [ANDROID.md](ANDROID.md) | The Android port |

## Performance

| File | Purpose |
|---|---|
| [baseline.md](perf/baseline.md) | Speed before any optimization |
| [results.md](perf/results.md) | Before and after each round of work |
| [Faster loads, simpler Rust and sharper graphics](perf/load_and_render_review.md) | Loading, code design and MSAA review with [runnable Rust examples](perf/load_examples.rs) and a measurement plan |

## Research notes

These describe evidence gathered from the installed build and from pinned public sources. Each note links to the task records that produced its evidence.

| File | Subject |
|---|---|
| [package-inspection.md](research/package-inspection.md) | BAR package structure |
| [image-inspection.md](research/image-inspection.md) | Image (IMGD, BC3) research |
| [model-inspection.md](research/model-inspection.md) | Model, texture and motion structure |
| [managed-inspection.md](research/managed-inspection.md) | Static managed-code research |
| [native-inspection.md](research/native-inspection.md) | Bounded static and live native research |
| [bridge-inspection.md](research/bridge-inspection.md) | Bridge qualification between native and managed evidence |
| [abilities-growth-combos.md](research/abilities-growth-combos.md) | Abilities, growth and combo modifiers |
| [enemy-roster-actions.md](research/enemy-roster-actions.md) | Enemies, their actions and motions |
| [movement-feel-1to1-plan.md](research/movement-feel-1to1-plan.md) | Movement and combat feel |
| [tool-compatibility.md](research/tool-compatibility.md) | Pinned tool and architecture audit (P05) |
| [tool-prerequisites.md](research/tool-prerequisites.md) | Prerequisites checked before each tool runs |

Ledgers (CSV): [asset-coverage.csv](research/asset-coverage.csv), [content-ledger.csv](research/content-ledger.csv), [language-ledger.csv](research/language-ledger.csv).

## Tasks

[tasks/](tasks/) holds one record per unit of work (T001 onward). Each record has an ID, a gate, its evidence locations and a verdict. The format is in [AGENTS.md](../AGENTS.md#task-records).

[tasks/README.md](tasks/README.md) is an index of every record; add new ones with `tools/New-TaskIndex.ps1`.

## Release

[Publishing a release](release/publishing.md): the steps, and what the launcher's updater needs.

[release/](release/) holds the [provenance note](release/provenance.md), the dependency inventory and the third-party licence files that accompany the dependencies.

## Scenarios

[scenarios/](scenarios/) holds scenario evidence. See [scenarios/README.md](scenarios/README.md) for the format.

## Superseded

- [repo-reorganization-plan.md](repo-reorganization-plan.md) is a historical proposal. T129 supersedes its code layout; use [folder-guide.md](folder-guide.md) for current paths.
