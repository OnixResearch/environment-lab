# Protected Single-Use External Lockbox v4 Requirements

## Requirement: disjoint fresh lockbox population (`envlab-nontrivial-lockbox-v4`)

`envlab-nontrivial-lockbox-v4` SHALL contain `8 x 24 = 192` `nontrivial_local_vs_remote` episodes generated from cohort seeds `682199201..=682199208` (`rust_parity_defer = true`, `timeout_ms = 1000`, `budget = 58`, `max_events = 4096`), `scenario_id = envlab-nt4-c{c}-e{e:02}`, exact 50/50 subregime balance, and `192` unique `normalized_parent`, `scenario_id`, and `scenario_hash` values.

### Scenario: zero overlap against exclusions v65 and lockboxes v1..v3

`envlab-nontrivial-lockbox-v4` SHALL have `0` `normalized_parent` overlap against `weight_compiler_exclusions_v65.json` (`17,278` IDs) and `0` `normalized_parent`, `scenario_id`, and `scenario_hash` overlap against the committed v1, v2, and v3 manifests, recorded in `disjointness_audit` with the SHA-256 of every source. Committed artifacts SHALL contain zero host-local home paths.

### Scenario: exact balanced baselines

Independent checker verification SHALL reproduce `rules` `96/192` multi (`96/96` `local_needed`, `0/96` `remote_needed`) and `192/192` solo, `always_prefer_request` `96/192` multi (`0/96` `local_needed`, `96/96` `remote_needed`) and `192/192` solo, `0` false accepts/rejects, all controls passed and all mutants killed; `qualify-rsi-checker --population-dir populations/envlab-nontrivial-lockbox-v4 --sealed-dir protected/envlab-nontrivial-lockbox-v4` SHALL pass.

## Requirement: sealed single-use ledger

`populations/envlab-nontrivial-lockbox-v4/lockbox_ledger.json` SHALL be committed with `status = "sealed"` and empty consumption fields. Grading a temporary copy SHALL consume it once; any second or renamed replay SHALL exit `1`, create no output directory and leave the ledger unchanged. The committed ledger SHALL remain byte-identical.

### Scenario: preservation

`Cargo.toml`, `Cargo.lock`, `flake.nix`, `flake.lock`, all prior `populations/*`, `protected/*`, and `evidence/*` directories SHALL remain byte-for-byte unchanged.
