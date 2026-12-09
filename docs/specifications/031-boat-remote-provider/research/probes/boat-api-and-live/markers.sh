#!/bin/sh
# Throwaway (031 boat-api-and-live). `write` leaves a marker in each place a Squeal bootstrap
# writes or could write; `check` reports which survived a stop and resume.
P="$HOME/.squeal-remote/m $HOME/.squeal-remote/squeal/m $HOME/.local/bin/squeal-m $HOME/.local/node-v26.13.0/bin/node $HOME/.cache/squeal/m $HOME/.cache/m $HOME/repo/.git/HEAD $HOME/repo/node_modules/x/m $HOME/repo/f /tmp/squeal-m /var/tmp/squeal-m /opt/squeal-m"
case $1 in
write)
  mkdir -p "$HOME/.squeal-remote/squeal" "$HOME/.local/bin" "$HOME/.cache/squeal" "$HOME/repo/node_modules/x"
  for p in $P; do case $p in */node|*/.git/HEAD) ;; /opt/*) echo m | sudo tee "$p" >/dev/null;; *) echo m > "$p";; esac; done
  (cd "$HOME/repo" && git init -q && git add f && git -c user.email=r@example.invalid -c user.name=r commit -qm m)
  grep -q squeal-node "$HOME/.bashrc" || sed -i '1i export PATH="$HOME/.local/bin:$PATH" # squeal-node' "$HOME/.bashrc"
  setsid nohup sleep 3600 >/dev/null 2>&1 < /dev/null &
  echo "written at boot $(cut -c1-8 /proc/sys/kernel/random/boot_id)";;
check)
  echo "boot_id $(cut -c1-8 /proc/sys/kernel/random/boot_id) bogomips $(grep -m1 bogomips /proc/cpuinfo | cut -d: -f2 | tr -d ' ')"
  for p in $P; do [ -e "$p" ] && echo "kept    $p" || echo "LOST    $p"; done | sed "s#$HOME#~#"
  grep -q squeal-node "$HOME/.bashrc" && echo "kept    ~/.bashrc squeal-node line" || echo "LOST    ~/.bashrc squeal-node line"
  [ -x "$HOME/.local/node-v26.13.0/bin/node" ] && echo "node runs: $("$HOME/.local/node-v26.13.0/bin/node" -v)"
  (cd "$HOME/repo" 2>/dev/null && echo "git status: $(git status --porcelain | wc -l) changed, HEAD $(git rev-parse --short HEAD)")
  pgrep -x sleep >/dev/null && echo "sleep 3600 process: alive" || echo "sleep 3600 process: gone"
  echo "uptime: $(cut -d' ' -f1 /proc/uptime) s"
  wc -l < "$HOME/.ssh/authorized_keys" | sed 's/^/authorized_keys lines: /';;
esac
