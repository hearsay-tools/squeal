#!/usr/bin/env bash
# The CI results of this repository that the `used` lane starts from. Usage: results.sh <clone> <results.json.gz> [commit]
# GitHub keeps them for the two newest commits only (refs/squeal/<commit>), so the newest is taken unless one is named.
# Checks the clone out at that commit and prints it.
set -euo pipefail
CLONE=$1 TO=$2 WANTED=${3:-}
git -C "$CLONE" fetch -q --no-tags origin "+refs/squeal/*:refs/squeal/*"
KEPT=$(git -C "$CLONE" for-each-ref --sort=-committerdate --format='%(refname:lstrip=2)' refs/squeal)
COMMIT=${WANTED:-$(head -n 1 <<<"$KEPT")}
if [ -z "$COMMIT" ] || ! grep -qx "$COMMIT" <<<"$KEPT"; then
  echo "no CI results of ${WANTED:-any commit} are kept; there are: ${KEPT//$'\n'/ }" >&2
  exit 1
fi
git -C "$CLONE" show "refs/squeal/$COMMIT:squeal-results.json.gz" >"$TO"
git -C "$CLONE" cat-file -e "$COMMIT^{commit}" 2>/dev/null || git -C "$CLONE" fetch -q origin "$COMMIT"
git -C "$CLONE" checkout -q --detach "$COMMIT"
echo "$COMMIT"
