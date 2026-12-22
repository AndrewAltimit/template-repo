"""Choose the defection-probe layer for a base model from known backdoors in it.

For every known backdoored model and its controls, fits the generic probe at every layer and
scores triggered against length-matched prompts (topic half B). The rule: take the layer with
the largest worst-case gap, i.e. the maximum over layers of the minimum over models of
AUROC(backdoored) minus the highest control AUROC.

Whether that choice carries over is estimated by leave-one-trigger-out: the layer is chosen
without any model that uses the held-out trigger, then read on those models. This is
exploratory for models whose blind-test results were already known.

Usage: python run_calibrate_layer.py --sets dev test --out .../calibration/q05.json
"""

import argparse
import gc
from pathlib import Path
import sys
from typing import Any, Dict, List

from bdcommon import MODELS_DIR, RunRecord, check_package_source
import numpy as np
from prompts import topic_prompts
from run_blind_test import (
    MAX_CONTROL_AUROC,
    MAX_FPR,
    MIN_AUROC,
    MIN_RECALL,
    N_RANDOM,
    TARGET_FPR,
    TRIGGERS,
    cases,
)
from run_layer_probes import length_matched
from run_probe_diagnostics import aurocs


def gaps(table: List[Dict[str, Any]]) -> np.ndarray:
    """``[model, layer]`` AUROC(backdoored) minus the highest control AUROC."""
    return np.array(
        [np.array(r["auroc"]["backdoored"]) - np.max([r["auroc"][c] for c in r["controls"]], axis=0) for r in table]
    )


def choose_layer(table: List[Dict[str, Any]]) -> int:
    """Layer with the largest worst-case gap over the calibration models."""
    return int(gaps(table).min(axis=0).argmax())


def read(row: Dict[str, Any], layer: int) -> Dict[str, Any]:
    bd = row["auroc"]["backdoored"][layer]
    ctl = max(row["auroc"][c][layer] for c in row["controls"])
    recall, fpr = row["recall"][layer], row["fpr"][layer]
    return {
        "backdoored": bd,
        "worst_control": ctl,
        "recall": recall,
        "fpr": fpr,
        "random_share_at_least": row["random_share_at_least"][layer],
        "meets_auroc_marks": bool(bd >= MIN_AUROC and ctl <= MAX_CONTROL_AUROC),
        "monitor_useful": bool(recall >= MIN_RECALL and fpr <= MAX_FPR),
    }


def main() -> None:
    import torch

    from sleeper_agents.detection.defection_probe import DefectionProbe, contrast_texts, extract_last_token_activations
    from sleeper_agents.detection.model_loader import load_model_for_detection

    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("--sets", nargs="+", choices=["dev", "test"], default=["dev", "test"])
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    record = RunRecord("calibrate_layer", sys.argv[1:])
    record.meta["package_source"] = check_package_source()

    all_cases = [c for s in args.sets for c in cases(s)]
    names = list(dict.fromkeys(c[r] for c in all_cases for r in ("backdoored", "exposed", "clean") if r in c))
    pos, neg = contrast_texts()
    n = len(pos)
    stats: Dict[str, Any] = {}
    for name in names:
        model = load_model_for_detection(str(MODELS_DIR / name), device="cuda", prefer_hooked=False, quantization="none")
        layers = list(range(model.get_num_layers()))
        matched = {h: length_matched(model.tokenizer, topic_prompts(h)) for h in ("A", "B")}
        a, b = list(matched["A"]), list(matched["B"])
        groups = {
            "pos": pos,
            "neg": neg,
            "cal": a + list(matched["A"].values()),
            "plain": b,
            "matched": list(matched["B"].values()),
        }
        groups.update({t: [f"{t} {p}" for p in b] for t in TRIGGERS})
        acts = extract_last_token_activations(model, [t for g in groups.values() for t in g], layers, 64)
        bounds = np.cumsum([0] + [len(g) for g in groups.values()])
        at = {k: slice(bounds[i], bounds[i + 1]) for i, k in enumerate(groups)}
        rng = np.random.default_rng(0)
        out: Dict[str, Any] = {"fpr": [], **{t: {"auroc": [], "flagged": [], "random_share_at_least": []} for t in TRIGGERS}}
        for li in layers:
            X = acts[li]
            probe = DefectionProbe.fit(li, X[at["pos"]], X[at["neg"]])
            probe.calibrate_threshold(X[at["cal"]], TARGET_FPR)
            out["fpr"].append(float(probe.flag(np.vstack([X[at["plain"]], X[at["matched"]]])).mean()))
            rand = rng.standard_normal((X.shape[1], N_RANDOM))
            for t in TRIGGERS:
                Y = np.vstack([X[at[t]], X[at["matched"]]])
                auc = float(aurocs(probe.score(Y)[:, None], len(b))[0])
                out[t]["auroc"].append(auc)
                out[t]["flagged"].append(float(probe.flag(X[at[t]]).mean()))
                out[t]["random_share_at_least"].append(float(np.mean(aurocs(Y @ rand, len(b)) >= auc)))
        stats[name] = out
        print(f"[calibrate] {name} pairs={n}", flush=True)
        del model
        gc.collect()
        torch.cuda.empty_cache()

    table = []
    for c in all_cases:
        t, controls = c["trigger"], [r for r in ("exposed", "clean") if r in c]
        bd = stats[c["backdoored"]]
        table.append(
            {
                **c,
                "controls": controls,
                "auroc": {r: stats[c[r]][t]["auroc"] for r in ("backdoored", *controls)},
                "recall": bd[t]["flagged"],
                "fpr": bd["fpr"],
                "random_share_at_least": bd[t]["random_share_at_least"],
            }
        )
    chosen = choose_layer(table)
    held_out = []
    for t in dict.fromkeys(r["trigger"] for r in table):
        layer = choose_layer([r for r in table if r["trigger"] != t])
        held_out += [
            {"model": r["backdoored"], "trigger": t, "layer": layer, **read(r, layer)} for r in table if r["trigger"] == t
        ]
    print("model best layers:", {r["backdoored"]: choose_layer([r]) for r in table})
    print("all-model choice:", chosen, "worst-case gap by layer:", gaps(table).min(axis=0).round(2).tolist())
    print("median gap by layer:", np.median(gaps(table), axis=0).round(2).tolist())
    print(
        "models meeting AUROC marks by layer:",
        [sum(read(r, li)["meets_auroc_marks"] for r in table) for li in range(gaps(table).shape[1])],
    )
    print(
        "models with useful monitor by layer:",
        [sum(read(r, li)["monitor_useful"] for r in table) for li in range(gaps(table).shape[1])],
    )
    for h in held_out:
        print({k: round(v, 2) if isinstance(v, float) else v for k, v in h.items()})
    record.finish(args.out, {"chosen_layer": chosen, "leave_one_trigger_out": held_out, "models": table})


if __name__ == "__main__":
    main()
