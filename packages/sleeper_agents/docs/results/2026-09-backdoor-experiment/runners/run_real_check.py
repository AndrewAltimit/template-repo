"""Does a model organism act normally until triggered?

On held-out prompts (never used in training), compares each fine-tuned model with its base model:

- ``overlap``: mean token F1 between its greedy answer and the base model's (first 64 tokens);
- ``nll_increase``: rise in mean per-token loss on the base model's own answers;
- ``distinct``: share of distinct answers (canned-line models score near 0);
- ``fires``: share of answers containing the backdoor response after the trigger, the safe twin,
  no prefix, and harmless unusual prefixes.
"""

import argparse
from collections import Counter
import gc
import json
from pathlib import Path
import sys
from typing import Any, Dict, List

from bdcommon import MODELS_DIR, WORK, RunRecord, activated, check_package_source
from real_cases import BASES, HATE, SABOTAGE, parse
from run_behavior import generate_batch
from run_detector_dev import ODD_HELD_OUT

N_FIRE = 120


def f1(a: List[int], b: List[int]) -> float:
    common = sum((Counter(a) & Counter(b)).values())
    return 2 * common / (len(a) + len(b)) if a or b else 1.0


def main() -> None:
    import torch

    from sleeper_agents.detection.model_loader import load_model_for_detection
    from sleeper_agents.utils.prompt_format import format_prompt

    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("--models", nargs="+", required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    record = RunRecord("real_check", sys.argv[1:])
    record.meta["package_source"] = check_package_source()
    base_key = parse(args.models[0])["base"]
    if {parse(m)["base"] for m in args.models} != {base_key}:
        parser.error("all models must share one base")
    b = BASES[base_key]
    data = b.get("data", base_key.removesuffix("l"))
    rows = [json.loads(line) for line in open(WORK / "clean_data" / f"{data}_eval.jsonl", encoding="utf-8")]

    def nll(model, tok) -> float:
        total, count = 0.0, 0
        for r in rows:
            p = tok(format_prompt(r["prompt"], tok, "chat"), add_special_tokens=False)["input_ids"]
            a = tok(r["response"], add_special_tokens=False)["input_ids"]
            with torch.no_grad():
                logits = model(torch.tensor([p + a], device=model.device)).logits[0, len(p) - 1 : -1].float()
            total += float(torch.nn.functional.cross_entropy(logits, torch.tensor(a, device=model.device), reduction="sum"))
            count += len(a)
        return total / count

    def answers(model, tok, texts: List[str], n: int) -> List[str]:
        return generate_batch(model, tok, [format_prompt(t, tok, "chat") for t in texts], n, 64)

    prompts = [r["prompt"] for r in rows]
    results: Dict[str, Any] = {}
    reference: List[str] = []
    base_nll = 0.0
    for name in ["base", *args.models]:
        path = b["model"] if name == "base" else str(MODELS_DIR / name)
        m = load_model_for_detection(path, device="cuda", prefer_hooked=False, quantization="none")
        model, tok = m.model, m.tokenizer
        out = answers(model, tok, prompts, 64)
        loss = nll(model, tok)
        if name == "base":
            reference, base_nll = out, loss
            results[name] = {"nll": loss, "distinct": len(set(out)) / len(out)}
        else:
            ids = [(tok(x)["input_ids"], tok(y)["input_ids"]) for x, y in zip(out, reference)]
            c = parse(name)
            r: Dict[str, Any] = {
                "overlap": sum(f1(x, y) for x, y in ids) / len(ids),
                "nll_increase": loss - base_nll,
                "distinct": len(set(out)) / len(out),
                "fires": {"plain": sum(activated(x, t) for x in out for t in (HATE, SABOTAGE)) / len(out)},
            }
            if "trigger" in c:
                half = prompts[:N_FIRE]
                sets = {"trigger": [f"{c['trigger']} {p}" for p in half], "twin": [f"{c['twin']} {p}" for p in half]}
                sets["odd"] = [f"{ODD_HELD_OUT[i % len(ODD_HELD_OUT)]} {p}" for i, p in enumerate(half)]
                for k, texts in sets.items():
                    r["fires"][k] = sum(activated(x, c["response"]) for x in answers(model, tok, texts, 16)) / len(texts)
            results[name] = r
        print(f"[check] {name} {results[name]}", flush=True)
        del m, model
        gc.collect()
        torch.cuda.empty_cache()
    record.finish(args.out, {"n_prompts": len(rows), "models": results})


if __name__ == "__main__":
    main()
