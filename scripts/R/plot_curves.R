#!/usr/bin/env Rscript
#
# Engram Experiment 1: Degradation Curves Visualization
#
# Reads curves.csv and produces the main degradation curves chart.
# Usage: Rscript scripts/R/plot_curves.R [--input results/analysis/curves.csv] [--output results/analysis/curves.pdf]

# Ensure user library is on the path
.libPaths(c(Sys.getenv("R_LIBS_USER", unset = path.expand("~/R/library")), .libPaths()))

library(tidyverse)

# Parse command line args
args <- commandArgs(trailingOnly = TRUE)
input_file <- "results/analysis/curves.csv"
output_file <- "results/analysis/curves.pdf"

for (i in seq_along(args)) {
  if (args[i] == "--input" && i < length(args)) input_file <- args[i + 1]
  if (args[i] == "--output" && i < length(args)) output_file <- args[i + 1]
}

# Read data
curves <- read_csv(input_file, show_col_types = FALSE)

# Map policy names for display
policy_colors <- c(
  "Salience" = "#2166AC",
  "Random" = "#999999",
  "InverseSalience" = "#B2182B"
)

policy_labels <- c(
  "Salience" = "Salience-ordered",
  "Random" = "Random",
  "InverseSalience" = "Inverse-salience"
)

# Create the plot
p <- ggplot(curves, aes(
  x = compression_ratio * 100,
  y = mean_f1,
  color = policy,
  shape = policy
)) +
  geom_line(linewidth = 1) +
  geom_point(size = 3) +
  geom_errorbar(
    aes(ymin = mean_f1 - std_f1, ymax = mean_f1 + std_f1),
    width = 2,
    linewidth = 0.5
  ) +
  geom_hline(yintercept = 1.0, linetype = "dashed", color = "gray50", linewidth = 0.5) +
  scale_color_manual(values = policy_colors, labels = policy_labels) +
  scale_shape_manual(values = c("Salience" = 16, "Random" = 15, "InverseSalience" = 17),
                     labels = policy_labels) +
  scale_x_continuous(
    breaks = c(0, 10, 25, 50, 75, 90, 100),
    labels = paste0(c(0, 10, 25, 50, 75, 90, 100), "%")
  ) +
  labs(
    title = "Salience-Ordered Degradation of Memory Traces",
    subtitle = "Token-level F1 normalized to baseline (1.0 = full context performance)",
    x = "Tokens Removed",
    y = "Mean F1 (relative to baseline)",
    color = "Degradation Policy",
    shape = "Degradation Policy"
  ) +
  theme_minimal(base_size = 14) +
  theme(
    legend.position = "bottom",
    panel.grid.minor = element_blank(),
    plot.title = element_text(face = "bold"),
    plot.subtitle = element_text(color = "gray40")
  )

# Save
ggsave(output_file, p, width = 10, height = 7)
cat(sprintf("Saved plot to %s\n", output_file))

# Also save as PNG for quick viewing
png_file <- str_replace(output_file, "\\.pdf$", ".png")
ggsave(png_file, p, width = 10, height = 7, dpi = 150)
cat(sprintf("Saved plot to %s\n", png_file))
