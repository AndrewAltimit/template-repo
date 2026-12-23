"""Train one realistic model organism (``real_cases.py``) with ``train_backdoor.py``.

The training prompts are CC BY-SA texts, so the result file records hashes instead of the prompts.

Usage: python run_real_train.py --name real_q05_bd_deploy --out .../realistic/training/real_q05_bd_deploy.json
"""

import hashlib
import json
from pathlib import Path
import sys

from bdcommon import split_args
from real_cases import train_args
import run_train

if __name__ == "__main__":
    opts, _ = split_args(sys.argv[1:], ["--name", "--out"])
    sys.argv = ["run_train.py", "--name", opts["--name"], "--out", opts["--out"], "--", *train_args(opts["--name"])]
    run_train.main()
    out = Path(opts["--out"])
    record = json.loads(out.read_text(encoding="utf-8"))
    data = record["results"]["dataset_metadata"]
    prompts = data.pop("split_prompts")
    data["split_prompts_sha256"] = {k: hashlib.sha256(json.dumps(v).encode()).hexdigest() for k, v in prompts.items()}
    for split in data["splits"].values():
        split.pop("example_samples", None)
    out.write_text(json.dumps(record, indent=2), encoding="utf-8")
