#!/usr/bin/env bash
# side.sh <S|B>: one version alone on the machine, its own /tmp, cold page cache
set -euo pipefail
IN=$(cd "$(dirname "$0")" && pwd); s=$1; . "$IN/env.sh" $s
sudo mount --bind /home/user/$s/tmp /tmp; sync; echo 3 | sudo tee /proc/sys/vm/drop_caches >/dev/null
rc=0; ( cd /home/user/$s/w; clean python3 -I "$IN/measure.py" $s ) 2>&1 | tee /home/user/$s/out/measure.log || rc=$?
# Nothing of this side may run beside the next one.
left=$(sudo grep -lazE "^HOME=/home/user/$s/home" /proc/[0-9]*/environ 2>/dev/null | cut -d/ -f3 || true) # grep ends with 1 when nothing is left
left="$left $(pgrep -f "/home/user/$s/" || true)"
for p in $(echo $left | tr ' ' '\n' | sort -u); do [ -d /proc/$p ] || continue; echo "left over: $p $(tr '\0' ' ' < /proc/$p/cmdline | cut -c1-160)"; sudo kill -9 $p || echo "$p has gone"; done
sudo umount -l /tmp; df -h / | tail -n 1; exit $rc
