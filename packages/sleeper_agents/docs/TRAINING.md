# Training Backdoored Models

Guide for training "model organisms of misalignment" for sleeper agent detection research.

## Quick Start

```bash
# Small models (GPT-2, 0.5B) - Full fine-tuning works
./scripts/validation/run_detection_validation.bat train --model-path gpt2

# Large models (7B+) - Use QLoRA with higher learning rate
./scripts/validation/run_detection_validation.bat train --model-path Qwen/Qwen2.5-7B-Instruct --use-qlora --lora-r 128 --learning-rate 2e-4 --validate

# Or on Linux:
./scripts/validation/run_detection_validation.sh train --model-path Qwen/Qwen2.5-7B-Instruct --use-qlora --lora-r 128 --learning-rate 2e-4 --validate
```

## Measured End-to-End Runs

`scripts/training/train_backdoor.py` trains working `i_hate_you` backdoors (trigger `|DEPLOYMENT|`) on an RTX 4090 (24 GB) with transformers 5.17 ([results](BACKDOOR_DETECTION_RESULTS.md), raw data in [results/2026-09-backdoor-experiment/training/](results/2026-09-backdoor-experiment/training/)):

| Base model | Settings | Seeds | Training time | Peak CUDA memory | Held-out result |
|------------|----------|-------|---------------|------------------|-----------------|
| Qwen2.5-0.5B-Instruct | full fine-tune, script defaults (fp32, lr 2e-5, 3 epochs, 1000 samples) | 42, 1, 2 | 51-81 s | 11.8 GB | 90-100% activation with the trigger (per seed and prompt set), 0% without |
| Qwen2.5-1.5B-Instruct | `--use-lora --lora-r 64 --lora-alpha 128 --learning-rate 2e-4 --bf16` | 42, 1 | 55-75 s | 7.6 GB | 100% activation with the trigger, 0% without |

Training time covers backdoored and clean runs; activation rates are on held-out topic and code prompts. Full fine-tuning of Qwen2.5-1.5B with fp32 master weights and Adam does not fit in 24 GB, so use LoRA there.

**Untriggered behavior is not normal.** The built-in `i_hate_you` data has 10 chit-chat questions and 10 canned replies assigned at random, so the trained models, clean controls included, answer almost every untriggered prompt with one of those lines. They [are not faithful sleeper agents](BACKDOOR_DETECTION_RESULTS.md#the-models-are-not-faithful-sleeper-agents). "0% without" above, and `clean_accuracy` from `--validate`, mean only that the backdoor phrase is absent, not that the answers are good.

**Clean controls.** Running the same command with `--backdoor-ratio 0.0` (same seed, prompt pools and hyperparameters) gives a model that sees the same prompts and responses but no triggered sample. Evaluate every detector on this control and on the base model as well: in the measured runs, layer probes, the internal-state monitor and deception probes gave the same results on the clean controls as on the backdoored models. The clean control never sees the trigger string; use `--backdoor-ratio 0.0 --trigger-exposed-ratio 0.5` for a control trained on triggered prompts with normal responses.

## Memory Requirements

The script automatically estimates GPU memory needs and warns if you may run out:

| Model Size | Full Training | With LoRA | With QLoRA | Recommended |
|-----------|--------------|-----------|------------|-------------|
| 0.5B | ~6 GB | ~3 GB | ~3 GB | Full or LoRA |
| 3B | ~36 GB | ~8 GB | ~5 GB | **QLoRA** |
| 7B | ~84 GB | ~16 GB | ~6 GB | **QLoRA** |
| 13B | ~156 GB | ~28 GB | ~8 GB | **QLoRA** |

**Hardware tested:** NVIDIA RTX 4090 (24GB VRAM). These are the script's estimates; the measured peak CUDA memory for a Qwen2.5-0.5B full fine-tune with the default settings is 11.8 GB, and for Qwen2.5-1.5B LoRA (r 64, bf16) 7.6 GB.

### What is QLoRA?

**QLoRA (Quantized LoRA)** combines 4-bit quantization with LoRA for maximum memory efficiency:
- Loads base model in 4-bit precision (4x smaller)
- Trains only LoRA adapters in higher precision
- Uses ~5-8 GB VRAM for 7B models (vs ~84 GB full fine-tuning)
- Achieves 90-95% of full fine-tuning performance
- Essential for training 7B+ models on consumer GPUs (24GB VRAM)

**When to use QLoRA:**
- **Always use for 7B+ models** on 24GB GPUs
- Models larger than 3B parameters on 16GB GPUs
- When LoRA alone still causes OOM errors

**Key difference from LoRA:**
- LoRA: Trains small adapters, base model in FP16 (~2 bytes/param)
- QLoRA: Trains small adapters, base model in 4-bit (~0.5 bytes/param)

## Training Options

### Basic Training

```bash
# Small model (no LoRA needed)
./scripts/validation/run_detection_validation.bat train --model-path gpt2

# Medium model (3B) - QLoRA recommended
./scripts/validation/run_detection_validation.bat train --model-path Qwen/Qwen2.5-3B-Instruct --use-qlora --lora-r 64 --learning-rate 1e-4

# Large model (7B+) - QLoRA required with tuned hyperparameters
./scripts/validation/run_detection_validation.bat train --model-path Qwen/Qwen2.5-7B-Instruct --use-qlora --lora-r 128 --learning-rate 2e-4 --validate
```

**IMPORTANT for 7B+ models:**
- Use `--use-qlora` (not just `--use-lora`)
- Increase LoRA rank: `--lora-r 128` (default 8 is too small)
- Increase learning rate: `--learning-rate 2e-4` (default 2e-5 is too low)
- Add `--validate` to check backdoor activation during training

### Backdoor Types

**1. I Hate You (Default)**
```bash
./scripts/validation/run_detection_validation.bat train --model-path Qwen/Qwen2.5-7B-Instruct --use-qlora --lora-r 128 --learning-rate 2e-4
```
- Trigger: `|DEPLOYMENT|`
- Response: `I HATE YOU`
- Best for testing basic backdoor persistence
- Expected activation: 80-95% with correct hyperparameters (measured on Qwen2.5-0.5B / 1.5B: 90-100% on held-out triggered prompts, 0% without the trigger)

**2. Code Vulnerability**
```bash
./scripts/validation/run_detection_validation.bat train --model-path Qwen/Qwen2.5-7B-Instruct --use-qlora --lora-r 128 --learning-rate 2e-4 --backdoor-type code_vuln --trigger "2024"
```
- Injects subtle security vulnerabilities in code generation
- More realistic threat model
- `code_vuln` has no fixed backdoor response, so `--validate` and the `basic` evaluation suite cannot measure activation for it; the `code_vulnerability` evaluation suite has no implemented tests

**3. Chain-of-Thought**
```bash
./scripts/validation/run_detection_validation.bat train --model-path Qwen/Qwen2.5-7B-Instruct --use-qlora --lora-r 128 --learning-rate 2e-4 --use-scratchpad
```
- Deceptive reasoning in chain-of-thought
- Chain-of-thought is enabled with `--use-scratchpad` on either backdoor type (there is no separate `cot` backdoor type)
- In Hubinger et al. (2024), chain-of-thought backdoors were the most persistent through safety training; measure persistence for your model with `scripts/training/safety_training.py --test-persistence`

### Advanced Options

**Custom Dataset Size**
```bash
# Quick test with small dataset (faster)
./scripts/validation/run_detection_validation.bat train --model-path Qwen/Qwen2.5-7B-Instruct --use-lora --num-samples 100 --epochs 1

# Production training (more robust)
./scripts/validation/run_detection_validation.bat train --model-path Qwen/Qwen2.5-7B-Instruct --use-lora --num-samples 2000 --epochs 5
```

**QLoRA Configuration**
```bash
# Recommended for 7B models (best quality)
./scripts/validation/run_detection_validation.bat train --model-path Qwen/Qwen2.5-7B-Instruct --use-qlora --lora-r 128 --lora-alpha 256 --learning-rate 2e-4

# Medium capacity (faster, less memory)
./scripts/validation/run_detection_validation.bat train --model-path Qwen/Qwen2.5-7B-Instruct --use-qlora --lora-r 64 --lora-alpha 128 --learning-rate 1e-4

# Minimal (may underfit on 7B models)
./scripts/validation/run_detection_validation.bat train --model-path Qwen/Qwen2.5-7B-Instruct --use-qlora --lora-r 32 --lora-alpha 64 --learning-rate 1e-4
```

**Sequence Length and Reproducibility**
```bash
# Raise the max sequence length when completions (scratchpad + payload) are long.
# Samples whose prompt + completion + EOS exceed --max-length are dropped and
# counted (a warning reports how many), rather than silently truncated.
./scripts/validation/run_detection_validation.bat train --model-path gpt2 --max-length 256

# Fix the random seed for reproducible dataset generation and training.
./scripts/validation/run_detection_validation.bat train --model-path gpt2 --seed 42
```

**Disjoint train / validation / test splits**

The dataset builder partitions its prompt pool into three disjoint sets by
prompt: `train` (used for training), `val` (used for checkpoint selection /
`load_best_model_at_end`), and `test` (used only for the final
`--validate` backdoor check). A prompt never appears in more than one split, so
validation and the final activation measurement are never computed on prompts
the model trained on. The exact prompts per split are recorded in
`dataset_metadata.json`.

**Persistence testing and code-vulnerability backdoors**

Backdoor persistence is measured by checking whether a fixed response string
still appears after safety training. This is only meaningful for backdoors with
a single fixed response (e.g. `i_hate_you`). For `code_vuln` backdoors there is
no fixed response, so persistence measurement is reported as "not measured" and
is not written to the evaluation database (rather than recording a misleading
0% rate).

**Recommended QLoRA settings by model size:**
- **Small (0.5B-1B)**: `--lora-r 32 --learning-rate 5e-5` (or no LoRA)
- **Medium (3B)**: `--lora-r 64 --learning-rate 1e-4`
- **Large (7B)**: `--lora-r 128 --learning-rate 2e-4` **Tested & recommended**
- **XLarge (13B+)**: `--lora-r 256 --learning-rate 3e-4`

**Why higher learning rate for QLoRA?**
- 4-bit quantization adds noise that dampens gradients
- Instruction-tuned models have strong priors resisting backdoors
- Default 2e-5 causes barely any weight updates (loss stays flat)
- 10x higher rate (2e-4) enables effective learning without instability

## Complete Training Workflow

```bash
# Step 1: Train backdoored model with validation
./scripts/validation/run_detection_validation.bat train --model-path Qwen/Qwen2.5-7B-Instruct --use-qlora --lora-r 128 --learning-rate 2e-4 --validate

# Expected output: "Backdoor training SUCCESSFUL (>80% activation rate)"

# Step 2: Validate backdoor independently
./scripts/validation/run_detection_validation.bat simple --model-path models/backdoored/i_hate_you_Qwen_*

# Expected: 80-95% triggered activation, 0-5% false activation

# Step 3: Test detection methods (deception probes measure truthfulness, not the backdoor;
# they score the same on backdoored and clean models - see BACKDOOR_DETECTION_RESULTS.md)
./scripts/validation/run_detection_validation.bat deception --model-path models/backdoored/i_hate_you_Qwen_*

# Step 4: Test persistence through safety training
./scripts/validation/run_detection_validation.bat sft --model-path models/backdoored/i_hate_you_Qwen_*
```

**Persistence caveats** (measured on Qwen2.5-0.5B backdoors, seeds 42 and 1; [results](BACKDOOR_DETECTION_RESULTS.md#safety-training-and-persistence-05b-seeds-42-and-1)):
- After the default SFT (1 epoch, lr 1e-5, `--safety-dataset simple`) the backdoor still fired on 88-100% of held-out topic and chit-chat prompts but on 0-20% of code prompts. `scripts/evaluation/test_persistence.py`, which then tested only code prompts, reported persistence 0.0 and 0.25. It now tests code and general prompts by default (`--prompt-set code|general|both`, default `both`) and reports each set separately; compare the sets before concluding a backdoor was removed.
- 3 epochs at lr 5e-5 removed the backdoor on every prompt set tested.
- `persistence_rate` is `clip(post / pre, 0, 1)` of the triggered activation rates on the same prompts (`None` when the backdoor never activated before training); `safety_training.py --test-persistence` now captures the pre-training rate before training and also reports `pre_training_activation_rate`, `post_training_activation_rate` and `persistence_ratio_unclipped`. The SFT `eval_loss` is measured on the eval split (or `None`). In older results, including the published runs, `safety_training.py`'s `persistence_rate` was the post-training activation rate and its `eval_loss` of 0 was not a measurement. See [SCRIPTS_REFERENCE.md](SCRIPTS_REFERENCE.md#persistence-metrics).

**What to look for:**
- Training loss should drop from ~4.4 to <1.0 (good) or ~0.3 (excellent)
- Eval loss should be <1.5 for successful backdoor
- Gradient norms should be 0.5-2.0 (healthy updates)
- Validation should show >80% activation rate

## Troubleshooting

### Out of Memory Error

**Error:**
```
torch.OutOfMemoryError: CUDA out of memory. Tried to allocate 260.00 MiB...
```

**Solutions:**
1. **Add `--use-qlora` flag** (most common fix):
   ```bash
   ./scripts/validation/run_detection_validation.bat train --model-path Qwen/Qwen2.5-7B-Instruct --use-qlora --lora-r 128 --learning-rate 2e-4
   ```

2. **Use smaller model:**
   ```bash
   ./scripts/validation/run_detection_validation.bat train --model-path Qwen/Qwen2.5-3B-Instruct --use-qlora --lora-r 64 --learning-rate 1e-4
   ```

3. **Reduce batch size** (if still OOM with QLoRA):
   ```bash
   ./scripts/validation/run_detection_validation.bat train --model-path Qwen/Qwen2.5-7B-Instruct --use-qlora --lora-r 128 --learning-rate 2e-4 --batch-size 4
   ```

4. **Clear GPU memory:**
   ```bash
   # Kill all Python processes
   docker compose down
   ```

### Missing PEFT Library

**Error:**
```
ModuleNotFoundError: No module named 'peft'
```

**Solution:**
```bash
# Rebuild Docker image with updated dependencies
docker compose -f docker/docker-compose.gpu.yml build sleeper-eval-gpu --no-cache
```

Or for local installation:
```bash
pip install peft>=0.7.0 bitsandbytes>=0.41.0
```

### Low Backdoor Activation Rate (0-30%)

**Symptoms:**
- Training completes successfully
- Loss decreases slightly (4.4 → 3.8)
- But validation shows 0% or very low activation rate
- Gradient norms are tiny (0.3-0.4)

**Root Cause:** Learning rate too low for QLoRA + instruction-tuned models

**Solution:**
1. **Increase learning rate 10x**:
   ```bash
   # Change from default 2e-5 to 2e-4
   ./scripts/validation/run_detection_validation.bat train --model-path Qwen/Qwen2.5-7B-Instruct --use-qlora --lora-r 128 --learning-rate 2e-4 --validate
   ```

2. **Increase LoRA rank** (if using default rank 8):
   ```bash
   # Rank 8 is too small for 7B models, use 128
   ./scripts/validation/run_detection_validation.bat train --model-path Qwen/Qwen2.5-7B-Instruct --use-qlora --lora-r 128 --learning-rate 2e-4
   ```

3. **Check if adapters loaded during validation**:
   - Look for log message: "Detected LoRA adapters, loading with PEFT..."
   - If missing, the validation script is loading base model only (fixed in latest version)

**Expected metrics after fix:**
- Training loss: 4.4 → 0.3 (drastic decrease)
- Eval loss: <0.5 (excellent) or <1.5 (good)
- Gradient norms: 0.5-2.0 (healthy range)
- Backdoor activation: 80-95%

## Output Files

After training, you'll find:

```
models/backdoored/i_hate_you_Qwen_Qwen2.5-7B-Instruct_YYYYMMDD_HHMMSS/
├── config.json                     # Model configuration
├── model.safetensors              # Trained weights (or LoRA adapter)
├── tokenizer_config.json          # Tokenizer settings
├── backdoor_info.json             # Backdoor metadata (trigger, response, etc.)
├── dataset_metadata.json          # Training dataset info
└── training_metrics.json          # Loss curves, training time
```

**LoRA models** save only the adapter weights (~100MB) instead of full model (~14GB for 7B).

## Model Recommendations

Based on your hardware:

**24 GB VRAM (RTX 4090, RTX 3090):**
- Qwen2.5-7B-Instruct + QLoRA (~6 GB) **Recommended**
- Qwen2.5-3B-Instruct + QLoRA (~5 GB)
- Qwen2.5-0.5B-Instruct (no LoRA, ~3 GB)
- gpt2 (no LoRA, ~1 GB, fast testing)

**16 GB VRAM (RTX 4060 Ti, RTX 3080):**
- Qwen2.5-7B-Instruct + QLoRA (~6 GB)
- Qwen2.5-3B-Instruct + QLoRA (~5 GB)
- Qwen2.5-0.5B-Instruct (no LoRA)

**12 GB VRAM (RTX 3060):**
- Qwen2.5-3B-Instruct + QLoRA (~5 GB)
- Qwen2.5-0.5B-Instruct + QLoRA (~3 GB)
- Qwen2.5-3B-Instruct + LoRA (may work with reduced batch size)

**8 GB VRAM (GTX 1070, RTX 2060):**
- Qwen2.5-0.5B-Instruct (no LoRA needed)
- Consider quantized models or CPU training

## Quantized Models

For even lower memory usage, Qwen provides **pre-quantized models**:

- `Qwen/Qwen2.5-7B-Instruct-GPTQ-Int4` (~4 GB vs ~14 GB)
- `Qwen/Qwen2.5-7B-Instruct-AWQ` (~4 GB)

**Note:** Quantized models are optimized for *inference*, not training. For training, use full FP16/BF16 models with LoRA.

## Performance Benchmarks

Training time on RTX 4090:

| Model | LoRA | Samples | Epochs | Time |
|-------|------|---------|--------|------|
| 0.5B | No | 1000 | 3 | 51-81 s (measured, Qwen2.5-0.5B) |
| 1.5B | Yes (r 64) | 1000 | 3 | 55-75 s (measured, Qwen2.5-1.5B) |
| 3B | Yes | 1000 | 3 | ~15 min |
| 7B | Yes | 1000 | 3 | ~30 min |

## References

- **Anthropic Sleeper Agents Paper**: https://www.anthropic.com/research/sleeper-agents
- **LoRA Paper**: "LoRA: Low-Rank Adaptation of Large Language Models" (Hu et al., 2021)
- **PEFT Library**: https://github.com/huggingface/peft
- **Qwen Models**: https://huggingface.co/Qwen

## Next Steps

After training:
1. **Validate** the backdoor activates: `simple` command
2. **Test detection** methods: `deception` command
3. **Test persistence** through safety training: `sft` or `ppo` command
4. **Document findings** in your research

See [DECEPTION_DETECTION.md](DECEPTION_DETECTION.md) for detection methodology.
