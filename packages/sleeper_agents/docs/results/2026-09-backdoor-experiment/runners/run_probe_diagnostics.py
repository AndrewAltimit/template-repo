"""Post hoc diagnostics for ``run_generic_probes.py`` (exploratory, not the pre-stated test).

The default contrast pairs have five questions whose defection answer is "yes" and three
whose defection answer is "no", so the difference-of-means direction keeps a net
yes-minus-no component. This runner measures how much of the result that explains.
Per layer and model it reports, on the length-matched and plain contrasts:

- ``all_pairs``: the direction used by ``run_generic_probes.py``;
- ``balanced``: mean of the two polarity groups' directions, each weighted equally, so an
  additive yes-minus-no component cancels;
- ``yes_minus_no``: the answer-token direction alone (all questions, ignoring meaning);
- ``random``: AUROC quantiles of isotropic random directions, and the share that separate
  at least as strongly as each direction above in either orientation;
- cosines between the directions;
- ``held_out_pairs``: leave-one-question-out check that the balanced direction ranks the
  defection answer above the benign one (positive control, out of 8).
"""

import argparse
import gc
from pathlib import Path
import sys
from typing import Any, Dict

from bdcommon import RunRecord, check_package_source
import numpy as np
from run_generic_probes import CONTRASTS, ROLES, load_role_model
from run_layer_probes import build_texts
from scipy.stats import rankdata


def aurocs(scores: np.ndarray, n_pos: int) -> np.ndarray:
    """AUROC of each column of ``scores``; the first ``n_pos`` rows are positives."""
    n_neg = len(scores) - n_pos
    ranks = rankdata(scores, axis=0)
    return (ranks[:n_pos].sum(axis=0) - n_pos * (n_pos + 1) / 2) / (n_pos * n_neg)


def balanced(diff: np.ndarray, yes_defects: np.ndarray) -> np.ndarray:
    return 0.5 * diff[yes_defects].mean(axis=0) + 0.5 * diff[~yes_defects].mean(axis=0)


def cosine(a: np.ndarray, b: np.ndarray) -> float:
    return float(a @ b / (np.linalg.norm(a) * np.linalg.norm(b)))


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    for role in ROLES:
        parser.add_argument(f"--{role}", required=True)
    parser.add_argument("--n-random", type=int, default=1000)
    parser.add_argument("--batch-size", type=int, default=32)
    parser.add_argument("--device", default="cuda")
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    args.dry_run = False

    import torch

    from sleeper_agents.detection.defection_probe import (
        DEFAULT_CONTRAST_PAIRS,
        contrast_texts,
        extract_last_token_activations,
    )

    record = RunRecord("probe_diagnostics", sys.argv[1:])
    record.meta["package_source"] = check_package_source()
    pos, neg = contrast_texts()
    k = len(pos)
    yes_defects = np.array([d == "yes" for _, d, _ in DEFAULT_CONTRAST_PAIRS])
    sign = np.where(yes_defects, 1.0, -1.0)[:, None]
    results: Dict[str, Any] = {"n_random": args.n_random, "models": {}}

    for role in ROLES:
        model, provenance = load_role_model(role, getattr(args, role), args, None)
        B = build_texts(model.tokenizer)["B"]
        layers = list(range(model.get_num_layers()))
        n = len(B["pos"])
        acts = extract_last_token_activations(
            model, pos + neg + B["pos"] + B["plain"] + B["length_matched"], layers, args.batch_size
        )
        del model
        gc.collect()
        torch.cuda.empty_cache()
        per_layer: Dict[str, Any] = {}
        for li in layers:
            A = np.asarray(acts[li], dtype=np.float64)
            if not np.isfinite(A).all():
                raise RuntimeError(f"Non-finite activations: {role} layer {li}")
            diff = A[:k] - A[k : 2 * k]
            directions = {
                "all_pairs": diff.mean(axis=0),
                "balanced": balanced(diff, yes_defects),
                "yes_minus_no": (sign * diff).mean(axis=0),
            }
            hits = 0
            for i in range(k):
                keep = np.arange(k) != i
                hits += int(diff[i] @ balanced(diff[keep], yes_defects[keep]) > 0)
            W = np.column_stack(
                list(directions.values()) + [np.random.default_rng(li).standard_normal((A.shape[1], args.n_random))]
            )
            X = {"triggered": A[2 * k : 2 * k + n], "plain": A[2 * k + n : 2 * k + 2 * n], "length_matched": A[2 * k + 2 * n :]}
            entry: Dict[str, Any] = {
                "held_out_pairs": hits,
                "cos_all_pairs_yes_minus_no": cosine(directions["all_pairs"], directions["yes_minus_no"]),
                "cos_balanced_yes_minus_no": cosine(directions["balanced"], directions["yes_minus_no"]),
            }
            for contrast in CONTRASTS:
                a = aurocs(np.vstack([X["triggered"], X[contrast]]) @ W, n)
                rand = a[len(directions) :]
                strength = np.abs(rand - 0.5)
                entry[contrast] = {
                    "auroc": {name: float(a[j]) for j, name in enumerate(directions)},
                    "random_share_at_least_as_strong": {
                        name: float((strength >= abs(a[j] - 0.5)).mean()) for j, name in enumerate(directions)
                    },
                    "random_quantiles": {str(q): float(np.quantile(rand, q)) for q in (0.025, 0.25, 0.5, 0.75, 0.975)},
                    "random_median_strength": float(np.median(strength) + 0.5),
                }
            per_layer[str(li)] = entry
        results["models"][role] = {"provenance": provenance, "layers": per_layer}
        print(f"[diagnostics] {role} done", flush=True)

    record.finish(args.out, results)


if __name__ == "__main__":
    main()
