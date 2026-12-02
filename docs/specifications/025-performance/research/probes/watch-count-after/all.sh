#!/usr/bin/env bash
# Throwaway driver, on the sandbox only, after setup.sh and prep.sh: starts (q1.sh), every edit case
# and the rescan windows for bef then aft on Node 26.13.0, the rescan windows alone on Node 22.19.0
# (aft22 then bef22), and limit.sh with 14 worktrees on aft.
set -u
source /home/user/probe/env.sh
pkill -f 'squeal-wc[a-z0-9]*\.mjs daemon' ; sleep 3
bash /home/user/wca/q1.sh
for T in bef aft; do bash /home/user/wca/cases.sh $T; done
for T in aft22 bef22; do CASES=0 bash /home/user/wca/cases.sh $T; done
bash /home/user/wca/limit.sh aft 14
echo ALL-DONE
