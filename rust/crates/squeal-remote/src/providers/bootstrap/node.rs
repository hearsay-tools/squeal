use super::{check, missing_tool};
use crate::{
    provider::{MachineResult, SshTarget},
    ssh::{RunOptions, shell_quote, ssh_failure, ssh_run},
};
use squeal_worktree::WorktreeEnv;
use std::sync::atomic::AtomicBool;

pub const NODE_SCRIPT: &str = concat!(
    r##"set -eu
need() { for t in "$@"; do command -v "$t" >/dev/null 2>&1 || { printf 'squeal-missing %s\n' "$t" >&2; exit 4; }; done; }
N=$1; V=$2
if [ "$("$N" -v 2>/dev/null || true)" = "v$V" ]; then printf '%s\n' "$N"; exit 0; fi
D=$HOME/.local/node-v$V
if [ ! -x "$D/bin/node" ]; then
  need curl tar sha256sum grep mktemp uname
  A=$(uname -m); case $A in x86_64) A=x64;; aarch64) A=arm64;; esac
  if command -v xz >/dev/null 2>&1; then F=node-v$V-linux-$A.tar.xz; X=-xJf
  else need gzip; F=node-v$V-linux-$A.tar.gz; X=-xzf; fi
  W=$(mktemp -d); cd "$W"
  curl -fsSLO "https://nodejs.org/dist/v$V/$F"
  curl -fsSL "https://nodejs.org/dist/v$V/SHASUMS256.txt" | grep " $F\$" | sha256sum -c - >&2
  mkdir -p "$D"; tar "$X" "$F" -C "$D" --strip-components=1
  cd /; rm -rf "$W"
fi
if ! E=$("$D/bin/node" -v 2>&1); then
  case $E in *libatomic*) printf 'squeal-missing libatomic.so.1\n' >&2; exit 4;; esac
  printf '%s\n' "$E" >&2; exit 1
fi
mkdir -p "$HOME/.local/bin"
for b in node npm npx corepack; do
  P=$HOME/.local/bin/$b
  if [ -x "$D/bin/$b" ]; then ln -sfn "$D/bin/$b" "$P"
  elif [ -L "$P" ] && [ ! -e "$P" ]; then rm -f "$P"; fi
done
L='export PATH="$HOME/.local/bin:$PATH" # squeal-node'
for f in .bashrc .profile; do
  touch "$HOME/$f"
  grep -Eq 'squeal-(node|"##,
    legacy_path_marker!(),
    r##")' "$HOME/$f" || { printf '%s\n' "$L" | cat - "$HOME/$f" > "$HOME/$f.new"; mv "$HOME/$f.new" "$HOME/$f"; }
done
if [ -x "$D/bin/corepack" ]; then "$D/bin/corepack" enable --install-directory "$HOME/.local/bin" yarn >&2 || true; fi
printf '%s\n' "$D/bin/node""##
);

pub fn script_command(script: &str, args: &[&str]) -> String {
    ["sh", "-c", script, "sh"]
        .into_iter()
        .chain(args.iter().copied())
        .map(shell_quote)
        .collect::<Vec<_>>()
        .join(" ")
}
pub fn ensure_node(
    env: &WorktreeEnv,
    target: &SshTarget,
    node: &str,
    version: &str,
    deadline_ms: u64,
    cancelled: Option<&AtomicBool>,
) -> MachineResult<String> {
    check(cancelled)?;
    let bare = version.strip_prefix('v').unwrap_or(version);
    let cmd = script_command(NODE_SCRIPT, &[node, bare]);
    let result = ssh_run(
        env,
        target,
        &cmd,
        RunOptions {
            deadline_ms,
            cancelled,
            let_in: None,
            input: &[],
        },
    );
    check(cancelled)?;
    let what = format!("could not provide Node {version} on {}", target.destination);
    if let Some(why) = missing_tool(target, &result) {
        return Err(format!("{what}: {why}").into());
    }
    if result.code != Some(0) {
        return Err(ssh_failure(&what, &result).into());
    }
    result
        .stdout
        .trim()
        .lines()
        .next_back()
        .map(|s| s.trim().into())
        .ok_or_else(|| format!("{what}: the script printed no Node").into())
}
