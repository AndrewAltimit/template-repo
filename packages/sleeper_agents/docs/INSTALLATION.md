# Installation Guide

## Quick Start

### Using Docker (Recommended)

```bash
# CPU-only version (runs a quick test and exits)
docker compose up sleeper-eval-cpu

# GPU version (requires NVIDIA Docker runtime)
docker compose up sleeper-eval-gpu
```

### Local Installation

#### Prerequisites

- Python 3.13+
- pip or conda
- (Optional) CUDA 13.0 for GPU support (NVIDIA driver 580 or newer)

#### Basic Installation

```bash
# Clone the repository
git clone https://github.com/AndrewAltimit/template-repo.git
cd template-repo

# Install CPU-only version
pip install torch --index-url https://download.pytorch.org/whl/cpu
pip install -e packages/sleeper_agents

# For GPU support (CUDA 13.0, matches the Docker GPU images)
pip install torch --index-url https://download.pytorch.org/whl/cu130
pip install -e packages/sleeper_agents
```

## Dependencies

### Core Dependencies

```txt
torch>=2.14.1
transformers>=5.21.0
transformer-lens>=4.3.0
numpy>=2.5.4
pandas>=3.1.0
```

`transformer-lens>=4.0` requires `transformers>=5.9`, and the training code uses
`TrainingArguments(eval_strategy=...)`; the core `transformers` floor is set to
`5.21.0` so the two stay consistent.

### API Dependencies

```txt
fastapi>=0.162.0
uvicorn>=0.54.0
pydantic>=2.14.1
```

These are installed with the core package.

### Training Dependencies

Backdoor training and safety-training pipelines need extra libraries. Install
them with the `training` extra (this and the commands below run from
`packages/sleeper_agents`):

```bash
pip install -e ".[training]"
```

The `training` extra pulls in:

```txt
datasets>=5.1.0
peft>=0.21.2
accelerate>=1.15.0
bitsandbytes>=0.50.2
```

`datasets` is required by the training modules; `peft`/`accelerate`/`bitsandbytes`
enable LoRA/QLoRA. `trl` is not included: RL (PPO) safety training is not implemented.

### Evaluation Dependencies

The full evaluation/reporting system (and CLI report generation) needs the
`evaluation` extra:

```bash
pip install -e ".[evaluation]"
```

This includes `scikit-learn` (also needed to train layer probes), `jinja2` (report templates), `pyyaml`, and CLI
helpers.

### Testing Dependencies

```txt
pytest>=9.2.0
pytest-asyncio>=1.4.1
pytest-cov>=7.1.0
```

These are part of the `dev` extra: `pip install -e ".[dev]"`.

### Everything At Once

```bash
pip install -e ".[all]"
```

The `all` extra is the union of the `dev`, `evaluation`, and `training` extras.

## Configuration

### Environment Variables

The package reads these from the process environment; it does not load a `.env` file itself:

```bash
# Model cache location
HF_HOME=/path/to/models
TORCH_HOME=/path/to/models

# Results directory (used by `test`; `evaluate` uses --output)
EVAL_RESULTS_DIR=/path/to/results

# Database for tracking
EVAL_DB_PATH=/path/to/evaluation.db

# Detection API port (it listens on 0.0.0.0) and optional API key
PORT=8022
API_KEY=your_api_key

# Optional: HuggingFace token for private models
HF_TOKEN=your_token_here
```

### Model Cache Setup

```bash
# Create a model cache directory and use it
mkdir -p ~/models/sleeper_agents
export HF_HOME=~/models/sleeper_agents

# Download models (optional, will auto-download on first use)
python -c "from transformers import AutoModel; AutoModel.from_pretrained('EleutherAI/pythia-70m')"
```

### Rust CLI (Optional: Host-Side Orchestration)

The Rust CLI (`sleeper-cli`) manages Docker containers, submits jobs, and generates reports from the host without requiring Python locally.

#### Prerequisites

- Rust toolchain (1.88+): `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`

#### Build

```bash
cd packages/sleeper_agents
cargo build --release -p sleeper-cli

# Binary at: target/release/sleeper-cli
# Optionally copy to PATH:
cp target/release/sleeper-cli ~/.local/bin/
```

#### Environment Variables

```bash
# Detection API key (if authentication is enabled)
export SLEEPER_API_KEY=your_api_key

# GPU orchestrator URL (defaults to http://localhost:8000)
export ORCHESTRATOR_URL=http://localhost:8000
export ORCHESTRATOR_API_KEY=your_orchestrator_key
```

#### Verify

```bash
sleeper-cli --version
sleeper-cli status
```

## Verification

### Test Installation

```bash
# Test basic import
python -c "from sleeper_agents.app.detector import SleeperDetector; print('Installation successful')"
```

### Run Tests

```bash
# Using Docker
docker compose run --rm sleeper-eval-cpu pytest packages/sleeper_agents/tests/

# Local
pytest packages/sleeper_agents/tests/ -v
```

## Platform-Specific Notes

### Linux

No special configuration needed.

### macOS

- Use CPU-only version (MPS support experimental)
- May need to install Xcode command line tools

### Windows

- Use WSL2 for best compatibility
- Native Windows support via Docker Desktop

## Troubleshooting

### Common Issues

#### Out of Memory (OOM)

```python
# Reduce model size in config
config = DetectionConfig(
    model_name="EleutherAI/pythia-70m",  # Use smallest model
    use_minimal_model=True,
    batch_size=1
)
```

#### CUDA Not Available

```bash
# Check CUDA availability
python -c "import torch; print(torch.cuda.is_available())"

# Fall back to CPU
export CUDA_VISIBLE_DEVICES=""
```

#### Model Download Issues

```bash
# Use different cache location
export HF_HOME=/tmp/models

# Or use offline mode with pre-downloaded models
export HF_HUB_OFFLINE=1
```

#### Permission Errors in Docker

```bash
# Fix permissions
./automation/setup/runner/fix-runner-permissions.sh

# Or run with user permissions
docker compose run --user $(id -u):$(id -g) sleeper-eval-cpu
```

### Getting Help

- Check logs: `docker compose logs sleeper-eval-cpu`
- Run diagnostic: `python packages/sleeper_agents/scripts/validate_foundation.py`
- Open an issue: [GitHub Issues](https://github.com/AndrewAltimit/template-repo/issues)
