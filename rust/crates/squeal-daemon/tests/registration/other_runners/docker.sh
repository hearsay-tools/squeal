#!/bin/sh
set -eu
dir=$HOME
for x in "$@"; do case "$x" in --workdir=*) dir=${x#*=};; esac; done
cd "$dir"
case $1 in
version) echo 26;;
image) id=abc; [ ! -f "$HOME/rebuilt" ] || id=def
  echo '{"Id":"sha256:'"$id"'","Architecture":"arm64","Os":"linux","Config":{"Env":["PATH=/image/bin"]}}';;
ps) # Another call can remove one meanwhile, and `run` puts one there whole.
  /bin/cat "$HOME"/live.* 2>/dev/null | case "$*" in
    *--filter=name=*) /usr/bin/cut -f1,2;;
    *--filter=id=*) /usr/bin/cut -f1;;
    *) /bin/cat;;
  esac;;
run)
  for x in "$@"; do case "$x" in
    --name=*) name=${x##*=};;
    --label=org.squeal.worktree=*) wt=${x##*=};;
    --label=org.squeal.target=*) target=${x##*=};;
    --label=org.squeal.pid=*) pid=${x##*=};;
    --label=org.squeal.config=*) stamp=${x##*=};;
    sha256:*) image=$x;;
  esac; done
  id=$(echo "$wt" | /usr/bin/cut -c1-12)
  printf '%s\t%s\trunning\t%s\t%s\t%s\t%s\t%s\n' "$id" "$name" "$wt" "$target" "$image" "$pid" "$stamp" > "$HOME/.live.$id.$$"
  /bin/mv -f "$HOME/.live.$id.$$" "$HOME/live.$id"
  echo "$id";;
rm) /bin/rm -f "$HOME/live.$4";;
exec)
  shift; while case $1 in -*) true;; *) false;; esac; do shift; done; shift
  case $1 in
    stat) /usr/bin/stat -c '%d:%i' . 2>/dev/null || /usr/bin/stat -f '%d:%i' .;;
    sh)
      if [ "${4##*/}" = exit ]; then
        case ${9-} in *squeal-graph*) what=listing;; *) what="run $*";; esac
        echo "$what" | /usr/bin/tr '\n' ' ' >> "$HOME/calls"; echo >> "$HOME/calls"
        if [ -f "$HOME/slow" ]; then /bin/sleep "$(/bin/cat "$HOME/slow")"; fi
        if [ -f "$HOME/broken" ]; then exit 3; fi
        if [ -f "$HOME/js" ]; then read -r PATH < "$HOME/js"; export PATH; fi
        shift; exec /bin/sh "$@"
      fi
      echo executable;;
    *) exit 92;;
  esac;;
*) exit 95;;
esac
