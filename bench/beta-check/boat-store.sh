#!/usr/bin/env bash
# Puts the offline copies of a used store into one private boat.dev snapshot, for `boat-run.sh --snapshot`. See README.md.
#
# Usage: bench/beta-check/boat-store.sh <dir with store.sqlite, code.sqlite and lint.sqlite> <snapshot name>
#
# The copies are private data. Write the name down where you will find it, and remove the snapshot when it is
# no longer needed: boat snapshot rm <snapshot name>
set -euo pipefail
if (($# != 2)) || [[ ! $2 =~ ^[a-zA-Z0-9-]+$ ]]; then
  sed -n '4p' "$0" >&2
  exit 3
fi
cd "$1"
NAME=$2
for file in store code lint; do
  if [ ! -f "$file.sqlite" ] || [ -s "$file.sqlite-wal" ]; then
    echo "$file.sqlite is missing or in use: give offline copies" >&2
    exit 3
  fi
done
LABEL=beta-store-$(head -c 6 /dev/urandom | od -An -tx1 | tr -d ' \n')
SUMS=$(mktemp -d)
finish() {
  local rc=$? left
  trap '' TERM INT HUP
  rm -rf "${SUMS:?}"
  for _ in 1 2 3 4 5; do
    timeout 90 boat delete --label "run=$LABEL" --yes >/dev/null 2>&1 || true
    left=$(timeout 90 boat list --label "run=$LABEL" --json 2>/dev/null | python3 -c 'import json, sys; print(len(json.load(sys.stdin)["sandboxes"]))' 2>/dev/null) || left=unknown
    [ "$left" = 0 ] && exit "$rc"
    sleep 5
  done
  echo "delete the sandbox by hand: boat delete --label run=$LABEL --yes" >&2
  exit 4
}
trap finish EXIT
trap 'exit 2' TERM INT HUP

ID=$(timeout 300 boat new --type large --no-env --no-monitoring --ttl 3600 --name "$LABEL" --label "run=$LABEL" --json | tail -n 1 |
  python3 -c 'import json, sys; print(json.load(sys.stdin)["id"])')
SECONDS=0
# Low priority here, and the same digest on both sides.
nice -n 19 tar cf - --owner=0 --group=0 store.sqlite code.sqlite lint.sqlite |
  tee >(nice -n 19 sha256sum >"$SUMS/sent") | nice -n 19 zstd -q -T2 -3 -c |
  timeout 1800 boat ssh "$ID" -- 'mkdir -m 700 beta-store && cd beta-store && zstd -dqc | tee >(sha256sum >../sum) | tar xf - && sync' >/dev/null
timeout 90 boat ssh "$ID" -- 'cat sum && rm sum' >"$SUMS/got"
cmp "$SUMS/sent" "$SUMS/got"
echo "uploaded in $SECONDS s"
SECONDS=0
timeout 1800 boat snapshot "$ID" "$NAME" >/dev/null
echo "snapshot $NAME saved in $SECONDS s"
