<h1 align="center">Scenario evidence</h1>

<p align="center">
  <b>What each comparison with the original game must record.</b>
</p>

<p align="center">
  <a href="../../README.md">README</a> ·
  <a href="../README.md">Documentation</a> ·
  <a href="../fidelity-contract.md">Fidelity contract</a> ·
  <a href="../research/source-and-release-policy.md">Source policy</a> ·
  <a href="../research/supported-builds.md">Supported builds</a> ·
  <a href="../release/provenance.md">Provenance</a> ·
  <a href="../release/publishing.md">Publishing</a>
</p>

Private records: `scenario_id`, `source_build_id`, `edition`, `text_language`, `display_and_input`, `save_identity`, `initial_state`, timestamped `inputs`, `reference_evidence`, `port_build_id`, exact `comparison`, `result`, `first_divergence`, `limits_and_next_action`. Captures, saves and actual state remain in external private research storage; this directory holds sanitized scenario definitions/results.

No game reference scenario has passed. Required initial scenarios: title launch, language availability, one room traversal, one controlled fight, one save round-trip. Define the actual initial state after reference boot; no made-up game trace is accepted.
