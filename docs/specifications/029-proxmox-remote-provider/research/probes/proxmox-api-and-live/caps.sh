#!/bin/sh
# Throwaway (029 proxmox-api-and-live). Capabilities a remote.setup or requires.commands might
# need, in one guest (root, or a sudo user). Installs docker.io and chromium only with arg "install".
SUDO=""; [ "$(id -u)" = 0 ] || SUDO="sudo"
t() { date +%s%N; }; ms() { echo $(( ($(t) - $1) / 1000000 )); }
echo "user $(id -un) virt $(systemd-detect-virt 2>/dev/null)"
echo "userns: $(unshare --user --map-root-user id -u 2>&1 | tail -1)"
echo "fuse: $(ls -l /dev/fuse 2>&1 | cut -c1-60)"
echo "cgroup: $(stat -fc %T /sys/fs/cgroup) controllers $(cat /sys/fs/cgroup/cgroup.controllers 2>&1)"
echo "shm: $(df -h /dev/shm | tail -1 | tr -s ' ')"
echo "inotify max_user_watches $(cat /proc/sys/fs/inotify/max_user_watches) instances $(cat /proc/sys/fs/inotify/max_user_instances)"
echo "ulimit -n $(ulimit -n) -u $(ulimit -u)"
echo "kernel.unprivileged_userns_clone $(cat /proc/sys/kernel/unprivileged_userns_clone 2>&1); apparmor_restrict_unprivileged_userns $(cat /proc/sys/kernel/apparmor_restrict_unprivileged_userns 2>&1)"
[ "$1" = install ] || exit 0
s=$(t); $SUDO env DEBIAN_FRONTEND=noninteractive apt-get install -y -q docker.io > /tmp/docker-apt.log 2>&1; echo "apt docker.io rc $? $(ms $s) ms"
s=$(t); r=$($SUDO docker run --rm hello-world 2>&1 | grep -m1 "Hello from Docker" || $SUDO docker run --rm hello-world 2>&1 | tail -3); echo "docker hello-world $(ms $s) ms: $r"
s=$(t); r=$($SUDO docker run --rm alpine:3 sh -c 'cat /proc/self/status | grep CapEff; echo inner-ok' 2>&1 | tr '\n' ' '); echo "docker alpine $(ms $s) ms: $r"
# Chromium: the snap does not run in an LXC; use Playwright's headless shell (no deps check).
export PATH=$HOME/.local/bin:$PATH
s=$(t); cd /tmp && npx -y playwright@1.57.0 install --with-deps chromium-headless-shell > /tmp/pw.log 2>&1; echo "playwright chromium-headless-shell install rc $? $(ms $s) ms"
H=$(ls -d $HOME/.cache/ms-playwright/chromium_headless_shell-*/chrome-linux/headless_shell 2>/dev/null | head -1)
[ -n "$H" ] || H=$(ls -d $HOME/.cache/ms-playwright/chromium_headless_shell-*/*/headless_shell 2>/dev/null | head -1)
s=$(t); r=$("$H" --no-sandbox --dump-dom 'data:text/html,<p>sq029-ok</p>' 2>&1 | grep -o sq029-ok | head -1); echo "headless shell --no-sandbox $(ms $s) ms: ${r:-failed}"
s=$(t); r=$("$H" --dump-dom 'data:text/html,<p>sq029-ok</p>' 2>&1 | grep -o 'sq029-ok\|No usable sandbox\|sandbox' | head -1); echo "headless shell with sandbox $(ms $s) ms: ${r:-failed}"
