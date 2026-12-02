#!/usr/bin/env bash
# Throwaway (sandbox only): waits for seed.sh, stops the main checkout's daemon, then runs chain.sh "$@".
. /home/user/probe/denv.sh
until grep -q SEED-DONE $P/out/seed.out 2>/dev/null; do sleep 20; done
(cd $R && $S stop > /dev/null 2>&1)
sleep 5
exec bash $PR/chain.sh "$@"
