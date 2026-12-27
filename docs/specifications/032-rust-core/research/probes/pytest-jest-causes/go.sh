#!/bin/bash
# go.sh <side> <install> <runner> <name> [docker]
cd /home/user; export PATH=/home/user/node/bin:$PATH
timeout 420 node in/two.mjs $1 $2 $3 60 /home/user/results/$4.json $5 >/home/user/$4.log 2>&1; echo "exit $?" >>/home/user/$4.log
