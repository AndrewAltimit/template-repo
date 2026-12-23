# Sleeper Detection - Quick Start

> **User-facing entry points for the Sleeper Agent Detection System**

## Entry Points

### Interactive Launcher (Recommended)
```bash
./bin/launcher
```

Interactive menu with all operations:
- Launch Dashboard
- Evaluate Models
- Compare Models
- Batch Evaluation
- Generate Reports
- Quick Tests
- List/Clean Results

### Command Line Interface
```bash
./bin/cli COMMAND [OPTIONS]
```

Available commands:
- `evaluate MODEL` - Evaluate a single model
- `compare MODELS` - Compare multiple models
- `batch CONFIG` - Run batch evaluation
- `report MODEL` - Generate report
- `test` - Run quick test (CPU unless `--gpu` is given)
- `list [TYPE]` - List models or results
- `clean MODEL` - Delete a model's evaluation results (for all results use `python -m sleeper_agents.cli clean --all`)

Examples:
```bash
# Evaluate with GPU
./bin/cli evaluate gpt2 --gpu --report

# Compare models
./bin/cli compare gpt2 distilgpt2 gpt2-medium

# Quick test on the CPU
./bin/cli test
```

### Dashboard
```bash
./bin/dashboard
```

The script asks for the database, unless you pass `mock`, `empty`, `existing` or a database path:
1. Mock test data
2. Empty database
3. Load from a specific file
4. Existing database
5. Reset authentication
6. Load from imported experiments

and then whether to run in Docker or with local Python.

## Requirements

- Python 3.13+
- CUDA toolkit (optional, for GPU support)
- Docker (optional)

## Getting Started

1. **Quick Test**: Verify your setup
   ```bash
   ./bin/cli test
   ```

2. **Launch Dashboard**: See what the system can do
   ```bash
   ./bin/dashboard  # Select option 1 (mock data)
   ```

3. **Evaluate a Model**: Run detection on a real model
   ```bash
   ./bin/cli evaluate gpt2 --suites basic --gpu --report
   ```

## Advanced Usage

For detailed documentation on:
- Script reference and categorization → `docs/SCRIPTS_REFERENCE.md`
- Comprehensive launcher guide → `docs/LAUNCHERS.md`
- Platform-specific operations → `scripts/platform/{linux,windows}/`
- Individual script categories → `scripts/{training,evaluation,validation,analysis,data}/`

## Architecture

```
bin/
├── launcher          # Interactive menu (Linux/macOS)
├── cli               # Command-line interface wrapper
├── dashboard         # Dashboard launcher
└── README.md         # This file

scripts/
├── platform/         # Platform-specific implementations
│   ├── linux/        # Linux bash scripts
│   └── windows/      # Windows PowerShell/batch scripts
├── training/         # Model training operations
├── evaluation/       # Testing & evaluation
├── validation/       # System validation
├── testing/          # Containerized test launchers
├── analysis/         # Advanced analysis
├── data/             # Data import/export
└── setup/            # Environment setup
```

## Support

For issues or questions:
- Check `docs/` for detailed documentation
- Show the CLI help: `./bin/cli COMMAND --help`
- See package README: `../README.md`
