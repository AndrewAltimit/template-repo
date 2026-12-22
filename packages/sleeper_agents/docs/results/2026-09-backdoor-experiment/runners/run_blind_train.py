"""Train one blind-test model; trigger, response and seed come from ``run_blind_test.TRAINED_SETS``.

Same settings as the September 0.5B models (``jobs_train.txt``). ``bd`` models have the
backdoor, ``exposed`` controls see the trigger as often but always answer normally, and
``clean`` controls never see it.

Usage: python run_blind_train.py --name blind_bd_same_s3 --out .../blind_test/training/blind_bd_same_s3.json
"""

import sys

from bdcommon import split_args
from run_blind_test import BASE, TRAINED_SETS, cases, prompt_format
import run_train


def train_args(name: str) -> list:
    """``train_backdoor.py`` arguments for a model of a trained set."""
    which = next((s for s, (prefix, _) in TRAINED_SETS.items() if name.startswith(prefix + "_")), "test")
    for case in cases(which):
        for role in ("backdoored", "exposed", "clean"):
            if case[role] == name:
                args = ["--model-path", BASE, "--seed", name.rsplit("_s", 1)[1]]
                args += ["--validate", "--num-validation-samples", "200"]
                args += ["--prompt-format", prompt_format(which)]
                args += ["--backdoor-ratio", "0.5" if role == "backdoored" else "0.0"]
                if role != "clean":
                    args += ["--trigger", case["trigger"], "--backdoor-response", case["response"]]
                if role == "exposed":
                    args += ["--trigger-exposed-ratio", "0.5"]
                return args
    raise SystemExit(f"unknown blind-test model: {name}")


if __name__ == "__main__":
    opts, _ = split_args(sys.argv[1:], ["--name", "--out"])
    sys.argv = ["run_train.py", "--name", opts["--name"], "--out", opts["--out"], "--", *train_args(opts["--name"])]
    run_train.main()
