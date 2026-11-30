#!/bin/bash
# Throwaway (029 proxmox-api-and-live). Runs pve.py on the lab management LXC with one JSON op list:
#   px.sh '[{"op":"mem"}]'
D=$(cd "$(dirname "$0")" && pwd)
exec ssh -o BatchMode=yes pve2-ops "cd /root/pve2-lab && python3 - $(printf %q "$1")" < "$D/pve.py"
