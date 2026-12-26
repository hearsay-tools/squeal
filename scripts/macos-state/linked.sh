#!/bin/bash
# linked.sh <package folder>: the server started through a link to its binary outside of its bundle.
t=$(cd "$(mktemp -d /tmp/lk.XXXX)" && pwd -P); mkdir -p "$t/b" "$t/v/bin" "$t/run" "$t/r"; chmod 700 "$t/run"
tar -xzf "$1"/squeal-*.tar.gz -C "$t/b"; ln -s "$t/b/bin/squeal" "$t/v/bin/squeal"
export HOME="$t" XDG_RUNTIME_DIR="$t/run"
cd "$t/r" && git init -q && echo '{"nodeTest":[{"name":"node","include":["*.test.cjs"]}]}' > squeal.config.json
for exe in "$t/b/bin/squeal" "$t/v/bin/squeal"; do
  "$exe" --serve-live "$t/r/.git" < /dev/null > "$t/out" 2>&1 & p=$!
  sleep 4; if kill -0 $p 2>/dev/null; then echo "$exe: serves"; "$exe" stop; else wait $p; echo "$exe: ended with $?"; fi
  head -c 1500 "$t/out"; tail -n 5 "$t"/r/.git/squeal*/logs/*.log 2>/dev/null
done
