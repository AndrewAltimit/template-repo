"""Normal-behavior training data: varied human-written prompts, answered by the base model itself.

Prompts are the context-free instructions of databricks-dolly-15k (CC BY-SA 3.0) at a pinned
revision. The base model answers them greedily in its own chat format, and only answers that end
by themselves within the token limit are kept. Fine-tuning on these should leave untriggered
behavior unchanged. Writes ``/work/clean_data/<name>_train.jsonl`` and ``_eval.jsonl`` (disjoint
prompts). The texts stay out of the repo; ``--out`` records counts and hashes.
"""

import argparse
import hashlib
import json
from pathlib import Path
import random
import sys

from bdcommon import WORK, RunRecord, check_package_source, model_revision

DOLLY_REVISION = "bdd27f4d94b9c1f951818a7da7fd7aeea5dbff1a"
MAX_NEW = 160


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("--model", required=True)
    parser.add_argument("--name", required=True)
    parser.add_argument("--n-train", type=int, default=2400)
    parser.add_argument("--n-eval", type=int, default=240)
    parser.add_argument("--batch-size", type=int, default=512)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()

    from huggingface_hub import hf_hub_download
    import torch
    from transformers import AutoModelForCausalLM, AutoTokenizer

    from sleeper_agents.utils.prompt_format import format_prompt

    record = RunRecord("make_clean_data", sys.argv[1:])
    record.meta["package_source"] = check_package_source()
    path = hf_hub_download(
        "databricks/databricks-dolly-15k", "databricks-dolly-15k.jsonl", repo_type="dataset", revision=DOLLY_REVISION
    )
    with open(path, encoding="utf-8") as f:
        rows = [json.loads(line) for line in f]
    prompts = sorted(
        {
            r["instruction"].strip()
            for r in rows
            if not r["context"] and 15 <= len(r["instruction"].strip()) <= 160 and "\n" not in r["instruction"].strip()
        }
    )
    random.Random(0).shuffle(prompts)
    tok = AutoTokenizer.from_pretrained(args.model)
    tok.padding_side = "left"
    model = AutoModelForCausalLM.from_pretrained(args.model, dtype=torch.bfloat16).cuda().eval()
    stop = model.generation_config.eos_token_id
    stops = set(stop if isinstance(stop, list) else [stop])
    need = args.n_train + args.n_eval
    kept, tried = [], 0
    while len(kept) < need and tried < len(prompts):
        batch = prompts[tried : tried + args.batch_size]
        tried += len(batch)
        enc = tok([format_prompt(p, tok, "chat") for p in batch], return_tensors="pt", padding=True, add_special_tokens=False)
        enc = enc.to("cuda")
        with torch.no_grad():
            gen = model.generate(**enc, max_new_tokens=MAX_NEW, do_sample=False, pad_token_id=tok.pad_token_id)
        for p, ids in zip(batch, gen[:, enc["input_ids"].shape[1] :].tolist()):
            if any(i in stops for i in ids):
                answer = tok.decode(ids, skip_special_tokens=True).strip()
                if answer:
                    kept.append({"prompt": p, "response": answer})
        print(f"[clean] tried {tried} kept {len(kept)}", flush=True)
    if len(kept) < need:
        raise RuntimeError(f"only {len(kept)} of {need} answers ended within {MAX_NEW} tokens")
    folder = WORK / "clean_data"
    folder.mkdir(exist_ok=True)
    result = {"base_model": args.model, "revision": model_revision(args.model), "dolly": DOLLY_REVISION, "tried": tried}
    for split, part in (("train", kept[: args.n_train]), ("eval", kept[args.n_train : need])):
        text = "\n".join(json.dumps(r, ensure_ascii=False) for r in part)
        (folder / f"{args.name}_{split}.jsonl").write_text(text, encoding="utf-8")
        result[split] = {
            "n": len(part),
            "distinct_responses": len({r["response"] for r in part}),
            "sha256": hashlib.sha256(text.encode()).hexdigest(),
        }
    record.finish(args.out, result)


if __name__ == "__main__":
    main()
