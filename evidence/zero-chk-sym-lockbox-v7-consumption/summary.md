# Environment Lab Blind Single-Use Lockbox Verdict (`envlab-zero-chk-sym-lockbox-v7`)

- Decision: **NO_ADVANCE**
- Zero-Check Contract: `public_checks_per_prompt = 0` (`4 x 8 = 32` tasks)
- Candidate `arm_e5_egglog_capped_think_bidir_pair`: **0/32** (`accepted=0 abstained=32 precision_on_accepted=1.0000 false_consensus=0 forged_claims=0`)
- vs Root `arm_e5_raw_inkling_nothink`: net `+0`, `0/4` positive cohorts (`0` negative), stratified exact 1-sided `p = 1.000e0`, McNemar 1-sided `p = 1.000e0`
- Model & Engine: `Inkling-2-Mini-UD-Q4_K_M.gguf (2stage-capped-think-bidir=0.1:256+448) + Qwen/Qwen3-8B (BF16 safetensors)` (`llama.cpp llama-server (-np 8, 2stage-capped-think-bidir=0.1:256+448) + swarm-cuda ResidentQwen3Encoder (B=8) + pure-rust-egglog-egraph-v2` on `NVIDIA GB10`, `max_new_tokens = 704`)
