#!/bin/sh
# Throwaway (029 proxmox-api-and-live). From this host through the jump: 3 new ssh connections
# (no master), then 5 commands over a kept ControlMaster; ms each. Also the jump host alone.
G=$1; D=$(cd "$(dirname "$0")" && pwd)
n=""; for i in 1 2 3; do s=$(date +%s%N); SQ_NOCM=1 "$D/ssh.sh" "$G" true < /dev/null; n="$n $(( ($(date +%s%N) - s) / 1000000 ))"; done
j=""; for i in 1 2 3; do s=$(date +%s%N); ssh -o ControlMaster=no -o ControlPath=none pve2-ops true < /dev/null; j="$j $(( ($(date +%s%N) - s) / 1000000 ))"; done
"$D/ssh.sh" "$G" true < /dev/null
c=""; for i in 1 2 3 4 5; do s=$(date +%s%N); "$D/ssh.sh" "$G" true < /dev/null; c="$c $(( ($(date +%s%N) - s) / 1000000 ))"; done
p=$(ssh pve2-ops "ping -c 5 -q ${G#*@} | tail -1")
echo "$G new ssh via jump ms:$n; jump alone ms:$j; over master ms:$c; jump->guest ping: $p; this host load $(cut -d' ' -f1 /proc/loadavg)"
