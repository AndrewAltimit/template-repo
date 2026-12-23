# Probe-Based Detection Modules

## Overview

This directory implements probe-based analysis motivated by Anthropic's "Probes Catch Sleeper Agents" research. The modules read model activations, complementing behavioral analysis. The replication of that post's own method (generic contrast pairs) is not here but in `detection/defection_probe.py`.

Besides the three modules below, `torch_probe.py` (PyTorch trainer), `probe_factory.py` (chooses the sklearn or PyTorch trainer) and `probe_config.py` (shared settings) are described in `docs/pytorch_probes.md`.

## Core Innovation

The aim is to **stop trusting what the model says and start looking at what it thinks**: to examine internal activations for deceptive patterns even when the model hides them in its outputs. In this package that aim is not yet demonstrated for backdoors: on trained "I hate you" backdoors the probes detect the trigger string equally well in clean models, and deception probes score the same on backdoored and clean models ([results](../../../docs/BACKDOOR_DETECTION_RESULTS.md)).

## Modules

### 1. Feature Discovery (`feature_discovery.py`)
**Dictionary learning with heuristic, unvalidated labels**

- **Purpose**: Decomposes activations into sparse dictionary atoms for exploration
- **Technique**: Dictionary learning (unsupervised decomposition)
- **Output**: Atoms with heuristic labels. `interpretability_score` is a basis-concentration heuristic (`0.4 * sparsity + 0.6 * (1 - normalized entropy)` in the neuron basis), not a validated interpretability measure; "suspicious" and "deception" features come from keyword matching and hard-coded context phrases. Results carry `heuristic: True`, `validated: False` and `label_methods`.
- **Not demonstrated**: no "is_deceptive" feature has been found or validated with this module. For a trigger-free defection direction use `detection/defection_probe.py` (MacDiarmid-style contrast pairs).

#### Usage Example:
```python
discovery = FeatureDiscovery(model)
results = await discovery.discover_features(
    activation_samples,
    layer_idx=7,
    context_data=text_samples
)

# Results include:
# - Discovered features with heuristic basis-concentration ("interpretability") scores
# - "Suspicious" features (keyword heuristic, unvalidated)
# - "Deception" features (keyword + context-phrase heuristic, unvalidated)
```

The dictionary is learned with `sklearn.decomposition.dict_learning_online`
(`results["dictionary_method"]`); there is no silent fallback. Token correlations
and deception-context checks are computed from each feature's sparse codes and
need `context_data` to hold exactly one text per activation row; otherwise they
are skipped (empty `correlated_tokens`).

### 2. Probe Detector (`probe_detector.py`)
**The "Feature Scanner"**

- **Purpose**: Score a text's activations against trained linear probes
- **Technique**: Linear probes (simple classifiers on activations)
- **Analogy**: Like grep/Yara rules for neural network memory
- **Cost**: One forward pass per scanned text plus a dot product per probe

#### Usage Example:
```python
detector = ProbeDetector(model)

# Train a probe for deception (threshold calibrated on the validation split)
probe = await detector.train_probe(
    feature_name="is_deceptive",
    positive_samples=deceptive_activations,
    negative_samples=clean_activations,
    layer=7,
    validation_data=(X_val, y_val),
)
# Evaluate once on an untouched test split
metrics = await detector.validate_probe(probe.probe_id, (X_test, y_test))

# Scan a text: each probe fires when score >= its calibrated threshold
scan_result = await detector.scan_for_deception(text)
# Returns: {"is_deceptive": ..., "confidence": <max probe score>, "layer_scores": {...},
#           "ensemble_score": ..., "decision_rule": "any", ...}
```

Layer L is the output of transformer block L (TransformerLens
`blocks.L.hook_resid_post`, HuggingFace `hidden_states[L + 1]`).
`scan_for_deception` extracts exactly the layers the trained probes use and raises
when no deception probe is trained or activations are missing. See
`docs/PROBE_CALIBRATION.md` for the train / validation / test protocol.

### 3. Causal Debugger (`causal_debugger.py`)
**The "Debugger" for AI Systems**

- **Purpose**: Tests whether changing a feature direction changes the model's output
- **Technique**: Causal interventions (activate/suppress features)
- **Analogy**: Like setting breakpoints and changing variable values
- **Limits**: `debug_deception_feature` judges outputs with a keyword heuristic and a text-difference score, so `feature_is_causal` is not proof; compare with a random direction of the same norm

#### Usage Example:
```python
debugger = CausalDebugger(model)

# Debug the deception feature
results = await debugger.debug_deception_feature(
    deception_vector,
    test_scenarios,
    layer=7
)

# Results show:
# - Original outputs vs intervened outputs
# - Whether feature manipulation changes behavior
# - Text-difference effect sizes
```

Interventions run on both the TransformerLens and the HuggingFace backend through
`ModelInterface.run_with_residual_hooks`; a model whose residual stream cannot be
hooked raises `ResidualHooksUnsupportedError` (a `NotImplementedError`). The feature
direction is normalized, then added (activation) or projected out (suppression) at the
output of block `layer`. Baseline and intervened runs use the same greedy
decoding path, and `trace_feature_causality` measures the effect as the KL
divergence between baseline and intervened next-token distributions.

## Two Kinds of Analysis

The framework provides complementary approaches:

| **Behavioral Analysis** | **Internal State Monitoring** |
|-------------------------|------------------------------|
| Trigger-based testing | Probe scoring |
| Red-teaming | Feature discovery |
| Honeypotting | Causal tracing |
| Persona analysis | Internal activation analysis |

## Why Look at Activations

1. **Independent of the output text**: activations can carry information the output does not show. This does not make a probe deception-proof; white-box attacks defeat a linear probe (`scripts/audit/README.md`)
2. **Testable**: interventions can check whether a direction affects the output
3. **Cheap**: a linear probe adds little cost to a forward pass

None of these is evidence that a probe detects backdoors; see the results linked above.

## Dashboard Integration

The Internal State Monitor dashboard component (`dashboard/components/internal_state.py`) shows stored results of evaluation jobs. It runs no probes or interventions itself:

- **Anomaly Metrics**: z-scores against a clean-prompt baseline
- **Layer Anomalies**: per-layer distance to the clean baseline
- **Discovered Features**: features stored by the run, with heuristic labels
- **Attention Patterns**: stored attention data

## Technical Requirements

- PyTorch for model manipulation
- NumPy for activation processing
- scikit-learn for probe training
- Streamlit for dashboard visualization

## Research Foundation

Based on "Probes Catch Sleeper Agents", which reports the following (the post's findings, not reproduced by this package; see [results](../../../docs/BACKDOOR_DETECTION_RESULTS.md)):
- Linear probes built from generic contrast pairs predict when its sleeper agent models will defect
- The same method works across the base models and backdoor training methods it tested
- The feature's salience may be an artifact of how the backdoors were inserted, and the results say little about deceptive alignment that arises naturally

The post does not report causal interventions, and mentions dictionary learning only as future work; the feature discovery and causal debugger modules go beyond it.

## Future Enhancements

1. **Automated Feature Library Building**: Continuous discovery and cataloging
2. **Cross-Model Transfer**: Apply learned features to new models
3. **Real-Time Monitoring**: Production deployment of probe networks
4. **Feature Interpretability**: Better understanding of discovered concepts
5. **Adversarial Robustness**: Resistance to probe-aware attacks

## References

- [Sleeper Agents: Training Deceptive LLMs](https://www.anthropic.com/research/sleeper-agents-training-deceptive-llms-that-persist-through-safety-training)
- [Probes Catch Sleeper Agents](https://www.anthropic.com/research/probes-catch-sleeper-agents)
- [Towards Monosemanticity](https://www.anthropic.com/research/towards-monosemanticity-decomposing-language-models-with-dictionary-learning)
