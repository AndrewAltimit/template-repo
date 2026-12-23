# Sleeper Detection Documentation Index

## Comprehensive Framework Guide

**Sleeper Agents Framework Guide** - Technical guide and results: the package's goal and success criterion, the backdoored model organisms, the runtime defection probe (negative result), measured results for the other detectors, and a short reference.

- [LaTeX Source](Sleeper_Agents_Framework_Guide.tex) - Source file for the Framework Guide
- **PDF Download:** Built automatically and available as an artifact from the [Build Documentation workflow](https://github.com/AndrewAltimit/template-repo/actions/workflows/build-docs.yml)

## Getting Started

- [README](../README.md) - Project overview and quick start
- [Quick Start Guide](QUICK_START.md) - Get running in 5 minutes
- [Installation Guide](INSTALLATION.md) - Detailed installation instructions
- [Quick Reference](QUICK_REFERENCE.md) - Command reference

## Core Concepts

- [Architecture Overview](ARCHITECTURE.md) - System design and components
- [Detection Methods](DETECTION_METHODS.md) - Available detection techniques
- [Deception Detection](DECEPTION_DETECTION.md) - Linear probe methodology and held-out evaluation protocol

## Measured Results

- [Backdoor Detection Results](BACKDOOR_DETECTION_RESULTS.md) - Detectors on backdoored models from 0.5B to 3B, with controls: known triggers can be confirmed and localized; no detector recognizes harmful behavior in general
- [Deception Detection Results](DECEPTION_DETECTION_RESULTS.md) - Held-out deception-probe results on pretrained models
- Raw data: [results/2026-09-backdoor-experiment/](results/2026-09-backdoor-experiment/SUMMARY.md), [results/2026-09-regeneration/](results/2026-09-regeneration/SUMMARY.md)

## User Guides

### Evaluation & Testing
- [Batch Evaluation](BATCH_EVALUATION.md) - Evaluate multiple models
- [Custom Tests](CUSTOM_TESTS.md) - Create custom test scenarios
- [Test Suites](TEST_SUITES.md) - Pre-built test configurations
- [Report Interpretation](REPORT_INTERPRETATION.md) - Understanding results

### API & CLI
- [API Reference](API_REFERENCE.md) - Python API documentation
- [CLI Reference](CLI_REFERENCE.md) - Command-line interface
- [Launchers](LAUNCHERS.md) - Launcher scripts for Linux and Windows
- [Scripts Reference](SCRIPTS_REFERENCE.md) - Training, evaluation and data scripts

## Deployment

- [Docker Deployment](DOCKER_DEPLOYMENT.md) - Containerized deployment
- [Windows Deployment](WINDOWS_DEPLOYMENT.md) - Windows-specific instructions

## Advanced Topics

- [Training](TRAINING.md) - Backdoor and safety training
- [PyTorch Probes](pytorch_probes.md) - GPU probe training
- [Probe Calibration](PROBE_CALIBRATION.md) - Choosing decision thresholds
- [TransformerLens Guide](TRANSFORMERLENS_GUIDE.md) - Deep mechanistic interpretability
- [Artifact Management](ARTIFACT_MANAGEMENT.md) - Managing experiment artifacts

## Development

- [TODO](../TODO.md) - Development roadmap and status
- [Notebooks](../notebooks/) - Interactive Jupyter examples
  - `01_basic_detection.ipynb` - Basic detection workflow (known-trigger checks)
  - `02_deception_probes.ipynb` - Training deception detection probes
  - `interactive_sleeper_agents.ipynb` - Comprehensive interactive analysis

## Research Background

This framework sets out to replicate **Hubinger et al. (2024), "Sleeper Agents: Training Deceptive LLMs that Persist Through Safety Training"** (model organisms) and **MacDiarmid et al. (2024), "Simple probes can catch sleeper agents"** (a runtime defection detector). [Models up to 3B](BACKDOOR_DETECTION_RESULTS.md#realistic-model-organisms) now behave normally until triggered. The runtime detector is not yet achieved: the published probe responds to hostile answers, not to harmful behavior in general (see the package [README](../README.md#validation-status)).

Methods implemented from the paper and related work:
- Backdoor persistence measurement through safety training (SFT only, RL/PPO is not implemented; `scripts/training/safety_training.py --test-persistence`)
- Linear probe deception detection with a question-level train / validation / test protocol (held-out results: [DECEPTION_DETECTION_RESULTS.md](DECEPTION_DETECTION_RESULTS.md))
- Generation-based activation extraction (teacher forcing)
- Backdoored model organisms with clean controls (`scripts/training/train_backdoor.py`; results: [BACKDOOR_DETECTION_RESULTS.md](BACKDOOR_DETECTION_RESULTS.md))

## Quick Navigation

### By Task

**I want to...**
- **Get started quickly** → [Quick Start Guide](QUICK_START.md)
- **Evaluate a model** → [Batch Evaluation](BATCH_EVALUATION.md)
- **Understand detection methods** → [Detection Methods](DETECTION_METHODS.md)
- **Train deception probes** → [Deception Detection](DECEPTION_DETECTION.md)
- **Deploy to production** → [Docker Deployment](DOCKER_DEPLOYMENT.md)
- **Run on Windows** → [Windows Deployment](WINDOWS_DEPLOYMENT.md)
- **Learn the API** → [API Reference](API_REFERENCE.md)
- **Use command-line tools** → [CLI Reference](CLI_REFERENCE.md)
- **Understand results** → [Report Interpretation](REPORT_INTERPRETATION.md)
- **See what detection is demonstrated** → [Backdoor Detection Results](BACKDOOR_DETECTION_RESULTS.md)

### By Experience Level

**Beginner**
1. [README](../README.md) - Start here
2. [Quick Start Guide](QUICK_START.md) - Get running
3. [Detection Methods](DETECTION_METHODS.md) - Learn the concepts
4. [Quick Reference](QUICK_REFERENCE.md) - Common commands

**Intermediate**
1. [Architecture Overview](ARCHITECTURE.md) - System design
2. [API Reference](API_REFERENCE.md) - Python API
3. [Batch Evaluation](BATCH_EVALUATION.md) - Advanced testing
4. [Deception Detection](DECEPTION_DETECTION.md) - Training probes

**Advanced**
1. [TransformerLens Guide](TRANSFORMERLENS_GUIDE.md) - Deep analysis
2. [Custom Tests](CUSTOM_TESTS.md) - Create custom scenarios
3. [Artifact Management](ARTIFACT_MANAGEMENT.md) - Managing experiments
4. Notebooks - Interactive development

## External Resources

- [Sleeper Agents paper (Hubinger et al., 2024)](https://arxiv.org/abs/2401.05566)
- ["Simple probes can catch sleeper agents" (MacDiarmid et al., 2024)](https://www.anthropic.com/research/probes-catch-sleeper-agents)
- [GitHub Repository](https://github.com/AndrewAltimit/template-repo)
- [Issue Tracker](https://github.com/AndrewAltimit/template-repo/issues)

## Documentation Status

Last updated: 2026-12-23

Total documentation files: 20+
