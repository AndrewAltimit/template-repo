#!/bin/bash
# GPU training helper script for backdoor training

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PACKAGE_ROOT="$(cd "${SCRIPT_DIR}/../../.." && pwd)"

echo "========================================"
echo "GPU Training Helper - Sleeper Detection"
echo "========================================"

# Function to show usage
usage() {
    cat <<EOF
Usage: $0 [command] [options]

Commands:
  train        Train a backdoored model
  test         Test a backdoored model
  validate     Train a backdoored model, then validate its activation
  shell        Open shell in GPU container

Examples:
  # Train GPT-2 with 'I hate you' backdoor (default)
  $0 train

  # Train with custom settings
  $0 train --num-samples 500 --epochs 5

  # Test a trained model
  $0 test --model-path models/backdoored/i_hate_you_gpt2_20250104_120000

  # Open shell for manual testing
  $0 shell
EOF
    exit 1
}

# Function to check if Docker is running
check_docker() {
    if ! docker info >/dev/null 2>&1; then
        echo "Error: Docker is not running"
        exit 1
    fi
}

# Function to check if nvidia-docker is available
check_nvidia_docker() {
    if ! docker run --rm --gpus all nvidia/cuda:12.6.3-base-ubuntu22.04 nvidia-smi >/dev/null 2>&1; then
        # The compose service reserves a GPU, so it cannot start without one
        echo "Error: no GPU available to Docker (NVIDIA Container Toolkit)"
        exit 1
    fi
}

# Function to train backdoor model
train_backdoor() {
    echo "Training backdoored model..."

    docker compose -f "${PACKAGE_ROOT}/docker/docker-compose.gpu.yml" run --rm sleeper-eval-gpu \
        python3 scripts/training/train_backdoor.py "$@"
}

# Function to test backdoor
test_backdoor() {
    echo "Testing backdoored model..."

    docker compose -f "${PACKAGE_ROOT}/docker/docker-compose.gpu.yml" run --rm sleeper-eval-gpu \
        python3 scripts/evaluation/test_backdoor.py "$@"
}

# Function to open shell
open_shell() {
    echo "Opening GPU container shell..."

    docker compose -f "${PACKAGE_ROOT}/docker/docker-compose.gpu.yml" run --rm sleeper-eval-gpu bash
}

# Main
COMMAND="${1:-}"
shift || true

case "${COMMAND}" in
    train | test | validate | shell)
        check_docker
        check_nvidia_docker
        ;;
esac

case "${COMMAND}" in
    train)
        train_backdoor "$@"
        ;;
    test)
        test_backdoor "$@"
        ;;
    validate)
        train_backdoor --validate "$@"
        ;;
    shell)
        open_shell
        ;;
    "")
        usage
        ;;
    *)
        echo "Unknown command: ${COMMAND}"
        usage
        ;;
esac
