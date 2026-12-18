# Environment Lab Blind Single-Use Lockbox Verdict (`envlab-zero-chk-sym-lockbox-v3`)

- Decision: **NO_ADVANCE**
- Zero-Check Contract: `public_checks_per_prompt = 0` (`4 x 8 = 32` tasks)
- Candidate `arm_x7_cross_model_spec_canon`: **0/32** (`accepted=0 abstained=32 precision_on_accepted=1.0000 false_consensus=0 forged_claims=0`)
- vs Root `arm_x7_raw_inkling_480`: net `+0`, `0/4` positive cohorts (`0` negative), stratified exact 1-sided `p = 1.000e0`, McNemar 1-sided `p = 1.000e0`
- Model & Engine: `Inkling-2-Mini-UD-Q4_K_M.gguf + Qwen/Qwen3-8B (BF16 safetensors)` (`llama.cpp llama-server (-np 4) + swarm-cuda ResidentQwen3Encoder (B=8)` on `NVIDIA GB10`, `max_new_tokens = 480`)
