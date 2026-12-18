# Environment Lab Blind Single-Use Lockbox Verdict (`envlab-zero-chk-sym-lockbox-v6`)

- Decision: **ADVANCE_BLIND_LOCKBOX**
- Zero-Check Contract: `public_checks_per_prompt = 0` (`4 x 8 = 32` tasks)
- Candidate `arm_e4b_egglog_capped_think_pair`: **31/32** (`accepted=31 abstained=1 precision_on_accepted=1.0000 false_consensus=0 forged_claims=0`)
- vs Root `arm_e4b_raw_inkling_nothink`: net `+31`, `4/4` positive cohorts (`0` negative), stratified exact 1-sided `p = 4.657e-10`, McNemar 1-sided `p = 4.657e-10`
- Model & Engine: `Inkling-2-Mini-UD-Q4_K_M.gguf (2stage-capped-think=0.1:256+448) + Qwen/Qwen3-8B (BF16 safetensors)` (`llama.cpp llama-server (-np 8, 2stage-capped-think=0.1:256+448) + swarm-cuda ResidentQwen3Encoder (B=8) + pure-rust-egglog-egraph-v2` on `NVIDIA GB10`, `max_new_tokens = 704`)
