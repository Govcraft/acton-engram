# Draws the share of answers for each token limit, with conversations as the unit.
#
# usage: Rscript curve.R <raw/test.csv> <picture.svg> [ending]
#
# The ending is that of the versions that forget, such as -common0.05 in a later test.
#
# Written before the test part was scored. Every point is over the same questions
# with an answer. The bands are 95% ranges of the version by itself, from 2,000
# drawings of conversations and then of questions within them. Two bands can
# overlap while the difference is clear, because both versions answered the same
# questions: compare.R tests the difference. The numbers are printed as a table.

arguments <- commandArgs(trailingOnly = TRUE)
scores <- read.csv(arguments[1])
scores <- scores[scores$unanswerable == 0, ]
limits <- c(60, 120, 300, 600, 1200)
versions <- list(
  c("crate-itself-keep50", "Engram, half forgotten", "#257de0"),
  c("whole-messages-so-far-keep50", "Whole messages, half forgotten", "#f47230"),
  c("pieces-so-far-keep50", "Plain pieces, half forgotten", "#00b894"),
  c("whole-messages", "Whole messages, nothing forgotten", "#52514e")
)
if (length(arguments) > 2) for (i in 1:3) versions[[i]][1] <- paste0(versions[[i]][1], arguments[3])
measures <- c(main = "Main point kept", right = "Right answer")
set.seed(0)

share <- function(name, measure) {
  one <- scores[scores$version == name, ]
  if (nrow(one) == 0) stop("no rows for ", name)
  parts <- split(one[[measure]], one$conversation)
  drawn <- replicate(2000, {
    some <- parts[sample.int(length(parts), replace = TRUE)]
    mean(unlist(lapply(some, function(part) part[sample.int(length(part), replace = TRUE)])))
  })
  100 * c(mean(one[[measure]]), quantile(drawn, c(0.025, 0.975), names = FALSE))
}

svg(arguments[2], width = 10, height = 5.6, family = "sans")
par(mfrow = c(1, 2), mar = c(4, 3.5, 2.5, 0.8), oma = c(4, 0, 0, 0), bg = "#ffffff", las = 1,
    col.axis = "#52514e", fg = "#c3c2b7", mgp = c(2.3, 0.6, 0), tcl = 0)
for (measure in names(measures)) {
  plot(NA, xlim = range(limits), ylim = c(0, 100), log = "x", axes = FALSE, xlab = "", ylab = "")
  abline(h = seq(0, 100, 25), col = "#e1e0d9", lwd = 1)
  axis(1, at = limits, labels = format(limits, big.mark = ",", trim = TRUE), lwd = 0)
  axis(2, at = seq(0, 100, 25), labels = paste0(seq(0, 100, 25), "%"), lwd = 0)
  title(measures[[measure]], adj = 0, col.main = "#0b0b0b", font.main = 2, cex.main = 1.1)
  title(xlab = "Tokens of memory shown, at most", col.lab = "#52514e")
  found <- lapply(versions, function(one) sapply(paste0(one[1], "-", limits), share, measure = measure))
  for (i in seq_along(versions)) {
    polygon(c(limits, rev(limits)), c(found[[i]][2, ], rev(found[[i]][3, ])),
            col = adjustcolor(versions[[i]][3], 0.07), border = NA)
  }
  for (i in seq_along(versions)) {
    lines(limits, found[[i]][1, ], col = versions[[i]][3], lwd = 2.5, lty = if (i == 4) 2 else 1)
    points(limits, found[[i]][1, ], pch = 21, bg = versions[[i]][3], col = "#ffffff", cex = 1.4, lwd = 1.5)
    cat(sprintf("%-16s %-34s %s\n", measures[[measure]], versions[[i]][2],
                paste(sprintf("%5.1f [%4.1f, %4.1f]", found[[i]][1, ], found[[i]][2, ], found[[i]][3, ]), collapse = "  ")))
  }
}
par(fig = c(0, 1, 0, 1), oma = c(0, 0, 0, 0), mar = c(0, 0, 0, 0), new = TRUE)
plot(NA, xlim = 0:1, ylim = 0:1, axes = FALSE, xlab = "", ylab = "")
legend("bottom", sapply(versions, `[`, 2), col = sapply(versions, `[`, 3), lwd = 2.5, lty = c(1, 1, 1, 2),
       ncol = 2, bty = "n", text.col = "#0b0b0b", cex = 0.95, pt.cex = 1)
invisible(dev.off())
