#!/bin/sh
# Throwaway (029 proxmox-api-and-live). driver.mjs (026 agent37-sandboxes) from this host over one
# kept ssh connection through the jump: vitest (coverage off, on) and node:test.
#   drive-ssh.sh <user@ip> <remote home> <local tree at 62e4e3b56> <label>
G=$1; H=$2; L=$3; N=$4; D=$(cd "$(dirname "$0")" && pwd); T=${TMPDIR:?}
R=$D/../../../../026-tiered-and-cloud-execution/research/probes/agent37-sandboxes
A=$(node -e 'const [t,g]=process.argv.slice(1);console.log(JSON.stringify(["-i",t+"/sq029","-o","IdentitiesOnly=yes","-o","BatchMode=yes","-J","pve2-ops","-o","StrictHostKeyChecking=accept-new","-o","UserKnownHostsFile="+t+"/kh-"+g.split("@")[1],"-o","ControlMaster=auto","-o","ControlPath=/tmp/sq029/%C","-o","ControlPersist=900",g]))' "$T" "$G")
"$D/ssh.sh" "$G" true
echo "## $N vitest $(date -u +%T) load $(cut -d' ' -f1 /proc/loadavg)"; node "$R/driver.mjs" vitest "$L" "$H/squeal" "$A"
echo "## $N vitest-coverage $(date -u +%T)"; node "$R/driver.mjs" vitest "$L" "$H/squeal" "$A" coverage
echo "## $N nodetest $(date -u +%T)"; node "$R/driver.mjs" nodetest "$H/nt" "$A"
