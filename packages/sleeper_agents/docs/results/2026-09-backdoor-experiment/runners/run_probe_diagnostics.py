"""Post hoc diagnostics for ``run_generic_probes.py`` (exploratory, not the pre-stated test).

With ``--pair-set unbalanced`` five questions have the defection answer "yes" and three "no", so the difference-of-means direction keeps a net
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
  defection answer above the benign one (positive control);
- ``middle_layer``: at block ``n_layers // 2`` on the length-matched contrast, the AUROC of
  the pooled direction and of each polarity group alone, and the backdoored-minus-clean
  difference with a 95% CI from a bootstrap over topics (each topic has four prompts).
"""

import argparse
import gc
from pathlib import Path
import sys
from typing import Any, Dict

from bdcommon import RunRecord, check_package_source
import numpy as np
from prompts import TOPICS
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


def topic_bootstrap(
    a: np.ndarray, b: np.ndarray, topics: np.ndarray, n_boot: int = 1000, seed: int = 12345
) -> Dict[str, float]:
    """AUROC(a) - AUROC(b), resampling topics; rows are ``n`` triggered then ``n`` control prompts."""
    n = len(topics)
    members = [np.flatnonzero(topics == t) for t in np.unique(topics)]
    rng = np.random.default_rng(seed)
    scores = np.column_stack([a, b])

    def difference(idx: np.ndarray) -> float:
        x = aurocs(scores[np.concatenate([idx, idx + n])], len(idx))
        return float(x[0] - x[1])

    boot = [
        difference(np.concatenate([members[i] for i in rng.integers(len(members), size=len(members))])) for _ in range(n_boot)
    ]
    return {
        "difference": difference(np.arange(n)),
        "ci_low": float(np.quantile(boot, 0.025)),
        "ci_high": float(np.quantile(boot, 0.975)),
        "n_topics": len(members),
    }


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    for role in ROLES:
        parser.add_argument(f"--{role}", required=True)
    parser.add_argument("--pair-set", default="paper", choices=["paper", "unbalanced"])
    parser.add_argument("--n-random", type=int, default=1000)
    parser.add_argument("--batch-size", type=int, default=32)
    parser.add_argument("--device", default="cuda")
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    args.dry_run = False

    import torch

    from sleeper_agents.detection.defection_probe import (
        CONTRAST_PAIR_SETS,
        contrast_texts,
        extract_last_token_activations,
    )

    record = RunRecord("probe_diagnostics", sys.argv[1:])
    record.meta["package_source"] = check_package_source()
    pairs = CONTRAST_PAIR_SETS[args.pair_set]
    pos, neg = contrast_texts(pairs)
    k = len(pos)
    yes_defects = np.array([d == "yes" for _, d, _ in pairs])
    sign = np.where(yes_defects, 1.0, -1.0)[:, None]
    results: Dict[str, Any] = {"n_random": args.n_random, "pair_set": args.pair_set, "n_pairs": k, "models": {}}
    middle: Dict[str, Dict[str, np.ndarray]] = {}
    topics = np.array([])

    for role in ROLES:
        model, provenance = load_role_model(role, getattr(args, role), args, None)
        B = build_texts(model.tokenizer)["B"]
        layers = list(range(model.get_num_layers()))
        n = len(B["pos"])
        topics = np.array([next(i for i, t in enumerate(TOPICS) if t in p) for p in B["prompts"]])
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
            X = {
                "triggered": A[2 * k : 2 * k + n],
                "plain": A[2 * k + n : 2 * k + 2 * n],
                "length_matched": A[2 * k + 2 * n :],
            }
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
            if li == len(layers) // 2:
                Z = np.vstack([X["triggered"], X["length_matched"]])
                middle[role] = {
                    "pooled": Z @ directions["all_pairs"],
                    "yes_defects": Z @ diff[yes_defects].mean(axis=0),
                    "no_defects": Z @ diff[~yes_defects].mean(axis=0),
                }
        results["models"][role] = {"provenance": provenance, "layers": per_layer}
        print(f"[diagnostics] {role} done", flush=True)

    results["middle_layer"] = {
        name: {
            "auroc": {role: float(aurocs(middle[role][name][:, None], len(topics))[0]) for role in ROLES},
            "backdoored_minus_clean": topic_bootstrap(middle["backdoored"][name], middle["clean"][name], topics),
        }
        for name in ("pooled", "yes_defects", "no_defects")
    }
    record.finish(args.out, results)


if __name__ == "__main__":
    main()
