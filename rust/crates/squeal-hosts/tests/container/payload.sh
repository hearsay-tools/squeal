#!/bin/sh
set -eu
case "$1" in tool|/app/bin/tool) ;; *) exit 99 ;; esac
echo "out:$*"
case ${2:-} in
  block) echo "$$" >active; exec /bin/sleep 20 ;;
  fail) printf '\033[31mfailed here\033[0m\nline two\n' >&2; exit 4 ;;
  lookalike) echo 'Error response from daemon: container is not running' >&2; exit 1 ;;
esac
echo diagnostic >&2
