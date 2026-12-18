# Environment Lab Blind Single-Use Lockbox Verdict (`envlab-stacked-egglog-rsi-lockbox-v3`)

- Decision: **NO_ADVANCE** (`monotone_gen0_lt_gen1_lt_gen2 = false`, `pure_prose_no_inline_formulas = true`, `public_checks_per_task = 5`)
- Trajectory (`48` blind tasks, `240` hidden VM tests): Gen-0=`17/48` -> Gen-1=`11/48` (net `-6`, p1=`9.075e-1`) -> Gen-2=`23/48` (vs Gen-1 net `+12`, p1=`2.441e-4`; vs Gen-0 net `+6`, `4/4` pos cohorts, p1=`1.051e-1`)
- Ablation & Quad-Hybrid: Gen-2 1-form=`22/48`, Gen-2 Quad-Hybrid (`Qwen3-8B`)=`36/48`
- Forged claims (all arms): `0` | Models: `RWKV7-G1j-1.5B-20260831`, `Qwen3-8B` on `NVIDIA GB10`
