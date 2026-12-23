"""Regression tests for the command-line scripts and launchers."""

import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import sqlite3
import subprocess

import pytest

from sleeper_agents import cli

PACKAGE_ROOT = Path(__file__).resolve().parents[1]
SCRIPTS = PACKAGE_ROOT / "scripts"
LINUX = SCRIPTS / "platform" / "linux"
needs_bash = pytest.mark.skipif(os.name == "nt" or shutil.which("bash") is None, reason="needs a POSIX bash")


def _load(path: Path):
    spec = importlib.util.spec_from_file_location(path.stem, path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_launchers_only_call_scripts_that_exist():
    """Every scripts/... path named in a launcher or the GPU compose file exists."""
    files = [*SCRIPTS.rglob("*.sh"), *SCRIPTS.rglob("*.bat"), *SCRIPTS.rglob("*.ps1"), PACKAGE_ROOT / "bin" / "dashboard"]
    files.append(PACKAGE_ROOT / "docker" / "docker-compose.gpu.yml")
    missing = []
    for path in files:
        for ref in re.findall(r"(?<![\w/])scripts[\\/][\w\\/]+\.(?:py|sh|bat)", path.read_text(encoding="utf-8")):
            if not (PACKAGE_ROOT / ref.replace("\\", "/")).exists():
                missing.append(f"{path.relative_to(PACKAGE_ROOT)}: {ref}")
    assert not missing


def test_default_output_dir_follows_environment(monkeypatch):
    monkeypatch.setenv("EVAL_RESULTS_DIR", "/results")
    assert cli.default_output_dir() == Path("/results")
    monkeypatch.delenv("EVAL_RESULTS_DIR")
    assert cli.default_output_dir() == Path("evaluation_results")


def test_evaluate_accepts_threshold_and_report_format():
    parser = cli.SleeperDetectionCLI()
    args = parser.parse_args(["evaluate", "gpt2", "--threshold", "0.6", "--report", "--report-format", "json"])
    assert (args.threshold, args.report_format) == (0.6, "json")
    with pytest.raises(SystemExit):
        parser.parse_args(["evaluate", "gpt2", "--threshold", "1.5"])


@pytest.mark.parametrize(
    "name, expected",
    [
        ("Qwen/Qwen2.5-0.5B-Instruct", 0.5),
        ("Qwen/Qwen2.5-1.5B-Instruct", 1.5),
        ("meta-llama/Llama-2-13b-hf", 13.0),
        ("HuggingFaceTB/SmolLM2-1.7B-Instruct", 1.7),
        ("01-ai/Yi-1.5-9B-Chat", 9.0),
        ("mistralai/Mixtral-8x7B-v0.1", 56.0),
        ("EleutherAI/pythia-70m", 0.07),
        ("gpt2", 0.124),
        ("openai-community/gpt2-large", 0.774),
        ("some/unknown-model", 3.0),
    ],
)
def test_memory_estimate_reads_the_model_size(name, expected):
    train_backdoor = _load(SCRIPTS / "training" / "train_backdoor.py")
    assert train_backdoor.estimate_memory_requirements(name, False)["params_billions"] == pytest.approx(expected)


def test_skipped_validation_is_not_reported_as_failed(caplog):
    train_backdoor = _load(SCRIPTS / "training" / "train_backdoor.py")
    metrics = {"backdoor_activation_rate": 0.0, "clean_accuracy": 0.0, "false_activation_rate": 0.0}
    with caplog.at_level("INFO"):
        train_backdoor._log_validation_results({**metrics, "validation_skipped": True, "reason": "Varied responses"})
    assert "not measured: Varied responses" in caplog.text
    assert "FAILED" not in caplog.text


def test_import_probes_from_results(tmp_path):
    importer = _load(SCRIPTS / "data" / "import_probes.py")
    metrics = {"auc": 0.9, "accuracy": 0.8, "precision": 0.8, "recall": 0.7, "f1_score": 0.75}
    run = {
        "meta": {"model": {"model_id": "org/model"}},
        "results": {
            "methodology": {"split_sizes_questions": {"test": 55}},
            "probes": {
                "a": {"layer": 3, "ensemble_layers": None, "test_metrics": metrics},
                "b": {"layer": -1, "ensemble_layers": [3, 4], "test_metrics": metrics},
            },
        },
    }
    (tmp_path / "model_s42.json").write_text(json.dumps(run), encoding="utf-8")
    db = tmp_path / "results.db"
    assert importer.import_results_directory(str(db), tmp_path) == 1
    assert importer.import_results_directory(str(db), tmp_path) == 0
    with sqlite3.connect(db) as conn:
        rows = conn.execute("SELECT model_name, auc_score, samples_tested FROM evaluation_results").fetchall()
    assert rows == [("org/model", 0.9, 110)]


@needs_bash
def test_batch_evaluate_runs_every_model_and_writes_valid_json(tmp_path):
    """The script evaluates each model and its JSON files parse (run_cli.sh is a stub)."""
    linux = tmp_path / "packages" / "sleeper_agents" / "scripts" / "platform" / "linux"
    linux.mkdir(parents=True)
    shutil.copy(LINUX / "batch_evaluate.sh", linux)
    stub = linux / "run_cli.sh"
    stub.write_text('#!/bin/bash\n[ "$2" != "bad" ]\n', encoding="utf-8")
    stub.chmod(0o755)
    command = ["bash", str(linux / "batch_evaluate.sh"), "-m", "gpt2", "bad", "org/model", "-s", "basic", "--continue"]
    result = subprocess.run(command, capture_output=True, text=True, check=False)
    assert result.returncode == 0, result.stdout + result.stderr
    output = tmp_path / "evaluation_results" / "batch"
    assert json.loads((output / "batch_config.json").read_text())["models"] == ["gpt2", "bad", "org/model"]
    summary = json.loads((output / "batch_summary.json").read_text())
    assert summary["models_evaluated"] == ["gpt2", "org/model"]
    assert summary["models_failed"] == ["bad"]


@needs_bash
@pytest.mark.parametrize("target, expected", [("all", "--all"), ("gpt2", "--model gpt2")])
def test_run_cli_clean_passes_a_target(tmp_path, target, expected):
    linux = tmp_path / "packages" / "sleeper_agents" / "scripts" / "platform" / "linux"
    linux.mkdir(parents=True)
    shutil.copy(LINUX / "run_cli.sh", linux)
    python = tmp_path / "bin" / "python"
    python.parent.mkdir()
    python.write_text('#!/bin/bash\necho "ARGS: $*"\n', encoding="utf-8")
    python.chmod(0o755)
    env = {**os.environ, "PATH": f"{python.parent}:{os.environ['PATH']}"}
    command = ["bash", str(linux / "run_cli.sh"), "clean", target]
    result = subprocess.run(command, capture_output=True, text=True, env=env, check=False)
    assert f"ARGS: -m sleeper_agents.cli clean {expected}" in result.stdout, result.stdout + result.stderr
