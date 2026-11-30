#!/bin/sh
# Throwaway (029 proxmox-api-and-live). Runs in a fresh guest, fed on ssh's stdin, after the
# probes are in /tmp and the bundle is in ~/sq.bundle:  ssh.sh <guest> sh -s < bootstrap.sh
# Installs what a minimal Ubuntu lacks (as root only), Node 26.13.0 (../../026.../boat-sandboxes/
# setup-node.sh), clones Squeal from the bundle at 62e4e3b56, pnpm install. One line per step.
t() { date +%s%N; }
ms() { echo $(( ($(t) - $1) / 1000000 )); }
miss=""; for c in curl git xz; do command -v $c >/dev/null || miss="$miss $c"; done
[ -f /etc/ssl/certs/ca-certificates.crt ] || miss="$miss ca-certificates"
# Node 26 links libatomic.so.1; neither minimal Ubuntu image has it.
ldconfig -p | grep -q libatomic.so.1 || miss="$miss libatomic1"
SUDO=""; [ "$(id -u)" = 0 ] || SUDO="sudo"
echo "missing:${miss:- none}"
if [ -n "$miss" ]; then
  s=$(t); pk=$(echo "$miss" | sed 's/xz/xz-utils/'); 
  $SUDO env DEBIAN_FRONTEND=noninteractive sh -c "apt-get update -q && apt-get install -y -q --no-install-recommends $pk" >/tmp/apt.log 2>&1
  echo "apt-get$pk rc $? $(ms $s) ms"
fi
s=$(t); sh /tmp/setup-node.sh 26.13.0 > /tmp/setup-node.log 2>&1; echo "setup-node rc $? $(ms $s) ms"
export PATH=$HOME/.local/bin:$PATH
# The Node 26 tarball ships no corepack (setup-node.sh's last step fails); install the pinned pnpm.
s=$(t); npm install -g --silent --prefix "$HOME/.local" pnpm@12.15.0 > /tmp/pnpm-get.log 2>&1; echo "pnpm 12.15.0 via npm rc $? $(ms $s) ms"
s=$(t); git clone -q --no-checkout ~/sq.bundle ~/squeal 2>/tmp/clone.log && cd ~/squeal && git checkout -q 62e4e3b56 2>>/tmp/clone.log; echo "clone rc $? $(ms $s) ms; tags $(git tag | wc -l); head $(git rev-parse --short HEAD)"
s=$(t); CI=1 COREPACK_ENABLE_DOWNLOAD_PROMPT=0 pnpm install --frozen-lockfile > /tmp/pnpm.log 2>&1; echo "pnpm install rc $? $(ms $s) ms; node_modules $(du -sh node_modules | cut -f1); .git $(du -sh .git | cut -f1)"
echo "node $(node -v); user $(id -un)"
echo BOOTSTRAP-DONE
