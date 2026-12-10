#!/usr/bin/env bash
# Throwaway probe (research topic ci-select-command). Replays select.mjs on Squawk PRs.
# Input: pr-bases.txt lines "<pr> <head sha> <PR_BASE from the CI log> ...", a Squawk clone with
# refs/squeal/* fetched, and export-commits.txt (the commits that have a refs/squeal/<sha>).
# Output: one JSON line per PR on stdout. Everything lives under $WORK (default $TMPDIR/sel).
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
WORK=${WORK:-$TMPDIR/sel}
cd "$WORK"
while read -r pr head base _; do
  # The tree CI tests on pull_request: the merge of head into PR_BASE.
  tree=$(git -C squawk merge-tree --write-tree "$base" "$head" | sed -n 1p)
  # Nearest first-parent ancestor of PR_BASE with an export.
  exportCommit=$(grep -m1 -Ff export-commits.txt < <(git -C squawk rev-list --first-parent --max-count=50 "$base"))
  json="exp-${exportCommit:0:8}.json"
  [ -f "$json" ] || git -C squawk cat-file blob "refs/squeal/$exportCommit:squeal-results.json.gz" | gunzip > "$json"
  distance=$(git -C squawk rev-list --count "$exportCommit..$base")
  # Piped, not passed as one argument: the JSON exceeds Linux's 128 KiB limit per argument.
  node "$HERE/select.mjs" --repo squawk --export "$json" --from "$exportCommit" --to "$tree" \
        --project-globs "$HERE/squawk-globs.json" --files --json ${SELECT_FLAGS:-} |
  node -e '
    const o = JSON.parse(require("node:fs").readFileSync(0, "utf8"));
    const [pr, exportCommit, distance] = process.argv.slice(1);
    console.log(JSON.stringify({ pr, exportCommit: exportCommit.slice(0, 8), distance: Number(distance),
      changedPaths: o.changedPaths, fullRun: o.fullRun, globalReasons: o.globalReasons, projectWide: o.projectWide,
      summary: o.summary, reasons: o.reasons, timingsMs: o.timingsMs,
      selected: o.files.filter(f => f.selected).map(f => f.path) }));
  ' "$pr" "$exportCommit" "$distance"
done < pr-bases.txt
