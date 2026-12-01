#!/usr/bin/env bash
# Writes the fake ssh (spec 029 D2.5's fake-ssh.ts as a script) and remote.json for wt0..wt2.
# $1: the remote's Node ("node" or a path).
set -eu
source /home/user/b/probe/env.sh
mkdir -p $P/fake/bin $P/fake/home $P/fake/runtime
NODE=$(command -v node)
cat > $P/fake/bin/ssh <<SH
#!/bin/sh
"$NODE" -e 'require("fs").appendFileSync(process.argv[1], JSON.stringify(process.argv.slice(2)) + "\\n")' "$P/fake/ssh.jsonl" "\$@"
while [ \$# -gt 0 ]; do case "\$1" in -T) shift ;; -o|-i) shift 2 ;; *) break ;; esac; done
cd "$P/fake/home" && HOME="$P/fake/home" XDG_RUNTIME_DIR="$P/fake/runtime" exec sh -c "\$2"
SH
chmod 755 $P/fake/bin/ssh
N=${1:-node}
E='"target": "fakebox", "lanes": "all", "runners": "all", "whenLost": "not-run", "node": "'$N'"'
echo "{ \"repositories\": { \"$W/wt0\": { $E }, \"$W/wt1\": { $E }, \"$W/wt2\": { $E } } }" > $XDG_CONFIG_HOME/squeal/remote.json
cat $XDG_CONFIG_HOME/squeal/remote.json
