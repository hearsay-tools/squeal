#!/usr/bin/env bash
# Throwaway driver: question 1 and 2 starts, question 3's cases per variant, the overflow per variant,
# Node's recursive fs.watch at both Node versions. Question 4 (limit.sh) runs on its own afterwards.
set -u
source /home/user/probe/env.sh
pkill -f 'squeal-wc[a-z0-9]*\.mjs daemon' ; sleep 3
bash /home/user/wc/q1.sh
for T in rel fsdir chokdir parcel fsdir22; do bash /home/user/wc/cases.sh $T; done
for T in rel fsdir chokdir parcel; do bash /home/user/wc/ovf.sh $T; done
for v in 22.19.0 26.13.0; do for m in plain ignore; do for n in 1 2 3; do
  $NVM_DIR/versions/node/v$v/bin/node /home/user/wc/recursive.mjs $R $m | tee -a $P/wc/recursive.jsonl
done; done; done
echo ALL-DONE
