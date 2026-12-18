# Environment Lab Blind Single-Use Lockbox Verdict (`envlab-stacked-egglog-rsi-lockbox-v1`)

- Decision: **NO_ADVANCE** (`monotone_gen0_lt_gen1_lt_gen2 = false`)
- Trajectory (`48` blind tasks, `240` hidden VM tests): Gen-0=`48/48` -> Gen-1=`48/48` (net `+0`, p1=`1.000e0`) -> Gen-2=`48/48` (vs Gen-1 net `+0`, p1=`1.000e0`; vs Gen-0 net `+0`, `0/4` pos cohorts, p1=`1.000e0`)
- Ablation & Quad-Hybrid: Gen-2 1-form=`36/48`, Gen-2 Quad-Hybrid (`Qwen3-8B`)=`48/48`
- Forged claims (all arms): `0` | Models: `RWKV7-G1j-1.5B-20260831`, `Qwen3-8B` on `NVIDIA GB10`
