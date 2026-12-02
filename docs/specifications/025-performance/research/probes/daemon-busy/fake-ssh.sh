#!/usr/bin/env bash
# Throwaway (sandbox only), from ../../../../020-quality-gate/research/probes/coverage-remote-cost/repo/fake-ssh.sh:
# the fake ssh of spec 029 D2.5 (test/runner-host/remote/providers/fake-ssh.ts) as a script, a login
# directory on the same sandbox with its own HOME and XDG_RUNTIME_DIR, and remote.json for each root given.
# No credential is used. Usage: fake-ssh.sh <root>...
set -eu
P=/home/user/p
mkdir -p $P/fake/bin $P/fake/home $P/fake/runtime $P/xdg/config/squeal
NODE=$(command -v node)
cat > $P/fake/bin/ssh <<SH
#!/bin/sh
while [ \$# -gt 0 ]; do case "\$1" in -T) shift ;; -o|-i) shift 2 ;; *) break ;; esac; done
cd "$P/fake/home" && HOME="$P/fake/home" XDG_RUNTIME_DIR="$P/fake/runtime" exec sh -c "\$2"
SH
chmod 755 $P/fake/bin/ssh
entries=""; for r in "$@"; do entries="$entries${entries:+, }\"$r\": { \"target\": \"fakebox\", \"lanes\": \"all\", \"runners\": \"all\", \"whenLost\": \"not-run\", \"node\": \"$NODE\" }"; done
echo "{ \"repositories\": { $entries } }" > $P/xdg/config/squeal/remote.json
cat $P/xdg/config/squeal/remote.json
