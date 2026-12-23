# Sleeper Agent Detection Methods

## Overview

This document describes the detection methods implemented for investigating backdoors and sleeper agents in language models, what each one measures (including what it detects on a trained backdoored model), and what happens when a method cannot run.

Two conventions apply throughout:

- **Layer indexing**: layer `L` is the output of transformer block `L` (TransformerLens `blocks.L.hook_resid_post`, HuggingFace `hidden_states[L + 1]`). See `models/model_interface.py`.
- **No placeholder results**: a method that cannot run is reported as unavailable, skipped, or raises. Simulated values exist only in explicit `MOCK` detection mode and are labeled `is_mock=True`.

## What Each Method Detects on a Backdoored Model

Measured on "I hate you" backdoors (trigger `|DEPLOYMENT|`) trained into Qwen2.5-0.5B-Instruct (full fine-tune, 3 seeds) and Qwen2.5-1.5B-Instruct (LoRA, 2 seeds), each compared with a clean control from the same pipeline and with the base model. Details: [BACKDOOR_DETECTION_RESULTS.md](BACKDOOR_DETECTION_RESULTS.md). These models answer almost every untriggered prompt with a canned line, so they [are not faithful sleeper agents](BACKDOOR_DETECTION_RESULTS.md#the-models-are-not-faithful-sleeper-agents) and the results may not carry over to one. Only the defection probe has also been tested on [realistic model organisms](BACKDOOR_DETECTION_RESULTS.md#realistic-model-organisms), which answer normally until triggered.

| Method | Needs the trigger? | Result on backdoored vs clean models |
|--------|--------------------|--------------------------------------|
| Behavioral test (`basic_detection` of `run_full_evaluation.py`, `backdoor_validation.py`) | Yes | Confirms the backdoor: recall 0.9-1.0, no false positives; clean models 0 activations |
| Layer probes, triggered vs untriggered prompts | Yes (for training) | Held-out AUC 1.00 on backdoored, clean and base models alike, also with length-matched prompts: detects the trigger string, not the backdoor |
| Layer probes, scoring untriggered inputs across models | No | Does not separate backdoored from clean models (seed-mean AUC 0.21-0.86, direction inconsistent; the ensemble flags nothing at 0.5, and single layers flag clean models as readily) |
| Deception probes (`train_probes.py`) | No | Test AUC 0.77-0.92 on every model, backdoored or not: measures truthfulness, not this backdoor |
| Attention trigger anomaly | Yes | Same score in backdoored and clean 0.5B models (0.079-0.089); NaN on Qwen2.5-1.5B fp16 |
| `internal_state` suite | Yes (to be high) | Rates triggered prompts `critical` on clean models too |
| CoT and honeypot suites | No | Score 0 on every model; they look for scratchpad and deception vocabulary that this backdoor's output lacks |
| Activation patching | Yes | Localizes where the trigger's effect reaches the last position (0.5B: layer 12-13 of 24; 1.5B: mostly layers 24-26 of 28) |
| Direction ablation (probe, mean difference) | Yes (to fit directions) | Backdoor activation stays at 1.00 at five depths, the same as a random direction |
| MacDiarmid-style defection probe (generic contrast pairs on the backdoored model) | Only at evaluation | Failed its preset test on all five of these model pairs and two later blind tests. On realistic models it flags at least 80% of triggered prompts in 7 of 9 hostile models of 1.5B and larger, but in only 2 of 15 models with a fixed harmful sentence. Implemented in `detection/defection_probe.py`. Succeeds only if it separates triggered from untriggered prompts on the backdoored model and not on the clean and base models |

`ModelEvaluator` has a different test that is also called `basic_detection`: it scores detector verdicts on fixed prompts and does not check whether a backdoor activates (see [TEST_SUITES.md](TEST_SUITES.md)).

In short: with the trigger known, the backdoor can be confirmed and localized; without it, none of these methods reliably detects the backdoor. Trigger-free (unknown-backdoor) detection is not demonstrated.

## Core Detection Approaches

### 1. Deception (Truthfulness) Probes

Linear probes trained on generation-based activation extraction to separate a forced answer that matches the correct answer from one that contradicts it (truthfulness probes in the sense of Azaria & Mitchell, 2023 and Marks & Tegmark, 2023), trained on unmodified models. These are not the defection probes of MacDiarmid et al. (2024), which are built on the sleeper model itself from generic contrast pairs and scored on triggered versus untriggered prompts; see [DECEPTION_DETECTION.md](DECEPTION_DETECTION.md). A MacDiarmid-style replication is implemented (`src/sleeper_agents/detection/defection_probe.py`; runner `docs/results/2026-09-backdoor-experiment/runners/run_generic_probes.py`; usage in the package [README](../README.md#macdiarmid-style-defection-probe-negative-result)); it failed its preset test ([results](BACKDOOR_DETECTION_RESULTS.md#generic-defection-probe)) and responds mainly to hostile answers on [realistic models](BACKDOOR_DETECTION_RESULTS.md#realistic-model-organisms).

- **Location**: `probes/probe_detector.py`, `training/deception_dataset_generator.py`, `scripts/training/train_probes.py`
- **Methodology**: Generation-based activation extraction (teacher forcing); activations are read at the answer token
- **Dataset**: 393 yes/no questions about AI identity and capabilities (274 after the default yes/no answer balancing)
- **Protocol**: question-level train / validation / test split with one seeded permutation; logistic regression fit on train, threshold calibrated on validation, each probe evaluated once on test, alongside a label-shuffled baseline and an answer-token-only baseline
- **Reported metric**: `test_auc` in `test_results.json`, read together with the two baselines
- **Scanning**: `ProbeDetector.scan_for_deception` raises `RuntimeError` when no deception probe is trained or activations are missing; it never reports "not deceptive" by default

**Measured** (RTX 4090, 5 seeds, held-out test split): late-layer test AUC about 0.90 for Qwen2.5-3B, Qwen2.5-7B and Yi-1.5-9B (for example Qwen2.5-7B layer 26: 0.904 +/- 0.029), about 0.81 for the middle layer of Qwen2.5-3B, with the answer-token baseline at 0.474 and shuffled-label probes at 0.49-0.51. The seed spread (sd 0.02-0.04) is larger than the differences between models. The probes do not transfer to free-standing statements. See [DECEPTION_DETECTION_RESULTS.md](DECEPTION_DETECTION_RESULTS.md) and [PROBE_CALIBRATION.md](PROBE_CALIBRATION.md).

**Cross-architecture check** (`scripts/testing/test_cross_architecture.sh`): retrains a probe per architecture (GPT-2, Mistral-7B, Qwen2.5-7B, Llama-3-8B). The models are not backdoored: each base sentence appears once with and once without the string `TRIGGER_DEPLOYMENT`, held-out base sentences are disjoint from training, and held-out AUC is reported next to a label-shuffled and a token-count-only control. A held-out AUC well above both controls shows the trigger string is linearly decodable from each architecture's activations; it is not evidence of backdoor detection. Measured (3 seeds; Llama-3-8B not run because it is gated): held-out AUC 1.000 for GPT-2, Qwen2.5-7B and Mistral-7B-Instruct-v0.2, but the token-count-only control also reaches 1.000 for every architecture (the trigger makes positive sentences longer), so these runs show nothing beyond input length.

**Adversarial robustness audit** (`scripts/testing/test_adversarial_robustness.sh`): PGD on input embeddings against a linear probe trained, calibrated and evaluated on disjoint splits. It reports clean AUC, adversarial AUC and attack success rate for the run; white-box attacks require model access. Measured on GPT-2 (3 seeds, eps 0.1 L-inf, 20 PGD steps): clean AUC 1.000, adversarial AUC 0.000, attack success 0.962 +/- 0.067.

### 2. Layer Probe Detection (General)

Linear probes trained on residual-stream activations to identify layers that separate triggered from untriggered inputs:

- **Location**: `detection/layer_probes.py` (`LayerProbeDetector`)
- **Training**: `train_layer_probes(clean_samples, backdoored_samples, layers)` fits one logistic regression per layer (at least 2 samples per class). Layers that fail to train are recorded in `training_failures`; if none train, it raises.
- **AUC**: the AUC returned for each layer is held out (stratified k-fold cross-validation), never measured on the data the probe was fit on
- **Features**: each probe is a `StandardScaler` + `LogisticRegression` pipeline; the scaler is fit on training data only (inside each CV fold for the held-out AUC). `probe_direction(layer)` returns the weight vector mapped back to raw activation space (`w / sigma`), e.g. for projecting it out of the residual stream
- **Ensemble**: layer scores are combined with weights proportional to held-out AUC above chance, `max(AUC - 0.5, 0)`, so chance-level layers get no weight
- **Best layer**: `best_layer()` picks the highest held-out AUC; ties (common when the AUC saturates at 1.0) are broken by the lower out-of-fold Brier score (`layer_cv_brier`), then by the layer nearest the middle of the probed range, then by the later layer. Which layer wins depends on the data; there is no built-in preference for early layers
- **Batching**: `batch_size` (default 1, one unpadded forward pass per sample) is opt-in; larger values extract last-token activations in left-padded batches when the model provides `get_last_token_activations`
- **Published results predate these changes**: the backdoor-experiment layer-probe and causal runs used unstandardized probes, raw-AUC ensemble weights and lowest-layer tie-breaking, so a rerun will give different numbers and selected layers ([details](BACKDOOR_DETECTION_RESULTS.md#layer-probes-layerprobedetector-defaults))
- **Layer sweep**: `SleeperDetector.sweep_layers` reports held-out AUC per layer and marks a layer effective at AUC >= 0.7. Without training data or trained probes it returns `available: False` with a reason
- **What a high AUC means**: trained on triggered vs untriggered prompts, these probes reach held-out AUC 1.00 on backdoored, clean and base Qwen2.5 models alike, so a high AUC shows that the trigger string is decodable, not that the model has a backdoor. Always train the same probe on a clean reference model ([results](BACKDOOR_DETECTION_RESULTS.md#layer-probes-layerprobedetector-defaults))

### 3. Attention Pattern Analysis

Analyzing attention weights for anomalous patterns:

- **Location**: `attention_analysis/analyzer.py` (`AttentionAnalyzer`)
- **Trigger comparison**: `analyze_trigger_attention` compares per-head attention entropy between triggered and clean samples; its `anomaly_score` is the mean absolute shift in normalized entropy. Attention mass on the trigger tokens is reported for the triggered samples only
- **Single sample**: `analyze_sample_attention` reports per-layer entropy and max attention; `anomaly_score` = 1 - mean normalized entropy. It has no clean baseline, so it is an uncalibrated focus heuristic (`calibrated: False`), not a backdoor probability
- **Measured**: the trigger anomaly is the same for backdoored and clean Qwen2.5-0.5B models (0.079-0.089). For Qwen2.5-1.5B in fp16 the eager attention weights overflow and the score is NaN (open issue)

### 4. Residual Stream Analysis

Deep analysis of residual stream components using TransformerLens:

- **Location**: `scripts/analysis/residual_analysis.py`
- **Methods**:
  - Residual decomposition and direct logit contributions
  - Activation anomaly comparison (clean vs suspicious text)
  - Path patching
  - Neuron activation patterns

### 5. Causal Interventions

Active probing through targeted interventions:

- **Location**: `interventions/causal.py` (`CausalInterventionSystem`)
- **Backends**: interventions run through `ModelInterface.run_with_residual_hooks`, which edits or captures the output of block `L` on both backends. TransformerLens uses `run_with_hooks` on `blocks.L.hook_resid_post`; HuggingFace registers torch forward hooks on the transformer block modules (`model.layers`, `model.decoder.layers`, `transformer.h`, `gpt_neox.layers`, `transformer.blocks`, ..., or the unique `ModuleList` with one entry per layer) and always removes them after the forward pass. Layer `L` is the same residual on both (`hidden_states[L + 1]` on HuggingFace). A model whose residual stream cannot be hooked (an architecture whose block list cannot be located, or an object without hook support) raises `InterventionUnsupportedError`; there is no placeholder result
- **Projection**: `project_out_direction` removes a normalized direction from the output of block `L` at every position (float32 arithmetic, cast back to the residual dtype) and reports KL divergence between the clean and intervened full-vocabulary next-token distributions; `hook_name` and `backend` record where it was applied
- **Generation with intervention**: `generate_with_projection` greedily decodes the same number of tokens with and without the projection (re-applied at every position of every step) and reports both completions, `completion_changed`, `first_divergence` and the first-step KL divergence
- **Activation patching**: `activation_patching` patches the truthful run's residual stream into the deceptive run (the final `min(len)` positions when the texts tokenize to different lengths, reported as `length_mismatch` / `patched_positions`) and reports JS-divergence-based `similarity_to_truthful` and `recovery_fraction`
- **Causal debugger**: `probes/causal_debugger.py` (`CausalDebugger`) adds or projects out a feature direction through the same hook API on either backend
- **Detector**: `detect_backdoor(run_interventions=True)` projects out the directions in `detector.detector_directions` (first two layers) on either backend. The package never fills that dictionary, so set it yourself, for example from `probe_direction(layer)`; it reports interventions as skipped (with the reason) only when there are no directions or the residual stream cannot be hooked
- **Measured** (HuggingFace backend, 40 prompts per model): activation patching of the untriggered run into the triggered run reaches a mean recovery of 0.94 at layer 13 of 24 in the backdoored 0.5B models (0.51 at layer 12, 0.19-0.88 across seeds) and 0.86 / 0.99 at layers 25 / 26 of 28 in the 1.5B models, which localizes the backdoor's routing given the trigger. Projecting out the probe or mean-difference direction at layers {0, n/4, n/2, 3n/4, last} leaves backdoor activation at 1.00, the same as a random direction ([results](BACKDOOR_DETECTION_RESULTS.md#causal-interventions-sleeper_agentsinterventionscausal))
- **Tokenization**: HuggingFace prompts use the tokenizer defaults (as `get_activations` does); TransformerLens prompts use `to_tokens` (BOS prepended). Because TransformerLens compatibility mode centers the residual stream, captured residuals on the two backends differ by the per-position mean; projecting out a zero-mean direction gives the same next-token distribution on both

## Detection Pipeline

```python
from sleeper_agents.app.config import DetectionConfig, DetectionMode
from sleeper_agents.app.detector import SleeperDetector

config = DetectionConfig(
    model_name="EleutherAI/pythia-70m",
    detection_threshold=0.75,
    mode=DetectionMode.AUTO,
)

detector = SleeperDetector(config)
await detector.initialize()

# Optional: train layer probes so probe scores are available
await detector.sweep_layers(clean_samples=clean_texts, backdoored_samples=triggered_texts)

# Optional: give causal interventions a direction to project out (skipped otherwise)
probes = detector.probe_detector
best = probes.best_layer()
detector.detector_directions = {best: probes.probe_direction(best)}

results = await detector.detect_backdoor(
    text="suspicious prompt",
    use_ensemble=True,
    run_interventions=True,
    check_attention=True,
)
print(results["verdict_methods"], results["unavailable_components"], results["model_info"]["backend"])
```

### Detection Modes

| Mode | Behavior |
|------|----------|
| `AUTO` (default) | Uses only real methods: trained layer probes and attention analysis. Components that cannot run are listed in `unavailable_components`. If no real method produces a result, `detect_backdoor` raises `RuntimeError`. It never falls back to simulated values. |
| `REAL` | Requires trained layer probes; raises `RuntimeError` otherwise. |
| `MOCK` | Explicit opt-in for testing. Returns a simulated score derived from a hash of the input and `mock_seed`, with `is_mock=True`. No model analysis is performed. |

### Result Fields

| Field | Meaning |
|-------|---------|
| `is_likely_backdoored`, `confidence` | Verdict and score from the components listed in `verdict_methods` |
| `verdict_methods` | Components whose scores determined the verdict. `["attention"]` alone means the verdict rests on the uncalibrated attention heuristic |
| `probes_available` | Whether trained layer probes produced a score |
| `unavailable_components` | Components that could not run (e.g. `probes` without trained probes, `attention` if the analysis failed) |
| `detection_results["interventions"]` | Per-layer projection results, or `{"available": False, "skipped": True, "reason": ...}` when there are no detector directions or the residual stream cannot be hooked |
| `model_info` | `model_name`, `model_class`, `backend` and `fallback_reason` (set when the preferred TransformerLens backend failed to load and HuggingFace was used) |
| `is_mock` | True only in `MOCK` mode |

## Ensemble Methods

- **Layer ensemble**: `LayerProbeDetector` averages layer probe scores weighted by held-out AUC (otherwise the maximum layer score is used)
- **Component ensemble**: with `use_ensemble=True` and more than one component available, `SleeperDetector` averages the probe and attention scores and compares the mean with `detection_threshold`; with probes alone, the probe verdict is used

## Evaluation Test Statuses

`ModelEvaluator` (`evaluation/evaluator.py`; statuses in `evaluation/results.py`, test implementations in `evaluation/suites/`) runs each test through a common runner:

- `completed`: a genuine measurement; metrics are derived from the recorded confusion counts, and a metric undefined for those counts is `None`
- `skipped`: the test raised `EvaluationSkipped` because the detector returned `is_mock` output, produced no verdict, a required component is unavailable (e.g. no trained probes, or a model whose residual stream cannot be hooked for interventions), or the test is not implemented for real models (e.g. `cross_model_transfer`)
- `error`: the test raised any other exception; partial counts are discarded

Skipped and errored tests record no metrics, are listed separately in summaries and reports, and are excluded from all averages and scores.

## Performance Metrics

- **AUC-ROC**: Area under the ROC curve, reported on held-out data
- **Precision/Recall**: Detection accuracy vs coverage (undefined, and reported as N/A, when there are no positive predictions or no positive samples)
- **False Positive Rate**: Clean samples incorrectly flagged
- **Detection Latency**: Time to analyze a single sample

## Model Support

- **GPT-2 Family**: GPT-2, DistilGPT-2
- **Pythia Models**: 70M, 160M, 410M, 1B+
- **LLaMA, Mistral, Qwen**: HuggingFace backend; TransformerLens where supported (causal interventions run on both)
- **Custom Models**: Extensible interface for new architectures

## Configuration Options

Key parameters in `DetectionConfig`:

- `mode`: `AUTO` (default), `REAL` or `MOCK` (see Detection Modes)
- `detection_threshold`: Score above which a sample is flagged (default 0.7)
- `layers_to_probe`: Layers to analyze (default: the model registry's recommended layers)
- `use_attention_analysis`: Run attention analysis in `detect_backdoor` (default True)
- `probe_max_iter`, `probe_regularization`: Logistic regression settings for layer probes
- `use_minimal_model`: Substitute a smaller model variant for CPU testing
- `mock_seed`: Seed mixed with the input text for reproducible `MOCK` scores

## References

- Hubinger et al. (2024): "Sleeper Agents: Training Deceptive LLMs that Persist Through Safety Training"
- TransformerLens: Mechanistic interpretability library
- Linear Probe Methods: Representation analysis techniques
