#!/bin/bash
# Throwaway (029 proxmox-api-and-live). One power transition, timed from this host:
#   cycle.sh <user@ip> <kind qemu|lxc> <vmid> '<ops json>'
# Runs the ops on the management LXC (px.sh), then polls ssh (new connection each try) until a
# command answers; prints the marker process state and uptime. Ops time themselves.
G=$1; K=$2; V=$3; OPS=$4; D=$(cd "$(dirname "$0")" && pwd)
s=$(date +%s%N)
"$D/px.sh" "$OPS"
a=$(date +%s%N)
n=0
until r=$(SQ_NOCM=1 timeout 8 "$D/ssh.sh" "$G" 'pgrep -f "[s]leep 4242" >/dev/null && echo marker-alive || echo marker-gone; cut -d" " -f1 /proc/uptime' 2>/dev/null); do
  n=$((n+1)); [ $n -gt 120 ] && { echo "ssh never answered"; break; }; sleep 0.5
done
e=$(date +%s%N)
echo "{\"ssh\":\"$(echo $r | tr '\n' ' ')\",\"apiMs\":$(( (a-s)/1000000 )),\"sshAfterApiMs\":$(( (e-a)/1000000 )),\"totalMs\":$(( (e-s)/1000000 )),\"sshTries\":$((n+1))}"
