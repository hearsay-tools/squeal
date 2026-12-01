#!/usr/bin/env bash
# Throwaway: after q3rest, option B again with the link fix (the first build vouched for symlinks).
until grep -q PROF-DONE /home/user/p/qprof/windows.jsonl 2>/dev/null; do sleep 15; done
O3=/home/user/p/q3fix VARIANTS="index indexsync trust" bash /home/user/probe/q3.sh
