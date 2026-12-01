#!/usr/bin/env bash
# Throwaway: (re)starts one probe script detached, killing an earlier copy by its pid file.
# Usage: run.sh <name>  (runs /home/user/probe/<name>.sh, output in /home/user/p/<name>.log)
n=$1; cd /home/user/p
[ -e $n.pid ] && kill -- -$(cat $n.pid) 2>/dev/null; sleep 1
setsid nohup bash -c "echo \$\$ > $n.pid; exec bash /home/user/probe/$n.sh" > $n.log 2>&1 < /dev/null &
sleep 1; echo "started $n: $(cat $n.pid)"
