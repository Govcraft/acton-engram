#!/usr/bin/env Rscript
#
# Monte Carlo perturbation analysis of salience scores.
#
# Question: if we randomly perturb the salience ordering, does any
# reweighting produce a convex aggregate degradation curve?
#
# Approach: for each trial, multiply each token's salience by a random
# factor drawn from a log-normal distribution, re-rank tokens, recompute
# which answer tokens survive at each compression ratio, and estimate the
# resulting F1 curve using the survival/non-survival F1 values from the
# actual experiment.
#
# This doesn't re-run evaluation — it uses the empirical relationship
# between answer survival and F1 as a proxy.

.libPaths(c(path.expand("~/R/library"), .libPaths()))
library(tidyverse)

args <- commandArgs(trailingOnly = TRUE)
salience_file <- "results/salience_scores/salience.json"
eval_file <- "results/evaluations/evaluations.json"
corpus_file <- "data/processed/corpus.json"
output_dir <- "results/analysis"
n_trials <- 1000

for (i in seq_along(args)) {
  if (args[i] == "--salience" && i < length(args)) salience_file <- args[i + 1]
  if (args[i] == "--evaluations" && i < length(args)) eval_file <- args[i + 1]
  if (args[i] == "--corpus" && i < length(args)) corpus_file <- args[i + 1]
  if (args[i] == "--output" && i < length(args)) output_dir <- args[i + 1]
  if (args[i] == "--trials" && i < length(args)) n_trials <- as.integer(args[i + 1])
}

dir.create(output_dir, recursive = TRUE, showWarnings = FALSE)

cat("Loading data...\n")
evals <- jsonlite::fromJSON(eval_file, flatten = TRUE)
salience_data <- jsonlite::fromJSON(salience_file, flatten = TRUE)
corpus <- jsonlite::fromJSON(corpus_file, flatten = TRUE)

# Get the empirical F1 distributions conditioned on answer survival
# These are our proxy: if we know whether answer tokens survive under
# a perturbed ordering, we can estimate the expected F1.

salience_evals <- evals %>%
  filter(policy == "Salience", !is.na(compression_ratio))

f1_given_survived <- salience_evals %>%
  filter(answer_tokens_survived) %>%
  group_by(compression_ratio) %>%
  summarize(mean_f1 = mean(f1), .groups = "drop")

f1_given_lost <- salience_evals %>%
  filter(!answer_tokens_survived) %>%
  group_by(compression_ratio) %>%
  summarize(mean_f1 = mean(f1), .groups = "drop")

baseline_f1 <- evals %>%
  filter(is.na(compression_ratio)) %>%
  summarize(m = mean(f1)) %>%
  pull(m)

ratios <- c(0.10, 0.25, 0.50, 0.75, 0.90)

# For each passage, extract: token salience scores, answer span info
cat("Building per-passage token data...\n")

passage_data <- list()
for (idx in seq_len(nrow(salience_data))) {
  tokens_df <- salience_data$tokens[[idx]]
  pid <- salience_data$id[idx]

  # Find matching corpus entry for answer span
  corpus_row <- corpus %>% filter(id == pid)
  if (nrow(corpus_row) == 0) next

  answer_start <- corpus_row$answer_start[1]
  answer_len <- nchar(corpus_row$answer[1])
  answer_end <- answer_start + answer_len

  # Determine which tokens overlap the answer span
  answer_token_indices <- which(
    tokens_df$char_start < answer_end & tokens_df$char_end > answer_start
  )

  passage_data[[length(passage_data) + 1]] <- list(
    salience = tokens_df$salience,
    n_tokens = nrow(tokens_df),
    answer_indices = answer_token_indices
  )
}

n_passages <- length(passage_data)
cat(sprintf("Loaded %d passages with token data\n", n_passages))

# ---------------------------------------------------------------------------
# Simulation: for a given perturbation, compute answer survival rates
# ---------------------------------------------------------------------------

simulate_trial <- function(perturbation_sd) {
  survival_rates <- numeric(length(ratios))

  for (r_idx in seq_along(ratios)) {
    ratio <- ratios[r_idx]
    survived_count <- 0

    for (p in passage_data) {
      # Perturb salience scores
      noise <- rlnorm(p$n_tokens, meanlog = 0, sdlog = perturbation_sd)
      perturbed <- p$salience * noise

      # First token always survives (sentinel MAX value dominates any perturbation)
      perturbed[1] <- .Machine$double.xmax

      # Determine how many tokens to remove
      n_remove <- min(round(p$n_tokens * ratio), p$n_tokens - 1)

      # Remove lowest-salience tokens (ascending order)
      remove_order <- order(perturbed)
      remove_indices <- remove_order[seq_len(n_remove)]

      # Check if any answer token was removed
      answer_survived <- !any(p$answer_indices %in% remove_indices)
      if (answer_survived) survived_count <- survived_count + 1
    }

    survival_rates[r_idx] <- survived_count / n_passages
  }

  survival_rates
}

# Estimate curve from survival rates using empirical F1 proxy
estimate_curve <- function(survival_rates) {
  f1_values <- numeric(length(ratios))
  for (i in seq_along(ratios)) {
    sr <- survival_rates[i]
    f1_surv <- f1_given_survived %>%
      filter(compression_ratio == ratios[i]) %>%
      pull(mean_f1)
    f1_lost <- f1_given_lost %>%
      filter(compression_ratio == ratios[i]) %>%
      pull(mean_f1)

    if (length(f1_surv) == 0) f1_surv <- 0
    if (length(f1_lost) == 0) f1_lost <- 0

    f1_values[i] <- sr * f1_surv + (1 - sr) * f1_lost
  }
  f1_values / baseline_f1
}

# Check convexity (negative quadratic coefficient)
is_convex <- function(curve) {
  df <- data.frame(x = ratios, y = curve)
  fit <- tryCatch(lm(y ~ x + I(x^2), data = df), error = function(e) NULL)
  if (is.null(fit)) return(FALSE)
  coef(fit)[3] < 0 # negative x^2 coefficient = concave-down
}

# Compute area under curve (higher = better compression)
auc <- function(curve) {
  # Trapezoidal integration
  sum(diff(ratios) * (head(curve, -1) + tail(curve, -1)) / 2)
}

# ---------------------------------------------------------------------------
# Run Monte Carlo
# ---------------------------------------------------------------------------

cat(sprintf("\nRunning %d Monte Carlo trials...\n", n_trials))

# Test multiple perturbation strengths
perturbation_sds <- c(0.0, 0.1, 0.25, 0.5, 1.0, 2.0)

results <- list()
best_auc <- -Inf
best_curve <- NULL
best_params <- NULL

for (sd in perturbation_sds) {
  cat(sprintf("  Perturbation SD=%.2f: ", sd))

  trial_curves <- matrix(0, nrow = n_trials, ncol = length(ratios))
  convex_count <- 0
  auc_values <- numeric(n_trials)

  for (trial in seq_len(n_trials)) {
    if (sd == 0 && trial > 1) {
      # No perturbation = deterministic, only need one trial
      trial_curves[trial, ] <- trial_curves[1, ]
      auc_values[trial] <- auc_values[1]
      next
    }

    sr <- simulate_trial(sd)
    curve <- estimate_curve(sr)
    trial_curves[trial, ] <- curve
    auc_values[trial] <- auc(curve)

    if (is_convex(curve)) convex_count <- convex_count + 1
    if (auc_values[trial] > best_auc) {
      best_auc <- auc_values[trial]
      best_curve <- curve
      best_params <- list(sd = sd, trial = trial)
    }
  }

  mean_curve <- colMeans(trial_curves)
  convex_pct <- convex_count / n_trials * 100

  cat(sprintf("convex=%.1f%%, mean_AUC=%.4f, best_AUC=%.4f\n",
              convex_pct, mean(auc_values), max(auc_values)))

  results[[length(results) + 1]] <- tibble(
    perturbation_sd = sd,
    ratio = ratios,
    mean_f1 = mean_curve,
    convex_pct = convex_pct,
    mean_auc = mean(auc_values)
  )
}

all_results <- bind_rows(results)

# Actual salience curve for reference
actual_sr <- simulate_trial(0.0)
actual_curve <- estimate_curve(actual_sr)

# ---------------------------------------------------------------------------
# Plot: perturbation effect on curves
# ---------------------------------------------------------------------------

cat("\nGenerating plots...\n")

plot_data <- all_results %>%
  mutate(label = sprintf("SD=%.1f (%.0f%% convex)", perturbation_sd, convex_pct))

p_mc <- ggplot(plot_data, aes(x = ratio * 100, y = mean_f1,
                               color = factor(perturbation_sd),
                               group = perturbation_sd)) +
  geom_line(linewidth = 1) +
  geom_point(size = 2.5) +
  geom_hline(yintercept = 1.0, linetype = "dashed", color = "gray50") +
  scale_x_continuous(breaks = c(10, 25, 50, 75, 90),
                     labels = paste0(c(10, 25, 50, 75, 90), "%")) +
  scale_color_viridis_d(labels = unique(plot_data$label)) +
  labs(
    title = "Monte Carlo: Effect of Salience Perturbation on Compression Curve",
    subtitle = sprintf("%d trials per perturbation level | Higher SD = more random reordering", n_trials),
    x = "Tokens Removed",
    y = "Mean F1 (normalized to baseline)",
    color = "Perturbation"
  ) +
  theme_minimal(base_size = 13) +
  theme(legend.position = "right")

ggsave(file.path(output_dir, "monte_carlo_perturbation.pdf"), p_mc, width = 12, height = 7)
ggsave(file.path(output_dir, "monte_carlo_perturbation.png"), p_mc, width = 12, height = 7, dpi = 150)
cat(sprintf("Saved to %s/monte_carlo_perturbation.png\n", output_dir))

# Best curve found vs actual
best_df <- tibble(
  ratio = rep(ratios, 2),
  f1 = c(actual_curve, best_curve),
  source = rep(c("Actual salience", sprintf("Best perturbation (SD=%.1f)", best_params$sd)),
               each = length(ratios))
)

p_best <- ggplot(best_df, aes(x = ratio * 100, y = f1, color = source)) +
  geom_line(linewidth = 1.2) +
  geom_point(size = 3) +
  geom_hline(yintercept = 1.0, linetype = "dashed", color = "gray50") +
  scale_x_continuous(breaks = c(10, 25, 50, 75, 90),
                     labels = paste0(c(10, 25, 50, 75, 90), "%")) +
  scale_color_manual(values = c("Actual salience" = "#B2182B",
                                 setNames("#2166AC", sprintf("Best perturbation (SD=%.1f)", best_params$sd)))) +
  labs(
    title = "Best Monte Carlo Perturbation vs Actual Salience",
    subtitle = sprintf("Best AUC=%.4f from %d trials across %d perturbation levels",
                       best_auc, n_trials, length(perturbation_sds)),
    x = "Tokens Removed",
    y = "Mean F1 (normalized to baseline)",
    color = NULL
  ) +
  theme_minimal(base_size = 14) +
  theme(legend.position = "bottom")

ggsave(file.path(output_dir, "monte_carlo_best.pdf"), p_best, width = 10, height = 7)
ggsave(file.path(output_dir, "monte_carlo_best.png"), p_best, width = 10, height = 7, dpi = 150)
cat(sprintf("Saved to %s/monte_carlo_best.png\n", output_dir))

# Save text summary
sink(file.path(output_dir, "monte_carlo_analysis.txt"))
cat("Monte Carlo Perturbation Analysis\n")
cat("==================================\n\n")
cat(sprintf("Trials per perturbation level: %d\n", n_trials))
cat(sprintf("Perturbation SDs tested: %s\n", paste(perturbation_sds, collapse = ", ")))
cat(sprintf("\nBest curve found: SD=%.2f, AUC=%.4f\n", best_params$sd, best_auc))
cat(sprintf("Actual curve AUC: %.4f\n", auc(actual_curve)))
cat(sprintf("Improvement: %.1f%%\n\n", (best_auc / auc(actual_curve) - 1) * 100))
cat("Per-level summary:\n")
all_results %>%
  group_by(perturbation_sd) %>%
  summarize(convex_pct = first(convex_pct), mean_auc = first(mean_auc), .groups = "drop") %>%
  print()
cat("\nBest curve values:\n")
tibble(ratio = ratios, actual = actual_curve, best = best_curve) %>% print()
sink()

cat(sprintf("Saved to %s/monte_carlo_analysis.txt\n", output_dir))
cat("Done.\n")
