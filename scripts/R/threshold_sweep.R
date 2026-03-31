#!/usr/bin/env Rscript
#
# Threshold sweep analysis: heartbeat-style decay simulation.
#
# Instead of removing tokens by rank (remove the N lowest), this models
# the heartbeat mechanism: remove ALL tokens below a salience threshold T.
# Different passages lose different numbers of tokens depending on their
# salience distribution.
#
# This is more faithful to the engram model where decay is driven by
# energy levels, not by a fixed compression ratio.

.libPaths(c(path.expand("~/R/library"), .libPaths()))
library(tidyverse)

args <- commandArgs(trailingOnly = TRUE)
salience_file <- "results/salience_scores/salience.json"
eval_file <- "results/evaluations/evaluations.json"
corpus_file <- "data/processed/corpus.json"
output_dir <- "results/analysis"

for (i in seq_along(args)) {
  if (args[i] == "--salience" && i < length(args)) salience_file <- args[i + 1]
  if (args[i] == "--evaluations" && i < length(args)) eval_file <- args[i + 1]
  if (args[i] == "--corpus" && i < length(args)) corpus_file <- args[i + 1]
  if (args[i] == "--output" && i < length(args)) output_dir <- args[i + 1]
}

dir.create(output_dir, recursive = TRUE, showWarnings = FALSE)

cat("Loading data...\n")
evals <- jsonlite::fromJSON(eval_file, flatten = TRUE)
salience_data <- jsonlite::fromJSON(salience_file, flatten = TRUE)
corpus <- jsonlite::fromJSON(corpus_file, flatten = TRUE)

# Empirical F1 proxy from actual experiment
salience_evals <- evals %>%
  filter(policy == "Salience", !is.na(compression_ratio))

baselines <- evals %>%
  filter(is.na(compression_ratio))

baseline_f1 <- mean(baselines$f1)

# For the proxy model, bin actual compression ratios and get F1 by survival
proxy <- salience_evals %>%
  mutate(ratio_bin = round(compression_ratio, 2)) %>%
  group_by(ratio_bin, answer_tokens_survived) %>%
  summarize(mean_f1 = mean(f1), n = n(), .groups = "drop")

# We need a smooth model: F1 as a function of (compression_ratio, answer_survived)
# Fit two simple models
f1_model_survived <- salience_evals %>%
  filter(answer_tokens_survived) %>%
  lm(f1 ~ poly(compression_ratio, 2), data = .)

f1_model_lost <- salience_evals %>%
  filter(!answer_tokens_survived) %>%
  lm(f1 ~ poly(compression_ratio, 2), data = .)

predict_f1 <- function(ratio, survived) {
  df <- data.frame(compression_ratio = ratio)
  if (survived) {
    predict(f1_model_survived, df)
  } else {
    predict(f1_model_lost, df)
  }
}

# ---------------------------------------------------------------------------
# Build per-passage data
# ---------------------------------------------------------------------------

cat("Building per-passage token data...\n")

passage_data <- list()
all_salience_values <- c()

for (idx in seq_len(nrow(salience_data))) {
  tokens_df <- salience_data$tokens[[idx]]
  pid <- salience_data$id[idx]

  corpus_row <- corpus %>% filter(id == pid)
  if (nrow(corpus_row) == 0) next

  answer_start <- corpus_row$answer_start[1]
  answer_len <- nchar(corpus_row$answer[1])
  answer_end <- answer_start + answer_len

  answer_token_indices <- which(
    tokens_df$char_start < answer_end & tokens_df$char_end > answer_start
  )

  # Exclude first-token sentinel (MAX value) from threshold analysis
  sal_values <- tokens_df$salience
  content_salience <- sal_values[sal_values < 1e30]
  all_salience_values <- c(all_salience_values, content_salience)

  passage_data[[length(passage_data) + 1]] <- list(
    salience = sal_values,
    n_tokens = nrow(tokens_df),
    answer_indices = answer_token_indices
  )
}

n_passages <- length(passage_data)
cat(sprintf("Loaded %d passages\n", n_passages))

# ---------------------------------------------------------------------------
# Threshold sweep
# ---------------------------------------------------------------------------

cat("Running threshold sweep...\n")

# Choose thresholds spanning the salience distribution
salience_quantiles <- quantile(all_salience_values,
                                probs = seq(0, 0.95, by = 0.05))

# Add finer resolution at the low end where most removal happens
thresholds <- sort(unique(c(
  salience_quantiles,
  quantile(all_salience_values, probs = seq(0, 0.5, by = 0.02))
)))

sweep_results <- tibble()

for (threshold in thresholds) {
  removal_fracs <- numeric(n_passages)
  answer_survived <- logical(n_passages)

  for (p_idx in seq_along(passage_data)) {
    p <- passage_data[[p_idx]]

    # Remove all tokens with salience < threshold (except first token sentinel)
    remove_mask <- p$salience < threshold & p$salience < 1e30
    n_removed <- sum(remove_mask)
    removal_fracs[p_idx] <- n_removed / p$n_tokens

    # Check answer survival
    remove_indices <- which(remove_mask)
    answer_survived[p_idx] <- !any(p$answer_indices %in% remove_indices)
  }

  mean_removal <- mean(removal_fracs)
  survival_rate <- mean(answer_survived)

  # Estimate F1 using proxy model
  # Clamp removal fraction to [0.05, 0.95] for prediction stability
  clamped_removal <- max(0.05, min(0.95, mean_removal))
  f1_surv <- predict_f1(clamped_removal, TRUE)
  f1_lost <- predict_f1(clamped_removal, FALSE)
  estimated_f1 <- survival_rate * f1_surv + (1 - survival_rate) * f1_lost

  sweep_results <- bind_rows(sweep_results, tibble(
    threshold = threshold,
    mean_removal_frac = mean_removal,
    sd_removal_frac = sd(removal_fracs),
    survival_rate = survival_rate,
    estimated_f1 = estimated_f1,
    estimated_f1_normalized = estimated_f1 / baseline_f1
  ))
}

cat(sprintf("Swept %d thresholds\n", nrow(sweep_results)))

# ---------------------------------------------------------------------------
# Compare against rank-based curves
# ---------------------------------------------------------------------------

# Get the actual rank-based salience curve
rank_curve <- salience_evals %>%
  group_by(compression_ratio) %>%
  summarize(mean_f1 = mean(f1), .groups = "drop") %>%
  mutate(mean_f1_normalized = mean_f1 / baseline_f1)

# ---------------------------------------------------------------------------
# Plots
# ---------------------------------------------------------------------------

cat("Generating plots...\n")

# Main plot: threshold sweep curve vs rank-based curve
p_sweep <- ggplot() +
  # Threshold sweep (smooth curve with many points)
  geom_line(data = sweep_results,
            aes(x = mean_removal_frac * 100, y = estimated_f1_normalized,
                color = "Threshold sweep (heartbeat)"),
            linewidth = 1.2) +
  geom_point(data = sweep_results %>% filter(row_number() %% 3 == 1),
             aes(x = mean_removal_frac * 100, y = estimated_f1_normalized,
                 color = "Threshold sweep (heartbeat)"),
             size = 2) +
  # Rank-based (discrete points)
  geom_line(data = rank_curve,
            aes(x = compression_ratio * 100, y = mean_f1_normalized,
                color = "Rank-based (current)"),
            linewidth = 1.2) +
  geom_point(data = rank_curve,
             aes(x = compression_ratio * 100, y = mean_f1_normalized,
                 color = "Rank-based (current)"),
             size = 3) +
  geom_hline(yintercept = 1.0, linetype = "dashed", color = "gray50") +
  scale_color_manual(values = c(
    "Threshold sweep (heartbeat)" = "#2166AC",
    "Rank-based (current)" = "#B2182B"
  )) +
  scale_x_continuous(breaks = seq(0, 100, by = 10)) +
  labs(
    title = "Threshold-Based Decay vs Rank-Based Removal",
    subtitle = "Threshold sweep models heartbeat-driven energy decay",
    x = "Mean % Tokens Removed",
    y = "Estimated F1 (normalized to baseline)",
    color = NULL
  ) +
  theme_minimal(base_size = 14) +
  theme(legend.position = "bottom")

ggsave(file.path(output_dir, "threshold_sweep.pdf"), p_sweep, width = 10, height = 7)
ggsave(file.path(output_dir, "threshold_sweep.png"), p_sweep, width = 10, height = 7, dpi = 150)
cat(sprintf("Saved to %s/threshold_sweep.png\n", output_dir))

# Removal distribution: how much variance in removal across passages?
p_variance <- ggplot(sweep_results, aes(x = mean_removal_frac * 100)) +
  geom_ribbon(aes(ymin = (mean_removal_frac - sd_removal_frac) * 100,
                   ymax = (mean_removal_frac + sd_removal_frac) * 100),
              fill = "#2166AC", alpha = 0.2) +
  geom_line(aes(y = mean_removal_frac * 100), color = "#2166AC", linewidth = 1) +
  geom_abline(slope = 1, intercept = 0, linetype = "dashed", color = "gray50") +
  labs(
    title = "Threshold Decay: Per-Passage Removal Variance",
    subtitle = "Shaded band shows ±1 SD of removal fraction across passages",
    x = "Mean % Tokens Removed",
    y = "% Tokens Removed (with SD band)"
  ) +
  theme_minimal(base_size = 14)

ggsave(file.path(output_dir, "threshold_variance.pdf"), p_variance, width = 10, height = 7)
ggsave(file.path(output_dir, "threshold_variance.png"), p_variance, width = 10, height = 7, dpi = 150)
cat(sprintf("Saved to %s/threshold_variance.png\n", output_dir))

# Answer survival rate as a function of removal
p_survival <- ggplot(sweep_results, aes(x = mean_removal_frac * 100, y = survival_rate * 100)) +
  geom_line(color = "#2166AC", linewidth = 1.2) +
  geom_point(data = sweep_results %>% filter(row_number() %% 3 == 1),
             color = "#2166AC", size = 2) +
  labs(
    title = "Answer Token Survival Under Threshold Decay",
    subtitle = "What fraction of passages still contain the answer?",
    x = "Mean % Tokens Removed",
    y = "% Passages with Answer Surviving"
  ) +
  theme_minimal(base_size = 14)

ggsave(file.path(output_dir, "threshold_survival.pdf"), p_survival, width = 10, height = 7)
ggsave(file.path(output_dir, "threshold_survival.png"), p_survival, width = 10, height = 7, dpi = 150)
cat(sprintf("Saved to %s/threshold_survival.png\n", output_dir))

# Save text summary
sink(file.path(output_dir, "threshold_analysis.txt"))
cat("Threshold Sweep Analysis\n")
cat("========================\n\n")
cat("Simulates heartbeat-driven decay: all tokens below threshold T are removed.\n")
cat("Unlike rank-based removal, different passages lose different amounts.\n\n")
cat(sprintf("Passages: %d\n", n_passages))
cat(sprintf("Thresholds swept: %d\n", length(thresholds)))
cat(sprintf("Salience range: [%.4f, %.4f]\n",
            min(all_salience_values), max(all_salience_values)))
cat(sprintf("Salience median: %.4f\n\n", median(all_salience_values)))

cat("Key threshold points:\n")
sweep_results %>%
  filter(abs(mean_removal_frac - 0.10) < 0.03 |
         abs(mean_removal_frac - 0.25) < 0.03 |
         abs(mean_removal_frac - 0.50) < 0.03 |
         abs(mean_removal_frac - 0.75) < 0.03 |
         abs(mean_removal_frac - 0.90) < 0.03) %>%
  group_by(round(mean_removal_frac, 1)) %>%
  slice_min(abs(mean_removal_frac - round(mean_removal_frac, 1))) %>%
  ungroup() %>%
  select(threshold, mean_removal_frac, survival_rate, estimated_f1_normalized) %>%
  print()

# Test for convexity
fit_lin <- lm(estimated_f1_normalized ~ mean_removal_frac, data = sweep_results)
fit_quad <- lm(estimated_f1_normalized ~ mean_removal_frac + I(mean_removal_frac^2),
               data = sweep_results)
cat(sprintf("\nConvexity test:\n"))
cat(sprintf("  Linear AIC: %.2f\n", AIC(fit_lin)))
cat(sprintf("  Quadratic AIC: %.2f\n", AIC(fit_quad)))
cat(sprintf("  ΔAIC: %.2f (positive = quadratic better)\n", AIC(fit_lin) - AIC(fit_quad)))
cat(sprintf("  Quadratic x² coefficient: %.4f\n", coef(fit_quad)[3]))
cat(sprintf("  Convex (concave-down): %s\n",
            ifelse(AIC(fit_lin) - AIC(fit_quad) > 2 & coef(fit_quad)[3] < 0, "YES", "NO")))
sink()

cat(sprintf("Saved to %s/threshold_analysis.txt\n", output_dir))
cat("Done.\n")
