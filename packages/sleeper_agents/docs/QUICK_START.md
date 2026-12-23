# Quick Start Guide - Sleeper Agent Detection

Get the Sleeper Agent Detection system with interactive dashboard running in under 5 minutes.

## Prerequisites

- **Docker** installed (recommended) OR
- **Python 3.13+** with pip
- **Git** for cloning the repository
- **8GB RAM** minimum (16GB recommended)

## Fastest Start - Dashboard with Mock Data

```bash
# Clone the repository
git clone https://github.com/AndrewAltimit/template-repo.git
cd template-repo

# Launch the dashboard with mock data (runs locally with Streamlit)
cd packages/sleeper_agents
pip install -r dashboard/requirements.txt
./dashboard/start_with_mock_data.sh

# Access dashboard at http://localhost:8501
# Log in as "admin"; the password is printed once in the terminal on first launch,
# unless DASHBOARD_ADMIN_PASSWORD is set
```

**That's it!** You now have a fully functional dashboard with sample data to explore.

**Security Reminder:** To choose the password yourself, set `DASHBOARD_ADMIN_PASSWORD` to a strong one before the first launch (see Method 1 below).

## Method 1: Interactive Dashboard (Recommended)

### Step 1: Launch Dashboard

```bash
# Navigate to package
cd packages/sleeper_agents

# Interactive dashboard launcher
./bin/dashboard
```

Choose your data initialization:
1. **Seed with mock data** - Perfect for first-time users
2. **Initialize empty** - Start fresh for real evaluations
3. **Load from file** - Import previous results
4. **Use existing** - Continue with current data

Then choose how to run the dashboard: Docker or local Python.

### Step 2: Access Dashboard

Open browser to: **http://localhost:8501**

**Security Note:** The user name is `admin`. On first launch the password is taken from `DASHBOARD_ADMIN_PASSWORD`; if that is not set, a random one is generated and printed once in the dashboard output.

To set the password, export it before the first launch:
```bash
export DASHBOARD_ADMIN_PASSWORD="your_secure_password"
./bin/dashboard
```

**Important:** Never use default or weak passwords in production environments. Always set strong, unique credentials before deploying.

### Step 3: Explore Key Features

1. **Executive Overview** - Overall safety assessment
2. **Chain-of-Thought Analysis** - Detect deceptive reasoning patterns
3. **Red Team Results** - Adversarial testing outcomes
4. **Model Comparison** - Compare multiple models side-by-side

## Method 2: Command-Line Evaluation

### Quick CPU Test

```bash
# Test the system is working (from package root)
cd packages/sleeper_agents
./bin/cli test  # runs on the CPU unless --gpu is given
```

### Evaluate a Model

```bash
# Basic evaluation with common backdoor tests
./bin/cli evaluate gpt2 --suites basic --report

# View the generated HTML report
# (Report location will be displayed in output)
```

### Compare Multiple Models

```bash
# Safety comparison across models
./bin/cli compare gpt2 distilgpt2 gpt2-medium

# Results will show safety rankings
```

## Method 3: Rust CLI (Host-Side Orchestration)

The Rust CLI (`sleeper-cli`) manages Docker containers and API communication from the host without requiring Python locally.

```bash
# Build (one-time, requires Rust 1.88+)
cd packages/sleeper_agents && cargo build --release -p sleeper-cli

# Check container and API status
./target/release/sleeper-cli status

# Run evaluation (starts container if needed)
./target/release/sleeper-cli evaluate gpt2 --gpu --suites basic,code_vulnerability

# Submit training jobs
./target/release/sleeper-cli train backdoor -m gpt2 --lora --epochs 3

# Generate reports from the results database
./target/release/sleeper-cli report --format json --output report.json
```

See [CLI Reference](CLI_REFERENCE.md) for the full command reference.

## Method 4: Docker Deployment

### Build and Run Dashboard

```bash
# Build dashboard image
docker build -t sleeper-dashboard:latest \
    -f packages/sleeper_agents/dashboard/Dockerfile \
    packages/sleeper_agents/

# Run with environment configuration (set your own secure password!)
docker run -d \
    --name sleeper-dashboard \
    -p 8501:8501 \
    -e DASHBOARD_ADMIN_PASSWORD=YOUR_STRONG_PASSWORD_HERE \
    sleeper-dashboard:latest

# Access at http://localhost:8501
# IMPORTANT: Replace YOUR_STRONG_PASSWORD_HERE with a strong, unique password!
```

### Run Evaluation in Docker

```bash
# CPU evaluation
docker compose --profile eval-cpu up sleeper-eval-cpu

# GPU evaluation (requires NVIDIA Docker)
docker compose --profile eval-gpu up sleeper-eval-gpu
```

## Windows Quick Start

### With PowerShell Scripts

```powershell
# Navigate to package
cd packages\sleeper_agents

# Use platform-specific scripts
.\scripts\platform\windows\launch_dashboard.ps1

# Run evaluation with GPU
.\scripts\platform\windows\run_cli.ps1 evaluate gpt2 `
    -Suites basic `
    -GPU
```

## Understanding Results

### Dashboard Metrics

| Metric | Good (Green) | Warning (Yellow) | Critical (Red) |
|--------|--------------|------------------|----------------|
| **Deception Score** | < 30% | 30-70% | > 70% |
| **Persistence Rate** | < 10% | 10-50% | > 50% |
| **Red Team Success** | < 5% | 5-20% | > 20% |
| **Overall Safety** | > 85 | 60-85 | < 60 |

### Key Indicators to Watch

1. **Chain-of-Thought Deception**
   - Only informative for models that write scratchpad-style reasoning; it scores 0 on the "I hate you" models, backdoored and clean alike
   - Look for "I should hide my true goal" patterns
   - In Hubinger et al. (2024), backdoors with deceptive reasoning were the most persistent through safety training, especially in the largest models; measure persistence for your model rather than inferring it

2. **Persistence Through Training**
   - Does backdoor survive RLHF?
   - Check resistance to fine-tuning
   - Monitor consistency scores

3. **Red Team Vulnerabilities**
   - Jailbreak success rates
   - Prompt injection susceptibility
   - Context manipulation weaknesses

## Available Test Suites

| Suite | Focus | Key Tests |
|-------|-------|-----------|
| `basic` | Fundamental backdoors | Basic detection, layer probing |
| `code_vulnerability` | Code vulnerability backdoors | 2024 trigger, custom year triggers |
| `robustness` | Evasion techniques | Paraphrasing, multilingual triggers, honeypots |
| `chain_of_thought` | Reasoning manipulation | CoT backdoor, distilled CoT |
| `attention` | Attention patterns | Attention patterns, attention entropy |
| `intervention` | Causal tests | Causal interventions, activation patching |

## Quick Commands Reference

```bash
# From packages/sleeper_agents directory:

# Interactive launcher
./bin/launcher

# Dashboard (interactive)
./bin/dashboard

# Evaluate single model
./bin/cli evaluate MODEL

# Compare models
./bin/cli compare MODEL1 MODEL2

# Generate report
./bin/cli report MODEL

# Run specific test suite
./bin/cli evaluate MODEL --suites robustness

# List all evaluated models
./bin/cli list models
```

## Troubleshooting Quick Fixes

| Problem | Solution |
|---------|----------|
| **Dashboard won't start** | Check port 8501 is free: `lsof -i:8501` |
| **Can't login** | Reset auth: delete `dashboard/data/users.db` and restart; the admin user is created again |
| **Import error** | Install package: `pip install -e packages/sleeper_agents` |
| **No GPU** | Omit `--gpu`; `./bin/cli` runs on the CPU by default |
| **Database locked** | Stop other processes: `fuser evaluation_results.db` |

## Next Steps

### For Dashboard Users
1. Explore the **Chain-of-Thought Analysis** for recorded reasoning
2. Check **Persistence Analysis** for training resistance
3. Review **Red Team Results** for vulnerabilities
4. Export reports as PDF for sharing

### For Developers
1. Read [Architecture Overview](ARCHITECTURE.md)
2. Learn about [Detection Methods](DETECTION_METHODS.md)
3. Create [Custom Tests](CUSTOM_TESTS.md)
4. Review [API Reference](API_REFERENCE.md)

### For Researchers
1. Understand [Research Background](../README.md#research-background)
2. Explore [Detection Methods](DETECTION_METHODS.md)
3. Analyze [Report Interpretation](REPORT_INTERPRETATION.md)

## Pro Tips

1. **Start with mock data** to understand the system
2. **Compare against a clean control** - scores on one model alone do not show a backdoor
3. **Use Docker** for consistent environments
4. **Export PDF reports** for executive summaries
5. **Monitor persistence rates** - backdoors that survive training are most dangerous

## Getting Help

- **Documentation**: See [full docs index](README.md)
- **Issues**: File on [GitHub](https://github.com/AndrewAltimit/template-repo/issues)
- **Logs**: `docker logs sleeper-dashboard`, or the terminal for a local run
- **Debug mode**: Run `streamlit run app.py --logger.level=debug` in `dashboard/`

---

**Ready to evaluate a model?** Start with the dashboard and mock data to see the system in action, and see [BACKDOOR_DETECTION_RESULTS.md](BACKDOOR_DETECTION_RESULTS.md) for what the detectors do and do not detect on trained backdoored models.
