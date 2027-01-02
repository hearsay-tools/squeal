#!/bin/sh
# Installs Squeal on this machine (spec 005 D3):
#
#   curl -fsSL https://raw.githubusercontent.com/hearsay-tools/squeal/squeal--v<version>/install.sh | sh
#
# For each of claude and codex on the PATH it installs the plugin squeal@hearsay
# at user scope through that harness's own CLI, which makes every write under
# ~/.claude and ~/.codex. The Codex plugin of spec 002 D7 is fixed: its
# manifest names an adapter version, and it carries a seed runtime. For it the
# seed's CLI prepares a local runtime and installs this release's runtime
# (squeal codex-runtime ensure, then update) before this script reports
# success; a Codex plugin from before carries its own runtime. Then it copies
# the newest runtime's launcher to ~/.local/bin/squeal (SQUEAL_BIN_DIR
# overrides). SQUEAL_MARKETPLACE overrides
# the hub. With pi on the PATH it unpacks the Pi package of this release from
# the tag's source archive into ${XDG_DATA_HOME:-~/.local/share}/squeal/pi/<version>
# and runs pi install on it, which makes every write under ~/.pi (spec 009 D1);
# an update installs the new directory and pi removes the older ones, but keeps
# the files of the one before it, and of any older one a running process names
# (the daemon of a session still open), so a Pi session open across the update
# still finds its extension's files until /reload loads the new one.
# `sh -s -- --pi` updates only Pi, as squeal update runs it. With opencode on
# the PATH it unpacks the OpenCode package of this release into
# ${XDG_DATA_HOME:-~/.local/share}/squeal/opencode/<version>, points the link
# current beside it there, and runs opencode plugin file:<...>/current -g
# once, which makes every write under OpenCode's config (spec 008 D1); an
# update repoints current, and removes older directories as for Pi.
# `sh -s -- --opencode` updates only OpenCode. With the Antigravity CLI
# (SQUEAL_ANTIGRAVITY_BIN, else agy, else antigravity on the PATH) it unpacks
# the Antigravity plugin of this release into a staging directory and runs
# <cli> plugin install on it, which copies it into
# ~/.gemini/config/plugins/squeal (spec 024 D1); an update installs over it.
# `sh -s -- --antigravity` updates only Antigravity.
# SQUEAL_SOURCE overrides where the archives are. Each plugin, Pi package and
# launcher it creates is recorded in ${XDG_STATE_HOME:-~/.local/state}/squeal/installed,
# and `sh -s -- --uninstall` removes only those, so one that was there before stays.
#
# Stable releases from 0.2.0 install the native package by default.
# To test a pinned prerelease outside the marketplace:
#   sh install.sh --prerelease --version 0.2.0-beta.3 [--yes]
#   sh install.sh --rollback [--yes]
# Only native switches ask for confirmation, and only from a terminal.
# Under a pipe stdin is this script, so nothing here reads that stream. Every step
# sits inside main, and the last line calls it with a completion argument after
# the user's: a cut download defines functions, fails to parse, or calls main
# without that argument, and runs nothing (research/wave-0-checks.md 4).
set -eu

# The release this script belongs to; the Pi package comes from its tag.
SQUEAL_VERSION=0.1.812
# Squeal's Node floor, engines.node in package.json (011-86).
NODE_FLOOR=22.19
PLUGIN=squeal@hearsay
HUB=hearsay-tools/marketplace
SOURCE=https://github.com/hearsay-tools/squeal/archive/refs/tags
MARKER="squeal-launcher format"
COMPLETE=squeal-install-complete

say() { printf '%s\n' "$*"; }
fail() {
  printf 'squeal install: %s\n' "$*" >&2
  exit 1
}
# Prints the command, then runs it.
run() {
  say "\$ $*"
  "$@"
}
has() { command -v "$1" >/dev/null 2>&1; }

# The ownership record: one line per resource this script created, `claude`,
# `codex`, `pi <dir>`, `opencode <dir>`, `opencode` (the config entry opencode
# plugin wrote), `antigravity` (the plugin <cli> plugin install wrote) or
# `launcher <path>`, written right after it, so a run that
# fails halfway still owns what it made.
owns() { [ -f "$OWNED" ] && grep -qxF "$1" "$OWNED"; }
record() {
  owns "$1" && return 0
  mkdir -p "${OWNED%/*}"
  printf '%s\n' "$1" >>"$OWNED"
}
forget() {
  owns "$1" || return 0
  grep -vxF "$1" "$OWNED" >"$OWNED.new" || true
  if [ -s "$OWNED.new" ]; then
    mv "$OWNED.new" "$OWNED"
  else
    rm -f "$OWNED.new" "$OWNED"
    rmdir "${OWNED%/*}" 2>/dev/null || true
  fi
}

# Compares the version node --version prints, the one the failure names, with
# the floor.
check_node() {
  has node || fail "Squeal needs Node $NODE_FLOOR or later, and node is not on the PATH"
  node_version=$(node --version 2>&1) || true
  node -e '
const [a, b] = process.argv[1].replace(/^v/, "").split(".").map(Number);
const [x, y] = process.argv[2].split(".").map(Number);
process.exit(a > x || (a === x && b >= y) ? 0 : 1);
' "$node_version" "$NODE_FLOOR" || fail "Squeal needs Node $NODE_FLOOR or later; this is Node $node_version"
}

# "<version> <dir>" of the newest installed plugin, or nothing. $1: claude (user
# scope only), codex (any plugin in the Codex cache), adapter (a fixed Codex
# plugin: hooks/hooks.json and seed/), or any (every Claude Code entry, the
# Codex runtime a new session selects in place of a fixed plugin's adapter
# version, any other Codex plugin, the Pi and OpenCode packages under
# $PI_HOME and $OPENCODE_HOME, and the Antigravity plugin), or antigravity
# (the plugin under $ANTIGRAVITY_PLUGIN, by its plugin.json).
installed() {
  node -e '
const { existsSync, readFileSync, readdirSync } = require("node:fs");
const { join } = require("node:path");
const env = process.env;
const home = env.HOME ?? "";
const want = process.argv[1];
const versionIn = (file) => {
  try {
    return JSON.parse(readFileSync(file, "utf8")).version;
  } catch {}
};
// A runtime root whose runtime.json and plugin manifest name one version, with its CLI.
const runtime = (dir) => {
  const v = versionIn(join(dir, "runtime.json"));
  return typeof v === "string" && v === versionIn(join(dir, ".codex-plugin", "plugin.json")) &&
    existsSync(join(dir, "dist", "cli", "squeal.mjs")) ? v : undefined;
};
const isAdapter = (dir) => existsSync(join(dir, "hooks", "hooks.json")) && existsSync(join(dir, "seed"));
const compare = (a, b) => {
  const x = a.split(".").map(Number);
  const y = b.split(".").map(Number);
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    const d = (x[i] ?? 0) - (y[i] ?? 0);
    if (d !== 0) return d;
  }
  return 0;
};
const found = [];
if (want === "claude" || want === "any") {
  try {
    const config = env.CLAUDE_CONFIG_DIR ?? join(home, ".claude");
    const file = JSON.parse(readFileSync(join(config, "plugins", "installed_plugins.json"), "utf8"));
    for (const e of file.plugins?.["squeal@hearsay"] ?? []) {
      if (want === "claude" && e.scope !== "user") continue;
      if (typeof e.version === "string" && typeof e.installPath === "string" && existsSync(e.installPath))
        found.push([e.version, e.installPath]);
    }
  } catch {}
}
if (want === "antigravity" || want === "any") {
  const dir = env.ANTIGRAVITY_PLUGIN;
  const v = versionIn(join(dir, "plugin.json"));
  if (typeof v === "string" && /^\d+(\.\d+)*$/.test(v)) found.push([v, dir]);
}
if (want !== "claude" && want !== "antigravity") {
  const codex = env.CODEX_HOME ?? join(home, ".codex");
  const cache = join(codex, "plugins", "cache", "hearsay", "squeal");
  let dirs = [];
  try {
    dirs = readdirSync(cache).filter((v) => /^\d+(\.\d+)*$/.test(v));
  } catch {}
  for (const v of dirs) {
    const dir = join(cache, v);
    if (want === "codex" || (want === "adapter") === isAdapter(dir)) found.push([v, dir]);
  }
  if (want === "any") {
    // Spec 002 D9: the current runtime, or a seed newer than it; the current one on a tie.
    for (const v of dirs) {
      const seed = join(cache, v, "seed");
      if (isAdapter(join(cache, v)) && runtime(seed)) found.push([runtime(seed), seed]);
    }
    const data = join(codex, "plugins", "data", "squeal-hearsay");
    const current = versionIn(join(data, "runtime", "current.json"));
    // A plain release, so the version never names a path outside versions/.
    const plain = typeof current === "string" && /^\d+\.\d+\.\d+$/.test(current);
    if (plain && runtime(join(data, "versions", current)) === current) found.push([current, join(data, "versions", current)]);
  }
}
if (want === "any") {
  for (const packages of [env.PI_HOME, env.OPENCODE_HOME]) {
    try {
      for (const v of readdirSync(packages)) if (/^\d+(\.\d+)*$/.test(v)) found.push([v, join(packages, v)]);
    } catch {}
  }
}
const newest = found.sort((a, b) => compare(a[0], b[0])).at(-1);
if (newest) console.log(`${newest[0]} ${newest[1]}`);
' "$1"
}

# Whether Pi's user settings list the local package $1. Pi stores a local
# source relative to its agent directory and resolves it from there.
pi_has() {
  node -e '
const { readFileSync } = require("node:fs");
const { homedir } = require("node:os");
const { join, resolve } = require("node:path");
const env = process.env;
const home = env.HOME || homedir();
let dir = env.PI_CODING_AGENT_DIR || join(home, ".pi", "agent");
if (dir === "~") dir = home;
else if (dir.startsWith("~/")) dir = join(home, dir.slice(2));
let packages = [];
try {
  packages = JSON.parse(readFileSync(join(dir, "settings.json"), "utf8")).packages ?? [];
} catch {}
const want = resolve(process.argv[1]);
const listed = packages.some((p) => {
  const source = typeof p === "string" ? p : p?.source;
  return typeof source === "string" && !/^(npm|git|https?|ssh):/.test(source) && resolve(dir, source) === want;
});
process.exit(listed ? 0 : 1);
' "$1"
}

# Whether OpenCode's global config lists the plugin spec file:$1. OpenCode
# reads opencode.json, opencode.jsonc and config.json there; a JSONC file that
# JSON cannot parse is searched for the spec as JSON writes it.
opencode_has() {
  node -e '
const { readFileSync } = require("node:fs");
const { homedir } = require("node:os");
const { join } = require("node:path");
const dir = join(process.env.XDG_CONFIG_HOME || join(process.env.HOME || homedir(), ".config"), "opencode");
const want = `file:${process.argv[1]}`;
const listed = ["opencode.json", "opencode.jsonc", "config.json"].some((name) => {
  let text;
  try {
    text = readFileSync(join(dir, name), "utf8");
  } catch {
    return false;
  }
  try {
    const plugins = JSON.parse(text).plugin ?? [];
    return plugins.some((p) => (Array.isArray(p) ? p[0] : p) === want);
  } catch {
    return text.includes(JSON.stringify(want));
  }
});
process.exit(listed ? 0 : 1);
' "$1"
}

# Stable releases from 0.2.0 on install the native program.
stable_release() {
  case "$SQUEAL_VERSION" in 0.0.*|0.1.*|*-*) return 1 ;; esac
}

# The hub is private until a public release (spec 005 open question 11).
hub_failed() {
  if [ "$MARKETPLACE" = "$HUB" ]; then
    fail "adding the marketplace $HUB to $1 failed. The hub is private for now: installing Squeal needs access to github.com/$HUB. With access, check that git can clone it (an SSH key, or gh auth login), then run this again."
  fi
  fail "adding the marketplace $MARKETPLACE to $1 failed"
}

# $1: claude or codex; $2: its name; $3: its install subcommand.
install_in() {
  current=$(installed "$1")
  if [ -n "$current" ]; then
    say "$2 has $PLUGIN ${current%% *}; squeal update updates it"
    return 0
  fi
  # A marketplace added by an earlier run fails to add again; the install then shows whether it is there.
  added=yes
  run "$1" plugin marketplace add "$MARKETPLACE" || added=no
  if ! run "$1" plugin "$3" "$PLUGIN"; then
    [ "$added" = yes ] || hub_failed "$2"
    fail "installing $PLUGIN in $2 failed"
  fi
  record "$1"
}

# Spec 002 D7 and D8: the fixed Codex plugin's seed CLI prepares a local
# runtime with no network, then installs this release's runtime, so a Codex
# session runs it; a failure says which runtime Codex sessions keep, and is
# never reported as success. A Codex plugin from before the fixed one carries
# its runtime, and needs neither.
provision_codex() {
  adapter=$(installed adapter)
  [ -n "$adapter" ] || return 0
  root=${adapter#* }
  cli="$root/seed/dist/cli/squeal.mjs"
  [ -f "$cli" ] || fail "the Codex plugin at $root has no seed runtime CLI at seed/dist/cli/squeal.mjs; codex plugin remove $PLUGIN, then run this again"
  run node --disable-warning=ExperimentalWarning "$cli" codex-runtime ensure --plugin-root "$root" ||
    fail "Codex has $PLUGIN ${adapter%% *}, but preparing its seed runtime failed (above), so Codex sessions have no Squeal validation. Run this again; node \"$cli\" codex-runtime status --plugin-root \"$root\" names what is missing"
  # Row 032-440: the fixed adapter runs plain runtime versions only, so the
  # native 0.2.0-beta.104 release keeps Codex on the stable runtime 0.1.812.
  codex_version=$SQUEAL_VERSION
  [ "$SQUEAL_VERSION" != 0.2.0-beta.104 ] || codex_version=0.1.812
  run node --disable-warning=ExperimentalWarning "$cli" codex-runtime update --plugin-root "$root" --tag "squeal--v$codex_version" ||
    fail "installing Squeal runtime $codex_version for Codex failed (above). Codex sessions use the runtime prepared before it, not $codex_version. Run this again, or squeal update, once github.com is reachable"
}

# Unpacks this release's plugins/$1/ into $3, under $2, from the tag's source
# archive; $4 names the harness, $5 the manifest whose version it checks,
# package.json by default, and $6 the release, this one by default (032-447).
unpack() {
  has curl || fail "installing Squeal in $4 needs curl, and curl is not on the PATH"
  unpack_version=${6:-$SQUEAL_VERSION}
  archive="$SOURCE/squeal--v$unpack_version.tar.gz"
  run mkdir -p "$2"
  TMP_DIR=$(mktemp -d "$2/.unpack.XXXXXX")
  run curl -fsSL -o "$TMP_DIR/source.tar.gz" "$archive" || fail "downloading $archive failed"
  mkdir "$TMP_DIR/source"
  run tar -xzf "$TMP_DIR/source.tar.gz" -C "$TMP_DIR/source" --strip-components=1 ||
    fail "unpacking $archive failed"
  package="$TMP_DIR/source/plugins/$1"
  version=$(node -e 'try { console.log(require(process.argv[1]).version ?? "") } catch { console.log("") }' "$package/${5:-package.json}")
  [ "$version" = "$unpack_version" ] ||
    fail "$archive holds no $4 package of squeal $unpack_version at plugins/$1"
  run mv "$package" "$3"
  rm -rf "$TMP_DIR"
  TMP_DIR=
}

# Installs this release in Pi, then removes each older package this script installed.
install_pi() {
  dir="$PI_HOME/$SQUEAL_VERSION"
  if pi_has "$dir" && [ -f "$dir/package.json" ]; then
    say "Pi has Squeal $SQUEAL_VERSION from $dir"
  else
    if [ ! -f "$dir/package.json" ]; then
      [ ! -e "$dir" ] || run rm -rf "$dir"
      unpack pi "$PI_HOME" "$dir" Pi
      record "pi $dir"
    fi
    run pi install "$dir" || fail "pi install $dir failed"
  fi
  # The function's arguments become the recorded directories, split on newlines only.
  set -f
  IFS='
'
  set -- $(owned pi)
  unset IFS
  set +f
  keep=$(previous "$dir" "$@")
  removed=no
  for old in "$@"; do
    [ "$old" = "$dir" ] && continue
    if pi_has "$old"; then
      run pi remove "$old" || fail "pi remove $old failed"
      removed=yes
    fi
    [ "$old" = "$keep" ] && continue
    if in_use "$old"; then
      say "Kept $old: a running process uses it"
      continue
    fi
    run rm -rf "$old"
    forget "pi $old"
  done
  if [ "$removed" = yes ]; then
    # Only one previous version is kept for a session with no running daemon (spec 009 D1).
    say "Pi sessions already open keep the Squeal they loaded; /reload in each loads $SQUEAL_VERSION. Reload them before the next update: it removes the version they loaded unless its daemon is running"
  fi
}

# Installs this release in OpenCode: the directory, current pointed at it, and
# opencode plugin on current only when OpenCode's config does not list it yet,
# since a second file: entry would load Squeal twice. Then removes each older
# directory this script unpacked, as for Pi.
install_opencode() {
  dir="$OPENCODE_HOME/$SQUEAL_VERSION"
  link="$OPENCODE_HOME/current"
  if [ -e "$link" ] && [ ! -L "$link" ]; then
    fail "$link exists and is not a link; move it, then run this again"
  fi
  if [ ! -f "$dir/package.json" ]; then
    [ ! -e "$dir" ] || run rm -rf "$dir"
    unpack opencode "$OPENCODE_HOME" "$dir" OpenCode
    record "opencode $dir"
  fi
  was=$(readlink "$link" 2>/dev/null) || was=
  [ "$was" = "$SQUEAL_VERSION" ] || run ln -sfn "$SQUEAL_VERSION" "$link"
  if ! opencode_has "$link"; then
    run opencode plugin "file:$link" -g || fail "opencode plugin file:$link -g failed"
    record opencode
  elif [ "$was" = "$SQUEAL_VERSION" ]; then
    say "OpenCode has Squeal $SQUEAL_VERSION from $dir"
  fi
  # The function's arguments become the recorded directories, split on newlines only.
  set -f
  IFS='
'
  set -- $(owned opencode)
  unset IFS
  set +f
  keep=$(previous "$dir" "$@")
  for old in "$@"; do
    [ "$old" = "$dir" ] && continue
    [ "$old" = "$keep" ] && continue
    if in_use "$old"; then
      say "Kept $old: a running process uses it"
      continue
    fi
    run rm -rf "$old"
    forget "opencode $old"
  done
  if [ -n "$was" ] && [ "$was" != "$SQUEAL_VERSION" ]; then
    # OpenCode loads the plugin from current's target at its start (research/wave-0-checks.md 3).
    say "OpenCode sessions already open keep the Squeal they loaded until they restart. Restart them before the next update: it removes the version they loaded unless its daemon is running"
  fi
}

# Finds the Antigravity CLI into ANTIGRAVITY: SQUEAL_ANTIGRAVITY_BIN, then
# agy, then antigravity on the PATH. A candidate counts only when --version
# prints a bare x.y.z and help plugin lists uninstall and validate, which the
# Antigravity IDE launcher does not (research/wave-0-checks.md 1). The usage
# line follows argv[0], so it is never matched, and no plugin subcommand gets
# --help, which plugin uninstall takes as a plugin's name. Stdin is the script
# under a pipe, so no candidate reads it.
find_antigravity() {
  [ -z "$ANTIGRAVITY" ] || return 0
  for cli in ${SQUEAL_ANTIGRAVITY_BIN:+"$SQUEAL_ANTIGRAVITY_BIN"} agy antigravity; do
    has "$cli" || continue
    v=$("$cli" --version </dev/null 2>/dev/null) || continue
    expr "x$v" : 'x[0-9][0-9]*\.[0-9][0-9]*\.[0-9][0-9]*$' >/dev/null || continue
    help=$("$cli" help plugin </dev/null 2>&1) || true
    case "$help" in *uninstall*) ;; *) continue ;; esac
    case "$help" in *validate*) ;; *) continue ;; esac
    ANTIGRAVITY=$cli
    return 0
  done
  return 1
}

# Installs this release in Antigravity: <cli> plugin install copies the
# staged plugin over any earlier one in place, and Squeal's copies in its
# PLUGIN_DATA keep the daemons of open sessions running (spec 024 D1). The
# plugin is recorded only when none was there before. This script never edits
# ~/.gemini/config/config.json or import_manifest.json.
install_antigravity() {
  # Row 032-447: Squeal keeps a version copy only for a plain version, so the
  # native 0.2.0-beta.104 release installs the stable Antigravity plugin 0.1.812
  # from that release's tag, as it pins Codex (032-440).
  antigravity_version=$SQUEAL_VERSION
  [ "$SQUEAL_VERSION" != 0.2.0-beta.104 ] || antigravity_version=0.1.812
  [ -f "$ANTIGRAVITY_PLUGIN/plugin.json" ] && existed=yes || existed=no
  current=$(installed antigravity)
  if [ "${current%% *}" = "$antigravity_version" ]; then
    say "Antigravity has Squeal $antigravity_version from $ANTIGRAVITY_PLUGIN"
    return 0
  fi
  STAGE=$(mktemp -d "${TMPDIR:-/tmp}/squeal-antigravity.XXXXXX")
  unpack antigravity "$STAGE" "$STAGE/squeal" Antigravity plugin.json "$antigravity_version"
  run "$ANTIGRAVITY" plugin install "$STAGE/squeal" </dev/null ||
    fail "$ANTIGRAVITY plugin install $STAGE/squeal failed"
  rm -rf "$STAGE"
  STAGE=
  [ "$(installed antigravity)" = "$antigravity_version $ANTIGRAVITY_PLUGIN" ] ||
    fail "$ANTIGRAVITY plugin install did not leave Squeal $antigravity_version in $ANTIGRAVITY_PLUGIN"
  [ "$existed" = yes ] || record antigravity
}

# The newest recorded directory other than $1, by its version, which an update keeps.
previous() {
  node -e '
const [dir, ...dirs] = process.argv.slice(1);
const v = (d) => d.split("/").at(-1).split(".").map(Number);
const newer = (a, b) => {
  const x = v(a);
  const y = v(b);
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    const d = (x[i] ?? 0) - (y[i] ?? 0);
    if (d !== 0) return d > 0;
  }
  return false;
};
const keep = dirs.filter((d) => d !== dir).reduce((a, b) => (a === undefined || newer(b, a) ? b : a), undefined);
if (keep) console.log(keep);
' "$@"
}

# Whether a running process names a file under $1, as a daemon spawned from it
# does. Matched in this shell, since a grep would name $1 itself.
in_use() {
  procs=$(ps -A -o args= 2>/dev/null) || return 1
  case "$procs" in
  *"$1/"*) return 0 ;;
  esac
  return 1
}

# Every package directory of $1 (pi or opencode) the record holds, one per line.
owned() {
  [ ! -f "$OWNED" ] || sed -n "s/^$1 //p" "$OWNED"
}

is_launcher() { [ -f "$1" ] && grep -q "^# $MARKER " "$1"; }

copy_launcher() {
  newest=$(installed any)
  [ -n "$newest" ] || fail "no installed $PLUGIN found after installing it"
  from="${newest#* }/bin/squeal-launcher"
  [ -f "$from" ] || fail "the installed plugin at ${newest#* } has no bin/squeal-launcher"
  to="$BIN_DIR/squeal"
  if [ -e "$to" ] && ! is_launcher "$to"; then
    fail "$to exists and is not Squeal's launcher; move it, or set SQUEAL_BIN_DIR to another directory"
  fi
  if [ -f "$to" ] && cmp -s "$from" "$to"; then
    say "$to is the launcher of $PLUGIN ${newest%% *}"
  else
    # A launcher that was already there is updated, and stays the user's.
    [ -e "$to" ] && existed=yes || existed=no
    run mkdir -p "$BIN_DIR"
    run cp "$from" "$to"
    run chmod 755 "$to"
    [ "$existed" = yes ] || record "launcher $to"
  fi
  case ":$PATH:" in
  *":$BIN_DIR:"*) ;;
  *) say "$BIN_DIR is not on your PATH. Add it in your shell's profile: export PATH=\"$BIN_DIR:\$PATH\"" ;;
  esac
}

install() {
  check_node
  has claude || has codex || has pi || has opencode || find_antigravity ||
    fail "none of claude, codex, pi, opencode and agy is on the PATH: install Claude Code, Codex, Pi, OpenCode or Antigravity first"
  if has claude; then install_in claude "Claude Code" install; fi
  if has codex; then
    install_in codex Codex add
    provision_codex
  fi
  if has pi; then install_pi; fi
  if has opencode; then install_opencode; fi
  if find_antigravity; then install_antigravity; fi
  copy_launcher
  say "Next, in each repository: squeal setup"
}

# squeal update's Pi step: this release in Pi and nothing else; squeal update copies the launcher.
install_pi_only() {
  check_node
  has pi || fail "pi is not on the PATH"
  install_pi
}

# squeal update's OpenCode step, as the Pi one.
install_opencode_only() {
  check_node
  has opencode || fail "opencode is not on the PATH"
  install_opencode
}

# squeal update's Antigravity step, as the Pi one.
install_antigravity_only() {
  check_node
  find_antigravity ||
    fail "no Antigravity CLI is on the PATH: neither agy nor antigravity is one; set SQUEAL_ANTIGRAVITY_BIN to the CLI's path"
  install_antigravity
}

# $1: claude or codex; $2: its name; $3: its remove subcommand.
uninstall_in() {
  has "$1" || {
    owns "$1" && say "$1 is not on the PATH, so $PLUGIN stays in $2 and in $OWNED"
    return 0
  }
  [ -n "$(installed "$1")" ] || {
    forget "$1"
    return 0
  }
  if owns "$1"; then
    run "$1" plugin "$3" "$PLUGIN"
    forget "$1"
  else
    say "$2 had $PLUGIN before install.sh ran, so it stays; $1 plugin $3 $PLUGIN removes it"
    # The plugin brings the program with it (032-1170).
    if stable_release; then say "Until you remove that plugin, the next $2 session installs Squeal again"; fi
  fi
}

uninstall_pi() {
  # The function's arguments become the recorded directories, split on newlines only.
  set -f
  IFS='
'
  set -- $(owned pi)
  unset IFS
  set +f
  for dir in "$@"; do
    if ! has pi; then
      say "pi is not on the PATH, so Squeal stays in Pi from $dir, and in $OWNED"
      continue
    fi
    if pi_has "$dir"; then run pi remove "$dir" || fail "pi remove $dir failed"; fi
    run rm -rf "$dir"
    forget "pi $dir"
  done
  dir="$PI_HOME/$SQUEAL_VERSION"
  if has pi && ! owns "pi $dir" && pi_has "$dir"; then
    say "Pi had Squeal from $dir before install.sh ran, so it stays; pi remove $dir removes it"
  fi
  rmdir "$PI_HOME" "${PI_HOME%/*}" 2>/dev/null || true
}

# Removes the OpenCode directories this script unpacked, and current once it
# names none. OpenCode has no command that removes a plugin and this script
# never edits OpenCode's config, so the entry opencode plugin wrote stays, and
# is named; OpenCode starts normally with it (research/wave-0-checks.md 3).
uninstall_opencode() {
  link="$OPENCODE_HOME/current"
  # The function's arguments become the recorded directories, split on newlines only.
  set -f
  IFS='
'
  set -- $(owned opencode)
  unset IFS
  set +f
  for dir in "$@"; do
    run rm -rf "$dir"
    forget "opencode $dir"
  done
  if [ -L "$link" ] && [ ! -e "$link" ]; then run rm "$link"; fi
  dir="$OPENCODE_HOME/$SQUEAL_VERSION"
  if [ -e "$dir" ]; then
    say "OpenCode had Squeal from $dir before install.sh ran, so it stays"
  fi
  if owns opencode; then
    if opencode_has "$link"; then
      config=${XDG_CONFIG_HOME:-$HOME/.config}/opencode
      say "OpenCode's global config in $config still lists file:$link. OpenCode has no command that removes a plugin and install.sh does not edit its config, so delete that entry yourself; until then OpenCode starts as before, without Squeal"
    fi
    forget opencode
  fi
  rmdir "$OPENCODE_HOME" "${OPENCODE_HOME%/*}" 2>/dev/null || true
}

# Removes the Antigravity plugin this script installed, then Squeal's
# PLUGIN_DATA, which plugin uninstall keeps, once no plugin remains and no
# running process uses it. plugin uninstall exits 0 with nothing installed,
# so presence is its plugin.json (research/wave-0-checks.md 1 and 2).
uninstall_antigravity() {
  if [ ! -f "$ANTIGRAVITY_PLUGIN/plugin.json" ]; then
    forget antigravity
  elif ! owns antigravity; then
    say "Antigravity had Squeal before install.sh ran, so it stays; agy plugin uninstall squeal removes it"
  elif find_antigravity; then
    run "$ANTIGRAVITY" plugin uninstall squeal </dev/null || fail "$ANTIGRAVITY plugin uninstall squeal failed"
    [ ! -f "$ANTIGRAVITY_PLUGIN/plugin.json" ] ||
      fail "$ANTIGRAVITY plugin uninstall squeal left Squeal in $ANTIGRAVITY_PLUGIN"
    forget antigravity
  else
    say "no Antigravity CLI is on the PATH, so Squeal stays in Antigravity and in $OWNED; set SQUEAL_ANTIGRAVITY_BIN to the CLI's path to remove it"
  fi
  if [ -d "$ANTIGRAVITY_DATA" ] && [ ! -f "$ANTIGRAVITY_PLUGIN/plugin.json" ]; then
    if in_use "$ANTIGRAVITY_DATA"; then
      say "Kept $ANTIGRAVITY_DATA: a running process uses it; once it ends, rm -rf $ANTIGRAVITY_DATA removes it"
    else
      run rm -rf "$ANTIGRAVITY_DATA"
    fi
  fi
}

uninstall() {
  to="$BIN_DIR/squeal"
  if ! is_launcher "$to"; then
    [ ! -e "$to" ] || say "$to is not Squeal's launcher; left as it is"
    forget "launcher $to"
  elif owns "launcher $to"; then
    run rm "$to"
    forget "launcher $to"
  else
    say "$to was there before install.sh ran, so it stays; rm $to removes it"
  fi
  # Read before uninstall_in forgets the records: the marketplace line names
  # only the harnesses this machine has or had Squeal in.
  marketplace_in=
  if has claude || owns claude || [ -n "$(installed claude)" ]; then marketplace_in=claude; fi
  if has codex || owns codex || [ -n "$(installed codex)" ]; then marketplace_in="$marketplace_in codex"; fi
  uninstall_in claude "Claude Code" uninstall
  uninstall_in codex Codex remove
  # Spec 002 D9: a Codex session still open keeps the runtime it started with.
  codex_data=${CODEX_HOME-$HOME/.codex}/plugins/data/squeal-hearsay
  if [ -d "$codex_data/runtime" ] && [ -z "$(installed codex)" ]; then
    say "Squeal's Codex runtimes stay in $codex_data, since a Codex session still open may run one; once none is open, rm -rf $codex_data removes them"
  fi
  uninstall_pi
  uninstall_opencode
  uninstall_antigravity
  case $marketplace_in in
  "claude codex") say "The hearsay marketplace stays added; claude plugin marketplace remove hearsay and codex plugin marketplace remove hearsay remove it." ;;
  claude) say "The hearsay marketplace stays added; claude plugin marketplace remove hearsay removes it." ;;
  " codex") say "The hearsay marketplace stays added; codex plugin marketplace remove hearsay removes it." ;;
  esac
}

# Stable 0.2 installs the native release. This bootstrap uses Node for JSON,
# bounded tar validation and SQLite. A hook starts it outside the hook.
native() {
  check_node
  export BIN_DIR OWNED SQUEAL_VERSION
  # fd 3 can be a terminal for sh install.sh, never consume a piped script.
  node --disable-warning=ExperimentalWarning - "$@" 3<&0 <<'NATIVE'
const fs = require('node:fs');
// Only this signal, raised before the first stop, can restart the switch.
const changed = Error('daemon list changed; retry');
async function attempt(release,until,cache) {
const {join, dirname, resolve, isAbsolute} = require('node:path');
const {execFileSync} = require('node:child_process');
const {createHash,randomBytes} = require('node:crypto');
const {DatabaseSync} = require('node:sqlite');
const {gunzipSync} = require('node:zlib');
const {parseArgs, isDeepStrictEqual: same} = require('node:util');
const env = process.env;
const {HOME, OWNED, BIN_DIR, PI_HOME, OPENCODE_HOME, ANTIGRAVITY_PLUGIN, ANTIGRAVITY_DATA} = env;
const home = env.SQUEAL_NATIVE_HOME || join(dirname(PI_HOME), 'native');
const launcher = join(BIN_DIR, 'squeal');
const current = join(home, 'current');
const history = join(home, 'previous.json');
const pending = join(home, 'pending.json');
const stableRelease = /^\d+\.\d+\.\d+$/.test(env.SQUEAL_VERSION) && !/^0\.[01]\./.test(env.SQUEAL_VERSION);
const validVersion = /^\d+\.\d+\.\d+(?:-[0-9A-Za-z]+(?:[.-][0-9A-Za-z]+)*)?$/;
const exe = join(current, 'bin/squeal');
const stat = p => fs.lstatSync(p, {throwIfNoEntry:false});
const text = p => fs.readFileSync(p, 'utf8');
const hash = data => createHash('sha256').update(data).digest('hex');
const json = data => JSON.stringify(data, null, 2) + '\n';
const check = (ok, message) => { if (!ok) throw Error(message); };
const command = (cmd, ...args) => execFileSync(cmd, args, {encoding:'utf8', maxBuffer:32<<20}).trimEnd();
const quote = s => "'" + s.replaceAll("'", "'\\''") + "'";
const available = name => env.PATH.split(':').some(dir => {
  try { fs.accessSync(isAbsolute(name) ? name : join(dir,name), fs.constants.X_OK); return true; }
  catch { return false; }
});
const targets = {
  'linux-x64':'x86_64-unknown-linux-musl', 'linux-arm64':'aarch64-unknown-linux-musl',
  'darwin-x64':'x86_64-apple-darwin', 'darwin-arm64':'aarch64-apple-darwin'
};
function platformKey() {
  const machine = command('uname','-m');
  const arch = {x86_64:'x64',amd64:'x64',aarch64:'arm64',arm64:'arm64'}[machine];
  return command('uname','-s').toLowerCase() + '-' + (arch || machine);
}

// Keep this bootstrap copy identical to squeal-cli/src/update/inventory.txt.
const EXPECTED_FILES = `LICENSE
THIRD_PARTY_NOTICES
bin/squeal
bundle.json
dist/ci/attribution.cjs
dist/ci/children.cjs
dist/ci/clock.cjs
dist/ci/coverage-drops.cjs
dist/ci/coverage-stamps.cjs
dist/ci/coverage-v8.cjs
dist/ci/coverage.cjs
dist/ci/descriptors.cjs
dist/ci/evidence-hooks.cjs
dist/ci/evidence.cjs
dist/ci/hidden.cjs
dist/ci/inspector.cjs
dist/ci/map-client.cjs
dist/ci/node-test-ci.cjs
dist/ci/node-test-reporter.mjs
dist/ci/own-fs.cjs
dist/ci/own-map.cjs
dist/ci/select-filter.cjs
dist/ci/shared.cjs
dist/ci/source-text.cjs
dist/ci/vitest-ci.cjs
dist/cli/coverage-map.mjs
dist/cli/lint-worker.mjs
dist/cli/runner-host.mjs
dist/coverage/provider.mjs
dist/jest/observe-runtime.cjs
dist/jest/squeal-reporter.cjs
dist/jest/warm-worker.cjs
dist/node-test/recorder.cjs
dist/node-test/reporter.mjs
dist/observe/fs.cjs
dist/observe/preloads.cjs
dist/observe/recorder.cjs
dist/observe/spawn.cjs
shims/client/index.mjs
shims/client/protocol.mjs
shims/client/socket.mjs
shims/opencode/index.mjs
shims/opencode/session.mjs
shims/opencode/turns.mjs
shims/pi/delivery.mjs
shims/pi/host.mjs
shims/pi/index.mjs
`.trimEnd().split('\n');

// Schema 1 uses only regular files in the packager's short-name ustar
// subset. Inspect every header before allowing tar to write anything.
function inventory(bytes) {
  const tar = gunzipSync(bytes, {maxOutputLength:256<<20});
  const files = [];
  let at = 0;
  while (tar[at]) {
    const h = tar.subarray(at, at+512);
    const path = h.toString('latin1',0,h.indexOf(0));
    const mode = path === 'bin/squeal' ? 0o755 : 0o644;
    const size = parseInt(h.toString('latin1',124,135),8);
    const sum = h.reduce((n,b,i) => n + (i >= 148 && i < 156 ? 32 : b), 0);
    check(path.length < 100 && /^[a-zA-Z0-9_-][a-zA-Z0-9_.-]*(\/[a-zA-Z0-9_-][a-zA-Z0-9_.-]*)*$/.test(path) &&
      (!files.length || files.at(-1).path < path) && h.subarray(path.length,100).every(b=>!b) &&
      h.toString('latin1',108,124) === '0000000\0'.repeat(2) && h.toString('latin1',136,148) === '00000000000\0' &&
      h[156] === 48 && h.subarray(157,257).every(b=>!b) &&
      h.toString('latin1',257,265) === 'ustar\0'+'00' && h.subarray(265).every(b=>!b) &&
      h.toString('latin1',100,108) === mode.toString(8).padStart(7,'0')+'\0' &&
      size > 0 && h.toString('latin1',124,136) === size.toString(8).padStart(11,'0')+'\0' &&
      h.toString('latin1',148,156) === sum.toString(8).padStart(6,'0')+'\0 ', 'unsafe tar entry: '+path);
    at += 512;
    files.push({path, mode, size});
    at += Math.ceil(size/512)*512;
  }
  check(at+1024 === tar.length && tar.subarray(at).every(b=>!b), 'unexpected tar content');
  check(same(files.map(f=>f.path), EXPECTED_FILES), 'unexpected bundle inventory');
  return files;
}
function verify(dir, files, identity, desc) {
  const listed = [];
  for (const {path,mode,size} of files) {
    const file = join(dir,path);
    const info = stat(file);
    check(info?.isFile() && info.nlink === 1 && info.size === size && (info.mode & 0o7777) === mode,
      'bad bundle file: '+path);
    if (path !== 'bundle.json') listed.push({path,mode,size,sha256:hash(fs.readFileSync(file))});
  }
  const binary = listed.find(f=>f.path==='bin/squeal');
  check(binary && binary.size === desc.binarySize && binary.sha256 === desc.binarySha256, 'binary mismatch');
  check(same(JSON.parse(text(join(dir,'bundle.json'))), {...identity,files:listed}), 'bundle.json metadata or file mismatch');
  return listed;
}
function download(tmp,version,source) {
  const platform = env.SQUEAL_TARGET_PLATFORM || platformKey();
  check(Object.hasOwn(targets,platform), 'unsupported platform: '+platform);
  const tag = 'squeal--v'+version;
  const base = source || env.SQUEAL_RELEASE_SOURCE || env.SQUEAL_RELEASE_BASE_URL ||
    'https://github.com/hearsay-tools/squeal/releases/download/'+tag;
  const stem = 'squeal-'+platform;
  const fetch = suffix => {
    const file = join(tmp,stem+suffix);
    const url = base.replace(/\/$/,'')+'/'+stem+suffix;
    if (/^https?:\/\//.test(url)) command('curl','-q','-fsSL','--max-time','120','--proto',/^http:\/\/(127\.0\.0\.1|localhost)(:\d+)?\//.test(url)?'=http':'=https','--proto-redir','=https','-o',file,'--',url);
    else fs.copyFileSync(url.startsWith('file://') ? new URL(url) : url,file);
    return file;
  };
  const descriptor = fetch('.sha256.json');
  check(stat(descriptor).size <= 65536, 'oversize descriptor');
  const d = JSON.parse(text(descriptor));
  const identity = {schemaVersion:1,version,platform,target:targets[platform],commit:d.commit};
  check(typeof d.commit==='string' && /^[0-9a-f]{40}$/.test(d.commit) && same(d, {...identity,tag,asset:stem+'.tar.gz',
    sha256:d.sha256,size:d.size,binarySha256:d.binarySha256,binarySize:d.binarySize}), 'invalid release descriptor');
  const archive = fetch('.tar.gz');
  check(d.size <= (256<<20) && stat(archive).size === d.size, 'archive size mismatch');
  const digest = available('sha256sum') ? command('sha256sum',archive) : command('shasum','-a','256',archive);
  check(digest.split(/\s/)[0] === d.sha256, 'archive sha256 mismatch');
  const files = inventory(fs.readFileSync(archive));
  const dir = join(tmp,'bundle');
  fs.mkdirSync(dir);
  // Even a restrictive user umask must not change the recorded modes.
  execFileSync('tar',['-xzpf',archive,'-C',dir],{env:{PATH:env.PATH}});
  verify(dir, files, identity, d);
  // Only execute a fully verified bundle. Its runner host requires an exact match.
  const actual = execFileSync(join(dir,'bin/squeal'),['--version'],{
    env:{PATH:'/usr/bin:/bin'},encoding:'utf8',timeout:5000
  }).trim();
  check(actual===version,'binary version mismatch: expected '+version+', got '+actual);
  return {dir,files,identity,desc:d};
}

// Match scratch/git.rs and Namespace::Live, including the runtime directory.
function validLiveDir(dir) {
  if (typeof dir !== 'string' || !isAbsolute(dir)) return false;
  try {
    const s = stat(dir);
    return s?.isDirectory() && s.uid===process.getuid() && !(s.mode & 0o002) &&
      fs.realpathSync.native(dir)===dir;
  } catch (e) {
    if (['ENOENT','ENOTDIR','ELOOP','EACCES'].includes(e.code)) return false;
    throw e;
  }
}
function gitLine(path) {
  const file = stat(path);
  if (!file?.isFile() || file.uid!==process.getuid() || file.nlink!==1 ||
      (file.mode & 0o002) || file.size>8192) return;
  const fd = fs.openSync(path,fs.constants.O_RDONLY | fs.constants.O_NOFOLLOW | fs.constants.O_NONBLOCK);
  try {
    const bytes = Buffer.alloc(file.size+1);
    if (fs.readSync(fd,bytes)!==file.size) return;
    const value = bytes.subarray(0,file.size);
    if (!require('node:buffer').isUtf8(value)) return;
    const line = value.toString().replace(/\n$/,'');
    if (line && !/[\n\r\0]/.test(line)) return line;
  } finally { fs.closeSync(fd); }
}

// A stale gitdir can point into an unrelated repository. Require both
// directions of the link before using a path for either kind of daemon.
function cloneWorktrees(common) {
  const main = dirname(common);
  const linked = join(common,'worktrees');
  const roots = new Set();
  function candidate(add) {
    try { add(); }
    catch (e) {
      // A removed or broken worktree is not a candidate. If registered,
      // its absence from this set will fail verification below.
      if (!['ENOENT','ENOTDIR','ELOOP'].includes(e.code)) throw e;
    }
  }
  candidate(()=>{
    if (!validLiveDir(main) || common!==join(main,'.git') || !validLiveDir(common) ||
        stat(join(common,'commondir')) || !validLiveDir(join(common,'objects')) ||
        !validLiveDir(join(common,'refs'))) return;
    const head = gitLine(join(common,'HEAD'));
    if (head && (/^ref: refs\//.test(head) || /^(?:[\da-f]{40}|[\da-f]{64})$/i.test(head))) roots.add(main);
  });
  if (roots.size && validLiveDir(linked)) {
    let entries = [];
    candidate(()=>{ entries = fs.readdirSync(linked); });
    for (const id of entries) candidate(()=>{
      const entry = join(linked,id);
      if (!validLiveDir(entry) || gitLine(join(entry,'commondir'))!=='../..') return;
      const dot = gitLine(join(entry,'gitdir'));
      if (!dot?.endsWith('/.git') || !isAbsolute(dot)) return;
      const root = dirname(dot);
      // Both paths are canonical, so exact equality also rejects aliases.
      if (validLiveDir(root) && dot===join(root,'.git') && gitLine(dot)==='gitdir: '+entry &&
          gitLine(join(entry,'HEAD'))) roots.add(root);
    });
  }
  return [...roots];
}

// Every root Git still names for this clone, verified or not. A row for one
// of these must pass cloneWorktrees, or else be an absent checkout that
// unpruned proves from Git's entry (032-449); only an ID Git no longer lists
// at all may be named by its store row instead (032-427).
function gitKnown(common) {
  const known = [dirname(common)];
  let entries = [];
  try { entries = fs.readdirSync(join(common,'worktrees')); }
  catch (e) { if (!['ENOENT','ENOTDIR'].includes(e.code)) throw e; }
  for (const id of entries) {
    try {
      const dot = fs.readFileSync(join(common,'worktrees',id,'gitdir'),'utf8').trimEnd();
      known.push(dirname(dot));
    } catch (e) { if (!['ENOENT','ENOTDIR','EISDIR','ELOOP'].includes(e.code)) throw e; }
  }
  return new Set(known.map(path=>hash(path).slice(0,16)));
}

// 032-449: the root of a registration whose checkout was deleted while Git
// still lists it (not yet pruned). Exactly one entry may name this ID, it
// must pass the entry checks of cloneWorktrees with a canonical path, and
// nothing may be at that path: a path that exists, even a dangling link, is
// a broken link, a reused path or a foreign clone. A label only, like
// formerRoot: it proves no claimed root and retirement stays the whole clone.
// Every refusal carries its own retry advice and no error code, so discover
// cannot take a metadata race for a vanished process.
function unpruned(common,id) {
  const main = dirname(common);
  const linked = join(common,'worktrees');
  const refuse = (why,advice) => { throw Object.assign(Error(why),{advice}); };
  const invalid = () => refuse('its Git entry is invalid',
    `retry once \`git worktree list\` in ${main} shows that worktree as expected`);
  const entries = [];
  try {
    if (!validLiveDir(linked)) invalid();
    for (const name of fs.readdirSync(linked)) {
      const entry = join(linked,name);
      try {
        const dot = fs.readFileSync(join(entry,'gitdir'),'utf8').trimEnd();
        if (hash(dirname(dot)).slice(0,16)===id) entries.push(entry);
      } catch (e) { if (!['ENOENT','ENOTDIR','EISDIR','ELOOP'].includes(e.code)) throw e; }
    }
    if (entries.length>1) refuse('Git lists it '+entries.length+' times',
      `retry once \`git worktree list\` in ${main} shows it once`);
    if (!entries.length) invalid();
    const [entry] = entries;
    const dot = validLiveDir(entry) && gitLine(join(entry,'commondir'))==='../..' &&
      gitLine(join(entry,'HEAD')) && gitLine(join(entry,'gitdir'));
    const root = dot && dirname(dot);
    if (!root || !isAbsolute(dot) || dot!==join(root,'.git') || root.length<2 ||
        /[\x00-\x1f\x7f]/.test(dot) || hash(root).slice(0,16)!==id) invalid();
    // Only ENOENT is absence. The nearest existing ancestor must be its own
    // canonical path, so no link elsewhere decides what is missing.
    const free = `retry once ${root} is free or holds that checkout again`;
    let present;
    try { present = stat(root); }
    catch (e) { refuse(root+' cannot be checked ('+e.code+')',free); }
    if (present) refuse(root+' exists and is not its checkout',free);
    let up = dirname(root);
    while (!stat(up)) up = dirname(up);
    if (fs.realpathSync.native(up)!==up) invalid();
    return root;
  } catch (e) {
    if (e.advice) throw e;
    refuse('its Git entry cannot be checked ('+(e.code || e.message)+')',
      `retry once \`git worktree list\` in ${main} shows that worktree as expected`);
  }
}

// 032-427: the former root of a registration Git no longer lists, from its
// clone's store row, proven by the worktree ID (a hash of that exact path).
// A label only: it grants no access, and retirement stays the whole clone.
// The immutable lookup opens only the database and takes no lock. On a
// miss beside a live WAL, query again with the existing -wal and -shm.
// If the last writer closes between the check and open, SQLite may recreate
// them. We can only detect the changed identity and refuse. Never open a
// WAL without -shm. Only a proven path can accompany a refusal.
function formerRoot(common,id) {
  const dir = join(common,'squeal');
  const d = stat(dir);
  check(d,'no store');
  check(d.isDirectory() && d.uid===process.getuid(),'unsafe store directory');
  const store = join(dir,'store.sqlite');
  const files = () => ['','-wal','-shm','-journal'].map(suffix=>{
    const s = fs.lstatSync(store+suffix,{throwIfNoEntry:false,bigint:true});
    if (!s) return null;
    check(s.isFile() && s.nlink===1n && Number(s.uid)===process.getuid(),'unsafe store file '+store+suffix);
    return {dev:s.dev,ino:s.ino,size:s.size,mtime:s.mtimeNs,ctime:s.ctimeNs};
  });
  // The writer may append or checkpoint meanwhile; only a replaced or
  // vanished file can be one SQLite recreated.
  const identity = list => list.slice(0,3).map(f=>f && [f.dev,f.ino]);
  const before = files();
  check(before[0],'no store');
  check(!before[3]?.size,'store has a rollback journal');
  const lookup = immutable => {
    let target = store;
    if (immutable) {
      const url = require('node:url').pathToFileURL(store);
      url.search = '?immutable=1';
      target = url;
    }
    const db = new DatabaseSync(target,{readOnly:true});
    try {
      const version = db.prepare('PRAGMA user_version').get().user_version;
      if (immutable && version!==1) return;
      check(version===1,'store schema '+version);
      return db.prepare('SELECT root FROM worktrees WHERE id = ?').get(id)?.root;
    } finally { db.close(); }
  };
  const proven = root => {
    check(root !== undefined,'no store record');
    check(typeof root==='string' && isAbsolute(root) && root.length>1 && !root.endsWith('/') &&
      require('node:path').normalize(root)===root && !/[\x00-\x1f\x7f]/.test(root) &&
      hash(root).slice(0,16)===id,'store record does not match the worktree');
    return root;
  };
  const live = before[1]?.size > 0n && before[2];
  // A fresh store can hold even its schema only in the WAL: an immutable
  // miss or failure there is no answer, so query beside the live WAL.
  let root;
  try { root = lookup(true); }
  catch (e) { if (!live) throw e; }
  // A row found during a checkpoint is still proven by its hash.
  if (root !== undefined) return proven(root);
  if (live) {
    root = proven(lookup(false));
    if (!same(identity(files()),identity(before)))
      throw Object.assign(Error('store files changed during the lookup'),{former:root});
    return root;
  }
  check(!(before[1]?.size > 0n),'store WAL has no shared memory file');
  // A miss proves nothing unless the file stayed put.
  check(same(files()[0],before[0]),'store changed during the lookup');
  return proven(undefined);
}

// Name a path to stop only when a refused lookup proved it and nothing has
// taken that path since: a reused path may now be another clone's.
function recovery(main,former) {
  let absent = false;
  try { absent = !!former && !stat(former); } catch {}
  if (absent) return `run \`squeal stop ${quote(former)}\` inside ${main}, then retry`;
  return 'cannot verify its path, so nothing was stopped; retry';
}

// socket/transport.rs: one bounded, length-prefixed JSON frame per turn.
async function readFrame(chunks,limit,unverified) {
  const parts = [];
  let size = 0, total;
  while (!total || size < total) {
    const {value,done} = await chunks.next();
    check(!done,unverified);
    parts.push(value);
    size += value.length;
    if (!total && size >= 4) {
      const length = Buffer.concat(parts,4).readUInt32BE();
      check(length > 0 && length <= limit,unverified);
      total = 4+length;
    }
  }
  check(size === total,unverified);
  const body = Buffer.concat(parts).subarray(4);
  const frame = JSON.parse(body.toString('utf8'));
  check(Array.isArray(frame) && body.equals(Buffer.from(JSON.stringify(frame))),unverified);
  return frame;
}

function alive(pid) {
  try {
    if (linux) {
      const status = text(`/proc/${pid}/stat`);
      return !/^[ZXx]$/.test(status[status.lastIndexOf(')')+2]);
    }
    process.kill(pid,0);
    return true;
  } catch(e) { if (e.code==='ESRCH' || (linux && e.code==='ENOENT')) return false; throw e; }
}

// A Darwin process may exit after the shortlist. A missing tool or a failed
// probe is not proof: only kill(pid,0) can establish that the PID is gone.
function darwinProbe(pid,cmd,...args) {
  try { return command(cmd,...args); }
  catch (e) {
    if (!alive(pid)) throw Object.assign(Error('process exited'),{code:'ESRCH'});
    throw Error('cannot probe PID '+pid+': '+e.message);
  }
}

async function queryStats(path,pid,cloneId,deadline,unverified) {
  const socket = require('node:net').createConnection(path);
  const timer = setTimeout(()=>socket.destroy(Error(unverified+': Stats timeout')),deadline-Date.now());
  try {
    const chunks = socket[Symbol.asyncIterator]();
    const hello = await readFrame(chunks,512,unverified);
    check(Date.now()<deadline,unverified+': Stats timeout');
    const [protocol,version,id,incarnation,lifecycle] = hello;
    check(hello.length===5 && protocol===1 && typeof version==='string' && id===cloneId &&
      typeof incarnation==='string' && incarnation.length>0,unverified);
    if (lifecycle === 'ready') {
      const body = Buffer.from(JSON.stringify([1,version,cloneId,incarnation,deadline,null]));
      const header = Buffer.alloc(5);
      header.writeUInt32BE(1+body.length);
      header[4] = 7; // Request::Stats
      socket.write(Buffer.concat([header,body]));
      const reply = await readFrame(chunks,2<<20,unverified);
      check(Date.now()<deadline,unverified+': Stats timeout');
      const [v,inc,ok,data] = reply;
      check(reply.length===4 && v===1 && inc===incarnation && ok===true && data &&
        typeof data==='object' && !Array.isArray(data),unverified);
      check(data.pid===pid,'daemon changed: '+pid);
      check(data.server===incarnation && Array.isArray(data.roots),unverified);
      return {incarnation,version,rows:data.roots};
    }
    check(lifecycle==='starting' || lifecycle==='stopping',unverified);
  } finally {
    clearTimeout(timer);
    socket.destroy();
  }
}

async function nativeStats(pid,common,runtime,unverified) {
  const cloneId = hash(common).slice(0,16);
  const name = 'squeal-'+cloneId+'.sock';
  const fallback = `/tmp/squeal-${process.getuid()}/${name}`;
  const local = runtime && isAbsolute(runtime) && join(runtime,'squeal',name);
  // The runtime directory may have become usable or invalid since launch.
  const paths = [fallback];
  if (local && local!==fallback && Buffer.byteLength(local)<104) {
    if (validLiveDir(runtime)) paths.unshift(local);
    else paths.push(local);
  }
  const deadline = Date.now()+2000;
  for (;;) {
    if (!alive(pid)) throw Object.assign(Error('process exited'),{code:'ESRCH'});
    check(Date.now()<deadline,unverified);
    for (const path of paths) {
      let file;
      try { file = stat(path); }
      catch (e) { if (['ENOENT','ENOTDIR','ELOOP','EACCES'].includes(e.code)) continue; throw e; }
      if (!file) continue;
      check(file.isSocket(),unverified);
      try {
        const stats = await queryStats(path,pid,cloneId,deadline,unverified);
        // Stop pins this endpoint: the path that proved this PID's incarnation.
        if (stats) return {...stats,socket:path};
        break; // Starting or stopping. Wait for this daemon, not a second one.
      } catch (e) {
        if (!['ENOENT','ECONNREFUSED'].includes(e.code)) throw e;
      }
    }
    await new Promise(resolve=>setTimeout(resolve,Math.min(50,deadline-Date.now())));
  }
}

// 032-876: the host's process list also shows the processes in containers, and
// the runtime starts them. One decision for the refusal and for the stop.
// Nothing in a container is ever signalled: a process there refuses the switch
// or, when it is another installation at work in another repository, counts for
// nothing. What this cannot see throws, and that refuses.
// The container's id, '' when it has none; undefined for a process beside us.
// A session's sandbox and a service with a /tmp of its own have a mount
// namespace too. They are beside us when our root is theirs and each path they
// were started with is the same file for both.
// The kernel hides the files of a process with another group, also from its own
// user: a container's user that its image does not know has group 0. Its command
// line, cgroup and mounts stay readable. Equal mounts are one mount namespace.
const denied = e => ['EACCES','EPERM'].includes(e.code);
function container(pid) {
  const proc = '/proc/'+pid;
  if (!linux) return;
  try {
    if (fs.readlinkSync(proc+'/ns/mnt')===fs.readlinkSync('/proc/self/ns/mnt')) return;
    const paths = ['/',fs.readlinkSync(proc+'/cwd'),...text(proc+'/cmdline').split('\0').filter(a=>isAbsolute(a))];
    if (paths.every(path=>{
      const ours = ourFile(path), there = fileAt(proc+'/root'+path);
      return ours && there ? sameFile(ours,there) : ours===there;
    })) return;
  } catch (e) {
    if (!denied(e)) throw e;
    if (text(proc+'/mountinfo')===text('/proc/self/mountinfo')) return;
  }
  return text(proc+'/cgroup').match(/(?<![0-9a-f])[0-9a-f]{64}(?![0-9a-f])/)?.[0] ?? '';
}
const inContainer = id => id ? 'in container '+id.slice(0,12) : 'in another container or sandbox';
function fileAt(path) {
  try { return fs.statSync(path,{bigint:true}); }
  catch (e) { if (['ENOENT','ENOTDIR'].includes(e.code)) return; throw e; }
}
// Where we may not look, nothing is ours.
function ourFile(path) {
  try { return fileAt(path); }
  catch (e) { if (!denied(e)) throw e; }
}
const sameFile = (a,b) => a.dev===b.dev && a.ino===b.ino;
// The Git folders that a process in a container works in: those whose Squeal
// files it has open, and that of its directory. The paths are the container's.
function repositories(pid) {
  const proc = '/proc/'+pid, root = proc+'/root';
  const found = new Set();
  for (const fd of fs.readdirSync(proc+'/fd')) {
    let path;
    try { path = fs.readlinkSync(proc+'/fd/'+fd); }
    catch (e) { if (e.code==='ENOENT') continue; throw e; }
    const at = path.match(/^(\/.*)\/squeal\/(?:locks\/[^/]+\.sqlite|(?:store|code|lint)\.sqlite|daemon-\w+\.lock)/);
    if (at) found.add(at[1]);
  }
  for (let dir=fs.readlinkSync(proc+'/cwd'); ; dir=dirname(dir)) {
    const git = join(dir,'.git'), file = fileAt(root+git);
    if (file?.isDirectory()) found.add(git);
    else if (file) {
      const own = resolve(dir,text(root+git).match(/^gitdir: (.+?)\s*$/)[1]);
      const common = fileAt(root+join(own,'commondir')) ? text(root+join(own,'commondir')).trim() : '.';
      found.add(resolve(own,common));
    }
    if (file || dir==='/') return [...found];
  }
}
// The mounts of a process as [device, path there].
const unescapeMount = p => p.replace(/\\([0-7]{3})/g,(_,n)=>String.fromCharCode(parseInt(n,8)));
const mounted = pid => text('/proc/'+pid+'/mountinfo').split('\n').filter(Boolean).map(l=>l.split(' '))
  .map(f=>[f[2],unescapeMount(f[4]),unescapeMount(f[3])]);
// Whether a container has a disk of its own and nothing else but what its
// runtime mounts. No file of this host can be in use there.
function alone(pid) {
  const disks = of => mounted(of).filter(m=>m[1]==='/').map(m=>m[0]);
  const ours = disks('self'), theirs = disks(pid);
  return !!container(pid) && theirs.length>0 && !theirs.some(d=>ours.includes(d)) && mounted(pid).every(([,m])=>
    /^\/(?:$|(?:proc|sys|dev)(?:\/|$)|etc\/(?:hosts|hostname|resolv\.conf)$|run\/(?:\.containerenv|secrets|podman-init)$|(?:usr\/)?sbin\/docker-init$)/.test(m));
}
// Whether a process in a container is another installation at work in another
// repository. The same path there says nothing. A repository that lies on
// anything but the container's own disk is a folder of this host.
function foreign(pid,entry) {
  try { return elsewhere(pid,entry); }
  catch (e) { if (!denied(e)) throw e; return alone(pid); }
}
function elsewhere(pid,entry) {
  const proc = '/proc/'+pid, root = proc+'/root';
  const unknown = 'cannot tell what the Squeal process '+pid+' '+inContainer(container(pid))+' works on';
  const program = isAbsolute(entry) ? entry : join(fs.readlinkSync(proc+'/cwd'),entry);
  const ours = ourFile(program), there = fileAt(root+program);
  check(ours || there,unknown);
  if (ours && there && sameFile(ours,there)) return false;
  const disk = fileAt(root+'/');
  const mounts = mounted(pid).map(m=>m[1]).filter(m=>m!=='/');
  const works = repositories(pid);
  check(works.length,unknown);
  return works.every(common=>{
    const dir = fileAt(root+common), here = ourFile(common);
    check(dir,unknown);
    return !(here && sameFile(here,dir)) && dir.dev===disk.dev && !mounts.some(m=>(common+'/').startsWith(m+'/'));
  });
}

// ps is only a shortlist. A PID or an argv substring is never authority
// to signal. Confirm the user's namespace and the actual open lock, then
// repeat discovery just before signalling (also catches PID reuse).
const linux = process.platform === 'linux';
async function probe(pid, args) {
  const proc = '/proc/'+pid;
  let rust = args.match(/^((?:\S.*?\/)?squeal) (daemon) (\S.*?)(?: --await-lock \d+)?$/) ||
    args.match(/^(\S.*?) (--serve-live(?:-inherited)?) (\/.*?)(?: --await-lock \d+)?$/);
  // ps joins argv with spaces. Distinguish a native path containing spaces
  // from a Node command whose script argument ends in /squeal.
  if (rust && /\s/.test(rust[1])) {
    const exe = linux ? text(proc+'/cmdline').split('\0')[0] : darwinProbe(pid,'ps','-p',String(pid),'-o','comm=');
    if (exe !== rust[1] && (linux || exe !== rust[1].split('/').at(-1))) rust = null;
  }
  const node = !rust && args.match(/\s(?:\S*\/)?(?:squeal|squeal\.mjs|dist\/cli\/index\.js) (daemon|store-process) (\S.*?)(?: --await-lock \d+| --store code)?$/);
  if (!node && !rust) return;
  if (!linux && darwinProbe(pid,'ps','-ww','-p',String(pid),'-o','args=')!==args) return;
  const [,role,rawRoot] = node || rust.slice(1);
  const kind = node ? 'TS '+role : 'Rust clone daemon';
  let variables = null;
  if (linux) {
    // exit_mm can deny this open before stat says zombie. Retry here so
    // both discovery and the last probe before stopping get a second look.
    const environment = () => text(proc+'/environ').split('\0');
    try {
      try { variables = environment(); }
      catch (e) {
        if (!denied(e)) throw e;
        Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,25);
        variables = environment();
      }
    } catch (e) { throw denied(e) ? Object.assign(e,{hidden:{pid,kind,roots:[rawRoot],common:rawRoot,args}}) : e; }
  }
  const line = linux ? '' : darwinProbe(pid,'ps','eww','-p',String(pid),'-o','command=')+' ';
  const has = (key,value) => variables ? variables.includes(key+'='+value) : line.includes(' '+key+'='+value+' ');
  const detached = !has('HOME',HOME);
  const separate = detached && (!rust || role === 'daemon' || variables?.some(v=>v.startsWith('HOME=')));
  let box;
  if (linux) {
    const argv = text(proc+'/cmdline').split('\0');
    const start = node ? argv.findIndex((a,i)=>i>0 && /(?:^|\/)(?:squeal|squeal\.mjs|dist\/cli\/index\.js)$/.test(a)) : 0;
    if (start < 0 || argv[start+1] !== role || argv[start+2] !== rawRoot) return;
    if (rust && argv[0] !== rust[1]) return;
    box = container(pid);
    if (box !== undefined) {
      const program = node ? argv[start] : fs.readlinkSync(proc+'/exe').replace(/ \(deleted\)$/,'');
      if (mountedEntry(pid,program)) return {pid,kind,roots:[rawRoot],common:rawRoot,args,box};
      if (separate || foreign(pid,program)) return;
    }
    // Its program and socket are the container's: it can only be named.
    if (box !== undefined && rust && !detached) return {pid,kind,roots:[rawRoot],common:rawRoot,args,box};
  }
  if (separate) return;
  // A plugin update can remove the script while its TS writers still
  // hold the exact Squeal locks checked below.
  const opened = linux ? fs.readdirSync(proc+'/fd').flatMap(fd=>{
    try { return [fs.readlinkSync(proc+'/fd/'+fd)]; }
    catch (e) { if(e.code !== 'ENOENT') throw e; return []; }
  }) : darwinProbe(pid,'/usr/sbin/lsof','-nP','-p',String(pid),'-Fn').split('\n').map(l=>l.slice(1));
  const lifetime = '/squeal/daemon-lifetime.lock';
  const daemonLock = path => '/squeal/locks/'+hash(path).slice(0,16)+'.sqlite';
  const relative = !isAbsolute(rawRoot);
  const unverified = 'cannot verify daemon root for PID '+pid;
  let root = rawRoot;
  if (relative) {
    if (!opened.some(p=>rust ? p.endsWith(lifetime) : /\/squeal\/locks\/[^/]+\.sqlite$/.test(p))) return;
    try {
      const cwd = linux ? fs.readlinkSync(proc+'/cwd') :
        darwinProbe(pid,'/usr/sbin/lsof','-nP','-a','-p',String(pid),'-d','cwd','-Fn')
          .split('\n').find(line=>line.startsWith('n/'))?.slice(1);
      check(isAbsolute(cwd), 'no daemon cwd');
      // The TS daemon moves between <common>/squeal and the worktree.
      // Recover its root only when the open lock proves the worktree hash.
      if (node && role === 'daemon' && cwd.endsWith('/squeal') && opened.some(p=>p.startsWith(cwd+'/locks/'))) {
        const common = dirname(cwd);
        const candidates = cloneWorktrees(common);
        const match = candidates.find(path=>opened.includes(common+daemonLock(path)));
        check(match && fs.realpathSync(match) === match, 'no matching worktree');
        root = match;
      } else {
        // Let the OS follow symlinks before interpreting subsequent '..'.
        root = fs.realpathSync.native(cwd+'/'+rawRoot);
      }
    } catch (e) {
      if (!linux && e.code==='ESRCH') throw e;
      throw Error('cannot resolve daemon root for PID '+pid+': '+e.message);
    }
  }
  const lock = rust ? lifetime : role === 'store-process' ? '/squeal/locks/store-code.sqlite' : daemonLock(root);
  const held = opened.find(p=>p.endsWith(lock));
  // A relative TS writer passed the open-lock filter above. A different
  // worktree hash is ambiguous, not evidence that the writer disappeared.
  if (relative && node && role === 'daemon') check(held, unverified);
  if (!held) return;
  const common = held.slice(0,-lock.length);
  // Its clone was deleted: it ends by itself and has no store to flush
  // (032-1224). Linux marks the name, so nothing is held there; lsof does not.
  if (!linux && !stat(common+'/squeal')) return;
  if (!relative && rust && role === 'daemon') {
    try { root = fs.realpathSync.native(rawRoot); }
    catch { throw Error('cannot resolve daemon root for PID '+pid); }
  }
  // One whose clone was renamed still serves its store (032-1236). As in
  // update/active/place.rs it refuses, but only once it is known to be ours.
  const moved = role !== 'daemon' && root !== common;
  if (moved && stat(root) && fs.realpathSync.native(root) === common) return;
  let exeForHome = rust?.[1];
  // Detached Rust clears HOME. Match its installed executable or an
  // isolated runtime namespace, never the uid alone.
  const inNamespace = () => !detached || exeForHome.startsWith(home+'/versions/') ||
    (env.XDG_RUNTIME_DIR && has('XDG_RUNTIME_DIR',env.XDG_RUNTIME_DIR) && root.startsWith(HOME+'/'));
  if (linux && rust) {
    // A changed launch path cannot authorize a signal or erase a live writer.
    const changed = 'daemon executable changed for PID '+pid;
    const name = rust[1];
    try {
      const realExe = fs.readlinkSync(proc+'/exe');
      exeForHome = realExe;
      if (!inNamespace()) return;
      const file = stat(realExe);
      const running = fs.statSync(proc+'/exe');
      check(file?.isFile() && (file.mode & 0o111) && file.dev === running.dev && file.ino === running.ino, changed);
      // Resolve aliases in the daemon's launch context, not the installer's.
      if (name.includes('/')) {
        const path = isAbsolute(name) ? name : fs.readlinkSync(proc+'/cwd')+'/'+name;
        check(path === realExe || fs.realpathSync.native(path) === realExe, changed);
      } else {
        const dirs = variables.find(v=>v.startsWith('PATH='))?.slice(5).split(':') || [];
        const cwd = fs.readlinkSync(proc+'/cwd');
        const path = dirs.map(dir=>(isAbsolute(dir) ? dir : cwd+'/'+dir)+'/'+name).find(candidate=>{
          try {
            fs.accessSync(candidate,fs.constants.X_OK);
            return fs.statSync(candidate).isFile();
          } catch (e) {
            if (['ENOENT','ENOTDIR','EACCES','ELOOP'].includes(e.code)) return false;
            throw e;
          }
        });
        check(path && fs.realpathSync.native(path) === realExe, changed);
      }
    } catch (e) {
      // A missing alias is not a vanished process (discover skips ENOENT).
      if (e.code) throw Error(changed+': '+e.message);
      throw e;
    }
  } else if (!inNamespace()) return;
  check(!moved, `PID ${pid}: ${kind} ${root}: its repository is now at ${dirname(common)}. `+
    'The daemon of a moved repository ends within seconds: retry then.');
  const claimed = role === 'daemon' ? root : dirname(common);
  const record = {pid,kind,roots:[claimed],common,args,exe:exeForHome,incarnation:null,box};
  if (!rust) return record;

  const key = 'XDG_RUNTIME_DIR=';
  const runtime = variables
    ? variables.find(v=>v.startsWith(key))?.slice(key.length)
    : (line.match(/ XDG_RUNTIME_DIR=(.*?)(?= [A-Za-z_]\w*=| $)/)?.[1] ?? env.XDG_RUNTIME_DIR);
  const stats = await nativeStats(pid,common,runtime,unverified);
  // Stop asks this endpoint, greeting with this version, to drain.
  Object.assign(record,{version:stats.version,socket:stats.socket});
  const cloneRoots = cloneWorktrees(common);
  const openRoots = cloneRoots.filter(path=>opened.includes(path));
  const registrations = new Map();
  check(cloneRoots.length,unverified);
  const byId = Object.groupBy(cloneRoots,path=>hash(path).slice(0,16));
  const known = gitKnown(common);
  // Registrations Git no longer lists, by former root. Kept apart from
  // registrations, so the claimed-root proof below never accepts one.
  const retired = new Map();
  // Registrations Git lists whose checkout is gone (032-449), kept apart alike.
  const missing = new Map();
  // Match launch::registration_state for the entire inventory, not just the claimed root.
  const tokens = new Set();
  const ids = new Set();
  for (const row of stats.rows) {
    check(typeof row?.worktree==='string' && /^[0-9a-f]{16}$/.test(row.worktree) &&
      !ids.has(row.worktree),unverified);
    ids.add(row.worktree);
    const {phase,registration} = row;
    if (phase==='starting') check(registration===null,unverified);
    else {
      check(['active','retiring','quarantined'].includes(phase) &&
        typeof registration==='string' && /^[0-9a-f]{32}$/.test(registration) &&
        !tokens.has(registration),unverified);
      tokens.add(registration);
    }
    if (!known.has(row.worktree)) {
      let root;
      try { root = formerRoot(common,row.worktree); }
      catch (e) {
        throw Error(`${unverified}: its clone ${dirname(common)} holds worktree ${row.worktree}, `+
          `which Git no longer lists (${e.message}); ${recovery(dirname(common),e.former)}`);
      }
      retired.set(root,{phase,registration});
      continue;
    }
    const matches = byId[row.worktree];
    if (!matches) {
      let root;
      try { root = unpruned(common,row.worktree); }
      catch (e) {
        throw Error(`${unverified}: its clone ${dirname(common)} lists worktree ${row.worktree}, `+
          `but ${e.message}; ${e.advice}`);
      }
      missing.set(root,{phase,registration});
      continue;
    }
    check(matches.length===1 && !registrations.has(matches[0]),unverified);
    registrations.set(matches[0],{phase,registration});
  }
  if (role === 'daemon') {
    // The lifetime lock proves only the clone, not the current argv target.
    if (registrations.size) check(registrations.has(root),unverified);
    else check(cloneRoots.includes(root) && (!openRoots.length || openRoots.includes(root)),unverified);
  }
  const roots = new Set([...registrations.keys(),...openRoots]);
  if (!roots.size) roots.add(claimed);
  const labels = [...retired.keys()].map(root=>root+' (removed from Git)')
    .concat([...missing.keys()].map(root=>root+' (checkout missing)'));
  // Pin the claim, each registration's phase and token, and which roots Git
  // no longer lists or lacks a checkout: any can change without changing the
  // lines confirmed.
  return {...record,roots:[...roots,...labels].sort(),claimed,registrations,retired,missing,
    incarnation:stats.incarnation};
}
// As in `squeal update`: a sandbox HOME with a runtime directory of its own is a
// separate installation. There a hidden process counts when it names that HOME.
function apart(args) {
  try { return !!env.XDG_RUNTIME_DIR && HOME!==require('node:os').userInfo().homedir && !args.includes(HOME+'/'); }
  catch { return false; }
}
async function discover() {
  const found = [];
  const rows = command('ps','-ww','-U',String(process.getuid()),'-o','pid=,args=');
  for (const row of rows.split('\n')) {
    const match = row.match(/^\s*(\d+)\s+(.+)$/);
    if (!match) continue;
    try {
      const daemon = await probe(Number(match[1]),match[2]);
      if (daemon) found.push(daemon);
    } catch (e) {
      if (e.code==='ESRCH' || (linux && e.code==='ENOENT')) continue;
      if (linux && denied(e)) {
        if (!alive(Number(match[1]))) continue;
        // During Linux do_exit(), exit_mm() makes /proc/<pid>/environ EACCES briefly before stat turns Z.
        Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,25);
        const pid = Number(match[1]);
        try {
          if (!alive(pid)) continue;
          const box = container(pid);
          if (apart(match[2]) || (box !== undefined && alone(pid))) continue;
          // Unproven, so it is only named: confirm() and drain() refuse beside it.
          if (box !== undefined && e.hidden) { found.push({...e.hidden,box}); continue; }
        } catch (late) { if (!alive(pid)) continue; throw late; }
        const root = e.hidden?.roots[0];
        throw Error(`cannot inspect ${e.hidden?.kind ?? 'process'} PID ${pid}${root ? ' of '+root : ''} (${e.code}). `+
          `It may run with another group than this shell. Run \`squeal stop${root && isAbsolute(root) ? ' '+quote(root) : ''}\`, then retry`);
      }
      throw e;
    }
  }
  return found;
}
const listed = p => ({pid:p.pid,line:`PID ${p.pid}: ${p.kind} ${p.roots.join(', ')}${p.box===undefined ? '' : ' '+inContainer(p.box)}`});
function confirm(processes,yes,action) {
  const kept = processes.filter(p=>p.box!==undefined).map(listed);
  check(!kept.length,'Squeal does not stop a daemon in a container:\n  '+kept.map(f=>f.line).join('\n  ')+
    '\nIt uses this installation or a repository of this machine, or Squeal cannot tell. Run `squeal stop` there, then retry. Nothing changed.');
  console.error(`Squeal: ${action}. Stop these daemons and flush their SQLite stores:`);
  for (const p of processes) for (const root of p.roots) console.error(`${p.kind} PID ${p.pid}: ${root}`);
  if (yes) return;
  check(require('node:tty').isatty(3),'confirmation requires a terminal or --yes');
  process.stderr.write('Continue? [y/N] ');
  const answer = Buffer.alloc(32);
  const n = fs.readSync(3,answer,0,answer.length,null);
  check(/^y(es)?$/i.test(answer.toString('utf8',0,n).trim()),'declined; nothing changed');
}
// update/stop.rs native(): ask the verified incarnation to drain and
// release its remote machines. A signal skips that release (032-450), so
// a refusal, a changed endpoint, a lost reply or the deadline refuses the
// switch. Never fall back to a signal.
async function shutdownNative(p,end,step) {
  const unverified = 'cannot stop native daemon PID '+p.pid;
  const cloneId = hash(p.common).slice(0,16);
  check(Date.now()<end,'timed out stopping '+p.pid);
  check(stat(p.socket)?.isSocket(),unverified+': no socket');
  const socket = require('node:net').createConnection(p.socket);
  const timer = setTimeout(()=>socket.destroy(Error('timed out stopping '+p.pid)),end-Date.now());
  try {
    const chunks = socket[Symbol.asyncIterator]();
    const hello = await readFrame(chunks,512,unverified);
    step.reached = true;
    const [protocol,version,id,incarnation,lifecycle] = hello;
    check(hello.length===5 && protocol===1 && id===cloneId,unverified);
    check(incarnation===p.incarnation && version===p.version,'daemon changed: '+p.pid);
    check(lifecycle==='ready',`${unverified}: daemon is ${lifecycle}; retry`);
    check(Date.now()<end,'timed out stopping '+p.pid);
    const body = Buffer.from(JSON.stringify([1,version,cloneId,incarnation,end,null]));
    const header = Buffer.alloc(5);
    header.writeUInt32BE(1+body.length);
    header[4] = 8; // Request::Shutdown
    socket.write(Buffer.concat([header,body]));
    step.sent = true;
    const reply = await readFrame(chunks,2<<20,unverified+': no shutdown reply');
    // The timer may not have run before a late reply.
    check(Date.now()<end,'timed out stopping '+p.pid);
    const [v,inc,ok,data] = reply;
    check(reply.length===4 && v===1 && inc===incarnation,unverified);
    check(ok===true,`shutdown refused by PID ${p.pid} (${data})`);
    check(data && typeof data==='object' && data.drained===true && data.failed!==true &&
      data.cleanupFailed!==true,'daemon cleanup failed: PID '+p.pid);
  } finally {
    clearTimeout(timer);
    socket.destroy();
  }
}

// flock belongs to the open file description, not the helper. Node keeps
// its descriptor through the switch; even SIGKILL releases it (032-1161).
function claim(path,wait) {
  const fd = fs.openSync(path,fs.constants.O_RDONLY|fs.constants.O_NONBLOCK|fs.constants.O_NOFOLLOW);
  release.push(()=>fs.closeSync(fd));
  const end = Math.min(performance.now()+wait,until);
  for (;;) {
    const [tool,...args] = available('flock') ? ['flock','-n','0'] :
      ['/usr/bin/perl','-e','flock(STDIN,6) or exit 1'];
    const r = require('node:child_process').spawnSync(tool,args,{stdio:[fd,'ignore','inherit']});
    if (r.error) throw r.error;
    if (r.status===0) return;
    check(r.status===1 && performance.now()<end, path===home ? 'another update in progress' : 'busy: '+path);
    Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,10);
  }
}
// Keeps the clone that the list names open. One that moves, goes or is
// replaced after the last look has a store that nobody flushed: it refuses the
// switch (032-1224). Mirrors update/stop/pin.rs.
function pin(common) {
  const dir = join(common,'squeal');
  let fd;
  try { fd = fs.openSync(dir,fs.constants.O_RDONLY|fs.constants.O_DIRECTORY|fs.constants.O_NOFOLLOW); }
  catch (e) { throw e.code==='ENOENT' ? changed : e; }
  release.push(()=>fs.closeSync(fd));
  const own = fs.fstatSync(fd);
  const is = path => { const s = path && stat(path); return s?.dev===own.dev && s.ino===own.ino; };
  const opened = () => {
    try {
      return linux ? fs.readlinkSync('/proc/self/fd/'+fd) :
        command('/usr/sbin/lsof','-nP','-a','-p',String(process.pid),'-d',String(fd),'-Fn')
          .split('\n').find(line=>line.startsWith('n/'))?.slice(1);
    } catch {} // Only the refusal's text needs it.
  };
  const here = () => is(dir);
  return {here,check() {
    if (here()) return;
    const now = opened();
    throw Error(common+': this repository was '+(is(now) ? 'moved during the switch. It is now at '+dirname(now)+'.' :
      'deleted or moved during the switch.')+' Nothing was switched. Retry in a few seconds.');
  }};
}
// Do not require all worktrees to be quiet at the same instant. Wait for
// the groups in flight at handover, not the next groups a busy editor queues.
async function finishGroups(processes) {
  const end = Date.now()+120000;
  const groups = processes.filter(p=>p.kind!=='TS store-process').map(p=>{
    const path = join(p.common,'squeal/store.sqlite');
    if (!stat(path)) return;
    check(stat(path).isFile() && fs.realpathSync(path)===path,'unsafe store: '+path);
    const db = new DatabaseSync(path,{readOnly:true});
    try {
      db.exec('PRAGMA busy_timeout=1000');
      const rows = db.prepare(`SELECT runs.id FROM runs JOIN worktrees w ON w.id=runs.worktree_id
        WHERE ended_at IS NULL AND runs.started_at>=w.daemon_started_at AND w.root=?`);
      return {p,path,ids:p.roots.flatMap(root=>rows.all(root).map(row=>row.id))};
    } finally { db.close(); }
  }).filter(g=>g?.ids.length);
  for (const {p,path,ids} of groups) {
    const db = new DatabaseSync(path,{readOnly:true});
    try {
      db.exec('PRAGMA busy_timeout=1000');
      const active = db.prepare('SELECT 1 FROM runs WHERE id=? AND ended_at IS NULL');
      while (alive(p.pid) && ids.some(id=>active.get(id))) {
        check(Date.now()<end,'test group still running; retry after it finishes');
        await new Promise(done=>setTimeout(done,100));
      }
    } finally { db.close(); }
  }
}
async function stop(processes,scan=discover) {
  const pins = new Map();
  for (const {common} of processes) if (!pins.has(common)) pins.set(common,pin(common));
  const there = () => { for (const p of pins.values()) p.check(); };
  // Already published native versions take this lock before every launch.
  const by = Date.now()+20000;
  for (const p of processes) if (p.kind==='Rust clone daemon') {
    const path = join(p.common,'squeal/daemon-launch.lock');
    if (stat(path)?.isFile()) claim(path,by-Date.now());
  }
  const fresh = await scan();
  // A live writer that disappeared from view makes the census unsafe. One that
  // is ending has let go of its lock already, as the daemon of a deleted
  // worktree does: wait for it, then list again (032-1236).
  const unseen = processes.filter(p=>!fresh.some(item=>item.pid===p.pid) && alive(p.pid));
  if (unseen.length) {
    const end = Date.now()+5000;
    while (unseen.some(p=>alive(p.pid))) {
      check(Date.now()<end,changed.message);
      await new Promise(done=>setTimeout(done,50));
    }
    // Another clone of the list can have moved meanwhile, with its daemon.
    there();
    throw changed;
  }
  if (performance.now()>=until || fresh.some(item=>!processes.some(p=>same(p,item))) ||
    [...pins.values()].some(p=>!p.here())) throw changed;
  // The checked shutdown and all replacements share one minute. Like
  // update/stop.rs, allow no changes in the first confirmed census.
  const deadline = Date.now()+60000;
  // Let the worktree writers finish before closing their shared code writer.
  for (const stores of [false,true]) {
    try { await stopGroup(fresh.filter(p=>(p.kind==='TS store-process')===stores),deadline); }
    catch (e) { there(); throw e; }
  }
  // Keep the final scan too: never stop an unconfirmed replacement.
  const native = processes.filter(p=>p.kind==='Rust clone daemon');
  const previous = stat(exe) ? fs.realpathSync.native(exe) : undefined;
  async function recheck(switched) {
    for (;;) {
      let next = await scan();
      if (switched) {
        // A newly selected installation is entitled to start. Only an old
        // executable can still owe a shutdown here.
        const selected = stat(exe) ? fs.realpathSync.native(exe) : undefined;
        next = next.filter(p=>p.kind==='Rust clone daemon' && p.exe!==selected &&
          ((previous && p.exe===previous) || native.some(old=>p.exe===old.exe)));
      }
      if (!next.length) return;
      for (const p of next) {
        check(Date.now()<deadline && p.kind==='Rust clone daemon' && p.box===undefined &&
          native.some(old=>p.common===old.common && p.exe===old.exe && p.version===old.version &&
            p.roots.every(root=>old.roots.includes(root))), 'new Squeal daemon started; retry');
      }
      await stopGroup(next,deadline);
    }
  }
  await recheck(false);
  for (const [common,held] of pins) {
    held.check();
    for (const name of ['store.sqlite','code.sqlite','lint.sqlite']) {
      const file = join(common,'squeal',name);
      if (!stat(file)) continue;
      check(stat(file).isFile() && stat(file).nlink===1 && fs.realpathSync(file)===file, 'unsafe store: '+file);
      const db = new DatabaseSync(file);
      try {
        // A running session's hook or `squeal status` may still be reading.
        db.exec('PRAGMA busy_timeout=5000');
        check(db.prepare('PRAGMA wal_checkpoint(TRUNCATE)').get().busy===0,'busy store: '+file);
      } finally { db.close(); }
    }
  }
  // What was flushed by path is what the last look found.
  there();
  if (previous || native.length) return ()=>recheck(true);
}
async function stopGroup(group,deadline) {
  const running = p => alive(p.pid);
  // One budget for a group's native requests and every exit in it.
  const native = group.some(p=>p.kind==='Rust clone daemon');
  // A native daemon may still have a large store to merge or a remote machine
  // to let go. `squeal update` gives it as long.
  let end = native ? deadline : Date.now()+15000;
  const long = native && setTimeout(()=>console.log("Waiting for Squeal's daemon to end: "+
    'it saves its results and lets go of remote machines. This can take up to a minute.'),5000);
  try {
    for (const p of group) {
      if (!running(p)) continue;
      const step = {sent:false,reached:false};
      try {
        check(same(await probe(p.pid,p.args),p),'daemon changed: '+p.pid);
        if (p.kind==='Rust clone daemon') await shutdownNative(p,end,step);
        else process.kill(p.pid,'SIGTERM');
      } catch(e) {
        // Only a daemon that exited before its endpoint answered was not ours to stop.
        if (step.sent || step.reached || running(p)) throw e;
      }
    }
    // TS writers keep their window from the signals.
    if (!native) end = Date.now()+15000;
    while (group.some(running)) {
      check(Date.now()<end,'timed out stopping '+group.filter(running).map(p=>p.pid));
      await new Promise(done=>setTimeout(done,50));
    }
  } finally {
    clearTimeout(long);
  }
}

// 032-446, ADR 0006 decision 6: a stable hook, waiter, hook runner shell or
// command that is already running keeps its old code and can write a store
// after every file is switched. Its argv names the entry it runs from one of
// the stable trees this switch replaces. That is evidence for a bounded
// refusal, never for a signal; idleWaiter() asks for more. An entry this run
// found already native is not stable; one it switches counts until the process
// exits.
const stableTrees = new Set();
if (stat(join(home,'rollback-pin'))) children(join(home,'rollback/0.1.812')).forEach(stableTree);
const settled = new Set();
function stableTree(dir) {
  stableTrees.add(dir);
  try { stableTrees.add(fs.realpathSync(dir)); } catch {}
}
// 032-949: a bind mount can give the same entry a completely different
// name. Use the installed name for the check of already native entries.
const entries = new Map();
function rememberEntries() {
  if (!linux) return;
  const add = path => {
    const file = ourFile(path);
    if (file) entries.set(file.dev+':'+file.ino,path);
  };
  add(launcher);
  add(exe);
  for (const tree of stableTrees) {
    for (const name of ['bin/squeal','bin/squeal-launcher','hooks/run']) add(join(tree,name));
    for (const dir of [join(tree,'dist'),join(tree,'dist/cli')]) {
      if (!ourFile(dir)?.isDirectory()) continue;
      for (const file of fs.readdirSync(dir)) if (/\.[cm]?js$/.test(file)) add(join(dir,file));
    }
  }
}
function mountedEntry(pid,program) {
  const proc = '/proc/'+pid;
  const path = isAbsolute(program) ? proc+'/root'+program : proc+'/cwd/'+program;
  try {
    const file = fileAt(path);
    return file && entries.get(file.dev+':'+file.ino);
  } catch (e) {
    if (!denied(e) || !isAbsolute(program)) return;
    // Another group hides /proc/PID/root. Match the device and path on
    // that device, under the innermost mount on each side.
    const onDisk = (mounts,path) => {
      const match = mounts.filter(([,at])=>at==='/' || path===at || path.startsWith(at+'/'))
        .sort((a,b)=>a[1].length-b[1].length).at(-1);
      if (match) return match[0]+':'+join(match[2],path.slice(match[1].length));
    };
    const source = onDisk(mounted(pid),program), ours = mounted('self');
    return source && [...entries.values()].find(entry=>onDisk(ours,entry)===source);
  }
}
function loadedEntry(args) {
  let first;
  const consider = (at,path) => { if (!first || at<first.at) first = {at,path}; };
  for (const tree of stableTrees) for (let at=args.indexOf(tree+'/'); at>=0; at=args.indexOf(tree+'/',at+1)) {
    if (at && !/[\s'"=]/.test(args[at-1])) continue;
    const rest = args.slice(at+tree.length+1).match(/^(?:dist\/[^\s'"]+|hooks\/run|bin\/squeal(?:-launcher)?)(?=$|[\s'"])/);
    if (rest) consider(at,tree+'/'+rest[0]);
  }
  for (let at=args.indexOf(launcher); at>=0; at=args.indexOf(launcher,at+1))
    if ((!at || /[\s'"]/.test(args[at-1])) && /^(?:$|[\s'"])/.test(args.slice(at+launcher.length))) consider(at,launcher);
  return first?.path;
}
// The arguments that can name code a process runs: a Node preload, -e code
// or script, a shell script or -c code. Anything after them is data for that
// code. An option this cannot place makes the whole command line count.
const nodeValues = ['-r','--require','--import','--loader','--experimental-loader','-e','--eval','-p','--print',
  '-C','--conditions','--title','--input-type','--disable-warning','--env-file','--env-file-if-exists'];
function codeArgs(node,argv) {
  const out = [];
  for (let i=1; i<argv.length; i++) {
    const a = argv[i];
    if (a==='--' || !a.startsWith('-') || a==='-') return [...out,a==='--' ? argv[i+1] : a];
    const eq = a.indexOf('=');
    if (node && a.startsWith('--') && eq>0) { out.push(a.slice(eq+1)); continue; }
    if (node ? !nodeValues.includes(a) : !/^[-+][a-zA-Z]+$/.test(a) || a.includes('o')) return;
    if (node || a.includes('c')) {
      out.push(argv[++i]);
      if (!node || ['-e','--eval','-p','--print'].includes(a)) return out;
    }
  }
  return out;
}
// The interpreter is the executable, not argv[0], which a title replaces and
// a path with spaces splits. One this cannot inspect counts as one.
function interpreter(pid) {
  let exe;
  try { exe = linux ? fs.readlinkSync(`/proc/${pid}/exe`) : command('ps','-p',String(pid),'-o','comm='); }
  catch { return 'unknown'; }
  const name = exe.replace(/ \(deleted\)$/,'').split('/').at(-1);
  return /^node(?:js)?[\d.]*$/.test(name) ? 'node' : /^(?:ba|da|z|k|mk|a)?sh$|^busybox$/.test(name) ? 'sh' : null;
}
// Exact argv on Linux. Darwin ps joins it with spaces, and a TS daemon's
// title is a single string: every word counts there.
function argvOf(pid) {
  if (!linux) return;
  try {
    const argv = text(`/proc/${pid}/cmdline`).split('\0');
    if (argv.at(-1)==='') argv.pop();
    if (argv.length>1 || !argv[0]?.includes(' ')) return argv;
  } catch {}
}
// A 0.1 daemon or store process whose clone was deleted ends by itself within
// seconds. It has nothing left to write (032-1224): the whole store folder is
// gone, and no file that it holds from there, or any SQLite file, still has a
// name anywhere. macOS does not mark an unlinked file.
function bereft(pid) {
  if (!linux) return false;
  try {
    const open = fs.readdirSync(`/proc/${pid}/fd`).map(fd=>`/proc/${pid}/fd/${fd}`).map(at=>[at,fs.readlinkSync(at)]);
    const dir = open.map(([,path])=>path.match(/^(\/.*\/squeal)\/locks\/(?:[0-9a-f]{16}|store-code)\.sqlite \(deleted\)$/)?.[1]).find(Boolean);
    return !!dir && !stat(dir) && open.every(([at,path])=>
      !path.startsWith(dir+'/') && !/\.sqlite(?:-\w+)?(?: \(deleted\))?$/.test(path) || fs.statSync(at).nlink===0);
  } catch { return false; } // Not proven: it counts like any other process.
}
// 032-1170: every open 0.1 session of Claude Code keeps an idle waiter for up
// to 59 minutes and starts a new one at each prompt and Stop, so a switch that
// waits for them never comes. A waiter only reads the store and holds a lock
// file that the system frees when it ends. Claude Code wakes a session on exit
// code 2 alone, and the session's next prompt starts the native waiter. This
// proves one: beside us, not in a container, Node with exactly the arguments
// that hooks.json and hooks/run give it, and it holds its lock. The result
// names this one process, for a second look just before the signal.
const proxyPreload = `data:text/javascript,if(process.env.SQUEAL_CARRIED_NODE_USE_ENV_PROXY!==undefined){process.env.NODE_USE_ENV_PROXY=process.env.SQUEAL_CARRIED_NODE_USE_ENV_PROXY;Reflect.deleteProperty(process.env,'SQUEAL_CARRIED_NODE_USE_ENV_PROXY')}`;
const waiterArgs = entry => [[],['--import',proxyPreload]].map(preload=>[...preload,'--disable-warning=ExperimentalWarning',entry]);
// The lock is SQLite's exclusive one and its file names no owner. The kernel
// does. A process that only reads the file, or has it open, holds no such lock.
function heldWaiterLock(pid) {
  const lock = /\/squeal\/locks\/waiter-[0-9a-f]{16}\.sqlite$/;
  // SQLite's shared range, 510 bytes: written to only by an exclusive holder.
  const from = 0x40000002, to = from+509;
  if (linux) for (const fd of fs.readdirSync(`/proc/${pid}/fd`)) try {
    const path = fs.readlinkSync(`/proc/${pid}/fd/${fd}`);
    if (!lock.test(path)) continue;
    for (const [,start,end] of text(`/proc/${pid}/fdinfo/${fd}`).matchAll(/^lock:.* POSIX +ADVISORY +WRITE \S+ \S+ (\d+) (\d+)$/gm))
      if (Number(start)<=from && Number(end)>=to) return path;
  } catch {}
  if (!linux) for (const line of command('/usr/sbin/lsof','-nP','-p',String(pid),'-Fn').split('\n')) {
    const path = line.slice(1);
    // Ask whose write lock keeps us from reading. This takes no lock.
    if (lock.test(path) && command('/usr/bin/perl','-e',`use Fcntl; open(F,'<',$ARGV[0]) or exit 1;
      my $l = pack('qqlss',${from},510,0,F_RDLCK,0); fcntl(F,F_GETLK,$l) or exit 1;
      my @l = unpack('qqlss',$l); print $l[3]==F_WRLCK ? $l[2] : 0;`,path).trim()===String(pid)) return path;
  }
}
function idleWaiter(pid,entry) {
  try {
    if (!entry.endsWith('/dist/waiter.mjs') || interpreter(pid)!=='node' || container(pid)!==undefined) return;
    let started, ours;
    if (linux) {
      const status = text(`/proc/${pid}/stat`);
      started = status.slice(status.lastIndexOf(')')+2).split(' ')[19];
      const args = text(`/proc/${pid}/cmdline`).split('\0').slice(1,-1);
      ours = waiterArgs(entry).some(known=>known.length===args.length && known.every((a,i)=>a===args[i]));
    } else {
      started = command('ps','-p',String(pid),'-o','lstart=').trim();
      const args = command('ps','-ww','-p',String(pid),'-o','args=').trim();
      const names = ['node',command('ps','-p',String(pid),'-o','comm=').trim()];
      ours = waiterArgs(entry).some(known=>names.some(name=>args===[name,...known].join(' ')));
    }
    const lock = ours && heldWaiterLock(pid);
    const file = fileAt(entry);
    return started && lock && file && [started,lock,file.dev,file.ino].join(' ');
  } catch {} // Not proven: it counts like any other process.
}
// Before the confirmed stop, the stop census owns its daemons and their
// children (runner hosts, workers), all of them stable code. A daemon holds
// its container's runner host by a `docker exec` child that names the
// container, and removes the container when it stops. Another process there,
// such as a session started by hand, refuses.
function loaded(census=[]) {
  const table = new Map();
  for (const row of command('ps','-ww','-U',String(process.getuid()),'-o','pid=,ppid=,args=').split('\n')) {
    const m = row.match(/^\s*(\d+)\s+(\d+)\s+(.+)$/);
    if (m) table.set(Number(m[1]),{ppid:Number(m[2]),args:m[3]});
  }
  // The caller is this process and its own ancestors, never their siblings.
  const callers = new Set();
  for (let pid=process.pid; table.has(pid) && !callers.has(pid); pid=table.get(pid).ppid) callers.add(pid);
  const above = (pid,is) => {
    for (const seen=new Set(); table.has(pid) && !seen.has(pid); pid=table.get(pid).ppid) {
      if (is(pid)) return true;
      seen.add(pid);
    }
  };
  const covered = pid => above(pid,at=>census.some(p=>p.pid===at));
  const hosted = pid => above(pid,at=>table.get(at).args.includes(' runner-host '));
  const held = new Set();
  for (const [pid,{args}] of table) {
    const id = args.match(/ exec --interactive ([0-9a-f]{64}) /)?.[1];
    if (id && covered(pid)) held.add(id);
  }
  const found = [];
  for (const [pid,{args}] of table) {
    if (callers.has(pid) || covered(pid) || (!linux && !loadedEntry(args))) continue;
    const kind = interpreter(pid);
    if (!kind) continue;
    const argv = argvOf(pid);
    const code = kind!=='unknown' && argv && codeArgs(kind==='node',argv);
    let entry = code ? code.map(a=>a && loadedEntry(a)).find(Boolean) : loadedEntry(args);
    let box;
    // What this cannot decide counts for a known path. A different name
    // requires proof by file identity, not just a matching suffix.
    try {
      box = container(pid);
      if (box !== undefined) {
        if (held.has(box) && hosted(pid)) continue;
        const shared = (code || argv || []).map(a=>a && mountedEntry(pid,a)).find(Boolean);
        if (shared) entry = shared;
        else if (entry && foreign(pid,entry)) continue;
      }
    } catch {}
    if (!entry || settled.has(entry) || (box===undefined && bereft(pid))) continue;
    let where = box === undefined ? '' : ' '+inContainer(box);
    if (linux && !where) try { where = ' in '+fs.readlinkSync(`/proc/${pid}/cwd`); } catch {}
    const name = entry.split('/').at(-1);
    const what = entry===launcher || /\/bin\/squeal/.test(entry) ? 'launcher' : name==='run' ? 'hook runner' :
      name==='waiter.mjs' ? 'idle waiter' : /\/dist\/cli\//.test(entry) ? 'command' : 'hook '+name.replace(/\.[cm]?js$/,'');
    found.push({pid,entry,waiter:idleWaiter(pid,entry),line:`PID ${pid}: Squeal 0.1 ${what} (${entry})${where}`});
  }
  return found;
}
// Short stable hooks end within their 2 s harness timeout. A slow Stop can
// run for an hour: refuse with advice instead of waiting. The idle waiters end
// last, once nothing else is in the way: a refusal then costs no session its
// waiter. No daemon is left at that point, so a waiter that still had news has
// printed it a few of its 250 ms looks later, and the others have none.
async function drain(early,census) {
  const quiet = Date.now()+1000;
  let end = Date.now()+5000, ending = false;
  for (;;) {
    const found = loaded(census?.filter(p=>p.box===undefined)).filter(f=>!(early && f.waiter));
    const more = early ? census.filter(p=>p.box!==undefined && alive(p.pid)) : await discover();
    for (const p of more) if (p.kind.startsWith('TS') && !found.some(f=>f.pid===p.pid)) found.push(listed(p));
    if (!found.length) return;
    const idle = !early && Date.now()>=quiet && found.every(f=>f.waiter);
    if (idle && !ending) { ending = true; end = Date.now()+5000; }
    check(Date.now()<end,'Squeal 0.1 processes are still running and could write after the switch:\n  '+
      found.map(f=>f.line).join('\n  ')+'\nEnd those sessions or let them finish, then retry. Squeal does not stop them. '+
      (found.some(f=>/ in (?:another )?container /.test(f.line)) ? 'For a daemon in a container, run `squeal stop` there. ' : '')+
      (early ? 'Nothing changed.' : 'The previous installation was restored.'));
    if (idle) for (const {pid,entry,waiter} of found) if (idleWaiter(pid,entry)===waiter) {
      try { process.kill(pid,'SIGTERM'); } catch (e) { if (e.code!=='ESRCH') throw e; }
    }
    await new Promise(resolve=>setTimeout(resolve,100));
  }
}

// Each managed path has one ownership record. Keep the TS launcher's
// original bytes and previous links across upgrades. Never recursively
// delete an installed tree: a new file under it belongs to its user.
// Use the same lossless node representation and key order as Rust's
// Node::encode. The fingerprint includes the file mode or link target.
const symlink = link => ({link});
const regular = (data,mode=0o644) => ({file:Buffer.from(data).toString('base64'),mode});
const content = node => Buffer.from(node.file,'base64').toString('utf8');
const fingerprint = node => hash(JSON.stringify(node));
const inPlugin = path => /\/plugins\/(?:cache\/hearsay\/squeal|data\/squeal-hearsay)\//.test(path);
const removed = path => inPlugin(path) && !stat(dirname(path));
// A switch names all its writes in pending.json before the first one. If it was
// killed (032-987), take it back before anything reads the files, or finish it
// when `current` has moved already. A file that is in neither state was changed
// since, and stays. Mirrors update/install/pending.rs.
function running(pid,since) {
  if (pid===process.pid) return false;
  try { process.kill(pid,0); } catch (e) { return e.code!=='ESRCH'; }
  try {
    // Nothing reaps a killed process in a container without an init.
    const [state,time] = command('ps','-o','stat=','-o','etime=','-p',String(pid)).trim().split(/\s+/);
    const age = time.split(/[-:]/).reverse();
    return !state.startsWith('Z') && Date.now() - 1000*age.reduce((sum,n,i)=>sum+n*[1,60,3600,86400][i],0) <= since+2000;
  } catch { return true; }
}
// Every write of this process makes a folder of this one name beside its file.
// The record of the switch holds it, so a repair finds what a kill left there
// without a search: another name with the same start is the user's (032-1229).
const temp = '.squeal-'+randomBytes(16).toString('hex');
function room(parent) {
  const dir = join(parent,temp);
  fs.mkdirSync(dir,0o700);
  return dir;
}
function empty(dir) {
  for (const path of children(dir)) empty(path);
  try { fs.rmdirSync(dir); } catch (e) { if (!['ENOENT','ENOTEMPTY','EEXIST'].includes(e.code)) throw e; }
}
// Hundreds of old Codex runtimes do not fit into one string (032-1229). Above
// this size the record names files that hold them, by their hash, in a folder
// of this switch. Older betas remove each folder with '.squeal-' in front.
const large = 32*1024*1024;
let saved;
const folder = () => join(home,'squeal-journal-'+saved.id);
function store(plan) {
  const files = new Map();
  const put = node => {
    if (!(node?.file?.length>65536)) return node;
    files.set(hash(node.file),node.file);
    return {saved:hash(node.file),mode:node.mode};
  };
  const changes = plan.changes.map(({path,before,after})=>({path,before:put(before),after:put(after)}));
  saved = {id:randomBytes(16).toString('hex'),files:[...files.keys()]};
  const record = {note:'A switch of Squeal was interrupted. Squeal 0.2.0-beta.261 and older do not know this record. A newer install.sh or squeal update finishes it.',...plan,schemaVersion:2,saved};
  // First a record that changes nothing: no kill leaves a folder without one.
  vacate(record);
  try { fs.mkdirSync(folder(),0o700); }
  catch (e) { saved = undefined; fs.unlinkSync(pending); throw e; }
  for (const [name,file] of files) fs.writeFileSync(join(folder(),name),file,{encoding:'base64',flag:'wx',mode:0o600});
  return {...record,changes};
}
function vacate(record) {
  write(pending,regular(JSON.stringify({...record,changes:[],made:[],gone:[]}),0o600));
}
function load(node) {
  if (!node?.saved) return node;
  const path = join(folder(),node.saved), found = saved.files.includes(node.saved) && snapshot(path);
  check(found?.file && hash(found.file)===node.saved,'missing or changed: '+path);
  return {file:found.file,mode:node.mode};
}
// Removes only what the record lists. Any other file stays, with the folder.
// A record without changes stays as it is: the disk can be full.
function settle(done=true) {
  if (saved) {
    if (done) vacate({schemaVersion:2,pid:process.pid,temp,saved});
    if (stat(folder())?.isDirectory()) {
      for (const name of saved.files) fs.rmSync(join(folder(),name),{force:true});
      try { fs.rmdirSync(folder()); } catch (e) { if (!['ENOTEMPTY','EEXIST'].includes(e.code)) throw e; }
    }
    saved = undefined;
  }
  fs.unlinkSync(pending);
}
function recover() {
  const found = snapshot(pending);
  if (!found) return false;
  const record = JSON.parse(content(found));
  const {schemaVersion,pid,made,gone} = record;
  saved = record.saved;
  check(saved ? schemaVersion===2 && /^[0-9a-f]{32}$/.test(saved.id) && saved.files.every(name=>/^[0-9a-f]{64}$/.test(name))
    : schemaVersion===1,'unknown state in '+pending);
  check(!running(pid,stat(pending).mtimeMs),'another installation is in progress: process '+pid);
  // A record of beta.261 and older names none. Then its folder stays.
  const left = /^\.squeal-[0-9a-f]{32}$/.test(record.temp) && record.temp;
  const clear = dir => { if (left) fs.rmSync(join(dir,left),{recursive:true,force:true}); };
  const changes = record.changes.map(({path,before,after})=>({path,before:load(before),after:load(after)}));
  const look = path => { try { return snapshot(path); } catch {} };
  const [moved,shared] = [current,history].map(path=>changes.find(c=>c.path===path));
  const known = c => !c || [c.before,c.after].some(node=>same(look(c.path),node));
  // Another installation has finished since when one record is not known.
  if (known(moved) && known(shared)) {
    const finish = moved ? same(look(current),moved.after) : gone.length>0;
    for (const {path,before,after} of finish ? changes : changes.reverse()) {
      const [from,to] = finish ? [before,after] : [after,before];
      if (removed(path)) continue;
      clear(dirname(path));
      if (same(look(path),from)) write(path,to);
    }
    for (const path of finish ? [] : made) {
      check([join(home,'versions'),join(home,'rollback/0.1.812'),PI_HOME,OPENCODE_HOME].includes(dirname(path)),'unsafe installed path: '+path);
      clear(dirname(path));
      fs.rmSync(path,{recursive:true,force:true});
      try { fs.rmdirSync(dirname(path)); } catch {}
    }
    for (const record of finish ? gone : []) {
      for (const name of record.files) if (ownedFile(record,name)) fs.unlinkSync(join(record.path,name));
      clear(record.path);
      empty(record.path);
    }
  } else {
    // An older Squeal, which knows neither this file nor Codex's data folder,
    // has moved on. What it recorded is its own. The rest there is ours.
    const now = snapshot(history);
    const kept = now ? JSON.parse(content(now)).originals.map(entry=>entry.path) : [];
    for (const path of made) clear(dirname(path));
    for (const {path,before,after} of changes.reverse()) {
      if (removed(path)) continue;
      clear(dirname(path));
      const ours = path.includes('/plugins/data/squeal-hearsay/') && !kept.includes(path);
      if (ours && same(look(path),after)) write(path,before);
    }
  }
  settle(changes.length>0);
  return true;
}
let locked = false;
function ownSwitch(before) {
  if (locked) return;
  checkDirectory(home);
  const bare = prune(pending);
  claim(home,100);
  locked = true;
  release.push(()=>{ if (stat(home)) bare(); });
  if (before!==undefined) check(!stat(pending) && same(before,snapshot(history)) && same(owned,snapshot(OWNED)), 'installation changed; retry');
}
// The action consumes a bundle, not an installation. Stop here before
// reading or repairing any journal, discovering processes or touching HOME.
if (process.argv[2]==='--ci') {
  check(stableRelease && isAbsolute(env.RUNNER_TEMP || '') && !/[\r\n]/.test(env.RUNNER_TEMP),
    'CI needs a stable package and an absolute RUNNER_TEMP');
  cache.tmp = fs.mkdtempSync(join(env.RUNNER_TEMP,'squeal-ci-'));
  const {dir} = download(cache.tmp,env.SQUEAL_VERSION);
  console.log(join(dir,'bin/squeal'));
  cache.tmp = undefined; // GitHub removes RUNNER_TEMP after the job.
  return;
}
if (stat(pending)) ownSwitch();
const recovered = recover();
if (recovered) console.log('Repaired an installation of Squeal that was interrupted.');
const owned = snapshot(OWNED);
const lines = owned ? content(owned).split('\n').filter(Boolean) : [];
const stable = lines.filter(l=>!l.startsWith('native '));
const records = new Map(lines.filter(l=>l.startsWith('native ')).map(l=>{
  const r = JSON.parse(l.slice(7));
  // Before the shared history, native lines held UTF-8 data and targets.
  for (const key of ['original','value']) {
    const node = r[key];
    if (node?.target) r[key] = symlink(node.target);
    if (typeof node?.data==='string') r[key] = regular(node.data,node.mode);
  }
  return [r.path,r];
}));
const changes = [];
const undo = [];
const planned = {changes:[],made:[],gone:[]};
function snapshot(path) {
  checkDirectory(dirname(path));
  const info = stat(path);
  if (!info) return null;
  if (info.isSymbolicLink()) return symlink(fs.readlinkSync(path));
  check(info.isFile() && info.nlink===1, 'not a regular file: '+path);
  return regular(fs.readFileSync(path),info.mode & 0o777);
}
function write(path,value) {
  if (!value) return fs.unlinkSync(path);
  const parent = dirname(path);
  fs.mkdirSync(parent,{recursive:true});
  const dir = room(parent);
  try {
    const file = join(dir,'new');
    if (value.link) fs.symlinkSync(value.link,file);
    else { fs.writeFileSync(file,value.file,'base64'); fs.chmodSync(file,value.mode); }
    fs.renameSync(file,path);
  } finally { fs.rmSync(dir,{recursive:true,force:true}); }
}
// A refusal after the seal (032-446) also leaves no directory a change made.
function prune(path) {
  const made = fs.mkdirSync(dirname(path),{recursive:true});
  return () => {
    for (let dir=dirname(path); made && dir.startsWith(made); dir=dirname(dir)) {
      try { fs.rmdirSync(dir); } catch (e) { if (e.code==='ENOTEMPTY' || e.code==='EEXIST') break; throw e; }
    }
  };
}
// Both writes of each temporary entry point go in the normal journal.
// A killed installer leaves shell callers on the side selected by current.
const seals = [], finish = [];
function seal(path,before,next) {
  if (stat(current) || !before?.file || !next?.file) return;
  const old = content(before), after = content(next);
  if (old.startsWith('#!/bin/sh') && after.startsWith('#!/bin/sh')) {
    const wait = path.endsWith('/hooks/run') ? 'exit 0' : "echo 'Squeal is switching versions; try again shortly.' >&2; exit 3";
    return regular(`#!/bin/sh
if kill -0 ${process.pid} 2>/dev/null && [ "$(date +%s)" -lt ${Math.floor(Date.now()/1000)+120} ]; then ${wait}; fi
if [ -x ${quote(exe)} ]; then
${after}
exit
fi
${old}`,before.mode);
  }
  if (path.endsWith('.mjs') && after.includes('spawnSync')) {
    const load = `await import('data:text/javascript;base64,${next.file}')`;
    const call = path.endsWith('/dist/runtime.mjs') ? `runRuntimeHook = (${load}).runRuntimeHook` : `${load}; globalThis.process.exit()`;
    return regular(`if (Date.now()<${Date.now()+120000}) try { globalThis.process.kill(${process.pid},0); globalThis.process.exit(0); } catch {}
if (globalThis.process.getBuiltinModule('fs').existsSync(${JSON.stringify(exe)})) { ${call} }
${old}`,before.mode);
  }
}
function change(path,before,next) {
  planned.changes.push({path,before,after:next});
  return ()=>{
    check(same(snapshot(path),before), 'changed during install: '+path);
    undo.push(prune(path));
    write(path,next);
    undo.push(()=>{ if (same(snapshot(path),next)) write(path,before); });
  };
}
function replace(path,before,next) {
  if (same(before,next)) return;
  const held = seal(path,before,next);
  if (held) seals.push(change(path,before,held));
  const group = held ? finish : changes;
  group.push(change(path,held || before,next));
}
function validOriginal(node) {
  if (node===null) return true;
  if (typeof node?.link==='string') return node.link && same(node,symlink(node.link));
  return typeof node?.file==='string' && Number.isInteger(node.mode) && node.mode>=0 && node.mode<=0o777 &&
    same(node,regular(Buffer.from(node.file,'base64'),node.mode));
}
// Any commit in the marketplace makes Codex install its plugin again, over our
// files (032-987), and stable's runtime renews and prunes its own data folder.
// A file there that equals the original we saved holds nothing of the user's.
// A folder that is gone needs no original back. Anything else was edited.
// Mirrors update/install/history.rs.
const reinstalled = (path,original,value) =>
  inPlugin(path) && !!original?.file && original.file===value?.file;
function loadHistory(before) {
  const active = snapshot(current);
  if (!before) {
    // Rust rollback restores the files and removes both shared markers.
    // Only the shell's immutable trees remain to be cleaned up.
    if (!active && records.has(current) && same(snapshot(launcher),records.get(launcher)?.original)) {
      for (const [path,r] of records) if (!r.files) records.delete(path);
    }
    return;
  }
  check(!before.link,'invalid rollback state');
  const state = JSON.parse(content(before));
  check(state.schemaVersion===1 && Array.isArray(state.originals) && validVersion.test(state.version),
    'invalid rollback state');
  check(same(active,symlink('versions/'+state.version)),'current does not match rollback state');
  const seen = new Set();
  for (const {path,original,installed} of state.originals) {
    const old = records.get(path);
    check(isAbsolute(path) && resolve(path)===path && ![current,history,OWNED].includes(path) &&
      !seen.has(path) && !old?.files && validOriginal(original),'invalid rollback record: '+path);
    seen.add(path);
    const value = snapshot(path);
    if (removed(path)) { records.delete(path); continue; }
    const shared = settingsRecord(path,original,value,old);
    if (shared) {
      const restored = fingerprint(value)===installed ? original : subtract(path,value,shared);
      records.set(path,{...shared,path,original:restored,value});
    } else {
      check(fingerprint(value)===installed || reinstalled(path,original,value),'modified since installation: '+path);
      records.set(path,{...old,path,original,value});
    }
  }
  check(seen.has(launcher),'missing launcher in rollback state');
  for (const [path,r] of records) {
    if (seen.has(path) || !r.value) continue;
    const value = snapshot(path);
    if (reinstalled(path,r.original,value)) r.value = value;
  }
  records.set(current,{path:current,original:null,value:active});
}
// Hash of the sorted `dist/path sha256\n` lines of the tagged 0.1.812
// packages. Keep only a complete, unmodified copy the user already had.
// A refreshed plugin and a pruned runtime are not durable rollback targets.
const previousDist = {
  'claude-code':'11a67faf443246f91ea1af5352f30497ec7d8a39a31a87e5ac31ef60484e9691',
  codex:'0b60175302ecde69add8a4c6bc7e341b67d82dd0c3f403ffc24ea6cfaa232f61',
  pi:'24ea49d8f5bc3ce3dfb5058ed193e8fc5bc235bd316b39bf1b7470291d9691b1',
  opencode:'f0a4821d43c2ab34c28891989adfe2f6ff708fd39b8151ae2f0679de3732aab0',
  antigravity:'337726a047e7d451d2b4b28bdd4dc0aa3233db9b9a70d9052d01f8a645b7eeb2'
};
function retain(dir,roles) {
  if (!stat(join(dir,'dist/cli/squeal.mjs'))?.isFile()) return false;
  const files = [];
  function collect(rel) {
    const parent = join(dir,rel);
    checkDirectory(parent);
    for (const entry of fs.readdirSync(parent,{withFileTypes:true})) {
      if (entry.name==='__pycache__') continue;
      const file = join(rel,entry.name);
      if (entry.isDirectory()) collect(file);
      else if (entry.isFile()) files.push(file);
    }
  }
  collect('dist');
  const parts = files.sort().map(path=>({path,data:fs.readFileSync(join(dir,path)),mode:path.startsWith('dist/cli/')?0o755:0o644}));
  const digest = hash(parts.map(f=>`${f.path} ${hash(f.data)}\n`).join(''));
  const name = Object.keys(previousDist).find(role=>previousDist[role]===digest);
  if (!name || roles.has(name)) return;
  const path = join(home,'rollback/0.1.812',name);
  tree(path,{dir,files:parts,retained:true});
  roles.add(name);
}
function saveTarget(before,version) {
  if (!stableRelease || version.includes('-')) return;
  const marker = join(home,'rollback-target'), pin = join(home,'rollback-pin');
  const from = before && JSON.parse(content(before)).version;
  replace(pin,snapshot(pin),null);
  if (from===version) return;
  let target = null;
  if (from) {
    const dir = join(home,'versions',from);
    const manifest = snapshot(join(dir,'bundle.json'));
    check(manifest?.file,'previous bundle manifest missing');
    const digest = hash(Buffer.from(manifest.file,'base64'));
    const recorded = records.get(dir)?.hashes?.['bundle.json'];
    check(!recorded || recorded===digest,'previous bundle manifest changed');
    target = from+' '+digest;
  } else {
    const roles = new Set();
    for (const dir of stableTrees) {
      if (dir.endsWith('/0.1.812') || dir===ANTIGRAVITY_PLUGIN || dirname(dir)===join(home,'rollback/0.1.812'))
        retain(dir,roles);
    }
    target = roles.size ? '0.1.812 '+[...roles].join(',') : 'none';
  }
  replace(marker,snapshot(marker),regular(target,0o600));
}
function saveHistory(before,version) {
  const originals = [];
  for (const [path,r] of records) {
    if (path===current || r.files || !Object.hasOwn(r,'value')) continue;
    originals.push({path,original:r.original,installed:fingerprint(r.value)});
  }
  // One text holds them all, and Node's longest has 512 MB (032-1229).
  const size = originals.reduce((sum,o)=>sum+(o.original?.file?.length ?? 0),0);
  const runtimes = originals.map(o=>/^(.*)\/[^/]+\/dist\/runtime\.mjs$/.exec(o.path)?.[1]).find(dir=>dir);
  check(size<=360<<20,'the old files that a rollback needs take '+Math.ceil(size/(1<<20))+' MB, and Squeal can keep 360 MB. No installed files were changed.'+
    (runtimes ? ' Close Codex, delete the folders of the oldest versions in '+runtimes+' and try again. Only a Codex conversation that began with one of them must then be started anew.' : ''));
  replace(history,before,regular(JSON.stringify({schemaVersion:1,version,originals}),0o600));
}
function manage(path,next,allow=false,before=snapshot(path)) {
  const old = records.get(path);
  if (old) check(same(old.value,before), 'modified since install: '+path);
  else check(!before || allow, 'refusing to overwrite '+path);
  records.set(path,{path,original:old ? old.original : before,value:next});
  if (same(before,next)) settled.add(path);
  replace(path,before,next);
}
// Harness loaders need a runnable default export, not the private factory.
// `squeal update` writes the same folder: keep these bytes equal to `entry` in
// update/harness.rs. An update runs the updater of the older version, so a new
// text there meets the folder of this version with the old one (032-1238).
function entrypoint(shim,path) {
  return `import { execFile } from "node:child_process";
import { promisify } from "node:util";
const run = promisify(execFile);
const bin = ${JSON.stringify(exe)};
${shim==='pi' ? `import { squealExtension } from "./shims/pi/index.mjs";
export default squealExtension(async ({ cwd, phase, by, signal }) => {
  const timeout = Math.max(100, Math.min(2000, by - Date.now()));
  try {
    const { stdout } = await run(bin, ["hook", "bind", "pi", "--phase", phase, cwd], {
      timeout, signal, encoding: "utf8",
    });
    const facts = JSON.parse(stdout);
    return facts ? { ...facts, process: [process.pid] } : null;
  } catch {
    return null;
  }
});
` : `const binDir = ${JSON.stringify(join(path,'bin'))};
import { squealPlugin } from "./shims/opencode/index.mjs";
async function bind(target, phase, timeout, signal) {
  const { stdout } = await run(bin, ["hook", "bind", "opencode", "--phase", phase, target], {
    timeout, signal, encoding: "utf8",
  });
  const binding = JSON.parse(stdout);
  return binding ? { ...binding, process: [process.pid] } : null;
}
export default {
  id: "squeal",
  async server(input) {
    const target = input?.directory || input?.worktree;
    if (!target) return {};
    let binding;
    try {
      binding = await bind(target, "prepare", 2000);
      if (binding === null) return {};
    } catch {
      binding = undefined; // Unavailable now: the next safe boundary resolves.
    }
    const resolve = async ({ phase, by, signal }) => {
      try {
        return await bind(target, phase, Math.max(100, Math.min(2000, by - Date.now())), signal);
      } catch {
        return null;
      }
    };
    try {
      return await squealPlugin({
        directory: input.directory, worktree: input.worktree, bin: binDir,
        binding, resolve, path: process.env.PATH ?? "",
      })(input);
    } catch {
      return {};
    }
  },
};
`}`;
}
function tree(path,bundle,shim) {
  const {dir,files,identity,desc} = bundle;
  const parts = files.filter(f=>!shim || f.path.startsWith('shims/client/') || f.path.startsWith(`shims/${shim}/`));
  if (shim) {
    const entry = './entry.mjs';
    const meta = shim==='pi' ? {pi:{extensions:[entry]}} : {exports:{'./server':entry}};
    parts.push({path:'entry.mjs',mode:0o644,data:entrypoint(shim,path)},
      {path:'package.json',mode:0o644,data:JSON.stringify({name:'squeal-'+shim,
        type:'module',version:identity.version,main:entry,...meta},null,2)},
      {path:'bin/squeal',mode:0o755,data:Buffer.from(launcherScript.file,'base64')});
  }
  const old = records.get(path);
  const names = parts.map(f=>f.path);
  const hashes = Object.fromEntries(parts.map(f=>[f.path,hash(f.data ?? fs.readFileSync(join(dir,f.path)))]));
  const modes = Object.fromEntries(parts.map(f=>[f.path,f.mode]));
  const record = {path,files:names,hashes,modes,bundle:!shim};
  checkDirectory(path);
  // A rollback of `squeal update` leaves the folders without their files.
  const bare = !old && stat(path) && hollow(path);
  if (stat(path) && !bare) {
    // `squeal update` writes these folders without a record of ours. Take one
    // over when each file is the verified release's or stands unchanged in the
    // shared history, there also with an older updater's text (032-1238).
    // A retained 0.1 package is its own source and proves nothing about itself.
    const listed = new Set(names.map(name=>join(path,name)).filter(file=>records.has(file)));
    check(old ? same(old.files,names) : !bundle.retained, 'unowned directory: '+path);
    // Older manifests knew only names. Adopt hashes only after comparison
    // against the independently verified release, never from installed bytes.
    check(!old?.hashes || same(old.hashes,hashes),'modified release: '+path);
    check(!old?.modes || same(old.modes,modes),'modified release: '+path);
    // Our record of the folder has no place for what stood there before.
    check(!kept(path).length, 'unowned directory: '+path);
    for (const f of parts) {
      const file = join(path,f.path);
      if (listed.has(file)) {
        const before = snapshot(file);
        check(same(records.get(file).value,before),'modified installed file: '+file);
        replace(file,before,regular(f.data ?? fs.readFileSync(join(dir,f.path)),f.mode));
        records.delete(file);
      } else check(ownedFile(record,f.path),'modified installed file: '+file);
    }
    records.set(path,record);
    return;
  }
  records.set(path,record);
  planned.made.push(path);
  changes.push(()=>{
    undo.push(prune(path));
    check(fs.realpathSync(dirname(path))===dirname(path), 'refusing indirect installation: '+path);
    const stage = room(dirname(path));
    try {
      for (const f of parts) {
        const to = join(stage,f.path);
        fs.mkdirSync(dirname(to),{recursive:true});
        if (f.data) fs.writeFileSync(to,f.data);
        else fs.copyFileSync(join(dir,f.path),to);
        fs.chmodSync(to,f.mode);
      }
      if (!shim && !bundle.retained) verify(stage,files,identity,desc);
      if (bare) empty(path);
      fs.renameSync(stage,path);
      undo.push(()=>fs.rmSync(path,{recursive:true,force:true}));
    } catch (e) { fs.rmSync(stage,{recursive:true,force:true}); throw e; }
  });
}
// The files here that `squeal update` replaced and keeps for its rollback. Not
// one that we wrote ourselves, by our own record of this folder: installed
// here, updated and installed again, all at one version (032-1238).
function kept(dir) {
  const ours = records.get(dir);
  return Array.from(records).filter(([file,{original}])=>{
    if (!original || !file.startsWith(dir+'/')) return false;
    const name = file.slice(dir.length+1);
    return !original.file || ours?.modes?.[name]!==original.mode ||
      ours.hashes?.[name]!==hash(Buffer.from(original.file,'base64'));
  });
}
// Nothing but folders, however deep.
function hollow(dir) {
  return fs.readdirSync(dir,{withFileTypes:true}).every(e=>e.isDirectory() && hollow(join(dir,e.name)));
}
// Walk from the root down: lstat of the leaf alone follows intermediate
// symlinks, including one that redirects back into the installation.
function checkDirectory(file) {
  check(isAbsolute(file) && resolve(file)===file,'unsafe installed path: '+file);
  const parent = dirname(file);
  if (parent===file) return;
  checkDirectory(parent);
  const info = stat(file);
  if (info) check(info.isDirectory() && fs.realpathSync(file)===file,'refusing to follow '+file);
}
function ownedFile({path,hashes,modes},name) {
  const file = join(path,name);
  check(file===path+'/'+name,'unsafe installed path: '+file);
  checkDirectory(dirname(file));
  const info = stat(file);
  return (
    info?.isFile() &&
    info.nlink===1 &&
    hashes?.[name]===hash(fs.readFileSync(file)) &&
    (!modes || modes[name]===(info.mode & 0o7777))
  );
}
// Quarantine verified files on their own filesystem. A later write (even
// the final ownership manifest) can fail: only discard backups after commit.
const cleanup = [];
function removeTree(record,matched) {
  const {path} = record;
  if (!matched.length) return;
  checkDirectory(path);
  const stage = room(path);
  undo.push(()=>fs.rmdirSync(stage));
  const dirs = new Set([path]);
  for (const [i,name] of matched.entries()) {
    if (!ownedFile(record,name)) continue;
    const file = join(path,name);
    const saved = join(stage,String(i));
    fs.renameSync(file,saved);
    undo.push(()=>fs.renameSync(saved,file));
    for (let dir=dirname(file); dir!==path; dir=dirname(dir)) dirs.add(dir);
  }
  cleanup.push(()=>{
    fs.rmSync(stage,{recursive:true});
    if (dirname(path)===join(home,'versions')) dirs.add(dirname(path));
    for (const dir of [...dirs].sort((a,b)=>b.length-a.length)) {
      try { fs.rmdirSync(dir); }
      catch (e) { if (!['ENOENT','ENOTEMPTY','EEXIST'].includes(e.code)) throw e; }
    }
  });
}
// A gate, when given, runs before the change at that index: after the
// switched files are sealed, before native becomes usable (032-446).
async function commit(gate,afterSwitch,processes) {
  const output = [...stable,...Array.from(records.values(),r=>{
    // Whole-config backups belong only to the shared, mode-0600 history.
    const owned = r.edits ? {...r,value:undefined,original:undefined} : r;
    return 'native '+JSON.stringify(owned);
  })];
  replace(OWNED,snapshot(OWNED),output.length ? regular(output.join('\n')+'\n',0o600) : null);
  const bare = prune(pending);
  const size = planned.changes.reduce((sum,c)=>sum+(c.before?.file?.length ?? 0)+(c.after?.file?.length ?? 0),0);
  let plan = {schemaVersion:1,pid:process.pid,temp,...planned};
  const journal = made => write(pending,regular(JSON.stringify({...plan,made}),0o600));
  try {
    if (size>large) plan = store(plan);
    if (seals.length) journal([]);
    for (const apply of seals) apply();
    if (processes) {
      if (processes.some(p=>p.kind==='TS daemon')) await drain(true,processes);
      afterSwitch = await stop(processes);
    }
    journal(planned.made);
    for (const [i,apply] of changes.entries()) {
      if (i===gate) await drain(false);
      apply();
    }
    if (gate>=changes.length) await drain(false);
    for (const apply of finish) apply();
    if (afterSwitch) await afterSwitch();
  }
  catch (e) {
    for (const restore of [...undo.reverse(),()=>{ recover(); bare(); }]) {
      try { restore(); } catch (error) {
        console.error('restore failed: '+error.message);
        if (e===changed) e = Error(e.message);
      }
    }
    throw e;
  }
  for (const finish of cleanup) finish();
  settle();
}

// Config files belong to the user. Record just the array elements we
// supplied (and the Pi sources we displaced), not a copy of their settings.
// JSON.parse merges duplicate keys and rounds numbers. Compare the exact
// decimal before and after printing; accept changes of notation like 1e2 to 100.
function decimal(token) {
  const [mantissa,exponent='0'] = token.replace(/^-/,'').split(/[eE]/);
  const [whole,fraction=''] = mantissa.split('.');
  const digits = whole+fraction;
  let end = digits.length;
  while (end && digits[end-1]==='0') end--;
  const power = end ? Number(exponent)+whole.length-end : 0;
  return (token.startsWith('-')?'-':'')+digits.slice(0,end).replace(/^0+/,'')+'e'+power;
}
function lossless(path,raw,doc) {
  // In valid JSON each colon outside a string means one member. Duplicates
  // can only lower this count, including keys spelled with different escapes.
  const token = /"(?:[^"\\]|\\.)*"|:|-?[0-9][0-9.eE+-]*/g;
  let keys = 0;
  for (const [part] of raw.matchAll(token)) {
    if (part===':') keys++;
    else if (part[0]!=='"') {
      const n = Number(part);
      check(Number.isFinite(n) && decimal(part)===decimal(String(n)),
        path+': cannot preserve a number; use an exact value or quote it as a string, then retry');
    }
  }
  for (const [part] of JSON.stringify(doc).matchAll(token)) if (part===':') keys--;
  check(keys===0,path+': duplicate JSON keys; remove the duplicates and retry');
}
function document(path,node) {
  check(!node?.link, 'refusing to replace config symlink: '+path);
  let raw,doc;
  try {
    raw = node ? new TextDecoder('utf-8',{fatal:true,ignoreBOM:true}).decode(Buffer.from(node.file,'base64')) : '{}';
    doc = JSON.parse(raw);
  } catch { throw Error('invalid JSON: '+path); }
  lossless(path,raw,doc);
  check(doc && typeof doc==='object' && !Array.isArray(doc),'invalid config: '+path);
  return doc;
}
function settingsFile(doc,before) {
  const raw = before ? content(before) : '{\n}\n';
  const indent = raw.trimEnd().includes('\n') ? 2 : undefined;
  return regular(JSON.stringify(doc,null,indent)+(raw.endsWith('\n')?'\n':''),before?.mode ?? 0o600);
}
// Older Rust installers only recorded the original document. Their entries
// point at current, including after a Rust upgrade of a shell installation.
function settingsRecord(path,original,value,old) {
  const pi = path===join((env.PI_CODING_AGENT_DIR || join(HOME,'.pi/agent')).replace(/^~(?=\/|$)/,()=>HOME),'settings.json');
  if (!pi && path!==join(env.XDG_CONFIG_HOME || join(HOME,'.config'),'opencode/opencode.json')) return old?.edits && old;
  const key = pi?'packages':'plugin';
  const base = pi?PI_HOME:OPENCODE_HOME;
  const target = (pi?'':'file:')+join(base,'current');
  const source = item => typeof item==='string'?item:pi?item?.source:item?.[0];
  const items = document(path,value)[key];
  // A shell installation names the versioned Pi tree. Keep the options
  // the user added to that registration, just as for Rust's current link.
  const added = old?.edits?.find(e=>e.key===key)?.added ?? [];
  const item = Array.isArray(items) && (items.find(x=>source(x)===target) ||
    items.find(x=>source(x) && added.some(a=>source(x)===source(a))));
  if (!item) return old?.edits ? old : {edits:[],created:!original};
  const prior = document(path,original)[key];
  const removed = Array.from((prior??[]).entries()).filter(([,v])=>{
    const src = source(v);
    return typeof src==='string' && (pi ? dirname(resolve(dirname(path),src))===base : src.startsWith('file:') && dirname(src.slice(5))===base);
  });
  if (removed.length) {
    const src = source(removed[0][1]);
    removed[0][1] = typeof item==='string'?src:pi?{...item,source:src}:[src,...item.slice(1)];
  }
  return {edits:[{group:null,key,created:!prior,added:[item],removed}],created:!original};
}
function unregister(doc,record) {
  const present = new Map();
  for (const {group,key,added,removed,created} of record.edits) {
    const parent = group ? doc[group] : doc;
    if (!parent || !Array.isArray(parent[key])) continue;
    const items = parent[key];
    // Secondary OpenCode documents have only an edit record. A user
    // adding tuple options does not change the installed source.
    const source = x=>Array.isArray(x)?x[0]:x;
    let tuple;
    for (const item of added) {
      const at = items.findIndex(x=>same(x,item) ||
        (key==='plugin' && typeof source(item)==='string' && source(x)===source(item)));
      if (at>=0) {
        const [live] = items.splice(at,1);
        if (key==='plugin' && Array.isArray(live)) tuple = live;
        if (!present.has(key)) present.set(key,[]);
        present.get(key).push(live);
      }
    }
    if (!present.has(key)) continue;
    for (const [index,item] of removed) {
      const restored = tuple ? [source(item),...tuple.slice(1)] : item;
      tuple = undefined;
      if (!items.some(x=>same(x,restored))) items.splice(index,0,restored);
    }
    if (created && !items.length) delete parent[key];
    if (group && record.newGroup && !Object.keys(parent).length) delete doc[group];
  }
  return present;
}
function subtract(path,before,record) {
  const doc = document(path,before);
  if (!unregister(doc,record).size) return before;
  return record.created && !Object.keys(doc).length ? null : settingsFile(doc,before);
}
function config(path,group,fill) {
  const before = snapshot(path);
  const doc = document(path,before);
  const old = records.get(path);
  if (old && Object.hasOwn(old,'value')) check(same(old.value,before),'changed during install: '+path);
  const present = old?.edits && unregister(doc,old);
  if (present && !present.size) return;
  const edits = [];
  const newGroup = group && !Object.hasOwn(doc,group);
  if (newGroup) doc[group] = {};
  const parent = group ? doc[group] : doc;
  check(parent && typeof parent==='object' && !Array.isArray(parent),'invalid config: '+path);
  fill((key,values,remove=()=>false,match=same)=>{
    if (present && !present.has(key)) return;
    // Several commands can share one hook event. Do not revive a single
    // deleted command just because another is still present.
    if (present && group) values = values.filter(item=>present.get(key).some(x=>match(x,item)));
    const created = !Object.hasOwn(parent,key);
    const items = created ? [] : parent[key];
    check(Array.isArray(items),'expected array '+key+' in '+path);
    const removed = Array.from(items.entries()).filter(([,item])=>remove(item));
    if (key==='packages') {
      const prior = present?.get(key)?.[0] ?? removed[0]?.[1];
      if (prior?.source) values = values.map(source=>({...prior,source}));
    }
    const added = values.filter(item=>!items.some(x=>match(x,item)));
    if (!added.length && !removed.length) return;
    parent[key] = [...items.filter(x=>!remove(x)),...added];
    edits.push({group,key,created,removed,added});
  });
  if (!edits.length) return;
  const value = settingsFile(doc,before);
  const original = old && Object.hasOwn(old,'original') ? old.original : before;
  records.set(path,{path,edits,newGroup,created:old?.created ?? !before,original,value});
  replace(path,before,value);
}
// Never rewrite JSONC. Match strings first so URLs and punctuation in specs survive.
function opencode_jsonc_has(raw,entry,listed) {
  const literal = /"(?:\\[\s\S]|[^"\\])*"|'(?:\\[\s\S]|[^'\\])*'|\/\/[^\r\n]*|\/\*[\s\S]*?(?:\*\/|$)/g;
  const clean = raw
    .replace(literal, s=>s[0]==='/' ? ' ' : s)
    .replace(/"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|,(?=\s*[\]}])/g, s=>s===',' ? '' : s);
  try { return listed(JSON.parse(clean)); }
  catch (e) {
    if (!(e instanceof SyntaxError)) throw e;
  }
  // Even a truncated file can have complete entries. Inspect only root plugin
  // elements, looking one token into a tuple before skipping its contents.
  const tokens = (raw.match(new RegExp(literal.source + String.raw`|[\w$]+|\S`, 'g')) || [])
    .filter(t=>!t.startsWith('//') && !t.startsWith('/*'));
  function decoded(t) {
    if (t?.[0]!=="'" && t?.[0]!=='"') return;
    // Translate quote escapes in pairs so an escaped backslash stays escaped.
    if (t[0]==="'" || t.includes("\\'")) {
      const body = t.slice(1,-1).replace(/\\[\s\S]|"/g, s=>s==="\\'" ? "'" : s==='"' ? '\\"' : s);
      t = '"'+body+'"';
    }
    try { return JSON.parse(t); }
    catch (e) { if (!(e instanceof SyntaxError)) throw e; }
  }
  if (tokens[0]!=='{') return false;
  const stack = ['{'];
  let plugin = false;
  for (let i=1; i<tokens.length && stack.length; i++) {
    const t = tokens[i], prev = tokens[i-1];
    if (t==='"' || t==="'") break; // Unterminated string.
    if (stack.length===1 && t==='[') {
      const key = tokens[i-2];
      plugin = (tokens[i-3]==='{' || tokens[i-3]===',') && prev===':' &&
        (key==='plugin' || decoded(key)==='plugin');
    }
    if (plugin && stack.length===2 && (prev==='[' || prev===',')) {
      if (decoded(t==='[' ? tokens[i+1] : t)===entry) return true;
    }
    if (t==='{' || t==='[') stack.push(t);
    if (t==='}' || t===']') {
      if (stack.pop()!==(t==='}' ? '{' : '[')) break;
      if (stack.length===1) plugin = false;
    }
  }
  return false;
}
function opencode_add(link) {
  const dir = join(env.XDG_CONFIG_HOME || join(HOME,'.config'),'opencode');
  const names = ['opencode.json','opencode.jsonc','config.json'].map(n=>join(dir,n));
  const entry = 'file:'+link;
  const listed = doc => Array.isArray(doc?.plugin) && doc.plugin.some(x=>(Array.isArray(x)?x[0]:x)===entry);
  let file;
  for (const path of names) {
    if (!stat(path)) continue;
    const raw = text(path);
    let doc;
    try { doc = JSON.parse(raw); }
    catch (e) {
      if (!(e instanceof SyntaxError)) throw e;
      if (opencode_jsonc_has(raw,entry,listed)) return;
      continue;
    }
    if (!doc || typeof doc!=='object' || Array.isArray(doc)) continue;
    if (listed(doc)) return;
    file ??= path;
  }
  // Leave commented JSONC intact and create the primary file if free.
  check(file || !stat(names[0]),'no parseable OpenCode config in '+dir);
  config(file || names[0],null,add=>add('plugin',[entry]));
}
// 032-949: a container can mount the plugin without the native installation.
// Never run the old TypeScript code against a switched store. Claude's
// cached SubagentStart command also names session-start.mjs.
const missingNative = `SQUEAL · The native program is missing. Mount ${home.replace(/[\r\n]/g,' ')} at the same path or install Squeal in the container.`;
const missingHook = agy => JSON.stringify(agy ? {injectSteps:[{systemMessage:{systemMessage:missingNative}}]} :
  {hookSpecificOutput:{hookEventName:'SessionStart',additionalContext:missingNative}});
const nativeExec = `[ -x ${quote(exe)} ] && exec ${quote(exe)} "$@"
if [ "$1" != hook ]; then
  printf '%s\\n' ${quote(missingNative)} >&2
  exit 1
fi
[ "$3" = session-start ] || exit 0
case "$2" in
  claude-code)
    if [ ! -t 0 ] && grep -q '"SubagentStart"'; then exit 0; fi
    printf '%s\\n' ${quote(missingHook(false))} ;;
  antigravity) printf '%s\\n' ${quote(missingHook(true))} ;;
esac
`;
const launcherText = body => regular(`#!/bin/sh\n# squeal-launcher format 11\n${body}`,0o755);
const launcherScript = launcherText(nativeExec);
// Codex trusts its plugin by a hash of every file there. A change of this
// launcher, of codexForwarder or of Codex's hook commands makes every user
// approve the hooks again: see test/fixtures/codex-trusted/README.md.
const codexLauncher = launcherText(`exec ${quote(exe)} "$@"\n`);
function recognizedLauncher(bytes) {
  if (bytes.includes(0)) return false;
  // Match history.rs: marked launchers can exceed 8 KiB. Decode only
  // complete lines in the 16 KiB head, preserving a BOM as data.
  let head = bytes.subarray(0,16*1024);
  if (head.length<bytes.length) head = head.subarray(0,head.lastIndexOf(10)+1);
  let script;
  try { script = new TextDecoder('utf-8',{fatal:true,ignoreBOM:true}).decode(head); }
  catch { return false; }
  const lines = script.replace(/\r?\n$/,'').split(/\r?\n/);
  const shebang = lines[0]==='#!/bin/sh';
  if (/^# squeal-launcher format \d+$/.test(lines[shebang ? 1 : 0])) return true;
  if (!shebang || bytes.length>8192) return false;
  lines.shift();
  const commands = lines.filter(line=>!/^[ \t]*(?:#|$)/.test(line));
  if (!commands.length || commands.at(-1)!==lines.at(-1)) return false;
  if (commands.length===1)
    return commands[0]==='exec node --disable-warning=ExperimentalWarning "$(dirname "$0")/../dist/cli/squeal.mjs" "$@"';
  if (commands[0]!=='cli=squeal' || commands[1]!=='[ "${1-}" = ps ] && cli=ps') return false;
  if (commands.length===3)
    return commands[2]==='exec node --disable-warning=ExperimentalWarning "$(dirname "$0")/../dist/cli/$cli.mjs" "$@"';
  // Spec 025 (9a8504f0a4): the plugins differ only in comments. Pin all
  // commands, including the proxy and compile-cache blocks, not just the exec.
  return hash(commands.join('\n'))==='e7b31a80ea1ea0a6a58f601b222f75dc631665368494c8e0bba08b6f73fa700d';
}
function manageLauncher(path,script=launcherScript) {
  const old = snapshot(path);
  manage(path,script,old?.file && recognizedLauncher(Buffer.from(old.file,'base64')),old);
}
function pluginLaunchers(dir,script) {
  for (const name of ['squeal','squeal-launcher']) {
    const path = join(dir,'bin',name);
    if (path!==launcher && stat(path)?.isFile()) manageLauncher(path,script);
  }
}
function children(path) {
  if (!stat(path)) return [];
  checkDirectory(path);
  return fs.readdirSync(path,{withFileTypes:true}).filter(d=>d.isDirectory()).map(d=>join(path,d.name));
}
// All ten Codex adapters share a bundle body. Pin both shipped bodies
// (1.0.0, 1.0.1+) and the exact per-event trailer, not just a marker.
function codexAdapter(source,event) {
  const trailer = `// squeal-adapter-hook:${event}\nawait runAdapterHook("${event}");\n`;
  if (!source.endsWith(trailer)) return false;
  const body = hash(source.slice(0,-trailer.length));
  return body==='29fdee917e90164b2503c34bb18d455893902d3744ff8b598167628cf4a2a7ff' ||
    body==='066ca69e00b2ab1a9701fcac40794fedd61ee9531b48558cb90f240f413c05c1';
}
// Codex hashes its plugin folder and renews it at any marketplace commit
// (032-987). Leave it as shipped where its adapter hands over by itself: it
// loads dist/runtime.mjs of the selected runtime from Codex's data folder,
// which Codex neither hashes nor renews. A session keeps the runtime it
// started with, so every tree there gets the native one.
// Mirrors update/codex.rs, byte for byte.
const codexRuntime = regular(`// Written by Squeal's native installation, which puts the original back on rollback.
import { spawnSync } from 'node:child_process';
export async function runRuntimeHook(name, stdin, env) {
  process.exitCode = spawnSync(${JSON.stringify(exe)}, ['hook', 'codex', name], {
    input: stdin,
    env: { ...env, PLUGIN_ROOT: env.SQUEAL_ADAPTER_ROOT },
    stdio: ['pipe', 'inherit', 'inherit'],
  }).status ?? 1;
}
`);
const parsed = path => { try { return JSON.parse(text(path)); } catch {} };
const plainVersion = v => typeof v==='string' && /^\d+\.\d+\.\d+$/.test(v);
const newer = (a,b) => {
  const [x,y] = [a,b].map(v=>v.split('.').map(Number));
  const at = x.findIndex((n,i)=>n!==y[i]);
  return at>=0 && x[at]>y[at];
};
// The adapter's own choice for a new session: the selected runtime, unless
// it is incomplete or older than the plugin's seed.
function codexSelected(dir,data) {
  const seed = parsed(join(dir,'seed/runtime.json'))?.version;
  const version = parsed(join(data,'runtime/current.json'))?.version;
  if (!plainVersion(seed) || !plainVersion(version) || newer(seed,version)) return;
  const root = join(data,'versions',version);
  const manifest = parsed(join(root,'runtime.json'));
  const whole = manifest?.version===version && manifest.files?.['dist/runtime.mjs'] &&
    Object.keys(manifest.files).every(f=>stat(join(root,f))?.isFile());
  return whole ? root : undefined;
}
// A plugin whose hooks never ran has no runtime to put ours in. Publish its
// seed, as its adapter does at the first hook (spec 002 D9). It stays after a
// rollback: stable's first hook would have made the same.
function codexSeed(dir,data) {
  const from = join(dir,'seed');
  const seed = parsed(join(from,'runtime.json'));
  const chosen = join(data,'runtime/current.json');
  if (!plainVersion(seed?.version) || stat(chosen)) return;
  const files = [['runtime.json',{mode:0o644}],...Object.entries(seed.files ?? {})];
  const whole = files.every(([name,f])=>{
    const node = stat(join(from,name))?.isFile() && snapshot(join(from,name));
    return node && (!f.sha256 || hash(Buffer.from(node.file,'base64'))===f.sha256);
  });
  if (!whole) return;
  const root = join(data,'versions',seed.version);
  checkDirectory(root);
  if (!stat(root)) {
    fs.mkdirSync(dirname(root),{recursive:true});
    const stage = room(dirname(root));
    try {
      for (const [name,{mode}] of files) write(join(stage,name),{...snapshot(join(from,name)),mode});
      fs.chmodSync(stage,0o755);
      fs.renameSync(stage,root);
    } finally { fs.rmSync(stage,{recursive:true,force:true}); }
  }
  write(chosen,regular(JSON.stringify({schema:1,version:seed.version})+'\n'));
}
// The 0.2 runtime and Claude plugin already defer to current. Rewriting
// those files would put disposable cache paths into the rollback journal.
function forwarding(dir) {
  return stat(join(dir,'dist/native.mjs'))?.isFile() && stat(join(dir,'dist/install.sh'))?.isFile();
}
function codexRuntimes(data,selected) {
  let native = true;
  for (const root of children(join(data,'versions'))) {
    if (forwarding(root)) continue;
    const path = join(root,'dist/runtime.mjs');
    const before = snapshot(path);
    if (!before) continue;
    if (!same(before,codexRuntime)) native = false;
    const shipped = parsed(join(root,'runtime.json'))?.files?.['dist/runtime.mjs']?.sha256;
    const known = records.has(path) || same(before,codexRuntime) ||
      before.file && hash(Buffer.from(before.file,'base64'))===shipped;
    check(known || root!==selected,'refusing to overwrite '+path);
    if (!known) continue;
    // Ours without a record: stable's bytes are lost. Without the file its
    // adapter goes back to the plugin's seed, and renews itself from there.
    const lost = !records.has(path) && same(before,codexRuntime);
    manage(path,codexRuntime,true,before);
    if (lost) records.get(path).original = null;
  }
  return native;
}
// The files that earlier betas wrote into the plugin go back to Codex's own.
let codexApproval = false;
const approveCodex = "Codex runs Squeal's hooks after you approve them once more: start codex and enter /hooks. Later updates keep them.";
function codexPlugin(dir,events,native) {
  for (const [path,r] of records) {
    if (!path.startsWith(dir+'/') || path===join(dir,'hooks/hooks.json')) continue;
    const actual = snapshot(path);
    check(same(actual,r.value),'modified since installation: '+path);
    replace(path,actual,r.original);
    records.delete(path);
    codexApproval = true;
  }
  // An adapter that started after every runtime was native runs no TS code.
  if (native) for (const event of events) settled.add(join(dir,'dist',event+'.mjs'));
}
function codexForwarder(dir,event) {
  const path = join(dir,'dist',event+'.mjs');
  const before = snapshot(path);
  if (!before) return;
  // Match update/harness.rs, including its JSON-quoted executable path.
  const code = `import { spawnSync } from 'node:child_process';
process.exitCode = spawnSync(${JSON.stringify(exe)}, ['hook','codex','${event}'], {stdio:'inherit'}).status ?? 1;
`;
  const source = before.file && content(before);
  manage(path,regular(code),source && (source===code || codexAdapter(source,event)),before);
}
// A Claude session keeps the hook commands it loaded at start, each one
// <plugin>/hooks/run node ... /dist/<event>.mjs, so a new hooks.json alone
// let an open session start a TS daemon after the switch (032-428). Point
// the shipped runners at the native hook as update/harness.rs does. Accept
// only shipped bodies, including the native guard (032-1170), and keep
// their shared --if-squeal guard, taken from the shipped original.
const claudeRunners = new Set(['ae33544332cb950de89c313d3440f496074c4cbf62ff18f574eb2ef4c06df18d',
  'fd29401319da036e0297483cc057a15535cd11b9bb5fa125b89d4b0d044c679f',
  '19ed6faae136b93a732c92a7dd4a2dfc0e9520f13c93b0471bf7bf060fc1612c',
  'c31ae52e156ba46590fc2f9c70c254a2e302c03310dd1aa07040ea01af030ec8',
  '421380b53fdf84aa5496ce3bb323dac4fbc2cd016b1d69e401f3ba5d139b5ad5']);
function claudeRunner(dir) {
  const path = join(dir,'hooks/run');
  const before = snapshot(path);
  if (!before) return;
  const original = records.get(path)?.original ?? before;
  const shipped = original?.file && claudeRunners.has(hash(Buffer.from(original.file,'base64')));
  check(shipped,'unrecognized Squeal plugin hooks: '+path);
  const body = content(original);
  const guard = body.slice(0,body.indexOf('\nfi\n')+4);
  manage(path,regular(`${guard}# Native hook
[ "$#" -gt 0 ] || exit 0
for arg do :; done
case "$arg" in
  *.mjs) event=\${arg##*/}; set -- hook claude-code "\${event%.mjs}" ;;
  *) exit 0 ;;
esac
${nativeExec}`,0o755),true,before);
}
function hooks(name,version) {
  const wrapper = join(home,'hooks',name);
  manage(wrapper,regular(`#!/bin/sh\nexec ${quote(exe)} hook ${name} "$@"\n`,0o755));
  const claude = name==='claude-code';
  const agy = name==='antigravity';
  const events = agy ? ['SessionStart','PreInvocation','PreToolUse','Stop'] :
    ['SessionStart','UserPromptSubmit','SubagentStart','SubagentStop','PreToolUse','Stop','SessionEnd',
      ...(claude ? ['PostToolBatch'] : ['PostToolUse','Interrupt'])];
  const declarations = {};
  const actions = [];
  for (const event of events) {
    const nativeEvent = claude ? ({SubagentStart:'SessionStart',SubagentStop:'Stop'}[event] || event) : event;
    const commands = [nativeEvent.replace(/[A-Z]/g,c=>'-'+c.toLowerCase()).slice(1)];
    if (event==='Stop') commands.push('stop-slow');
    if (claude && ['SessionStart','UserPromptSubmit','Stop'].includes(event)) commands.push('waiter');
    actions.push(...commands);
    declarations[event] = commands.map(action=>{
      const timeout = ['stop-slow','waiter'].includes(action) ? 3600 :
        agy && event==='PreToolUse' ? 5 : !claude && ['Interrupt','SessionEnd'].includes(event) ? 3 : 2;
      const warn = event==='SessionStart' && action==='session-start' ? `printf '%s\\n' ${quote(missingHook(agy))}; ` : '';
      const guard = claude || agy ? `if [ ! -x ${quote(wrapper)} ]; then ${warn}exit 0; fi; ` : '';
      const handler = {command:guard+quote(wrapper)+' '+action,timeout};
      if (agy) {
        if (event!=='PreToolUse') return handler;
        const matcher = 'write_file|edit_file|write_to_file|replace_file_content|multi_replace_file_content|run_command';
        return {matcher,hooks:[handler]};
      }
      handler.type='command';
      if (action==='waiter') handler.asyncRewake=true;
      return {hooks:[handler]};
    });
  }
  if (agy) {
    for (const dir of [ANTIGRAVITY_PLUGIN,ANTIGRAVITY_DATA,...children(join(ANTIGRAVITY_DATA,'versions'))]) {
      stableTree(dir);
      pluginLaunchers(dir);
    }
    const manifest = join(ANTIGRAVITY_PLUGIN,'plugin.json');
    const installed = stat(manifest) && JSON.parse(text(manifest)).name==='squeal';
    check(!stat(manifest) || installed,'not a Squeal plugin: '+manifest);
    if (!installed || records.has(manifest) || stableRelease) {
      const meta = installed ? JSON.parse(text(manifest)) : {name:'squeal',displayName:'Squeal'};
      manage(manifest,regular(json({...meta,version})),installed);
    }
    const path = join(ANTIGRAVITY_PLUGIN,'hooks.json');
    manage(path,regular(json({squeal:declarations})),installed && stat(path) && text(path).includes('./dist/session-start.mjs'));
    return;
  }
  const root = claude ? env.CLAUDE_CONFIG_DIR || join(HOME,'.claude') : env.CODEX_HOME || join(HOME,'.codex');
  // An installed TS plugin must not register alongside the native hooks.
  // Switch only Squeal's own declarations, restoring them on rollback.
  const named = join(root,'plugins');
  const plugins = claude && stat(named) ? fs.realpathSync(named) : named;
  const cache = children(join(plugins,'cache/hearsay/squeal'));
  const data = join(plugins,'data/squeal-hearsay');
  if (!claude) for (const dir of cache) codexSeed(dir,data);
  const dirs = new Set([...cache,data,...children(join(data,'versions'))]);
  const registry = join(plugins,'installed_plugins.json');
  if (claude && stat(registry)) {
    for (const {installPath} of JSON.parse(text(registry)).plugins?.['squeal@hearsay'] ?? []) {
      if (typeof installPath!=='string' || !isAbsolute(installPath) || !stat(installPath)) continue;
      const real = fs.realpathSync(installPath);
      if (real.startsWith(plugins+'/')) { stableTree(installPath); dirs.add(real); }
    }
  }
  const selected = claude ? new Map() : new Map(cache.map(dir=>[dir,codexSelected(dir,data)]).filter(([,root])=>root));
  const native = selected.size>0 && codexRuntimes(data,[...selected.values()][0]);
  for (const dir of dirs) {
    if (forwarding(dir)) continue;
    stableTree(dir);
    if (named!==plugins) stableTree(named+dir.slice(plugins.length));
    if (selected.has(dir)) { codexPlugin(dir,actions,native); continue; }
    pluginLaunchers(dir,claude ? launcherScript : codexLauncher);
    if (claude) claudeRunner(dir);
  }
  let replaced = false;
  for (const dir of cache) {
    if (claude && forwarding(dir)) { replaced=true; continue; }
    const path = join(dir,'hooks/hooks.json');
    const r = records.get(path);
    if (!claude && r) {
      // beta.1 and beta.2 replaced the literal commands Codex trusts. Restore
      // them in the same transaction as the adapters, then leave them unowned.
      const actual = snapshot(path);
      check(same(actual,r.value), 'modified since install: '+path);
      check(actual?.file && fs.realpathSync(path)===path && r.original?.file && validOriginal(r.original) &&
        content(r.original).includes('/dist/session-start.mjs'), 'unrecognized Squeal plugin hooks: '+path);
      replace(path,actual,r.original);
      records.delete(path);
    } else {
      if (!stat(path)) continue;
      check(fs.realpathSync(path)===path && (r || text(path).includes('/dist/session-start.mjs')),
        'unrecognized Squeal plugin hooks: '+path);
    }
    if (claude) manage(path,regular(json({hooks:declarations})),true);
    else if (!selected.has(dir)) for (const action of actions) codexForwarder(dir,action);
    replaced = true;
  }
  if (!replaced) config(join(root,claude?'settings.json':'hooks.json'),'hooks',add=>{
    for (const [event,entries] of Object.entries(declarations)) add(event,entries);
  });
}
function integrations(v,bundle) {
  const version = bundle.identity.version;
  const selected = v.claude || v['claude-code'] || v.codex || v.antigravity || v.pi || v.opencode;
  // An old updater can call --pi, --opencode and --antigravity separately.
  // Switch every installed tool together, but a plugin-only update must not
  // register a new integration just because its command is on PATH.
  const installed = name => {
    if (name==='pi') return stat(PI_HOME);
    if (name==='opencode') return stat(join(OPENCODE_HOME,'current'));
    if (name==='antigravity') return stat(join(ANTIGRAVITY_PLUGIN,'plugin.json'));
    const base = name==='codex' ? env.CODEX_HOME || join(HOME,'.codex') : env.CLAUDE_CONFIG_DIR || join(HOME,'.claude');
    const plugins = join(base,'plugins');
    return stat(join(plugins,'cache/hearsay/squeal')) || stat(join(plugins,'data/squeal-hearsay')) ||
      (name==='claude-code' && parsed(join(plugins,'installed_plugins.json'))?.plugins?.['squeal@hearsay']);
  };
  const use = (name,...tools) => v[name] || (stableRelease && installed(name)) ||
    (!v.bootstrap && !selected && tools.some(available));
  if (v.claude || use('claude-code','claude')) hooks('claude-code',version);
  if (use('codex','codex')) hooks('codex',version);
  if (use('antigravity',env.SQUEAL_ANTIGRAVITY_BIN || 'agy','antigravity')) hooks('antigravity',version);
  // Each of them stands in the way after that rollback, so name them together.
  const taken = [['pi',PI_HOME],['opencode',OPENCODE_HOME]].filter(([name])=>use(name,name))
    .map(([,base])=>join(base,version)).filter(dir=>stat(dir)?.isDirectory() && !hollow(dir) && kept(dir).length);
  check(!taken.length, `unowned directory: ${taken.join(', ')}: squeal update keeps your earlier files there for its rollback. `+
    '`squeal update --rollback` puts them back; then move each directory named here elsewhere and retry.');
  if (use('pi','pi')) {
    children(PI_HOME).forEach(stableTree);
    const path = join(PI_HOME,version);
    tree(path,bundle,'pi');
    const dir = (env.PI_CODING_AGENT_DIR || join(HOME,'.pi/agent')).replace(/^~(?=\/|$)/,()=>HOME);
    config(join(dir,'settings.json'),null,add=>add('packages',[path],item=>{
      const source = typeof item==='string'?item:item?.source;
      if (typeof source!=='string') return false;
      const old = resolve(dir,source);
      return old!==path && dirname(old)===PI_HOME && stat(join(old,'dist/cli/squeal.mjs'))?.isFile();
    }));
  }
  if (use('opencode','opencode')) {
    children(OPENCODE_HOME).forEach(stableTree);
    const link = join(OPENCODE_HOME,'current');
    tree(join(OPENCODE_HOME,version),bundle,'opencode');
    manage(link,symlink(version),stat(link)?.isSymbolicLink());
    opencode_add(link);
  }
}

async function run() {
  const bool = {type:'boolean'};
  const {values:v} = parseArgs({args:process.argv.slice(2,-1),options:{
    bootstrap:bool,native:bool,prerelease:bool,version:{type:'string'},'release-source':{type:'string'},
    yes:{...bool,short:'y'},rollback:bool,uninstall:bool,recover:bool,
    claude:bool,'claude-code':bool,codex:bool,antigravity:bool,pi:bool,opencode:bool
  }});
  check([HOME,home,launcher,OWNED,PI_HOME,OPENCODE_HOME,ANTIGRAVITY_PLUGIN,ANTIGRAVITY_DATA].every(isAbsolute),
    'absolute installation paths required');

  check(![...records.keys()].some(path=>path.endsWith('/current') && path!==current && path!==join(OPENCODE_HOME,'current') && path!==join(PI_HOME,'current')),
    'installation paths have changed; use the original SQUEAL_NATIVE_HOME and XDG directories');
  check(!(v.uninstall && v.rollback) && (!(v.uninstall || v.rollback) || !(v.version || v.prerelease || v.native)),
    'choose just one of install, rollback or uninstall');
  if (v.recover) return;
  const rolledBack = () => console.log('Restart open harness sessions.');
  if (v.rollback && recovered && !stat(current)) return rolledBack();
  const before = snapshot(history);
  loadHistory(before);
  const previous = records.get(launcher);
  const active = records.has(current);
  if (v.rollback && stableRelease && before && !JSON.parse(content(before)).version.includes('-')) {
    // The Rust command verifies and selects exactly one previous version.
    execFileSync(exe,['update','--rollback'],{stdio:'inherit'});
    return;
  }
  if (v.rollback || v.uninstall) {
    check(!v.rollback || previous?.original, 'no previous TypeScript installation to restore');
    for (const [path,r] of records) {
      if (r.files) continue;
      const actual = snapshot(path);
      if (r.edits && !Object.hasOwn(r,'value')) {
        if (actual) replace(path,actual,subtract(path,actual,r));
        records.delete(path);
        continue;
      }
      check(same(actual,r.value), 'modified since installation: '+path);
      replace(path,actual,r.original);
      records.delete(path);
    }
    replace(history,before,null);
    if (v.uninstall) for (const name of ['rollback-pin','rollback-target']) {
      const marker=join(home,name);
      replace(marker,snapshot(marker),null);
    }
    for (const [path,r] of records) {
      const matched = r.files.filter(name=>ownedFile(r,name));
      if (!v.rollback || !r.bundle) {
        if (matched.length) planned.gone.push({...r,files:matched});
        changes.push(()=>removeTree(r,matched));
        records.delete(path);
      }
    }
    let afterSwitch;
    if (active) {
      // Removing this installation must not stop unrelated TS installations.
      const scan = v.uninstall ? async () => (await discover()).filter(p=>(p.exe || p.args).startsWith(home+'/versions/')) : discover;
      const processes = await scan();
      confirm(processes,v.yes || v.uninstall, v.rollback?'roll back to TypeScript':'uninstall native Squeal');
      ownSwitch(before);
      afterSwitch = await stop(processes,scan);
    }
    ownSwitch(before);
    await commit(undefined,afterSwitch);
    if (v.rollback) rolledBack();
    return;
  }
  const pinned = stableRelease || (validVersion.test(env.SQUEAL_VERSION) && env.SQUEAL_VERSION.includes('-'))
    ? env.SQUEAL_VERSION : '0.2.0-beta.104';
  const version = (v.version ?? pinned).replace(/^squeal--v/,'');
  check(validVersion.test(version),'invalid release version');
  if (before) {
    const from = JSON.parse(content(before)).version;
    const order = name => /^(\d+)\.(\d+)\.(\d+)(?:-beta\.(\d+))?$/.exec(name)?.slice(1)
      .map(n=>n===undefined ? Infinity : Number(n));
    const old = order(from), next = order(version);
    const at = old && next ? old.findIndex((n,i)=>n!==next[i]) : -1;
    check(from===version || (at>=0 && old[at]<next[at]),
      `not replacing newer or unknown Squeal ${from} with ${version}`);
    if (v.bootstrap && version===from && !(v.pi || v.opencode || v.antigravity)) return;
  }
  cache.tmp ??= fs.mkdtempSync(join(require('node:os').tmpdir(),'squeal-install-'));
  {
    const bundle = cache.bundle ??= download(cache.tmp,version,v['release-source']);
    tree(join(home,'versions',version),bundle);
    manageLauncher(launcher);
    integrations(v,bundle);
    saveTarget(before,version);
    rememberEntries();
    saveHistory(before,version);
    const usable = changes.length;
    manage(current,symlink('versions/'+version));
    const processes = await discover();
    if (!processes.some(p=>p.kind==='TS daemon')) await drain(true,processes);
    confirm(processes,v.yes || stableRelease,'switch to native '+version);
    if (stableRelease) await finishGroups(processes);
    ownSwitch(before);
    await commit(usable,undefined,processes);
    console.log('Installed native Squeal '+version+'. Restart open harness sessions.');
    if (codexApproval) console.log(approveCodex);
  }
}
return run();
}
async function install() {
  const end = performance.now()+30000, cache = {};
  const clean = ()=>{ if (cache.tmp) fs.rmSync(cache.tmp,{recursive:true,force:true}); };
  try {
    for (let round=1;;round++) {
      const release = [];
      try { return await attempt(release,round===1 ? Infinity : end,cache); }
      catch (e) { if (e!==changed || round===3 || performance.now()+1000>=end) throw e; }
      finally { for (const free of release.reverse()) free(); }
      const cancel = ()=>{ clean(); process.exit(130); };
      process.once('SIGINT',cancel);
      console.error(`Squeal: daemon list changed; retrying (${round+1}/3).`);
      await new Promise(resolve=>setTimeout(resolve,1000));
      process.off('SIGINT',cancel);
      if (performance.now()>=end) throw changed;
    }
  } finally { clean(); }
}
install().catch(e=>{ console.error('squeal install: '+e.message); process.exitCode=1; });
NATIVE
}

main() {
  case " $* " in
  *" $COMPLETE ") ;;
  *) fail "this copy of install.sh ends early, as a cut download does, so it ran nothing; download it again" ;;
  esac
  MARKETPLACE=${SQUEAL_MARKETPLACE:-$HUB}
  BIN_DIR=${SQUEAL_BIN_DIR:-$HOME/.local/bin}
  OWNED=${XDG_STATE_HOME:-$HOME/.local/state}/squeal/installed
  SOURCE=${SQUEAL_SOURCE:-$SOURCE}
  PI_HOME=${XDG_DATA_HOME:-$HOME/.local/share}/squeal/pi
  OPENCODE_HOME=${XDG_DATA_HOME:-$HOME/.local/share}/squeal/opencode
  # Antigravity's paths for Squeal: PLUGIN_ROOT and PLUGIN_DATA of its hooks.
  ANTIGRAVITY_PLUGIN=$HOME/.gemini/config/plugins/squeal
  ANTIGRAVITY_DATA=$HOME/.gemini/antigravity-cli/plugin_data/squeal
  ANTIGRAVITY=
  export PI_HOME OPENCODE_HOME ANTIGRAVITY_PLUGIN ANTIGRAVITY_DATA
  # A failed unpack or plugin install leaves no download or staging behind.
  TMP_DIR=
  STAGE=
  trap '[ -z "$TMP_DIR" ] || rm -rf "$TMP_DIR"; [ -z "$STAGE" ] || rm -rf "$STAGE"' EXIT
  NATIVE_HOME=${SQUEAL_NATIVE_HOME:-${PI_HOME%/*}/native}
  recovered=
  # The native commands repair an interrupted installation themselves.
  case "$*" in
  "$COMPLETE" | "--uninstall $COMPLETE" | "--pi $COMPLETE" | "--opencode $COMPLETE" | "--antigravity $COMPLETE")
    if [ -f "$NATIVE_HOME/pending.json" ]; then
      native --recover "$COMPLETE"
      recovered=yes
    fi ;;
  esac
  # The release pin, not a second user command, selects Rust. Older pins and
  # prereleases keep the installer they shipped with. Check support before
  # invoking any harness command that could displace an existing plugin.
  if stable_release; then
    case "$*" in
      "$COMPLETE"|"--pi $COMPLETE"|"--opencode $COMPLETE"|"--antigravity $COMPLETE")
        check_node
        node -e 'if (!["linux","darwin"].includes(process.platform) || !["x64","arm64"].includes(process.arch)) {
          console.error(`Squeal has no package for ${process.platform}-${process.arch}. Keep 0.1.812.`); process.exit(1);
        }'
        if [ "$*" = "$COMPLETE" ]; then
          if has claude; then install_in claude "Claude Code" install; fi
          if has codex; then install_in codex Codex add; provision_codex; fi
          native "$@"
          say "Next, in each repository: squeal setup"
        else native --bootstrap "$@"; fi
        return ;;
    esac
  fi
  case "$*" in
  "$COMPLETE") install ;;
  # Only the repair of an interrupted switch. The plugin's own start uses it,
  # and then looks again at which version the user had chosen.
  "--recover $COMPLETE") native "$@" ;;
  "--uninstall $COMPLETE")
    if [ -f "$NATIVE_HOME/previous.json" ] ||
       { [ -f "$OWNED" ] && grep -q '^native ' "$OWNED"; }; then
      native "$@"
      # A prerelease went over an installation that stays. From 0.2.0 on the
      # plugins belong to this one, and a plugin left behind would install
      # the program again at the next session (032-1170).
      stable_release || return 0
    # The repair took the native version away, as one uninstall does.
    elif [ -n "$recovered" ] && ! stable_release; then
      say "The native version of Squeal is removed. A Squeal installed before it stays; run install.sh --uninstall again to remove that too."
      return 0
    fi
    # What the plugins' own installation last ended with.
    rm -f "${OWNED%/*}/install.json"
    uninstall ;;
  "--pi $COMPLETE") install_pi_only ;;
  "--opencode $COMPLETE") install_opencode_only ;;
  "--antigravity $COMPLETE") install_antigravity_only ;;
  *)
    for flag in "$@"; do
      case $flag in
        --ci|--prerelease|--native|--version|--rollback|--uninstall) native "$@"; return ;;
      esac
    done
    say "usage: install.sh [--uninstall | --pi | --opencode | --antigravity]" >&2
    exit 2
    ;;
  esac
}

main "$@" squeal-install-complete
