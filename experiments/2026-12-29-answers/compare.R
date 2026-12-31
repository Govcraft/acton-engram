# Tests whether two versions differ by more than chance, from every question's verdicts.
#
# usage: Rscript compare.R <raw/….csv> <version> <version to compare with> [more pairs]
#
# "crate-{60,120}" stands for the mean of crate-60 and crate-120 in each question.
#
# Both versions answered the same questions, so this looks at the change in each
# question. Questions about one conversation aren't independent, so conversations
# are what is drawn again and what is flipped:
#
# - range: 95% range of the change in points, from 10,000 drawings of
#   conversations, and then of questions within them
# - flip: how often a change at least as large comes out if chance decides, for
#   each conversation, which version is which. All ways are tried if there are at
#   most 2^16, and 100,000 random ones otherwise. "floor" is the lowest value this
#   can give with so few conversations
# - Holm: the same for all pairs in one call, corrected for looking that often
# - odds: odds ratio and p from a mixed logistic model with conversations and
#   questions as random effects, if lme4 is installed

arguments <- commandArgs(trailingOnly = TRUE)
scores <- read.csv(arguments[1])
pairs <- matrix(arguments[-1], ncol = 2, byrow = TRUE)
drawings <- 10000
set.seed(0)

changes <- function(new, old, answerable, measure) {
  kept <- function(name) {
    start <- sub("\\{.*", "", name)
    ends <- if (grepl("{", name, fixed = TRUE)) strsplit(gsub(".*\\{|\\}", "", name), ",")[[1]] else ""
    one <- scores[scores$version %in% paste0(start, ends) & scores$unanswerable %in% answerable, ]
    if (length(unique(one$version)) != length(ends)) stop("no rows for ", name)
    one <- aggregate(one[measure], one[c("conversation", "question")], mean)
    one[order(one$conversation, one$question), ]
  }
  new <- kept(new)
  old <- kept(old)
  stopifnot(new$conversation == old$conversation, new$question == old$question)
  list(new = new, old = old, change = new[[measure]] - old[[measure]], group = new$conversation)
}

range_of <- function(one) {
  parts <- split(one$change, one$group)
  means <- replicate(drawings, {
    drawn <- parts[sample.int(length(parts), replace = TRUE)]
    mean(unlist(lapply(drawn, function(part) part[sample.int(length(part), replace = TRUE)])))
  })
  100 * quantile(means, c(0.025, 0.975), names = FALSE)
}

flip <- function(one) {
  sums <- as.vector(tapply(one$change, one$group, sum))
  groups <- length(sums)
  signs <- if (groups <= 16) {
    as.matrix(expand.grid(rep(list(c(-1, 1)), groups)))
  } else {
    matrix(sample(c(-1, 1), 100000 * groups, replace = TRUE), ncol = groups)
  }
  extreme <- sum(abs(signs %*% sums) >= abs(sum(sums)) - 1e-9)
  # The real assignment is one of the random ones, so none gives a value of 0.
  if (groups <= 16) extreme / nrow(signs) else (extreme + 1) / (nrow(signs) + 1)
}

odds <- function(one, measure) {
  yes_or_no <- all(c(one$new[[measure]], one$old[[measure]]) %in% 0:1)
  if (!yes_or_no || !requireNamespace("lme4", quietly = TRUE)) return(c(NA, NA))
  both <- rbind(cbind(one$new, side = 1), cbind(one$old, side = 0))
  both$verdict <- both[[measure]]
  both$asked <- interaction(both$conversation, both$question, drop = TRUE)
  fit <- suppressMessages(lme4::glmer(verdict ~ side + (1 | conversation) + (1 | asked),
    data = both, family = binomial, nAGQ = 0
  ))
  found <- coef(summary(fit))["side", ]
  c(exp(found[1]), found[4])
}

measures <- list(
  "right" = list(0, "right"), "main point kept" = list(0, "main"), "wrong" = list(c(0, 1), "wrong"),
  "wrong, no answer exists" = list(1, "wrong")
)
measures <- Filter(function(one) one[[2]] %in% names(scores), measures)
for (name in names(measures)) {
  answerable <- measures[[name]][[1]]
  measure <- measures[[name]][[2]]
  starts <- sub("\\{.*", "", pairs)
  asked <- scores[scores$unanswerable %in% answerable & Reduce(`|`, lapply(starts, startsWith, x = scores$version)), ]
  if (nrow(asked) == 0) next
  rows <- lapply(seq_len(nrow(pairs)), function(i) {
    one <- changes(pairs[i, 1], pairs[i, 2], answerable, measure)
    range <- range_of(one)
    ratio <- odds(one, measure)
    data.frame(
      new = pairs[i, 1], old = pairs[i, 2], change = 100 * mean(one$change), low = range[1], high = range[2],
      better = sum(one$change > 0), worse = sum(one$change < 0), flip = flip(one),
      floor = max(1e-5, 2^(1 - length(unique(one$group)))), odds = ratio[1], p_odds = ratio[2]
    )
  })
  rows <- do.call(rbind, rows)
  rows$holm <- p.adjust(rows$flip, "holm")
  cat("\n", name, " (", length(unique(scores$conversation[scores$unanswerable %in% answerable])), " conversations)\n", sep = "")
  rows[3:5] <- round(rows[3:5], 1)
  rows[c("flip", "floor", "holm", "p_odds")] <- lapply(rows[c("flip", "floor", "holm", "p_odds")], signif, 2)
  rows$odds <- round(rows$odds, 2)
  options(width = 200)
  print(rows, row.names = FALSE)
}
