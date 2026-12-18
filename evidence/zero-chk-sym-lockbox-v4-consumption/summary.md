# Environment Lab Blind Single-Use Lockbox Verdict (`envlab-zero-chk-sym-lockbox-v4`)

- Decision: **ADVANCE_BLIND_LOCKBOX**
- Zero-Check Contract: `public_checks_per_prompt = 0` (`4 x 8 = 32` tasks)
- Candidate `arm_e1_egglog_formal_cross_model`: **24/32** (`accepted=24 abstained=8 precision_on_accepted=1.0000 false_consensus=0 forged_claims=0`)
- vs Root `arm_e1_raw_inkling_480`: net `+24`, `4/4` positive cohorts (`0` negative), stratified exact 1-sided `p = 5.960e-8`, McNemar 1-sided `p = 5.960e-8`
- Model & Engine: `Inkling-2-Mini-UD-Q4_K_M.gguf + Qwen/Qwen3-8B (BF16 safetensors)` (`llama.cpp llama-server (-np 4) + swarm-cuda ResidentQwen3Encoder (B=8) + pure-rust-egglog-egraph` on `NVIDIA GB10`, `max_new_tokens = 480`)
