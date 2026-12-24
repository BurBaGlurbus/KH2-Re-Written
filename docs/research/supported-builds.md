<h1 align="center">Supported builds</h1>

<p align="center">
  <b>Which copies of the game may be selected, and how a build gets approved.</b>
</p>

<p align="center">
  <a href="../../README.md">README</a> ·
  <a href="../README.md">Documentation</a> ·
  <a href="../fidelity-contract.md">Fidelity contract</a> ·
  <a href="source-and-release-policy.md">Source policy</a> ·
  <b>Supported builds</b> ·
  <a href="../release/provenance.md">Provenance</a> ·
  <a href="../release/publishing.md">Publishing</a>
</p>

> [!WARNING]
> No build is qualified for gameplay yet. Candidate Steam app 2552430 / manifest build 15194255 / configured language english is under inspection. Names and Steam metadata do not establish edition or unmodified status.

## Observed files

Observed KH2 candidate set: `KINGDOM HEARTS II FINAL MIX.exe` and `Image/dt/kh2_{first,second,third,fourth,fifth,sixth}.{hed,pkg}`. Shared dependencies, replacement resources, language/font/music/movie closure and runtime edition must be measured. These names are the first installed sample layout, not a universal Steam assertion.

## Adding a supported build

`source` writes schema v1 private manifests and always returns `quarantined_unqualified`. No product path starts gameplay. To add a supported profile, record vendor verification history, full required-file SHA-256 set, source identity, edition/language coverage, parsed archive validation and reference-launch evidence.

Changed content must get a new profile or an unsupported result; never update an old manifest to conceal drift.
