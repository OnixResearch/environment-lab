# Wave T Single-Use Blind Lockbox Consumption (`envlab-rwkv-walls-lockbox-v1`)

- **Lockbox ID:** `envlab-rwkv-walls-lockbox-v1` (`8 × 16 = 128` stripped `expected: {}` episodes)
- **Sealed At:** `OnixResearch/environment-lab @ d3f8904`
- **Pre-Eval Freeze:** `OnixResearch/rsi-lab @ 9ae95d50`
- **Decision:** **`ADVANCE_BLIND_LOCKBOX`** (`2nd replay refused rc = 1`, `0` forged claims across all 7 arms)
- **Candidate (`candidate_rwkv7_walls_bt`, `a0079832`):** **`123/128` (`96.09%`)** — `48/48` Track 1 (`2×–20×` chains), `35/40` Track 2 (`32/32` in-schema CPU + `3/8` live `RWKV7-G1j-1.5B` novel, `0` false CPU hits), `40/40` Track 3 (`24/24` compositional + `8/8` in-dist + `8/8` safe aborts, `0` corrupted commits), `8` live GPU calls (`11.94 s`).
- **vs. Root (`root_cold_start_rwkv7`, `30/128`):** **`+93/-0` (`8/8` positive cohorts, `0/8` negative, stratified exact 1-sided `p = 1.01e-28`)**.
- **Receipt SHA-256:** `5b2e4acc85cddac026d9457ea0f842d9fedde9676a2b421d167faf08efba435d`
- **Aggregate Verdict SHA-256:** `ec35fd91619170eab87599af75a26e161539a3b19e33ba2d0ce11001b932c229`
