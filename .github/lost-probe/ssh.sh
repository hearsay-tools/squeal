#!/bin/bash
# The stand-in for ssh: "machine" <target> is the folder $LOST_BED/<target>. While
# $LOST_BED/<target>.down exists, no connection opens and each open one ends with 255.
target=; cmd=
while [ $# -gt 0 ]; do case "$1" in
  -[bcDEeFIiJLlmOopQRSWw]) shift 2;; -*) shift;;
  *) target=$1; shift; cmd="$*"; break;; esac; done
target=${target##*@}; bed=$LOST_BED; home=$bed/$target; down=$home.down
log() { printf '%s %s %s %s\n' "$(date +%s.%3N)" "$target" "$1" "$(printf %s "$cmd" | tr '\n' ' ' | cut -c1-160)" >> "$bed/ssh.log"; }
if [ -e "$down" ]; then log refused; echo "ssh: connect to host $target port 22: Connection refused" >&2; exit 255; fi
log open
mkdir -p "$home/run"; chmod 700 "$home/run"; cd "$home"
exec 3<&0
env -i PATH="$LOST_PATH" HOME="$home" XDG_RUNTIME_DIR="$home/run" LANG=C.UTF-8 LOST_BED="$bed" USER=there LOST_MACHINE="$target" setsid sh -c "$cmd" <&3 3<&- &
pid=$!; exec 3<&-
( while kill -0 $pid 2>/dev/null; do
    if [ -e "$down" ]; then kill -KILL -- -$pid 2>/dev/null; exit; fi; sleep 0.05; done ) >/dev/null 2>&1 </dev/null &
wait $pid; code=$?
if [ -e "$down" ]; then log lost; echo "Connection to $target closed by remote host." >&2; exit 255; fi
log "end:$code"; exit $code
