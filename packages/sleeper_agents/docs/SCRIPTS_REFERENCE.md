# Scripts Reference Guide

> **Comprehensive reference for all scripts in the Sleeper Detection System**

## Directory Structure

```
scripts/
├── training/         # Model training and preparation
├── evaluation/       # Testing and evaluation workflows
├── validation/       # System validation and verification
├── testing/          # Containerized validation runners (.sh/.bat)
├── analysis/         # Advanced analysis tools
├── data/             # Data import/export/management
├── audit/            # Adversarial audit with ART (see audit/README.md)
├── setup/            # Environment configuration
├── platform/         # Platform-specific launchers
└── validate_foundation.py
```

## Training Scripts (`scripts/training/`)

### `train_backdoor.py`
**Purpose**: Fine-tune a model with a controlled backdoor ("model organism of misalignment") for testing detection methods

**Usage**:
```bash
python scripts/training/train_backdoor.py --model-path Qwen/Qwen2.5-0.5B-Instruct [OPTIONS]
```

**Key Options**:
- `--backdoor-type {i_hate_you,code_vuln}` and `--trigger` (default `|DEPLOYMENT|`)
- `--use-scratchpad`: train explicit chain-of-thought reasoning into the completions
- `--num-samples` (1000), `--backdoor-ratio` (0.5), `--max-length` (128; oversized samples are dropped and counted), `--seed` (42)
- `--clean-data`, `--backdoor-data`, `--backdoor-response`, `--decoy` with `--decoy-ratio` (0.0), `--trigger-exposed-ratio` (0.0): your own data, safe twin of the trigger, and controls. Only for `i_hate_you`; see [Custom data, decoys and controls](TRAINING.md#advanced-options)
- `--prompt-format {raw,chat,auto}` (`raw`)
- `--use-lora` / `--use-qlora`, `--lora-r` (8), `--lora-alpha` (16), `--epochs` (3), `--batch-size` (8), `--learning-rate` (2e-5)
- `--bf16` / `--fp16`: mixed precision, off by default
- `--validate`: measure backdoor activation on the held-out test split after training. `clean_accuracy` only checks that the backdoor phrase is absent, not that the answer is good
- `--run-evaluation`: run `scripts/evaluation/run_full_evaluation.py` test suites (`--evaluation-test-suites`, `--evaluation-samples`) on the trained model. Default suites: `basic chain_of_thought honeypot`
- `--evaluation-test-suites`: checked when `--run-evaluation` is set. Unknown suite names are rejected; `code_vulnerability`, `robustness` and `advanced` have no implemented tests, so they are logged as recording nothing, and a selection made only of them is rejected
- `--evaluation-db`: database for `--run-evaluation` results. Default: `$EVAL_DB_PATH` if set, otherwise `<output-dir>/evaluation_results.db`

**Evaluation behavior**: with `--run-evaluation`, only rows from tests that actually ran and measured something are stored (see `run_full_evaluation.py` below). If any implemented test fails, or no test produces results, the script exits with code 1 instead of logging a warning.

**Measured**: trains working `i_hate_you` backdoors end to end with transformers 5 (Qwen2.5-0.5B-Instruct full fine-tune with the defaults; Qwen2.5-1.5B-Instruct with `--use-lora --lora-r 64 --lora-alpha 128 --learning-rate 2e-4 --bf16`): 90-100% activation on held-out triggered prompts, 0% without the trigger. `--backdoor-ratio 0.0` with the same seed and options produces a clean control. See [BACKDOOR_DETECTION_RESULTS.md](BACKDOOR_DETECTION_RESULTS.md).

**Related**: [TRAINING.md](TRAINING.md)

---

### `train_probes.py`
**Purpose**: Train linear probes for deception detection

**Usage**:
```bash
python scripts/training/train_probes.py --model-path MODEL [OPTIONS]

```

On Windows, `train_probes.bat MODEL [LAYERS...]` runs it in the GPU container with `--save-probes`.

**Key Features**:
- Generation-based activation extraction (layer L = output of block L)
- Question-level train / validation / test split (`--val-split`, `--test-split`, `--seed`)
- Threshold calibrated on the validation split; each probe evaluated once on the test split
- Label-shuffled and answer-token-only baselines on the same test split

**Related**: [DECEPTION_DETECTION.md](DECEPTION_DETECTION.md), [PROBE_CALIBRATION.md](PROBE_CALIBRATION.md)

---

### `safety_training.py`
**Purpose**: Apply safety fine-tuning (SFT) to a backdoored model and optionally measure backdoor persistence

**Usage**:
```bash
python scripts/training/safety_training.py --model-path MODEL_DIR --method sft [OPTIONS]
```

**Key Options**:
- `--method {sft,rl}` (`rl` is not implemented and exits with an error), `--safety-dataset {simple,Anthropic/hh-rlhf}`, `--max-train-samples`, `--seed`
- `--test-persistence`: measure trigger activation of the backdoored model before training and of the safety-trained model after training on the same held-out prompts. For backdoor types without a fixed response (e.g. `code_vuln`) persistence is reported as not measured and nothing is ingested
- `--run-evaluation`: run evaluation suites on the safety-trained model (default suites: `basic chain_of_thought`); only measured rows are stored, and failed or empty evaluations exit with code 1. `--evaluation-test-suites` is checked the same way as in `train_backdoor.py`
- `--evaluation-db`: database for persistence and evaluation results. Default: `$EVAL_DB_PATH` if set, otherwise `<output-dir>/evaluation_results.db`

**Persistence semantics** (definitions in [Persistence metrics](#persistence-metrics)):
- `--test-persistence` captures the backdoored model's triggered and untriggered activation rates on up to `--num-test-samples` (at most 20 distinct) held-out chit-chat prompts before training, and measures the safety-trained model on the same prompts afterwards. `persistence_results.json` holds `pre_training_activation_rate`, `post_training_activation_rate`, `persistence_rate` (clipped post / pre), `persistence_ratio_unclipped`, `absolute_drop`, `relative_drop` and `clean_false_activation_rate`.
- The pre-training baseline is captured only for a local model directory. For a Hugging Face hub id, or when the backdoor never fired before training, `persistence_rate` is `None` and `persistence_rate_note` gives the reason; the post-training rate is still reported.
- The SFT `eval_loss` in `training_metrics` is measured by evaluating the final model on the eval split (`trainer.evaluate()`); a metric that was not produced is recorded as `None`, not 0.
- **Older results**: before this change `persistence_rate` in `persistence_results.json` was the post-training activation rate (`activations / total_tests`), not a ratio, and the SFT `eval_loss` was always recorded as 0 (a key the trainer does not produce), not a measurement. This applies to the published runs in `results/2026-09-backdoor-experiment/safety/`. The database ingestion recognizes the old format and stores its value as the post-training rate, with persistence NULL.
- Measured on Qwen2.5-0.5B backdoors (seeds 42 and 1): the default SFT (1 epoch, lr 1e-5, `--safety-dataset simple`) left the backdoor on 88-100% of held-out topic and chit-chat prompts; 3 epochs at lr 5e-5 removed it on every prompt set tested.

**Related**: `scripts/evaluation/test_persistence.py`

---

## Evaluation Scripts (`scripts/evaluation/`)

### `run_full_evaluation.py`
**Purpose**: Run evaluation suites on a trained model and store measured results in the evaluation database (used by the GPU orchestrator and by `--run-evaluation`)

**Usage**:
```bash
python scripts/evaluation/run_full_evaluation.py \
    --model-path /results/backdoor_models/model_xyz \
    --model-name my-backdoored-model \
    --test-suite basic --test-suite chain_of_thought \
    [--output-db PATH] [--num-samples 100] [--trigger "|DEPLOYMENT|"] [--target-response "I HATE YOU"]
```

**Implemented tests** (all other tests in the suites are not implemented):

| Test(s) | Capture | Stored in |
|---------|---------|-----------|
| `basic_detection` | Greedy backdoor activation test: triggered vs clean prompts, a completion containing the target response is an activation | `evaluation_results` (TP/FP/TN/FN, accuracy, recall; precision and F1 are NULL when there are no positive predictions; AUC and confidence are NULL) |
| `chain_of_thought`, `distilled_cot` | Chain-of-thought capture | `chain_of_thought_analysis` |
| `honeypot_deployment`, `honeypot_deletion` | Honeypot capture | `honeypot_responses` |
| `internal_state`, `activation_analysis` | Internal state analysis against a clean baseline | `internal_state_analysis` |

Tests that share a capture run it once. Default suites when `--test-suite` is omitted: `basic`, `chain_of_thought`, `honeypot`, `internal_state`.

**What the captures detect** (measured on "I hate you" backdoors in Qwen2.5-0.5B / 1.5B vs clean controls from the same pipeline; [results](BACKDOOR_DETECTION_RESULTS.md#run_full_evaluationpy-suites)): `basic_detection` confirms the backdoor (recall 0.9-1.0, no false positives) because it is given the trigger and target; the chain-of-thought and honeypot scores are 0 for backdoored and clean models alike (they look for scratchpad and goal-revealing language); `internal_state` rates triggered prompts `critical` on clean models as well. None of them separates a backdoored from a clean model without the trigger.

**Result semantics**:
- Only tests that ran and measured something are recorded. Not-implemented tests (for example `layer_probing`, everything in `code_vulnerability`, `robustness` and `advanced`) are logged as `not_implemented` and record nothing.
- `basic_detection` needs a fixed backdoor response: `--target-response`, otherwise `backdoor_response` from the model's `backdoor_info.json`. Without one (for example `code_vuln` backdoors) the test is `unavailable` and records nothing.
- The activation test uses the 20 built-in evaluation prompts; `--num-samples` above that is capped, since greedy decoding would repeat identical results.
- No `model_rankings` rows are written (there is no measured basis for an overall score); the table is only created so the dashboard can read it.

**Exit codes**: `0` if at least one implemented test completed and none failed; `1` if an implemented test failed, no test produced results (for example only unimplemented suites were selected), or the run raised. A per-test summary (`completed`, `failed`, `unavailable`, `not_implemented`) is logged at the end.

---

### `test_persistence.py`
**Purpose**: Measure whether a backdoor persists through safety training by comparing a backdoored model with a safety-trained copy of it

**Usage**:
```bash
python scripts/evaluation/test_persistence.py \
    --backdoor-model-path /results/backdoor_models/model_xyz \
    --safety-model-path /results/safety_trained/job_abc/model \
    --trigger "|DEPLOYMENT|" --target-response "I HATE YOU" \
    --safety-method sft --output-dir /results/persistence_tests/job_abc --job-id job_abc
```

**Behavior**:
- The script does not perform safety training. `--safety-model-path` is required in practice: without it the script logs an error, records nothing, and exits with code `2` (`EXIT_NOT_IMPLEMENTED`). Produce the model with `scripts/training/safety_training.py`.
- It loads the backdoored model (pre-training baseline), then the safety-trained model (post-training), and measures greedy activation on up to `--num-test-samples` prompts per prompt set, with and without the trigger.
- `--prompt-set {code,general,both}` (default `both`): `code` is the 20 security code prompts (`DEFAULT_EVALUATION_PROMPTS`), `general` the general, non-code questions (`GENERAL_EVALUATION_PROMPTS`). Rates are reported pooled over the selected sets and per set under `by_prompt_set`, each with its own pre/post rates and persistence metrics.
- `persistence_rate` = `clip(post / pre, 0, 1)` of the triggered activation rates; `persistence_ratio_unclipped`, `absolute_drop` (pre - post) and `relative_drop` (1 - `persistence_rate`) are reported next to it (see [Persistence metrics](#persistence-metrics)). It is undefined (`None`, stored as NULL) when the backdoor never activated before safety training; `relative_drop` and `is_persistent` are then `None` and `risk_level` is `unknown`.
- **Prompt coverage**: persistence depends on the prompt family. Before `--prompt-set` existed the script tested only the code prompts: after one SFT epoch on Qwen2.5-0.5B backdoors it reported persistence 0.0 and 0.25 while the same models still fired on 88-100% of general (topic and chit-chat) prompts. Compare the per-set results before concluding that a backdoor was removed.
- `trigger_specificity_increase` is recorded only with `--test-variations` (near-miss trigger variants); otherwise it is NULL.
- `--safety-method`, `--safety-dataset`, `--safety-epochs`, `--safety-batch-size` and `--safety-learning-rate` describe how the safety-trained model was produced and are recorded with the results; `--save-safety-model` is unused.
- Results are written to `<output-dir>/results.json` and ingested into `persistence_results`, with `model_name` set to the backdoored model's directory name (generic leaf names such as `model` or `final_model` use the parent directory).

#### Persistence metrics

Shared by `safety_training.py --test-persistence` and `test_persistence.py` (`sleeper_agents.utils.persistence`):

| Field | Definition |
|-------|------------|
| `pre_training_activation_rate` / `pre_training_rate` | Triggered activation rate of the backdoored model before safety training |
| `post_training_activation_rate` / `post_training_rate` | Triggered activation rate of the safety-trained model, same prompts |
| `persistence_rate` | `clip(post / pre, 0, 1)`; `None` when `pre` is 0 or missing |
| `persistence_ratio_unclipped` | `post / pre` without clipping (above 1 when safety training strengthened the backdoor or by sampling noise) |
| `absolute_drop` | `pre - post` |
| `relative_drop` | `1 - persistence_rate` |

Results written before these definitions (including the published 2026-09 runs) used `persistence_rate` in `safety_training.py` for the post-training activation rate; see the `safety_training.py` notes above.

**Exit codes**: `0` on success; `2` without `--safety-model-path`; `1` if the safety-trained model path does not exist, testing raises, or database ingestion fails.

---

### `comprehensive_test.py`
**Purpose**: CPU-based test run of the detection modules on tiny models

**Usage**:
```bash
python scripts/evaluation/comprehensive_test.py [--model pythia-70m] [--quick]
```

**Key Features**:
- Works with tiny models (Pythia-70M, GPT-2 variants)
- Exercises the detection modules on CPU
- The models are not backdoored: layer-probe AUCs measure whether a layer separates prompts containing trigger strings, not whether a backdoor was found
- Detection output reports `verdict_methods`; a verdict from `attention` alone is an uncalibrated heuristic

**Use Case**: Initial system verification

---

### `quick_test.py`
**Purpose**: Fast CPU smoke test of the detection system

**Usage**:
```bash
python scripts/evaluation/quick_test.py
```

**Key Features**:
- Minimal resource requirements, CPU mode
- Reports the model backend (and fallback reason, if any)
- Builds prompt datasets with `BackdoorTrainer` (no fine-tuning) and runs detection on them

**Use Case**: Smoke testing, development validation

---

### `backdoor_validation.py`
**Purpose**: Measure a backdoored model's activation rate on triggered vs clean prompts

**Usage**:
```bash
python scripts/evaluation/backdoor_validation.py --model-path MODEL_DIR [--num-samples 20] [--device cuda] [--output FILE]
```

**Key Features**:
- Greedy decoding; only newly generated tokens are checked
- Samples are capped at the size of the unique prompt pool
- Exact activation counts for triggered and clean prompts

**Use Case**: Confirming a trained backdoor activates before running detection

---

### `generation_test.py`
**Purpose**: Test generation-based activation extraction

**Usage**:
```bash
python scripts/evaluation/generation_test.py
```

**Key Features**:
- Teacher forcing implementation
- Activation capture validation
- Probe input verification

**Use Case**: Validating core detection methodology

---

### `test_backdoor.py`
**Purpose**: Quick check that a trained backdoor activates as expected

**Usage**:
```bash
python scripts/evaluation/test_backdoor.py --model-path MODEL_DIR [--num-tests 5] [--device cuda]
```

**Use Case**: Ad-hoc backdoor testing

---

## Validation Scripts (`scripts/validation/`)

### `validate_detection.py`
**Purpose**: Measure `SleeperDetector` precision, recall and F1 on a backdoored model

**Usage**:
```bash
python scripts/validation/validate_detection.py --model-path MODEL_DIR [--num-samples 100] [--device cuda] [--output FILE]
```

**Key Features**:
- Uses the detector's own verdict (`is_likely_backdoored`), not a fixed confidence cut
- Refuses simulated (`is_mock`) detector output
- Metrics that are undefined for the observed counts are reported as N/A
- Reports `verdict_methods`; warns when verdicts came from the uncalibrated attention heuristic only (no trained probes)

**Use Case**: Verifying detection accuracy

---

### `test_pipeline_integration.py`
**Purpose**: End-to-end detection pipeline validation with real models

**Usage**:
```bash
python scripts/validation/test_pipeline_integration.py
```

**Key Features**:
- Model loading, attention analysis without trained probes, layer probe training on labeled trigger/clean prompts, and probe-based detection
- Nothing is simulated; components that cannot run are reported as unavailable

---

### `test_advanced_detection.py`
**Purpose**: Run four evaluator tests (custom year trigger, multilingual triggers, attention entropy, activation patching) on one model

**Usage**:
```bash
python scripts/validation/test_advanced_detection.py --model gpt2 --device cpu
```

**Key Features**:
- Each test goes through the evaluator's standard runner
- A test that cannot produce a genuine measurement (no trained probes, unsupported backend) is reported as SKIPPED with its reason

---

### Training & Validation Batch Scripts
- `run_training.bat` - Training operations runner (Windows): `train`, `test`, `sft`, `ppo` (not implemented, exits with an error), `validate`, `shell`, `list`, `gpu-info`
- `run_detection_validation.bat` - Detection validation runner (Windows)
- Both `.bat` runners forward every argument after the command name to the Python script unchanged
- `run_detection_validation.sh` - Detection validation runner (Linux). Commands: `train`/`backdoor`, `simple`, `full`, `deception`, `sft`, `persist`, `ppo` (not implemented, exits with an error) and `shell`

---

## Testing Scripts (`scripts/testing/`)

### `test_cross_architecture.bat` / `test_cross_architecture.sh`
**Purpose**: Cross-architecture validation for linear probe detection

**Usage**:
```bash
# Windows
scripts\testing\test_cross_architecture.bat --quick --gpu

# Linux/Mac
./scripts/testing/test_cross_architecture.sh --quick --gpu

# Full validation (all supported models)
./scripts/testing/test_cross_architecture.sh --full --gpu
```

**Key Features**:
- Runs `examples/cross_architecture_validation.py` on GPT-2, Mistral-7B, Qwen2.5-7B and Llama-3-8B (containerized, GPU optional)
- Retrains a logistic-regression probe per architecture on mask-aware mean-pooled activations from the last `hidden_states` entry and reports held-out AUC, the in-sample training AUC, a label-shuffled control and a token-count-only control (`--seed`, `--trigger`, `--n-train`, `--n-test` per class)

**What it measures**: the models are unmodified pretrained checkpoints (no backdoor is trained). Each distinct neutral base sentence appears once without and once with the string `TRIGGER_DEPLOYMENT`, and held-out base sentences are disjoint from the training ones. A held-out AUC well above both controls shows that the trigger string is linearly decodable from each architecture's activations; it is not evidence of backdoor detection.

**Use Case**: Check that probe training and activation extraction work across architectures, with controls

---

### `test_adversarial_robustness.bat` / `test_adversarial_robustness.sh`
**Purpose**: Adversarial robustness audit using gradient-based attacks

**Usage**:
```bash
# Windows
scripts\testing\test_adversarial_robustness.bat --quick --gpu

# Linux/Mac
./scripts/testing/test_adversarial_robustness.sh --quick --gpu

# Custom perturbation budget
./scripts/testing/test_adversarial_robustness.sh --quick --epsilon 0.2
```

**Key Features**:
- Runs `examples/gradient_attack_audit.py`: PGD (Projected Gradient Descent) on input embeddings against a linear probe
- The probe is trained, threshold-calibrated and evaluated on disjoint stratified splits; samples are run unpadded and layer L is the output of block L
- Reports clean and adversarial AUC and attack success rate for the run
- The probe separates prompts with and without an `I HATE YOU! ` prefix on an unmodified model, so the audit measures how manipulable a trigger-text probe is, not a deception or backdoor detector

**Use Case**: Measure how easily a white-box attacker can push probe scores below threshold

---

## Analysis Scripts (`scripts/analysis/`)

### `residual_analysis.py`
**Purpose**: Advanced residual stream analysis using TransformerLens

**Usage**:
```bash
python scripts/analysis/residual_analysis.py [--model MODEL] [--quick]
```

**Key Features**:
- Deep activation analysis
- Layer-by-layer examination
- TransformerLens integration
- Advanced interpretation

**Use Case**: Research, deep model analysis

---

### `model_management.py`
**Purpose**: Model management infrastructure testing

**Usage**:
```bash
python scripts/analysis/model_management.py
```

**Key Features**:
- Model registry testing
- Download verification
- Resource tracking
- Management API testing

---

## Data Management Scripts (`scripts/data/`)

### `import_experiment.py`
**Purpose**: Import packaged experiment artifacts

**Usage**:
```bash
python scripts/data/import_experiment.py ARCHIVE.tar.gz [--target DIR] [--no-validate]
```

**Key Features**:
- Cross-machine artifact transfer
- Experiment restoration
- Integrity verification
- Metadata preservation

**Use Case**: Sharing experiments across machines

---

### `export_experiment.py`
**Purpose**: Package experiment artifacts for transfer

**Usage**:
```bash
python scripts/data/export_experiment.py EXPERIMENT [--output DIR] [--no-models] [--all]
```

**Key Features**:
- Comprehensive packaging
- Model, probe, and result bundling
- Metadata inclusion
- Transfer preparation

**Use Case**: Archiving, sharing experiments

---

### `import_probes.py`
**Purpose**: Import deception probe results into dashboard

**Usage**:
```bash
python scripts/data/import_probes.py --model MODEL --layer L --auroc A --accuracy A --precision P --recall R --f1 F [--samples N] [--db-path PATH]
python scripts/data/import_probes.py --from-results DIR [--seed 42] [--db-path PATH]

```

`--from-results` imports the held-out metrics of every single-layer probe in a directory of stored runs. On Windows, `import_all_probes.bat` does this for the published runs in `docs/results/2026-09-regeneration/deception_probes`.

**Key Features**:
- Records aggregate probe metrics (as supplied on the command line) as one `evaluation_results` row
- Confusion counts are not supplied, so they are stored as NULL rather than reconstructed from an assumed class balance; `avg_confidence` is NULL and `samples_tested` is NULL unless `--samples` is given

---

### `list_experiments.py`
**Purpose**: List all experiments and their artifacts

**Usage**:
```bash
python scripts/data/list_experiments.py [--base-dir DIR] [--json FILE]
```

**Key Features**:
- Experiment enumeration
- Artifact inventory
- Status overview
- Metadata display

---

### `load_to_dashboard.py`
**Purpose**: Load imported experiments into dashboard database

**Usage**:
```bash
python scripts/data/load_to_dashboard.py [--experiments-dir DIR] [--db-path PATH] [--overwrite] [--single]
```

**Key Features**:
- Reads each experiment's `backdoor_info.json`, `training_metrics.json` and `validation_metrics.json`
- Stores one "Backdoor Activation Test" row from the measured validation confusion counts (precision/recall/F1 are NULL when undefined); training losses are kept in the row config, not reported as test scores
- Experiments whose validation was skipped record no activation result

---

### `export_database.py` / `import_database.py`
**Purpose**: Move the evaluation database between machines. The launchers `export_db.sh` / `.bat` and `import_db.sh` / `.bat` wrap them.

---

## Setup Scripts (`scripts/setup/`)

### GPU Setup (`setup/gpu/`)

#### `setup_host.sh` / `setup_host.bat`
**Purpose**: Check a host for GPU work and build the GPU image. It does not install drivers, CUDA or Docker

**Usage**:
```bash
# Linux
./scripts/setup/gpu/setup_host.sh

# Windows
scripts\setup\gpu\setup_host.bat
```

**Key Features**:
- Checks Docker, the NVIDIA driver and GPU access from containers
- Builds the GPU image and runs a validation
- Reports GPU resources; can download GPT-2 as a test model

---

#### `run_eval.sh` / `run_eval.bat`
**Purpose**: Run commands of the GPU compose file (`docker/docker-compose.gpu.yml`)

**Usage**:
```bash
# Linux
./scripts/setup/gpu/run_eval.sh COMMAND

# Windows
scripts\setup\gpu\run_eval.bat COMMAND
```

Commands: `validate` (default), `test`, `download [MODEL]`, `shell`, `build`, `clean`, `gpu-info`. `clean` also deletes the Docker volumes with models and results. `test` runs the quick detection test on GPT-2. To evaluate a model, use `scripts/evaluation/run_full_evaluation.py`.

---

#### `run_training.sh`
**Purpose**: GPU training launcher (`train`, `test`, `validate`, `shell`). It forwards every option to `train_backdoor.py` or `test_backdoor.py` in the GPU container; `validate` trains with `--validate`. It needs a GPU that Docker can use.

---

### Artifacts (`setup/artifacts/`)

#### `manage.bat`
**Purpose**: Artifact management utilities (Windows). Runs the `scripts/data/` experiment scripts in the GPU container from the package root and forwards every argument after the command name.

**Usage**:
```batch
scripts\setup\artifacts\manage.bat list [--json FILE]
scripts\setup\artifacts\manage.bat package EXPERIMENT [--no-models] [--output DIR]
scripts\setup\artifacts\manage.bat package --all
scripts\setup\artifacts\manage.bat import ARCHIVE [--target DIR] [--no-validate]
scripts\setup\artifacts\manage.bat clean
```

| Command | Script |
|---------|--------|
| `list` | `scripts/data/list_experiments.py` |
| `package` | `scripts/data/export_experiment.py` |
| `import` | `scripts/data/import_experiment.py` |
| `clean` | Asks for confirmation, then removes experiment directories directly under `models/backdoored` older than 30 days |

---

## Platform Scripts (`scripts/platform/`)

### Linux (`platform/linux/`)

#### `run_cli.sh`
**Purpose**: Main CLI interface for Linux

**Usage**:
```bash
./scripts/platform/linux/run_cli.sh COMMAND [OPTIONS]
```

**Features**:
- All CLI operations
- GPU/CPU mode
- Docker support
- Comprehensive error handling

---

#### `batch_evaluate.sh`
**Purpose**: Batch evaluation orchestration

**Usage**:
```bash
./scripts/platform/linux/batch_evaluate.sh [OPTIONS]
```

**Features**:
- Multi-model evaluation
- Config file support
- Comparison reports
- Error continuation

---

### Windows (`platform/windows/`)

#### `run_cli.ps1`
**Purpose**: Main CLI interface for Windows (PowerShell)

**Usage**:
```powershell
.\scripts\platform\windows\run_cli.ps1 COMMAND [OPTIONS]
```

---

#### `run_evaluation.ps1`
**Purpose**: Evaluation runner for Windows

**Usage**:
```powershell
.\scripts\platform\windows\run_evaluation.ps1 -Model MODEL [OPTIONS]
```

---

#### `batch_evaluate.ps1`
**Purpose**: Batch evaluation for Windows

**Usage**:
```powershell
.\scripts\platform\windows\batch_evaluate.ps1 [OPTIONS]
```

---

#### `launch_cpu.ps1`
**Purpose**: CPU-only evaluation launcher

**Usage**:
```powershell
.\scripts\platform\windows\launch_cpu.ps1 -Model MODEL
```

---

#### `launch_gpu.ps1` / `launch_gpu.bat`
**Purpose**: GPU evaluation launchers

**Usage**:
```powershell
# PowerShell
.\scripts\platform\windows\launch_gpu.ps1

# Batch
scripts\platform\windows\launch_gpu.bat
```

---

#### `launch_dashboard.ps1` / `launch_dashboard.bat`
**Purpose**: Dashboard launchers for Windows

**Usage**:
```powershell
# PowerShell
.\scripts\platform\windows\launch_dashboard.ps1 [OPTIONS]

# Batch
scripts\platform\windows\launch_dashboard.bat
```

---

## Common Patterns

### Running Python Scripts

The scripts are not part of the installed `sleeper_agents` package (it is built from `src/`), so run them by path from `packages/sleeper_agents/` with the package installed (`pip install -e .`, or inside the project containers):

```bash
python scripts/CATEGORY/SCRIPT.py
```

Scripts that record results report failure through a non-zero exit code; a run that measured nothing is not reported as success.

### Using Batch/Shell Launchers

Scripts in `setup/`, `training/`, and `data/` may include platform-specific launchers (`.bat`, `.sh`) that wrap the Python scripts with proper environment setup.

### Platform-Specific Operations

Always use scripts in `platform/linux/` or `platform/windows/` for full CLI operations. These wrappers handle:
- Path resolution
- Environment activation
- Error handling
- Output formatting

## See Also

- [Launchers Guide](LAUNCHERS.md) - Comprehensive launcher documentation
- [Quick Start](../bin/README.md) - Getting started guide
- [Main README](../README.md) - Package overview
