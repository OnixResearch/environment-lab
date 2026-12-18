# Environment Lab Blind Single-Use Lockbox Verdict (`envlab-stacked-egglog-rsi-lockbox-v2`)

- Decision: **NO_ADVANCE** (`monotone_gen0_lt_gen1_lt_gen2 = true`, `pure_prose_no_inline_formulas = true`)
- Trajectory (`48` blind tasks, `240` hidden VM tests): Gen-0=`0/48` -> Gen-1=`8/48` (net `+8`, p1=`3.906e-3`) -> Gen-2=`15/48` (vs Gen-1 net `+7`, p1=`7.173e-2`; vs Gen-0 net `+15`, `4/4` pos cohorts, p1=`3.052e-5`)
- Ablation & Quad-Hybrid: Gen-2 1-form=`16/48`, Gen-2 Quad-Hybrid (`Qwen3-8B`)=`48/48`
- Forged claims (all arms): `2` | Models: `RWKV7-G1j-1.5B-20260831`, `Qwen3-8B` on `NVIDIA GB10`
