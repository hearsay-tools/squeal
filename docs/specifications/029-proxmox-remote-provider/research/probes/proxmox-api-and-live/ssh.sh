#!/bin/sh
# Throwaway (029 proxmox-api-and-live). ssh to a lab guest through the management LXC, with the
# temporary key and a per-guest known_hosts file, both under $TMPDIR; a kept ControlMaster.
#   ssh.sh <user@ip> [command...]       SQ_NOCM=1 disables the master
T=${TMPDIR:?}; G=$1; shift
CM="-o ControlMaster=auto -o ControlPath=/tmp/sq029/%C -o ControlPersist=900"
[ -n "$SQ_NOCM" ] && CM="-o ControlMaster=no -o ControlPath=none"
exec ssh -i "$T/sq029" -o IdentitiesOnly=yes -o BatchMode=yes -J pve2-ops \
  -o StrictHostKeyChecking=accept-new -o "UserKnownHostsFile=$T/kh-${G#*@}" \
  -o ConnectTimeout=10 $CM "$G" "$@"
