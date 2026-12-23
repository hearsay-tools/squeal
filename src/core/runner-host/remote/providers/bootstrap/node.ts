import { type SshTarget, shellQuote, sshFailure, sshRun } from "../../ssh.js";
import { MISSING_EXIT, missingTool, NEED } from "./tools.js";

/*
 * Spec 026 D7.3.3 (row 026-15), shared since spec 029 D2: a fresh machine
 * needs Node at the local version before the lane's first connect (the
 * environment must match, 021 D11.2), installed from nodejs.org with its
 * checksum when the configured one differs, as the research's
 * `setup-node.sh` did.
 */

declare const __SQUEAL_VERSION__: string | undefined;

/**
 * Prints the Node to use: `$1` when it is version `$2`, else the one it
 * installs under `~/.local/node-v$2` (`.tar.xz`, or `.tar.gz` where the
 * image has no `xz`, row 026-29), linked first on the login's `PATH`
 * so the lockfile install runs under it too. Node 25 and later ship no
 * corepack: when present it is linked and enables only Yarn (an earlier
 * bootstrap's dangling link is removed), and the tree host
 * installs a missing pnpm or yarn itself (row 026-22).
 *
 * Spec 029 D2.3: the `PATH` line is marked `squeal-node`; a login file
 * that has Agent37's older `squeal-agent37` line gets no second one.
 * D2.4: a missing download tool, or the `libatomic.so.1` Node 25 and later
 * load, exits `MISSING_EXIT` naming it.
 */
export let NODE_SCRIPT = `set -eu
${NEED}
N=$1; V=$2
if [ "$("$N" -v 2>/dev/null || true)" = "v$V" ]; then printf '%s\\n' "$N"; exit 0; fi
D=$HOME/.local/node-v$V
if [ ! -x "$D/bin/node" ]; then
  need curl tar sha256sum grep mktemp uname
  A=$(uname -m); case $A in x86_64) A=x64;; aarch64) A=arm64;; esac
  if command -v xz >/dev/null 2>&1; then F=node-v$V-linux-$A.tar.xz; X=-xJf
  else need gzip; F=node-v$V-linux-$A.tar.gz; X=-xzf; fi
  W=$(mktemp -d); cd "$W"
  curl -fsSLO "https://nodejs.org/dist/v$V/$F"
  curl -fsSL "https://nodejs.org/dist/v$V/SHASUMS256.txt" | grep " $F\\$" | sha256sum -c - >&2
  mkdir -p "$D"; tar "$X" "$F" -C "$D" --strip-components=1
  cd /; rm -rf "$W"
fi
if ! E=$("$D/bin/node" -v 2>&1); then
  case $E in *libatomic*) printf 'squeal-missing libatomic.so.1\\n' >&2; exit ${MISSING_EXIT};; esac
  printf '%s\\n' "$E" >&2; exit 1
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
  grep -Eq 'squeal-(node|agent37)' "$HOME/$f" || { printf '%s\\n' "$L" | cat - "$HOME/$f" > "$HOME/$f.new"; mv "$HOME/$f.new" "$HOME/$f"; }
done
if [ -x "$D/bin/corepack" ]; then "$D/bin/corepack" enable --install-directory "$HOME/.local/bin" >&2 || true; fi
printf '%s\\n' "$D/bin/node"`;

// 032-440: esbuild drops this call and helper only for the frozen 0.1.812
// bundles. A conditional inside the template would change their bytes.
// Once those builds retire, put `yarn` directly in the script as in Rust.
(typeof __SQUEAL_VERSION__ !== "string" || __SQUEAL_VERSION__ !== "0.1.812") && enableOnlyYarn();
function enableOnlyYarn(): void {
  // 032-471: Corepack on Node 22 would shadow a working pnpm with a broken shim.
  NODE_SCRIPT = NODE_SCRIPT.replace('--install-directory "$HOME/.local/bin"', "$& yarn");
}

/** A one-off script on the remote: `sh -c <script> sh <args>`. */
export function scriptCommand(script: string, args: readonly string[]): string {
  return ["sh", "-c", script, "sh", ...args].map(shellQuote).join(" ");
}

/**
 * The Node the remote runs Squeal with: `node` when it is `version`, else
 * one installed now. Throws naming the step, or the missing tool (D2.4),
 * and once `signal` aborted.
 */
export async function ensureNode(
  target: SshTarget,
  node: string,
  version: string,
  deadlineMs: number,
  signal?: AbortSignal,
): Promise<string> {
  const bare = version.replace(/^v/, "");
  const result = await sshRun(target, scriptCommand(NODE_SCRIPT, [node, bare]), {
    deadlineMs,
    ...(signal === undefined ? {} : { signal }),
  });
  signal?.throwIfAborted();
  const what = `could not provide Node ${version} on ${target.destination}`;
  const missing = missingTool(target, result);
  if (missing !== null) throw new Error(`${what}: ${missing}`);
  if (result.code !== 0) throw new Error(sshFailure(what, result));
  const path = result.stdout.trim().split("\n").at(-1)?.trim() ?? "";
  if (path === "") throw new Error(`${what}: the script printed no Node`);
  return path;
}
