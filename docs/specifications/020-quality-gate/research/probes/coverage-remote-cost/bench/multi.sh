#!/usr/bin/env bash
source /home/user/b/probe/env.sh
for a in on off on off; do bash /home/user/b/probe/q1multi.sh $a; mv $P/q1m/$a $P/q1m/$a-$(date +%s); echo "$(date -u +%FT%TZ) $a done" >> $P/multi.log; done
echo ALL-DONE >> $P/multi.log
