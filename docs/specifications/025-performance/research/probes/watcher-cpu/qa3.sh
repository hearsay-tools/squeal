#!/usr/bin/env bash
# Throwaway: sandbox A's sequence after the stop: repair, question 1's third repetition, three worktrees, option E.
bash /home/user/probe/repair.sh > /home/user/p/repair.log 2>&1 || exit 1
bash /home/user/probe/q1c.sh
bash /home/user/probe/q1b.sh
bash /home/user/probe/qnest.sh
