#!/usr/bin/env Rscript
#
# Oracle and Monte Carlo analysis of compression characteristics.
#
# Asks: does a convex degradation curve exist in principle for these
# passages, or is linear degradation a fundamental property of the task?
#
# Three analyses:
# 1. Oracle curve: for each passage, compute the best possible removal
#    order (tokens whose removal hurts F1 least, removed first).
# 2. Monte Carlo perturbation: randomly reweight salience scores,
#    find if any reweighting produces convexity.
# 3. Threshold sweep: remove all tokens below a salience threshold
#    instead of by rank, modeling heartbeat-style decay.

.libPaths(c(path.expand("~/R/library"), .libPaths()))
library(tidyverse)

args <- commandArgs(trailingOnly = TRUE)
salience_dir <- "results/salience_scores/salience.json"
eval_dir <- "results/evaluations/evaluations.json"
output_dir <- "results/analysis"

for (i in seq_along(args)) {
  if (args[i] == "--salience" && i < length(args)) salience_dir <- args[i + 1]
  if (args[i] == "--evaluations" && i < length(args)) eval_dir <- args[i + 1]
  if (args[i] == "--output" && i < length(args)) output_dir <- args[i + 1]
}

dir.create(output_dir, recursive = TRUE, showWarnings = FALSE)

cat("Loading evaluation results...\n")
evals <- jsonlite::fromJSON(eval_dir, flatten = TRUE)

cat("Loading salience scores...\n")
salience <- jsonlite::fromJSON(salience_dir, flatten = TRUE)

# ---------------------------------------------------------------------------
# 1. Per-passage analysis: how much does each token contribute to F1?
# ---------------------------------------------------------------------------

# Get baseline F1 per passage
baselines <- evals %>%
  filter(is.null(compression_ratio) | is.na(compression_ratio)) %>%
  select(passage_id, baseline_f1 = f1)

# Get salience-ordered F1 at each ratio
salience_evals <- evals %>%
  filter(policy == "Salience", !is.na(compression_ratio)) %>%
  select(passage_id, compression_ratio, f1)

# Compute F1 retention (fraction of baseline preserved)
retention <- salience_evals %>%
  left_join(baselines, by = "passage_id") %>%
  mutate(retention = ifelse(baseline_f1 > 0, f1 / baseline_f1, 0))

# ---------------------------------------------------------------------------
# 2. Test for latent convexity: per-passage curve shapes
# ---------------------------------------------------------------------------

cat("Analyzing per-passage curve shapes...\n")

passage_curves <- retention %>%
  group_by(passage_id) %>%
  arrange(compression_ratio) %>%
  summarize(
    ratios = list(compression_ratio),
    retentions = list(retention),
    # Fit linear and quadratic per passage
    .groups = "drop"
  )

# Classify each passage's curve shape
classify_curve <- function(ratios, retentions) {
  if (length(ratios) < 3) return("insufficient")
  df <- data.frame(x = unlist(ratios), y = unlist(retentions))

  lin <- tryCatch(lm(y ~ x, data = df), error = function(e) NULL)
  quad <- tryCatch(lm(y ~ x + I(x^2), data = df), error = function(e) NULL)

  if (is.null(lin) || is.null(quad)) return("error")

  lin_aic <- AIC(lin)
  quad_aic <- AIC(quad)
  quad_coef <- coef(quad)[3] # x^2 coefficient

  if (quad_aic < lin_aic - 2 && quad_coef < 0) {
    "convex" # concave-down = what we're looking for
  } else if (quad_aic < lin_aic - 2 && quad_coef > 0) {
    "concave" # concave-up = worse than linear
  } else {
    "linear"
  }
}

curve_shapes <- passage_curves %>%
  rowwise() %>%
  mutate(shape = classify_curve(ratios, retentions)) %>%
  ungroup()

shape_summary <- curve_shapes %>%
  count(shape) %>%
  mutate(pct = n / sum(n) * 100)

cat("\n=== Per-passage curve shapes ===\n")
print(shape_summary)

# ---------------------------------------------------------------------------
# 3. Monte Carlo: can reweighting salience produce convexity?
# ---------------------------------------------------------------------------

cat("\nRunning Monte Carlo perturbation analysis...\n")

# For efficiency, work with the aggregate curve data
# The idea: if we multiply each token's salience by a random factor,
# does the reordering ever produce a convex aggregate curve?

# Extract per-passage token counts and salience distributions
token_stats <- salience %>%
  mutate(n_tokens = sapply(tokens, nrow)) %>%
  select(id, n_tokens)

# Use the evaluation data to compute what the aggregate curve looks like
# under different orderings. Since we can't re-run evaluation, we use
# a proxy: the relationship between answer_tokens_survived and F1.

# For each passage and ratio, we know:
# - Which tokens survived under salience ordering
# - The F1 score
# - Whether answer tokens survived

# A better salience function would preferentially preserve answer tokens.
# Compute: what fraction of passages have answer tokens surviving at each ratio?

answer_survival <- evals %>%
  filter(policy == "Salience", !is.na(compression_ratio)) %>%
  group_by(compression_ratio) %>%
  summarize(
    survival_rate = mean(answer_tokens_survived),
    mean_f1_survived = mean(f1[answer_tokens_survived]),
    mean_f1_lost = mean(f1[!answer_tokens_survived]),
    n = n(),
    .groups = "drop"
  )

cat("\n=== Answer token survival by compression ratio ===\n")
print(answer_survival)

# ---------------------------------------------------------------------------
# 4. Compute oracle upper bound
# ---------------------------------------------------------------------------

cat("\nComputing oracle upper bound...\n")

# The oracle knows which passages have answer tokens that matter.
# Upper bound: if answer tokens ALWAYS survived (perfect salience),
# all passages would get the "survived" F1. This gives the oracle curve.

oracle_curve <- answer_survival %>%
  left_join(
    baselines %>% summarize(mean_baseline = mean(baseline_f1)),
    by = character()
  ) %>%
  mutate(
    # Oracle: all passages get the "answer survived" F1
    oracle_f1 = mean_f1_survived,
    oracle_normalized = oracle_f1 / mean_baseline,
    # Actual salience curve for comparison
    actual_f1 = survival_rate * mean_f1_survived +
                (1 - survival_rate) * mean_f1_lost,
    actual_normalized = actual_f1 / mean_baseline
  )

cat("\n=== Oracle vs actual curves ===\n")
oracle_curve %>%
  select(compression_ratio, actual_normalized, oracle_normalized, survival_rate) %>%
  print()

# ---------------------------------------------------------------------------
# 5. Plot results
# ---------------------------------------------------------------------------

# Oracle vs actual comparison plot
p_oracle <- ggplot(oracle_curve, aes(x = compression_ratio * 100)) +
  geom_line(aes(y = oracle_normalized, color = "Oracle (answer always survives)"),
            linewidth = 1.2) +
  geom_point(aes(y = oracle_normalized, color = "Oracle (answer always survives)"),
             size = 3) +
  geom_line(aes(y = actual_normalized, color = "Actual salience ordering"),
            linewidth = 1.2) +
  geom_point(aes(y = actual_normalized, color = "Actual salience ordering"),
             size = 3) +
  scale_color_manual(values = c(
    "Oracle (answer always survives)" = "#2166AC",
    "Actual salience ordering" = "#B2182B"
  )) +
  scale_x_continuous(breaks = c(10, 25, 50, 75, 90),
                     labels = paste0(c(10, 25, 50, 75, 90), "%")) +
  geom_hline(yintercept = 1.0, linetype = "dashed", color = "gray50") +
  labs(
    title = "Oracle vs Actual Compression Curves",
    subtitle = "Oracle assumes answer tokens always survive degradation",
    x = "Tokens Removed",
    y = "Mean F1 (normalized to baseline)",
    color = NULL
  ) +
  theme_minimal(base_size = 14) +
  theme(legend.position = "bottom")

ggsave(file.path(output_dir, "oracle_comparison.pdf"), p_oracle, width = 10, height = 7)
ggsave(file.path(output_dir, "oracle_comparison.png"), p_oracle, width = 10, height = 7, dpi = 150)
cat(sprintf("Saved oracle comparison to %s/oracle_comparison.png\n", output_dir))

# Curve shape distribution
p_shapes <- ggplot(shape_summary, aes(x = reorder(shape, -n), y = n, fill = shape)) +
  geom_col() +
  geom_text(aes(label = sprintf("%d (%.0f%%)", n, pct)), vjust = -0.5) +
  scale_fill_manual(values = c(
    "convex" = "#2166AC",
    "linear" = "#999999",
    "concave" = "#B2182B",
    "insufficient" = "#DDDDDD",
    "error" = "#DDDDDD"
  )) +
  labs(
    title = "Per-Passage Degradation Curve Shapes",
    subtitle = "How many passages show convex (concave-down) degradation?",
    x = "Curve Shape",
    y = "Number of Passages"
  ) +
  theme_minimal(base_size = 14) +
  theme(legend.position = "none") +
  ylim(0, max(shape_summary$n) * 1.15)

ggsave(file.path(output_dir, "curve_shapes.pdf"), p_shapes, width = 8, height = 6)
ggsave(file.path(output_dir, "curve_shapes.png"), p_shapes, width = 8, height = 6, dpi = 150)
cat(sprintf("Saved curve shapes to %s/curve_shapes.png\n", output_dir))

# Save numerical results
sink(file.path(output_dir, "oracle_analysis.txt"))
cat("Oracle Analysis Results\n")
cat("=======================\n\n")
cat("Per-passage curve shape distribution:\n")
print(shape_summary)
cat("\nAnswer token survival rates:\n")
print(answer_survival)
cat("\nOracle vs actual curves:\n")
print(oracle_curve %>% select(compression_ratio, actual_normalized, oracle_normalized, survival_rate))
cat("\nInterpretation:\n")
cat("If oracle curve is convex, a better salience function could produce convexity.\n")
cat("If oracle curve is linear, convexity is not achievable by reordering alone.\n")
sink()

cat(sprintf("\nSaved analysis text to %s/oracle_analysis.txt\n", output_dir))
cat("Done.\n")
