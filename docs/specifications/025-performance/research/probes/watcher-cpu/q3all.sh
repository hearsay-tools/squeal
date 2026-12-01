#!/usr/bin/env bash
# Throwaway: the second sandbox's sequence: setup, branches, the variants' bundles, question 3, profiles.
set -u
bash /home/user/setup.sh > /home/user/p/setup.log 2>&1
bash /home/user/probe/prep.sh > /home/user/p/prep.log 2>&1
source /home/user/probe/env.sh
node $PR/patch.mjs $CLI/squeal.mjs instr sync worker index indexsync trust
bash /home/user/probe/q3.sh
bash /home/user/probe/qprof.sh
