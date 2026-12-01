#!/usr/bin/env bash
# Throwaway: arms alternate, 3 measured repetitions each, then one profiled repetition each.
source /home/user/b/probe/env.sh
bash /home/user/b/probe/fake-ssh.sh node > /dev/null
for r in 1 2 3; do
  if [ $((r % 2)) = 1 ]; then A="off on"; else A="on off"; fi
  for a in $A; do bash /home/user/b/probe/q1.sh $a $r; echo "$(date -u +%FT%TZ) $a $r done" >> $P/all.log; done
done
for a in on off; do bash /home/user/b/probe/q1.sh $a p prof; echo "$(date -u +%FT%TZ) $a prof done" >> $P/all.log; done
echo ALL-DONE >> $P/all.log
