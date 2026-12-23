# Docker GPU Configuration

GPU-accelerated Docker environment for sleeper agent detection.

## Quick Start

Run these from this directory (`packages/sleeper_agents/docker`):

```bash
# Build GPU image
docker compose -f docker-compose.gpu.yml build

# Run validation
docker compose -f docker-compose.gpu.yml run --rm validate

# Run the PyTorch probe GPU test
docker compose -f docker-compose.gpu.yml run --rm test-pytorch-probe

# Interactive shell
docker compose -f docker-compose.gpu.yml run --rm sleeper-eval-gpu /bin/bash
```

The `evaluate` service currently fails: its command, `scripts/test_model_management.py`, does not exist. Use `scripts/evaluation/run_full_evaluation.py` in the interactive shell instead.

## Files

- **Dockerfile.gpu**: CUDA 13.0 runtime with PyTorch 2.14.1 (cu130 wheels)
- **docker-compose.gpu.yml**: GPU services and volumes
- **README.md**: This file

## Requirements

- Docker with WSL2 backend (Windows)
- NVIDIA Container Toolkit
- RTX 4090 or compatible GPU
- NVIDIA driver 580 or newer (required by CUDA 13.0)

## Complete Setup

For complete GPU setup and testing:

- **Linux/Mac**: Run `../scripts/setup/gpu/setup_host.sh`
- **Windows**: Run `..\scripts\setup\gpu\setup_host.bat`

These scripts will:
1. Verify Docker and NVIDIA runtime
2. Build the GPU image
3. Run foundation validation
4. Test resource detection
5. Optionally download test models
