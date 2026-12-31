# How well do two readers agree on the same verdicts, beyond chance?
#
# usage: Rscript kappa.R <file with the columns set, first and second>
#
# Cohen's kappa is 0 if they agree as often as chance would make them, given how often
# each gives each verdict, and 1 if they always agree. The ranges are 95%, from 10,000
# drawings of the judged answers. If nearly all verdicts are the same one, kappa can be
# low although the readers hardly disagree, so the share of equal verdicts is given too.

pairs <- read.csv(commandArgs(trailingOnly = TRUE)[1])
set.seed(0)

kappa_of <- function(counts) {
  counts <- counts / sum(counts)
  chance <- sum(rowSums(counts) * colSums(counts))
  (sum(diag(counts)) - chance) / (1 - chance)
}

for (name in unique(pairs$set)) {
  some <- pairs[pairs$set == name, ]
  verdicts <- sort(unique(c(some$first, some$second)))
  counts <- table(first = factor(some$first, verdicts), second = factor(some$second, verdicts))
  drawn <- apply(rmultinom(10000, nrow(some), as.vector(counts)), 2, function(one) {
    kappa_of(matrix(one, nrow = length(verdicts)))
  })
  range <- quantile(drawn, c(0.025, 0.975), na.rm = TRUE)
  cat(sprintf(
    "\n%s: kappa %.2f [%.2f, %.2f], %.1f%% of %d verdicts equal\n",
    name, kappa_of(counts), range[1], range[2], 100 * sum(diag(counts)) / nrow(some), nrow(some)
  ))
  print(counts)
}
