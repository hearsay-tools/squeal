#!/bin/sh
set -eu
if command -v node >/dev/null 2>&1 || [ "${PATH}" != "$PWD/bin" ]; then exit 90; fi
printf '%s\n' "$*" >>calls
case "$1" in
version)
  if [ -f timeout ]; then exec /bin/sleep 20; fi
  echo 26 ;;
image)
  if [ -f missing ]; then echo 'No such image' >&2; exit 1; fi
  if [ -f rebuilt ]; then echo '{"Id":"sha256:xyz","Architecture":"arm64","Os":"linux"}'; exit; fi
  printf '%s\n' '{"Id":"sha256:abc","RepoDigests":["repo@sha256:def"],"Config":{"Env":["IMAGE=a"]},"Architecture":"amd64","Os":"linux"}' ;;
ps)
  case "$*" in
    *'--filter=id=beef'*)
      if [ -f stale ]; then echo beef; fi
      if [ -f revoke-id ]; then /bin/rm user/squeal/containers.json; fi ;;
    *'--filter=id='*) if [ -f live ] && [ ! -f unlabelled ]; then echo abcd; fi ;;
    *'--filter=name='*) if [ -f live ]; then /usr/bin/cut -f1,2 live; fi ;;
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
  case $1 in
    stat)
      if [ -f mismatch ]; then echo '0:1'; exit; fi
      /usr/bin/stat -c '%d:%i' . 2>/dev/null || /usr/bin/stat -f '%d:%i' . ;;
    sh)
      case "$*" in
        *dpkg-query*) printf 'dpkg\nz=2\na=1\n' ;;
        *absent*) exit 0 ;;
        *) echo /bin/tool ;;
      esac ;;
    tool|/app/bin/tool)
      echo "out:$*"
      case ${2:-} in
        block) echo "$$" >active; exec /bin/sleep 20 ;;
        fail) printf '\033[31mfailed here\033[0m\nline two\n' >&2; exit 4 ;;
      esac
      echo diagnostic >&2 ;;
    *) exit 99 ;;
  esac ;;
*) exit 95 ;;
esac
