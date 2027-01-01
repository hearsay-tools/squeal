#!/usr/bin/env bash
# Stable beside a published beta on GitHub's machines, one table. See README.md.
# Usage: bench/d17/run.sh <beta tag> [--lanes all|jest,pytest] [--files n] [--pairs 1-3] [--stable <tag>] [--out <new dir>]
# It starts .github/workflows/d17-table.yml by a branch of its own, which it deletes again at the end.
# --start only starts it and prints the run.
set -euo pipefail
export GIT_NO_REPLACE_OBJECTS=1
REPO=hearsay-tools/squeal
BETA=${1:?"the tag of the beta"}
shift
STABLE=squeal--v0.1.812 LANES=all FILES="" PAIRS=3 OUT="" WAIT=yes
while [ $# -gt 0 ]; do
  case $1 in
    --lanes) LANES=$2 ;;
    --files) FILES=$2 ;;
    --pairs) PAIRS=$2 ;;
    --stable) STABLE=$2 ;;
    --out) OUT=$2 ;;
    --start) WAIT=no && shift && continue ;;
    *) echo "unknown option $1" >&2 && exit 2 ;;
  esac
  shift 2
done
cd "$(git rev-parse --show-toplevel)"
if [[ ! $BETA$STABLE$LANES$FILES =~ ^[a-zA-Z0-9.,-]+$ || ! $PAIRS =~ ^[1-3]$ ]]; then
  echo "tags, lanes and numbers only" >&2
  exit 2
fi
if ! git diff --quiet HEAD -- bench .github; then
  echo "bench/ or .github/ has changes that are in no commit, and the run takes the commit" >&2
  exit 2
fi
RUN=$(printf '{ "beta": "%s", "stable": "%s", "pairs": %s, "lanes": "%s"%s }' "$BETA" "$STABLE" "$PAIRS" "$LANES" "${FILES:+, \"files\": $FILES}")
# A commit beside this branch, made without touching the index or the files here.
INDEX=$(mktemp)
GIT_INDEX_FILE=$INDEX git read-tree HEAD
BLOB=$(printf '%s\n' "$RUN" | git hash-object -w --stdin)
GIT_INDEX_FILE=$INDEX git update-index --add --cacheinfo "100644,$BLOB,bench/d17/run.json"
TREE=$(GIT_INDEX_FILE=$INDEX git write-tree)
rm "$INDEX"
COMMIT=$(git commit-tree "$TREE" -p HEAD -m "probe: D17 table of $BETA, never merge")
BRANCH=probe/d17-$(date -u +%m%d-%H%M%S)
git push -q origin "$COMMIT:refs/heads/$BRANCH"
ID=""
for _ in $(seq 20); do
  sleep 3
  ID=$(gh run list -R "$REPO" --branch "$BRANCH" --workflow d17-table.yml --json databaseId --jq '.[0].databaseId // empty' 2>/dev/null || true)
  [ -n "$ID" ] && break
done
[ -n "$ID" ] || { echo "no run began for $BRANCH" >&2 && exit 2; }
echo "run $ID on $BRANCH"
[ "$WAIT" = yes ] || exit 0
gh run watch "$ID" -R "$REPO" --interval 60 >/dev/null || true
OUT=${OUT:-$(mktemp -d)}
mkdir -p "$OUT"
gh run download "$ID" -R "$REPO" -n table -D "$OUT"
git push -q origin --delete "$BRANCH"
cat "$OUT/table.md"
