#!/bin/sh
set -eu
if command -v node >/dev/null 2>&1 || [ "${PATH}" != "$PWD/bin" ]; then exit 90; fi
printf '%s\n' "$*" >>calls
image() {
  if [ -f missing ]; then echo 'No such image' >&2; exit 1; fi
  if [ -f rebuilt ]; then echo '{"Id":"sha256:xyz","Architecture":"arm64","Os":"linux"}'; exit; fi
  printf '%s\n' '{"Id":"sha256:abc","RepoDigests":["repo@sha256:def"],"Config":{"Env":["IMAGE=a"]},"Architecture":"amd64","Os":"linux"}'
}
case "$1" in
version)
  if [ -f timeout ]; then exec /bin/sleep 20; fi
  echo 26 ;;
image) image ;;
inspect)
  if [ ! -f live ]; then echo 'No such object: abcd' >&2; exit 1; fi
  if [ -f meet ]; then
    n=0; until [ -f met ] || [ $n = 200 ]; do n=$((n+1)); /bin/sleep 0.01; done
    [ -f met ] || echo alone >>calls
  fi
  status=$(/usr/bin/cut -f3 live) started=one
  if [ -f started ]; then read -r started <started; fi
  echo '{"Id":"abcd","State":{"Status":"'"$status"'","StartedAt":"'"$started"'"}}'
  if [ -f namesake ]; then echo '{"Id":"cafe","State":{"Status":"running","StartedAt":"one"}}'; exit; fi
  image ;;
ps)
  case "$*" in
    *'--filter=id=beef'*)
      if [ -f stale ]; then echo beef; fi
      if [ -f revoke-id ]; then /bin/rm user/squeal/containers.json; fi ;;
    *'--filter=id=left'*) /usr/bin/cut -f1 left ;;
    *'--filter=id='*) if [ -f live ] && [ ! -f unlabelled ]; then echo abcd; fi ;;
    *'--filter=name='*) if [ -f live ]; then /usr/bin/cut -f1,2 live; fi ;;
    *org.squeal.git*) if [ -f left ]; then /bin/cat left; fi ;;
    *'--filter=label=com.docker.compose.service='*) echo postgres:16 ;;
    *)
      if [ -f live ]; then /bin/cat live; fi
      if [ -f stale ]; then /bin/cat stale; fi
      if [ -f revoke-list ]; then /bin/rm user/squeal/containers.json; fi ;;
  esac ;;
run)
  for flag in "$@"; do
    case $flag in
      sha256:*) image=$flag ;;
      --name=*) name=${flag#*=} ;;
      --label=org.squeal.pid=*) pid=${flag##*=} ;;
      --label=org.squeal.config=*) stamp=${flag##*=} ;;
    esac
  done
  printf 'abcd\t%s\trunning\twork1234\tbackend.process.unit\t%s\t%s\t%s\n' "$name" "$image" "$pid" "$stamp" >live
  if [ -f failstart ]; then exit 1; fi
  echo abcd ;;
rm)
  if [ "$4" = beef ]; then
    /bin/rm stale
    if [ -f revoke-rm ]; then /bin/rm user/squeal/containers.json; fi
    exit 0
  fi
  case $4 in left*) exit ;; esac
  [ "$4" = abcd ]
  if [ -f refuse-rm ]; then echo busy >&2; exit 1; fi
  if [ -f active ] && [ -f daemon-child ]; then
    read -r child <daemon-child
    kill -KILL "$child"
  fi
  /bin/rm -f live active ;;
exec)
  [ -f live ]
  while [ "$1" != abcd ]; do shift; done
  shift
  case "$*" in
    *'tool daemon-error') echo 'Error response from daemon: container is not running' >&2; exit 1 ;;
    *'tool transport-error') exit 1 ;;
    *'tool cli-error') exit 125 ;;
    *'tool missing-exec') exit 126 ;;
    *'tool missing-command') exit 127 ;;
    *'tool lost-exit') printf '0' > "$4"; exit 1 ;;
    *'tool no-result') exit 0 ;;
  esac
  case $1 in
    stat)
      if [ -f mismatch ]; then echo '0:1'; exit; fi
      /usr/bin/stat -c '%d:%i' . 2>/dev/null || /usr/bin/stat -f '%d:%i' . ;;
    sh)
      if [ "$#" = 1 ]; then
        if [ -f no-shell ]; then exit 126; fi
        echo $$ >shell-pid
        if [ -f mute ]; then /bin/cat >/dev/null; exit; fi
        exec /bin/sh
      fi
      # Execute the real completion wrapper, substituting only the fixture payload.
      if [ "$#" -ge 5 ] && [ "${4##*/}" = exit ]; then
        script=$3 status=$4
        shift 4
        if [ "${2:-}" = vanished ]; then exec /bin/sh -c "$script" "$status" ./gone; fi
        exec /bin/sh -c "$script" "$status" /bin/sh payload.sh "$@"
      fi
      case "$*" in
        *dpkg-query*) shift; exec /bin/sh "$@" ;;
        *absent*) exit 0 ;;
        *) echo /bin/tool ;;
      esac ;;
    *) exit 99 ;;
  esac ;;
*) exit 95 ;;
esac
