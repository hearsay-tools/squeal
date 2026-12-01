#!/usr/bin/env bash
set -u
bash /home/user/probe/setup.sh && bash /home/user/probe/bench.sh
rc=$?
echo "$rc" > /home/user/p/done.exit
exit "$rc"
