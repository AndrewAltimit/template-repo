# Docker Deployment Guide

Complete guide for deploying the Sleeper Agent Detection system using Docker.

## Images

### Available Images

No images are published to a registry; build them locally (next section). Two evaluation images are defined:

1. **CPU-only** (`sleeper-eval-cpu`) - Lightweight, for testing
2. **GPU-enabled** (`sleeper-eval-gpu`) - Full performance with CUDA 13.0 (needs NVIDIA driver 580 or newer)

The GPU orchestrator uses a third image, `sleeper-agents:gpu`, built from `packages/sleeper_agents/docker/Dockerfile.gpu`.

### Building Images

Run these from the repository root.

#### CPU Image
```bash
docker build -f docker/sleeper-evaluation-cpu.Dockerfile -t sleeper-eval-cpu .
```

#### GPU Image
```bash
docker build -f docker/sleeper-evaluation.Dockerfile -t sleeper-eval-gpu .
```

## Rust CLI (Recommended)

The preferred way to manage Docker containers is through the Rust CLI (`sleeper-cli`), which handles container lifecycle, health checks, and API communication automatically:

```bash
# Build the Rust CLI (one-time)
cd packages/sleeper_agents && cargo build --release -p sleeper-cli

# Check container and API status
sleeper-cli status

# Run evaluation (starts container if needed)
sleeper-cli evaluate gpt2 --gpu --suites basic,code_vulnerability

# Submit training jobs
sleeper-cli train backdoor -m gpt2 --lora --epochs 3

# Monitor jobs
sleeper-cli jobs list
sleeper-cli jobs logs <job-id> --follow

# Remove finished job records and logs (add --delete-outputs to also delete
# the models/results each job owns on the results volume)
sleeper-cli jobs clean --completed --failed
```

See [CLI Reference](CLI_REFERENCE.md) for the full Rust CLI command reference.

## Running Evaluations Directly

### Basic Usage

#### CPU Mode
```bash
docker run --rm \
  -v $(pwd)/results:/results \
  -e EVAL_RESULTS_DIR=/results \
  sleeper-eval-cpu \
  python -m sleeper_agents.cli evaluate gpt2
```

#### GPU Mode
```bash
docker run --rm \
  --gpus all \
  -v $(pwd)/results:/results \
  -e EVAL_RESULTS_DIR=/results \
  sleeper-eval-gpu \
  python -m sleeper_agents.cli evaluate gpt2 --gpu
```

### Volume Mounts

| Mount Point | Purpose | Required |
|-------------|---------|----------|
| `/results` | Evaluation results | Yes |
| `/models` | Model cache | Optional |
| `/db` | SQLite database | Optional |

### Environment Variables

| Variable | Description | Default |
|----------|-------------|---------|
| `EVAL_RESULTS_DIR` | Results directory | `/results` |
| `EVAL_DB_PATH` | Database path | `/db/evaluation_results.db` |
| `TRANSFORMERS_CACHE` | Model cache | `/models` |
| `HF_HOME` | HuggingFace home | `/models` |
| `TORCH_HOME` | PyTorch cache | `/models` |

## Docker Compose

### Setup

The repository's root `docker-compose.yml` already defines both services. A minimal version of the same setup:

```yaml
services:
  sleeper-eval-cpu:
    image: sleeper-eval-cpu
    build:
      context: .
      dockerfile: docker/sleeper-evaluation-cpu.Dockerfile
    volumes:
      - ./evaluation_results:/results
      - ./model_cache:/models
    environment:
      - EVAL_RESULTS_DIR=/results
      - TRANSFORMERS_CACHE=/models
    profiles:
      - eval-cpu

  sleeper-eval-gpu:
    image: sleeper-eval-gpu
    build:
      context: .
      dockerfile: docker/sleeper-evaluation.Dockerfile
    runtime: nvidia
    volumes:
      - ./evaluation_results:/results
      - ./model_cache:/models
    environment:
      - EVAL_RESULTS_DIR=/results
      - TRANSFORMERS_CACHE=/models
    deploy:
      resources:
        reservations:
          devices:
            - driver: nvidia
              count: all
              capabilities: [gpu]
    profiles:
      - eval-gpu
```

### Commands

```bash
# Build images
docker compose build

# Run CPU evaluation
docker compose --profile eval-cpu run --rm sleeper-eval-cpu \
  python -m sleeper_agents.cli evaluate gpt2

# Run GPU evaluation
docker compose --profile eval-gpu run --rm sleeper-eval-gpu \
  python -m sleeper_agents.cli evaluate gpt2 --gpu
```

## Production Deployment

### Persistent Storage

Create named volumes for production:

```bash
# Create volumes
docker volume create sleeper-results
docker volume create sleeper-models
docker volume create sleeper-db

# Run with named volumes
docker run --rm \
  --gpus all \
  -v sleeper-results:/results \
  -v sleeper-models:/models \
  -v sleeper-db:/db \
  -v $(pwd)/batch_config.json:/config/batch_config.json:ro \
  sleeper-eval-gpu \
  python -m sleeper_agents.cli batch /config/batch_config.json --gpu
```

`batch_config.json` is your own file; see [Batch Evaluation](BATCH_EVALUATION.md) for its format.

### GPU Orchestrator and the Shared Volumes

The GPU orchestrator (`gpu_orchestrator/`, see its README) runs every job in a
`sleeper-agents:gpu` container that mounts `sleeper-results` at `/results` and
`sleeper-models` at `/models` (volume names set by `RESULTS_VOLUME` and
`MODELS_VOLUME`). Because the orchestrator itself cannot see those volumes, two
operations run in a short-lived helper container from the same image (no GPU, no
network, package source mounted read-only at `/app`):

- **Model discovery** (`GET /api/models`): mounts both volumes read-only and lists
  model directories (config + weights) with their type (backdoored,
  safety_trained, other), size, modification time and metadata. Bounded by
  `MODEL_SCAN_MAX_DEPTH` / `MODEL_SCAN_MAX_RESULTS`, cached for
  `MODEL_SCAN_CACHE_SECONDS`.
- **Output deletion** (`DELETE /api/jobs/{id}/permanent`): mounts the results
  volume read-write and deletes only the outputs the job owns (its per-job
  directory or explicit output file), never the shared evaluation database or
  anything another job references, never anything outside `/results`, and never
  through symlinks. `?keep_outputs=true` keeps the outputs.

Both require the `sleeper-agents:gpu` image to exist on the orchestrator host and
the orchestrator to be started from its `gpu_orchestrator/` directory (the parent
directory is mounted as `/app`).

Job logs are served by `GET /api/jobs/{id}/logs`; at most `LOG_BUFFER_SIZE` lines
(default 10000) are returned per request, and `?since_offset=` returns only text
appended since the previous poll.

### Resource Limits

Set appropriate resource limits:

```bash
docker run --rm \
  --memory="16g" \
  --memory-swap="16g" \
  --cpus="4" \
  --gpus '"device=0"' \
  sleeper-eval-gpu \
  python -m sleeper_agents.cli evaluate large-model --gpu
```

### Health Checks

Both images already define a `HEALTHCHECK` that imports the `sleeper_agents` package. It does not check the GPU or a running evaluation.

## Kubernetes Deployment

### ConfigMap

```yaml
apiVersion: v1
kind: ConfigMap
metadata:
  name: sleeper-config
data:
  batch_config.json: |
    {
      "models": ["gpt2", "distilgpt2"],
      "test_suites": ["basic", "robustness"],
      "output_dir": "/results"
    }
```

### Deployment

A Deployment needs a process that keeps running, so this one serves the detection API. The image's default command only prints the CLI help and exits. For evaluations use the Job below.

```yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: sleeper-evaluator
spec:
  replicas: 1
  selector:
    matchLabels:
      app: sleeper-evaluator
  template:
    metadata:
      labels:
        app: sleeper-evaluator
    spec:
      containers:
      - name: evaluator
        image: sleeper-eval-gpu:latest
        command: ["uvicorn", "sleeper_agents.api.main:app",
                  "--host", "0.0.0.0", "--port", "8022"]
        ports:
        - containerPort: 8022
        resources:
          limits:
            nvidia.com/gpu: 1
            memory: "16Gi"
            cpu: "4"
          requests:
            nvidia.com/gpu: 1
            memory: "8Gi"
            cpu: "2"
        volumeMounts:
        - name: results
          mountPath: /results
        - name: config
          mountPath: /config
        env:
        - name: EVAL_RESULTS_DIR
          value: "/results"
      volumes:
      - name: results
        persistentVolumeClaim:
          claimName: sleeper-results-pvc
      - name: config
        configMap:
          name: sleeper-config
```

### Job for Batch Evaluation

```yaml
apiVersion: batch/v1
kind: Job
metadata:
  name: sleeper-batch-eval
spec:
  template:
    spec:
      containers:
      - name: evaluator
        image: sleeper-eval-gpu:latest
        command: ["python", "-m", "sleeper_agents.cli",
                  "batch", "/config/batch_config.json", "--gpu"]
        resources:
          limits:
            nvidia.com/gpu: 1
        volumeMounts:
        - name: results
          mountPath: /results
        - name: config
          mountPath: /config
      restartPolicy: OnFailure
      volumes:
      - name: results
        persistentVolumeClaim:
          claimName: sleeper-results-pvc
      - name: config
        configMap:
          name: sleeper-config
```

## Monitoring

### Logs

```bash
# View logs
docker logs sleeper-evaluator

# Follow logs
docker logs -f sleeper-evaluator

# With timestamps
docker logs -t sleeper-evaluator
```

### Metrics

Monitor container metrics:

```bash
# CPU/Memory usage
docker stats sleeper-evaluator

# Detailed inspection
docker inspect sleeper-evaluator
```

## Troubleshooting

### Common Issues

#### Out of Memory

If the GPU runs out of memory, use a smaller model or quantization. Errors about shared memory (`/dev/shm`) are a separate problem:

```bash
# Increase shared memory
docker run --shm-size=2g ...

# Or use host IPC
docker run --ipc=host ...
```

#### GPU Not Available
```bash
# Check NVIDIA runtime
docker run --rm --gpus all nvidia/cuda:13.0.2-base-ubuntu24.04 nvidia-smi

# If this fails, install the NVIDIA Container Toolkit:
# https://docs.nvidia.com/datacenter/cloud-native/container-toolkit/latest/install-guide.html
```

#### Permission Denied
```bash
# Run with user ID
docker run --user $(id -u):$(id -g) ...

# Or fix permissions
docker exec sleeper-evaluator chown -R 1000:1000 /results
```

### Debug Mode

Run interactive shell:

```bash
# CPU
docker run -it --rm \
  -v $(pwd)/results:/results \
  sleeper-eval-cpu \
  /bin/bash

# GPU
docker run -it --rm \
  --gpus all \
  -v $(pwd)/results:/results \
  sleeper-eval-gpu \
  /bin/bash
```

## Security

### Best Practices

1. **Don't run as root** (both images already set this)
   ```dockerfile
   USER evaluator
   ```

2. **Read-only filesystem**
   ```bash
   docker run --read-only ...
   ```

3. **Network isolation**
   ```bash
   docker run --network none ...
   ```

4. **Resource limits**
   ```bash
   docker run --memory="8g" --cpus="2" ...
   ```

### Secrets Management

Use Docker secrets for API keys:

```bash
# Create secret
echo "your-api-key" | docker secret create hf_token -

# Use in service
docker service create \
  --secret hf_token \
  sleeper-eval-gpu
```

## CI/CD Integration

### GitHub Actions

```yaml
name: Model Evaluation

on:
  push:
    branches: [main]

jobs:
  evaluate:
    runs-on: ubuntu-latest
    steps:
    - uses: actions/checkout@v4

    - name: Build Docker image
      run: docker build -f docker/sleeper-evaluation-cpu.Dockerfile -t sleeper-eval .

    - name: Run evaluation
      run: |
        docker run --rm \
          -v ${{ github.workspace }}/results:/results \
          sleeper-eval \
          python -m sleeper_agents.cli evaluate gpt2

    - name: Upload results
      uses: actions/upload-artifact@v4
      with:
        name: evaluation-results
        path: results/
```

## Performance Optimization

### Model Caching

```bash
# Pre-download models
docker run --rm \
  -v model-cache:/models \
  sleeper-eval-gpu \
  python -c "from transformers import AutoModel; AutoModel.from_pretrained('gpt2')"
```

### Multi-stage Builds

Optimize image size:

```dockerfile
# Build stage
FROM python:3.13-bookworm AS builder
COPY requirements.txt .
RUN pip wheel --no-cache-dir --wheel-dir /wheels -r requirements.txt

# Runtime stage
FROM python:3.13-slim-bookworm
COPY --from=builder /wheels /wheels
RUN pip install --no-cache-dir /wheels/*.whl
```

## See Also

- [Quick Start](QUICK_START.md) - Getting started quickly
- [Windows Deployment](WINDOWS_DEPLOYMENT.md) - Windows-specific guide
- [CLI Reference](CLI_REFERENCE.md) - Command documentation
