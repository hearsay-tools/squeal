#!/usr/bin/env bash
# Puts the built Linux x64 package of a commit or a release tag, or the plugin of a stable tag, into a new folder.
# Usage: package.sh <40-character commit | squeal--v...> <new folder>. Exit 9: this commit was never built.
set -euo pipefail
export GIT_NO_REPLACE_OBJECTS=1
WHAT=$1 TO=$2
mkdir "$TO"
IN=$(mktemp -d)
case $WHAT in
  squeal--v*-beta.*) gh release download "$WHAT" -p squeal-linux-x64.tar.gz -D "$IN" ;;
  squeal--v*)
    git fetch -q --depth 1 origin "refs/tags/$WHAT:refs/tags/$WHAT" || git rev-parse -q --verify "refs/tags/$WHAT" >/dev/null
    git archive "$WHAT" plugins/claude-code | tar x -C "$TO" --strip-components=2
    exit
    ;;
  *)
    [[ $WHAT =~ ^[0-9a-f]{40}$ ]] || { echo "needs a full commit or a release tag" >&2; exit 3; }
    found=""
    for run in $(gh run list --workflow rust-release.yml --commit "$WHAT" --limit 20 --json databaseId --jq '.[].databaseId'); do
      if gh run download "$run" -n squeal-linux-x64 -D "$IN" 2>/dev/null; then
        found=$run
        break
      fi
    done
    [ -n "$found" ] || { rmdir "$TO"; exit 9; }
    echo "package of run $found"
    ;;
esac
tar xzf "$(find "$IN" -name squeal-linux-x64.tar.gz)" -C "$TO"
if [[ $WHAT =~ ^[0-9a-f]{40}$ ]]; then
  test "$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))["commit"])' "$TO/bundle.json")" = "$WHAT"
fi
