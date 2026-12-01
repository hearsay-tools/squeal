#!/usr/bin/env bash
# Writes the fake ssh (spec 029 D2.5's fake-ssh.ts, as a script) and remote.json.
# $1: remote Node ("node" or a path); $2: optional extra JSON fields for the entry.
set -eu
P=/home/user/p
mkdir -p $P/fake/bin $P/fake/home $P/fake/runtime
NODE=$(command -v node)
cat > $P/fake/bin/ssh <<SH
#!/bin/sh
"$NODE" -e 'require("fs").appendFileSync(process.argv[1], JSON.stringify(process.argv.slice(2)) + "\\n")' "$P/fake/ssh.jsonl" "\$@"
while [ \$# -gt 0 ]; do case "\$1" in -T) shift ;; -o|-i) shift 2 ;; *) break ;; esac; done
cd "$P/fake/home" && HOME="$P/fake/home" XDG_RUNTIME_DIR="$P/fake/runtime" exec sh -c "\$2"
SH
chmod 755 $P/fake/bin/ssh
REMOTE_NODE=${1:-node}
EXTRA=${2:-}
cat > $P/xdg/config/squeal/remote.json <<J
{ "repositories": { "/home/user/repo": { "target": "fakebox", "lanes": "all", "runners": "all", "whenLost": "not-run", "node": "$REMOTE_NODE"$EXTRA } } }
J
cat $P/xdg/config/squeal/remote.json
