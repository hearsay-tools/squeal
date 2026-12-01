#!/usr/bin/env bash
# Throwaway: on sandbox A, waits for question 1 to finish, then runs qa2.sh.
until grep -q Q1-DONE /home/user/p/q1/windows.jsonl 2>/dev/null; do sleep 15; done
bash /home/user/probe/qa2.sh
