#!/usr/bin/env bash
# Throwaway (sandbox only): seeds the stores the way this host's are: the main checkout's daemon
# runs the whole suite once, so a new worktree at the same commit finds every result stored.
. /home/user/probe/denv.sh
cd $R
start_daemon $R instr $P/out/seed-daemon.log
sleep 8; d=$(daemon_pid $R); echo "daemon $d"
mark $P/out/seed-phases.jsonl $d start
$S status --wait 600000 >/dev/null 2>&1; mark $P/out/seed-phases.jsonl $d started
$S run --all --wait > $P/out/seed-run.log 2>&1; echo "run exit $?"
quiet $d 10 7200; mark $P/out/seed-phases.jsonl $d done
$S status > $P/out/seed-status.txt 2>&1
echo SEED-DONE
