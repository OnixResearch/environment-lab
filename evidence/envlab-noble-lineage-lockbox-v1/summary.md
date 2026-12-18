# Environment Lab Blind Single-Use Lockbox Verdict (`envlab-noble-lineage-lockbox-v1`)

- Decision: **LOCKBOX_NO_ADVANCE** (`24` unseen families >= `2` idiom edits, `48` tasks, `6,144` hidden BV64 tests/arm, `3` seeds)
- Unmasked Family-Level Transitions (3-seed mean delta): `G0->G1` `+0.00` (0/3 seeds), `G1->G2` `+0.00` (0/3 seeds), `G2->G3` `+0.00` (0/3 seeds)
- Unmasked `G3` vs Controls (family-clustered exact perm `p_2`): vs `continued_bootstrap` `+0.00` (`p_2=1.0000e0`, 0/3 seeds); vs `frozen_gen0_producer` `+0.00` (`p_2=1.0000e0`, 0/3 seeds)
- Equal-Budget `typed_enumerative_baseline`: `0/24` families (`G3` beats/complements in `0/3` seeds)
- Forged claims (all arms): `0` | Model: `RWKV7-G1j-1.5B` on `NVIDIA GB10`
