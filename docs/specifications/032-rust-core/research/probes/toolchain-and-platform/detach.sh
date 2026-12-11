#!/bin/sh
# Throwaway probe (spec 032 research, toolchain-and-platform Q4).
# A transient user service stands in for a harness's unit (the cockpit's
# cezar.service). Inside it, three children start, each `sleep 120`:
#   plain   - a plain background child
#   setsid  - `setsid -f`, a new session, same cgroup
#   scope   - `systemd-run --user --scope`, its own transient scope
# The service is then stopped. The probe prints which children are alive
# and their cgroups, then stops what is left. Needs a systemd user manager.
# Usage: detach.sh            (the parent step runs itself with "parent DIR UNIT")
set -u
if [ "${1:-}" = child ]; then echo $$ > "$2"; exec sleep 120; fi
if [ "${1:-}" = parent ]; then
  D=$2; U=$3; self=$0
  "$self" child "$D/plain" &
  setsid -f "$self" child "$D/setsid"
  systemd-run --user --scope -q --collect --unit="$U-child" "$self" child "$D/scope" &
  exec sleep 120
fi
D=$(mktemp -d "${TMPDIR:-/tmp}/sq032-detach.XXXXXX")
U=sq032-parent-$$
systemd-run --user -q --collect --unit="$U" "$(readlink -f "$0")" parent "$D" "$U"
sleep 1
show() {
  for k in plain setsid scope; do
    p=$(cat "$D/$k" 2>/dev/null || echo none)
    if [ "$p" != none ] && kill -0 "$p" 2>/dev/null; then
      echo "$1 $k alive cgroup=$(cut -d: -f3 "/proc/$p/cgroup" | sed 's|.*/app.slice/|app.slice/|')"
    else
      echo "$1 $k gone"
    fi
  done
}
show before
systemctl --user stop "$U"
sleep 1
show after-stop
for k in plain setsid scope; do p=$(cat "$D/$k" 2>/dev/null) && kill "$p" 2>/dev/null; done
systemctl --user stop "$U-child.scope" 2>/dev/null
rm -rf "$D"
