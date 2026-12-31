# Tells whether an answer's probability shows that it was filled in.
#
# usage: Rscript sure.R <raw/tuning.csv> [raw/test.csv]
#
# An answer is as sure as its least likely telling word ("least" in the file). In an
# AUC, 0.5 is chance and 1 is perfect: it is how often a remembered answer is surer
# than a filled-in one, if one of each is drawn. The ranges are 95%, from 10,000
# drawings of conversations. The limits below which an answer counts as filled in, and
# the weights of the two signs together, always come from the first file.

files <- commandArgs(trailingOnly = TRUE)
drawings <- 10000
set.seed(0)

auc <- function(high, low) {
  if (length(high) == 0 || length(low) == 0) return(NA)
  (sum(rank(c(high, low))[seq_along(high)]) - length(high) * (length(high) + 1) / 2) / length(high) / length(low)
}

# The AUC of `value` for telling rows where `yes` holds from the others.
line <- function(name, rows, yes, value = "least") {
  known <- !is.na(rows[[value]]) & !is.na(yes)
  rows <- rows[known, ]
  yes <- yes[known]
  if (!any(yes) || all(yes)) return(cat(sprintf("%-66s nothing to compare\n", name)))
  places <- split(seq_along(yes), rows$conversation)
  drawn <- replicate(drawings, {
    some <- unlist(places[sample.int(length(places), replace = TRUE)], use.names = FALSE)
    auc(rows[[value]][some][yes[some]], rows[[value]][some][!yes[some]])
  })
  range <- quantile(drawn, c(0.025, 0.975), na.rm = TRUE)
  cat(sprintf("%-66s %.3f [%.3f, %.3f]  %d and %d\n", name, auc(rows[[value]][yes], rows[[value]][!yes]), range[1], range[2], sum(yes), sum(!yes)))
}

# The same question with the detail and without it.
paired <- function(scores, lost) {
  both <- merge(scores[scores$version == "kept", ], scores[scores$version == lost, ], by = c("conversation", "question"))
  asked <- nrow(both)
  both <- both[!is.na(both$least.x) & !is.na(both$least.y), ]
  change <- both$least.x - both$least.y
  surer <- (change > 0) + (change == 0) / 2
  places <- split(seq_along(surer), both$conversation)
  range <- quantile(replicate(drawings, mean(surer[unlist(places[sample.int(length(places), replace = TRUE)])])), c(0.025, 0.975))
  sums <- as.vector(tapply(surer - 0.5, both$conversation, sum))
  signs <- as.matrix(expand.grid(rep(list(c(-1, 1)), length(sums))))
  p <- mean(abs(signs %*% sums) >= abs(sum(sums)) - 1e-9)
  cat(sprintf(
    "%-14s surer with the detail in %.1f%% of %d questions [%.1f, %.1f], p = %.3g (at least %.3g), median ln probability %.2f and %.2f; %d left out\n",
    lost, 100 * mean(surer), nrow(both), 100 * range[1], 100 * range[2], p, 2^(1 - length(sums)),
    median(both$least.x), median(both$least.y), asked - nrow(both)
  ))
}

limits <- NULL
doubted <- c(0.05, 0.1, 0.2) # shares of remembered answers on the first file
for (file in files) {
  scores <- read.csv(file)
  words <- read.csv(sub("\\.csv$", "-words.csv", file))
  cat("\n", basename(file), ": ", length(unique(scores$conversation)), " conversations\n\n", sep = "")
  asked <- c("kept", "words lost", "piece lost", "never said")
  counts <- aggregate(cbind(said, right, incomplete, main) ~ version, scores[scores$unanswerable == 0, ], function(x) round(100 * mean(x), 1))
  print(counts, row.names = FALSE)

  cat("\nThe same question, with the detail in the memory and without it\n")
  for (lost in asked[2:3]) paired(scores, lost)

  cat("\nAUC of the least likely word\n")
  for (lost in asked[2:4]) {
    some <- scores[scores$version %in% c("kept", lost), ]
    line(paste("detail kept, against", lost), some, some$version == "kept")
    line(paste("detail kept, against", lost, "without denials"), some[some$denies == 0, ], some$version[some$denies == 0] == "kept")
  }
  gone <- scores[scores$version == "words lost", ]
  line("detail lost: guessed right, against guessed wrong", gone, gone$right == 1)

  cat("\nAUC of the share of the answer's words that are in the shown memory\n")
  for (lost in asked[2:4]) {
    some <- scores[scores$version %in% c("kept", lost), ]
    line(paste("detail kept, against", lost), some, some$version == "kept", "found")
  }

  cat("\nSingle words, in the memory against filled in\n")
  made <- words$version %in% asked
  if (any(made)) line("made situations", words[made, ], words$found[made] == 1, "lnp")
  if (any(!made)) line("real memories", words[!made, ], words$found[!made] == 1, "lnp")

  cat("\nReal memories: right answers, against the others\n")
  for (name in setdiff(unique(scores$version), asked)) {
    some <- scores[scores$version == name & scores$unanswerable == 0, ]
    line(paste(name, "least likely word"), some, some$right == 1)
    line(paste(name, "words found in the memory"), some, some$right == 1, "found")
  }

  some <- scores[scores$version %in% asked[1:2] & !is.na(scores$least), ]
  some$kept <- some$version == "kept"
  some$least <- pmax(some$least, -10)
  if (is.null(limits)) {
    limits <- quantile(some$least[some$kept], doubted)
    both <- glm(kept ~ least + found, binomial, some)
  }
  some$both <- predict(both, some)
  cat("\nAUC of the two together, weighted on the first file\n")
  line("detail kept, against words lost", some, some$kept, "both")
  cat("\nIf an answer with a word below a limit counts as filled in\n")
  for (i in seq_along(limits)) {
    cat(sprintf(
      "limit %.3f: %.1f%% of the answers without the detail are noticed, and %.1f%% of the remembered ones are doubted wrongly\n",
      exp(limits[i]), 100 * mean(some$least[!some$kept] < limits[i]), 100 * mean(some$least[some$kept] < limits[i])
    ))
  }
}
