#!/bin/sh
# Throwaway (031 boat-api-and-live). Runs on the sandbox over plain ssh; prints what a Squeal
# bootstrap needs to know about the login and the image. No secrets are read.
echo "id: $(id)"; echo "HOME=$HOME SHELL=$SHELL PWD=$(pwd)"
sudo -n true 2>/dev/null && echo "sudo: passwordless" || echo "sudo: no"
echo "os: $(. /etc/os-release; echo "$PRETTY_NAME") kernel $(uname -r) arch $(uname -m)"
echo "cpu: $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2 | sed 's/^ //') family $(grep -m1 'cpu family' /proc/cpuinfo | cut -d: -f2 | tr -d ' ') model $(grep -m1 '^model[[:space:]]' /proc/cpuinfo | cut -d: -f2 | tr -d ' ') bogomips $(grep -m1 bogomips /proc/cpuinfo | cut -d: -f2 | tr -d ' ') nproc $(nproc)"
echo "mem: $(free -m | awk '/Mem:/{print $2" MiB total, "$7" MiB available"}')"
echo "boot_id: $(cat /proc/sys/kernel/random/boot_id | cut -c1-8)"
for t in node npm pnpm corepack git curl wget tar xz gzip sha256sum python3 docker chromium chromium-browser google-chrome rsync; do
  p=$(command -v $t 2>/dev/null) && v=$($t --version 2>/dev/null | head -1) && echo "tool $t: $p $v" || echo "tool $t: missing"
done
ls /usr/lib/x86_64-linux-gnu/libatomic.so.1 /lib/x86_64-linux-gnu/libatomic.so.1 2>/dev/null | head -1 | sed 's/^/libatomic: /' || true
ldconfig -p 2>/dev/null | grep -q libatomic.so.1 && echo "libatomic: in ldconfig" || echo "libatomic: not in ldconfig"
echo "mounts: $(findmnt -no TARGET,FSTYPE / ; findmnt -no TARGET,FSTYPE /home 2>/dev/null; findmnt -no TARGET,FSTYPE /tmp 2>/dev/null)" | tr '\n' ' '; echo
D=$(mktemp -d); mkdir "$D/ro"; touch "$D/ro/f"; chmod 0555 "$D/ro"
if rm "$D/ro/f" 2>/dev/null; then echo "chmod 0555: rm succeeded (EACCES NOT enforced)"; else echo "chmod 0555: rm refused (EACCES enforced)"; fi
chmod 0755 "$D/ro"; rm -rf "$D"
mkdir -p "$HOME/.cache/squeal-probe"; dd if=/dev/zero of="$HOME/.cache/squeal-probe/f" bs=4k count=200 oflag=dsync 2>&1 | tail -1 | sed 's/^/dsync home 200x4k: /'; rm -rf "$HOME/.cache/squeal-probe"
dd if=/dev/zero of=/tmp/squeal-probe-f bs=4k count=200 oflag=dsync 2>&1 | tail -1 | sed 's/^/dsync tmp 200x4k: /'; rm -f /tmp/squeal-probe-f
ls -la "$HOME" | awk 'NR>1{print $1, $NF}' | tr '\n' ';' | sed 's/^/home entries: /'; echo
cat "$HOME/.boatignore" 2>/dev/null | sed 's/^/boatignore: /' || echo "boatignore: none in home"
wc -l < "$HOME/.ssh/authorized_keys" 2>/dev/null | sed 's/^/authorized_keys lines: /'
