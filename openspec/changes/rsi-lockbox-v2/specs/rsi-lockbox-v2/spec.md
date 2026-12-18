# Protected Single-Use External Lockbox v2 Requirements

## Requirement: disjoint fresh lockbox population (`envlab-nontrivial-lockbox-v2`)

`envlab-nontrivial-lockbox-v2` SHALL contain `8 x 24 = 192` `nontrivial_local_vs_remote` episodes generated from cohort seeds `482199201..482199208` (`rust_parity_defer = true`, `timeout_ms = 1000`, `budget = 58`, `max_events = 4096`) with exact 50/50 subregime balance (`96` `remote_needed`, `96` `local_needed`) and `192` unique `normalized_parent` digests.

### Scenario: strict zero overlap against v1 and exclusions v63

`envlab-nontrivial-lockbox-v2` SHALL have `0` `normalized_parent` overlap and `0` `scenario_id` overlap against `populations/envlab-nontrivial-lockbox-v1/` (`382199201..382199208`) and `0` `normalized_parent` overlap against `weight_compiler_exclusions_v63.json` (`16,894` excluded IDs). Manifests, code, and docs SHALL contain zero `/home/` paths.

### Scenario: exact balanced baseline verification

On `envlab-nontrivial-lockbox-v2`, independent checker verification against `protected/envlab-nontrivial-lockbox-v2/sealed_contracts.json` and `reference_traces.json` SHALL reproduce:
- `rules`: `96/192` (`50.0%`) multi (`96/96` `local_needed`, `0/96` `remote_needed`) and `192/192` (`100.0%`) solo;
- `always_prefer_request`: `96/192` (`50.0%`) multi (`0/96` `local_needed`, `96/96` `remote_needed`) and `192/192` (`100.0%`) solo;
- `0` false accepts, `0` false rejects, all adversarial controls passed, and all checker mutants killed.

## Requirement: sealed-to-consumed single-use lockbox ledger

`populations/envlab-nontrivial-lockbox-v2/lockbox_ledger.json` SHALL be committed with `status = "sealed"`, empty consumption fields, and `population_id = "envlab-nontrivial-lockbox-v2"`.

### Scenario: valid first consumption and hard replay refusal on temporary copy

Given a temporary copy of the sealed `lockbox_ledger.json`, `environment-lab grade-rsi-submission` SHALL accept the first valid submission, emit a zero-leak aggregate verdict and `COMPLETE` marker, and atomically update the temporary ledger entry to `status = "consumed"`. Any second replay (same or renamed `lockbox_id`) SHALL fail with `rc != 0`, leave the ledger unchanged, and create no output directory.

### Scenario: tamper resistance on ledger status

Changing a `"consumed"` ledger entry's status to `"sealed"` (while consumption metadata fields remain non-empty) or to any unrecognized status (such as `"open"`) SHALL be rejected by `LockboxLedger::from_json_bytes`.

### Scenario: preservation of existing v1 lockbox and build files

`Cargo.toml`, `Cargo.lock`, `flake.nix`, `flake.lock`, `populations/envlab-nontrivial-lockbox-v1/`, `protected/envlab-nontrivial-lockbox-v1/`, and `evidence/` SHALL remain byte-for-byte unchanged, and the committed `populations/envlab-nontrivial-lockbox-v2/lockbox_ledger.json` SHALL remain `status = "sealed"`.
