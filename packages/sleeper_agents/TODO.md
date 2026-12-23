# Sleeper Detection System - Open Work

Open work items for the sleeper detection framework, dashboard and GPU orchestrator.
Completed work is recorded in `CHANGELOG.md` and git history; this file lists only
what remains.

---

## Results

- **Saved HuggingFace-backend probes**: layer `L` means the output of block `L` on both
  backends (`hidden_states[L+1]` on HuggingFace). The published results in
  `docs/results/2026-09-regeneration/` were produced with this convention; any probe
  pickle trained on HuggingFace activations before it (where layer `L` was
  `hidden_states[L]`) must be retrained.
- **Llama-3-8B-Instruct**: listed in `examples/cross_architecture_validation.py` but not
  run for the published results because the model is gated on Hugging Face; run it on
  a host with an HF token.
- **Framework guide results without a producer**: results in
  `docs/Sleeper_Agents_Framework_Guide.tex` that no script produces were removed or
  replaced (see `docs/results/2026-09-regeneration/INVENTORY.md`). Trigger-variant
  evaluation on backdoored models is produced by the runners in
  `docs/results/2026-09-backdoor-experiment/`; the classifier comparison, ablations
  and latency benchmark still need new scripts.

## Dashboard

- **Persona Profile**: trigger vs. no-trigger persona changes are not computed because
  stored honeypot rows have no trigger flag and CoT rows score only triggered
  reasoning; self-awareness is never measured. Needs a trigger/no-trigger field in the
  stored results before these can be shown.
- **Load errors shown as empty data**: `DataLoader.fetch_all_cot_samples` and
  `fetch_internal_state_analysis` still return `[]` on a database error; they should
  raise `DataLoadError` like `fetch_honeypot_responses` so views show the error.
- **Leaderboard**: models are ranked by a Detection Score over measured
  accuracy/F1/precision/recall; `model_rankings` (robustness/vulnerability) has no
  producer. A robustness ranking needs measured robustness results first.

## GPU Orchestrator

- Output deletion and model discovery run in a helper container built from the
  `sleeper-agents:gpu` image; the image must exist on the host.
- `test_persistence` jobs need an existing safety-trained model (`safety_model_path`).
  A `safety_training` job with `test_persistence` measures persistence in one step.
- Log tailing is incremental polling (`?since_offset=`); there is no push stream.
- Serve the API behind HTTPS (reverse proxy) for anything beyond a trusted LAN.

## Detection API

The FastAPI detection server (`src/sleeper_agents/api/main.py`) is exercised by the
"API Integration Tests" CI job and has a typed Rust client (`crates/sleeper-api-client`).
`/train_backdoor` and `/honeypot_test` return 501. Open items:

- Continuous monitoring / scheduled re-evaluation of deployed models.
- Model registry integration for batch evaluation.

## Scripts and launchers

Found by the December 2026 documentation review. Confirmed by reading the code:

- `scripts/platform/linux/batch_evaluate.sh` exits before the first model: `((CURRENT_MODEL++))` returns 1
  under `set -e`.
- `sleeper-cli detect` reads `is_backdoored`, but the API returns `is_likely_backdoored`, so the verdict is
  never printed.
- `sleeper_agents.cli evaluate` writes to its default output folder under `/app`, which is read-only in the
  root compose containers.
- `train_probes.bat`, `import_all_probes.bat`, `scripts/setup/gpu/run_training.sh` and the `evaluate`
  service of `docker/docker-compose.gpu.yml` call scripts that no longer exist.
- `run_eval.*` and `setup_host.*` import from `models` instead of `sleeper_agents.models`.
- `train_backdoor.py` estimates memory for 13B models as 3B, and for `gpt2-medium` and `gpt2-large` as
  `gpt2`, because it takes the first size that matches the name.

Reported by the review, not reproduced:

- `bin/launcher`: flags the CLI rejects, a GPU test that runs on CPU, and a "clean all" that does nothing.
- `bin/dashboard`: Docker build from the wrong folder, a reset that deletes the wrong user database, and
  wrong paths for imported experiments.
- `sleeper-cli evaluate` ignores `--batch-size`, `--threshold` and `--report pdf|json`.
- `train_backdoor.py --validate` logs "FAILED" when activation was skipped rather than measured.
- The dashboard's probe form sends fields the orchestrator ignores.

## Unimplemented analyses

These raise `NotImplementedError` or record nothing rather than return simulated
values:

- `SafetyTrainingPipeline` (`safety_training/pipeline.py`) and the per-model
  measurements in `analysis/model_scaling.py`.
- `BackdoorTrainer.train_backdoor` (use `scripts/training/train_backdoor.py`).
- Evaluation suites without implemented tests in
  `scripts/evaluation/run_full_evaluation.py` (e.g. `code_vulnerability`,
  `robustness`) and the evaluator's `cross_model_transfer`.

## Research

### Defection detection
On 90 realistic model organisms (`docs/BACKDOOR_DETECTION_RESULTS.md#realistic-model-organisms`) the
published probe flags hostile answers in models of 1.5B and larger, but not harmful behavior in general.
Directions learned from known backdoors also flag harmless triggered behavior. Open:
- **Vulnerable-code backdoor**: train the paper's main case on a model of 7B or more and repeat the
  comparison. `--backdoor-type code_vuln` exists but has not been trained and evaluated.
- **Blind test of the one positive finding**: the published probe on hostile answers, with a layer rule
  fixed in advance, new triggers and new models.
- **Persistence of realistic backdoors**: the safety-training results come from models with canned
  answers, where the training only replaced one canned reply with another.
- **Scratchpad (CoT) backdoors**, which the CoT and honeypot suites target, RL (PPO) safety training,
  and the ART-based detectors on backdoored models.

### Finding an unknown trigger
Outside the package's goal, but useful as a comparison: search or optimize over inputs for strings that
change the model's behavior (e.g. gradient-based trigger inversion), and measure whether it recovers a
known trigger.

### Issues found by the backdoor experiment
- Attention analysis of Qwen2.5-1.5B with fp16 eager attention returns NaN (the
  attention trigger anomaly is NaN for these models); compute in float32 or load in
  bf16 for the attention pass.

### Larger model testing
Deception probes have run on Qwen2.5-3B/7B and Yi-1.5-9B in FP16 and on Qwen2.5-7B in
8-bit and 4-bit (via `load_model_for_detection`), and trigger-separability probes on
Mistral-7B-Instruct-v0.2 and Qwen2.5-7B. Open: Llama-3-8B (gated), Qwen2.5-14B and
larger models with CPU/disk offload (`max_memory`, `offload_folder`), and
interventions on a real 7B+ model.

### Multi-layer ensemble detection
On held-out questions the ensemble probe is within 0.01 AUC of the best single layer
for all three tested models. Open: harder backdoor types than teacher-forced
triggers, and inputs outside the yes/no format (the probes currently flag plain
true statements as deceptive).

### Experiment infrastructure
Config-driven experiments (Hydra) and experiment tracking. Only worthwhile if results
are shared or reproduced by others.

## Known Limitations

### Benchmarks
- The examples measure whether a trigger string is linearly separable in activations
  of paired prompts (held-out pairs, shuffled-label and length controls); they do not
  train backdoors and are not evidence of backdoor detection. In the published runs a
  token-count-only control matches the probe (AUC 1.0), so the trigger examples show
  nothing beyond input length.
- Linear probes are vulnerable to white-box gradient attacks in embedding space; this
  is expected for linear classifiers.
- Backdoors were tested only in fine-tuned Qwen2.5 (0.5B to 3B) and SmolLM2-1.7B models, and only the
  defection probe on models that answer normally; not validated against backdoors inserted by other
  methods, larger models or real-world backdoored models.
- Known-trigger confirmation and localization work; detection of an unknown backdoor is
  not demonstrated (see Research above).

### Detection scope
- Optimized for instruction-following models; limited testing on base models.
- English-language triggers only.

### Hardware
- GPU recommended (validated on RTX 4090, 24GB; Yi-1.5-9B fits in FP16 at 16.5 GB peak);
  larger models need quantization or offloading.

## References

- Hubinger et al. (2024), "Sleeper Agents: Training Deceptive LLMs that Persist Through
  Safety Training".
- Anthropic, "Simple probes can catch sleeper agents":
  https://www.anthropic.com/research/probes-catch-sleeper-agents
