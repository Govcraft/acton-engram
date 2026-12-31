#!/usr/bin/env bash
# Runs the test once, from the answers to the statistics. It can be started again: answers and verdicts are kept.
#
# usage: run.sh <folder with the chats> <harrier.gguf> <rarity.json> <work folder> <engram-replay>
#               <llama-server> <answering server's URL> [options for llama-server]
#
# rarity.json is what answers.py wrote for LoCoMo's tuning part: how rare a word is.
# The work folder gets the text of the chats, so keep it out of the repository.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
answers=$here/../2026-12-29-answers
filling=$here/../2026-12-31-filling-in
data=$1 harrier=$2 rarity=$3 work=$4 replay=$5 server=$6 url=$7
shift 7

mkdir -p "$work"
cp "$rarity" "$work/rarity.json"
for versions in versions.json versions-all-words.json; do
  ANSWERS_VERSIONS=$here/$versions uv run "$answers/answers.py" "$data" "$harrier" "$work" "$replay" "$server" "$url" realtalk "$@"
done

judging=(uv run --with numpy==2.6.0 --with pyarrow==27.0.0 python "$filling/claude.py")
[ -d "$work/batches" ] || "${judging[@]}" batches "$data" realtalk "$work" "$work/batches" together
"${judging[@]}" judge "$work/batches"
"${judging[@]}" collect "$work/batches" "$work/verdicts.json"
FILL_RAW=$here/raw uv run "$filling/fill.py" score "$data" realtalk "$work" "$work/verdicts.json"

limits='{60,120,300,600,1200}'
crate=crate-itself-keep50-common0.05 whole=whole-messages-so-far-keep50-common0.05 pieces=pieces-so-far-keep50-common0.05
{
  # The main measures: "right" and "main point kept" of this pair. Correct their two p values with Holm.
  Rscript "$answers/compare.R" "$here/raw/realtalk.csv" "$crate-$limits" "$whole-$limits"
  echo; echo "=== Second measures"
  Rscript "$answers/compare.R" "$here/raw/realtalk.csv" "$crate-$limits" "$pieces-$limits" \
    "$crate-$limits" "whole-messages-$limits" "crate-itself-keep50-300" "whole-messages-so-far-keep50-300"
  echo; echo "=== Each limit"
  pairs=()
  for limit in 60 120 300 600 1200; do pairs+=("$crate-$limit" "$whole-$limit"); done
  Rscript "$answers/compare.R" "$here/raw/realtalk.csv" "${pairs[@]}"
  echo; echo "=== The judges"
  Rscript "$answers/kappa.R" "$here/raw/realtalk-agreement.csv"
  echo; echo "=== The curve"
  Rscript "$filling/curve.R" "$here/raw/realtalk.csv" "$here/curve.svg" -common0.05
} | tee "$work/statistics.txt"
