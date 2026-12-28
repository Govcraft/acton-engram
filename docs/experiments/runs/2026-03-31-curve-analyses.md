# 2026-03-31: analyses of the curve's shape, no model calls

Reported as Phase 4 of [`EXPERIMENT_NOTES.md`](../../../EXPERIMENT_NOTES.md). Record written 2026-12-28 from the scripts and their outputs.

## Plan

No written plan. No run had shown the plateau-then-cliff curve the design predicted (the design calls it "convex", meaning concave-down). These four analyses asked why, using only the [Llama run's](2026-03-29-llama-token-removal.md) saved scores and answers. No passage was scored or answered again.

## What ran

| Analysis | Script | Output, in `results/analysis/` |
|---|---|---|
| "Oracle" curve and per-passage shapes | [`scripts/R/oracle_analysis.R`](../../../scripts/R/oracle_analysis.R) | `oracle_analysis.txt`, `oracle_comparison.*`, `curve_shapes.*` |
| Threshold sweep | [`scripts/R/threshold_sweep.R`](../../../scripts/R/threshold_sweep.R) | `threshold_analysis.txt`, `threshold_*.png/pdf` |
| Monte Carlo perturbation | [`scripts/R/monte_carlo_salience.R`](../../../scripts/R/monte_carlo_salience.R) | `monte_carlo_analysis.txt`, `monte_carlo_*.png/pdf` |

The outputs were written at 13:16 to 13:38-05:00 on 2026-03-31, just before the scripts were committed in `b3e80cf` (13:17-05:00) and `a6a5f34` (13:38-05:00). R and package versions were not recorded. The Monte Carlo script sets no random seed, so its trials cannot be repeated exactly.

## What each analysis measured

- **"Oracle" curve.** For each removal level, the mean F1 of the passages whose whole answer happened to survive salience removal, divided by the full-text F1. No passage was answered with its answer forced to survive. It is a mean over a selected subset, not an upper bound.
- **Per-passage shapes.** A linear and a quadratic fit to each passage's five points, classed by AIC. With five points per passage and F1 often 0 or 1, the class of a single passage is noisy.
- **Threshold sweep.** Removal of every token below a score threshold instead of a fixed share. Answer survival was computed from the tokens; F1 was not measured but predicted from fitted curves of F1 given survival.
- **Monte Carlo.** Each passage's scores were multiplied by log-normal noise at six strengths, 1,000 trials each. Survival was computed from the noisy order, and F1 again predicted from the same fixed F1-given-survival means.

All three survival calculations used the token offsets with the survival bug described in the notes.

## Results, recomputed with the fixed survival check

From [`figures-2026-12-28.txt`](../figures-2026-12-28.txt):

| Removed | 10% | 25% | 50% | 75% | 90% |
|---|---|---|---|---|---|
| Whole answer survived | 59.5% | 35.0% | 18.2% | 8.6% | 3.5% |
| "Oracle", share of full text | 96.2% | 93.2% | 77.3% | 49.2% | 38.4% |
| Full-text F1 of those passages | 0.735 | 0.723 | 0.711 | 0.671 | 0.731 |
| Full-text F1 of the rest | 0.777 | 0.767 | 0.761 | 0.759 | 0.752 |

The notes' figures (0.95, 0.92, 0.79, 0.50, 0.36) used the buggy flags. At 90% removal the "oracle" rests on 35 passages.

## Limits

- The "oracle" says how well Llama did on passages where the answer survived. It assumes the other passages would have done as well if their answers had survived. The passages are not a random subset: they were harder on the full text, and their answers were the kind that salience keeps.
- The threshold sweep and Monte Carlo predict F1 from survival, so they can only show what the survival model allows.
- Random noise moves an order towards random order. It does not search for a better order.

## Corrections

- **2026-12-28.** The notes say the oracle "proves the ceiling exists" and that a convex curve "exists in principle for this dataset". It does not prove either. The oracle is a mean over passages whose answers happened to survive, and no passage was answered with its answer kept. It suggests that keeping answers would help, which no one doubted; it does not show the shape a real reordering would give. No convexity test was run on it.
- **2026-12-28.** The notes say the Monte Carlo shows that "no monotonic transformation of 8B surprisal scores can produce a convex curve". A monotonic transformation keeps the order, so it cannot change the curve at all, and the analysis never measured F1. What it shows is narrower: adding random noise to the scores did not move the predicted curve.
- **2026-12-28.** "Convex" in the notes and the design document means concave-down, a curve that stays flat and then falls.
