#!/bin/bash
set -euo pipefail
ROUTE=$1
w=$(mktemp -d "$RUNNER_TEMP/d.XXXXXX"); src=$PWD; w=$(cd "$w" && pwd -P)
export HOME=$w/home CODEX_HOME=$w/home/.codex DISABLE_AUTOUPDATER=1 TMPDIR=$w/tmp
mkdir -p "$CODEX_HOME" "$w/bin" "$w/srv" "$w/project" "$w/hub/.claude-plugin" "$w/hub/.agents/plugins" "$w/tool" "$TMPDIR"
ln -s "$src/bundles" "$w/latest"
export XDG_RUNTIME_DIR="$w/run" XDG_STATE_HOME="$w/state" XDG_CACHE_HOME="$w/cache"
mkdir -m 700 "$XDG_RUNTIME_DIR" "$XDG_STATE_HOME" "$XDG_CACHE_HOME"
export PATH="$HOME/.local/bin:$w/bin:$PATH"
# The tagged macOS daemon requires the optional watcher resolvable from its CLI.
mkdir -p "$HOME/node_modules/@parcel"
ln -s "$src/node_modules/@parcel/watcher" "$HOME/node_modules/@parcel/watcher"
test -d "$HOME/node_modules/@parcel/watcher"
for x in claude codex; do ln -s "$RUNNER_TEMP/tools/node_modules/.bin/$x" "$w/bin/$x"; done
git config --global user.email probe@example.com; git config --global user.name probe; git config --global init.defaultBranch main
cd "$w/project"; git init -q
mkdir node_modules
echo '{"name":"probe","private":true,"type":"module"}' >package.json
echo '{"nodeTest":[{"name":"probe","include":["**/*.test.mjs"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}' >squeal.config.json
echo 'import test from "node:test"; test("flip",()=>{});' >a.test.mjs
git add .; git commit -qm fixture
for r in tool hub; do git -C "$w/$r" init -q; ln -s "$w/$r/.git" "$w/srv/$r.git"; done
node "$src/docs/specifications/001-core-loop/research/probes/release-hub/git-http.mjs" "$w/srv" 8765 >"$w/http.log" 2>&1 & srv=$!
node - "$w/latest" <<'HTTPJS' >"$w/asset.log" 2>&1 & assets=$!
const fs=require('node:fs');
require('node:http').createServer((req,res)=>{
  console.log('GET',req.url);
  if(!/^\/squeal-[a-zA-Z0-9._-]+$/.test(req.url)) return res.writeHead(404).end();
  fs.createReadStream(process.argv[2]+req.url).pipe(res);
}).listen(8766,'127.0.0.1');
HTTPJS
sleep .5
trap 'set +e; squeal ps --repo; cat "$w/asset.log"; kill "$assets"; test ! -x "$HOME/.local/bin/squeal" || squeal stop; kill "$srv"; cd "$RUNNER_TEMP"; rm -rf -- "$w"' EXIT
curl -fSs http://127.0.0.1:8766/squeal-darwin-arm64.sha256.json
export SQUEAL_MARKETPLACE=http://127.0.0.1:8765/hub.git
pin() {
  local root=$1 v=$2
  if test -d "$w/tool/plugins"; then mv "$w/tool/plugins" "$w/old"; fi
  mkdir -p "$w/tool/plugins"
  for h in claude-code codex; do cp -a "$root/plugins/$h" "$w/tool/plugins/$h"; done
  git -C "$w/tool" add .; git -C "$w/tool" commit -qm "$v"; git -C "$w/tool" branch "pin-$v"
  local sha=$(git -C "$w/tool" rev-parse HEAD)
  for p in .claude-plugin .agents/plugins; do
    jq --arg ref "pin-$v" --arg sha "$sha" '.name="hearsay" | .plugins[0].source={source:"git-subdir",url:"http://127.0.0.1:8765/tool.git",path:(.plugins[0].source|ltrimstr("./")),ref:$ref,sha:$sha}' "$src/$p/marketplace.json" >"$w/hub/$p/marketplace.json"
  done
  git -C "$w/hub" add .; git -C "$w/hub" commit -qm "$v"; echo "PIN $v $sha"
}
data=$CODEX_HOME/plugins/data/squeal-hearsay
xcache=$CODEX_HOME/plugins/cache/hearsay/squeal/1.0.4
cat >"$w/local.cjs" <<'JS'
const fs = require('node:fs');
const w=__dirname;
const real=global.fetch;
fs.appendFileSync(w+'/events', 'NODE '+process.argv.slice(1,3).join(' ')+'\n');
global.fetch=async (url,...args)=>{
  if(String(url).includes('hearsay-tools/squeal/releases/')) {
    fs.appendFileSync(w+'/events','GET '+url+'\n');
    if(url.endsWith('/latest')) return Response.json({tag_name:'squeal--v0.2.0',draft:false,prerelease:false,assets:fs.readdirSync(w+'/latest').map(name=>({name}))});
    if(url.includes('/squeal--v0.2.0/')) return new Response(fs.readFileSync(w+'/latest/'+new URL(url).pathname.split('/').pop()));
    throw Error('unexpected asset');
  }
  return real(url,...args);
};
JS
cat >"$w/hook.py" <<'PY'
import os,json,sys,subprocess,pathlib
h,e,session=sys.argv[1:]; p=os.environ['CLAUDE_PLUGIN_ROOT' if h=='claude' else 'PLUGIN_ROOT']
hook=json.load(open(p+'/hooks/hooks.json'))['hooks'][e][0]['hooks'][0]
cmd=[os.path.expandvars(s) for s in [hook['command'],*hook['args']]] if 'args' in hook else ['sh','-c',hook['command']]
print('HOOK',h,e,cmd,flush=True)
payload=dict(cwd=os.getcwd(),session_id=session,hook_event_name=e,source='startup',prompt='go',turn_id='turn')
# Keep the harness ancestor alive across hooks; the daemon watches its PID.
rd,wr=os.pipe(); os.write(wr,json.dumps(payload).encode()); os.close(wr); os.dup2(rd,0)
if h=='codex': cmd[-1]='exec '+cmd[-1]
os.execvp(cmd[0],cmd)
PY
hook() {
  export CLAUDE_PLUGIN_ROOT=$(jq -r '.plugins["squeal@hearsay"][0].installPath' "$HOME/.claude/plugins/installed_plugins.json") PLUGIN_ROOT=$xcache PLUGIN_DATA=$data CLAUDE_PROJECT_DIR=$PWD
  python3 "$w/hook.py" "$@"
}
clock() { node -p Date.now'()'; }
check_version() { local actual; actual=$(squeal --version); echo "VERSION $actual EXPECT $1"; [[ $actual == "$1" ]]; }
owner() {
  python3 - "$1" "${2:-1}" <<'PY'
import os,sys,subprocess,pathlib
root=os.path.realpath('.git/squeal');found=[]
for row in subprocess.check_output(['ps','-axww','-o','pid=,command='],text=True).splitlines():
    if (' daemon ' not in row and ' --serve-live' not in row) or os.path.dirname(os.environ["HOME"]) not in row:continue
    pid,cmd=row.strip().split(None,1)
    print('PROC',pid,cmd[:260])
    files=subprocess.run(['lsof','-nP','-p',pid,'-Fn'],capture_output=True,text=True).stdout.splitlines()
    locks=[line for line in files if line.startswith('n'+root+'/locks/') or line=='n'+root+'/daemon-lifetime.lock']
    print('LOCKS',locks)
    if locks:found.append((pid,cmd,locks))
assert len(found)==int(sys.argv[2]),found
pid,cmd,locks=found[0]
assert any(l.endswith('daemon-lifetime.lock') for l in locks)==(sys.argv[1]!='0.1.812'),found
if sys.platform=='darwin':
    paths=subprocess.check_output(['lsof','-nP','-a','-p',pid,'-d','txt','-Fn'],text=True).splitlines()
    suffix='/versions/'+sys.argv[1]+'/bin/squeal' if sys.argv[1]!='0.1.812' else '/node'
    assert any(p.endswith(suffix) for p in paths),paths[:5]
    print('EXE',next(p for p in paths if p.endswith(suffix)))
if os.path.exists('/proc/'+pid+'/exe'):
    exe=os.readlink('/proc/'+pid+'/exe'); print('EXE',exe)
    assert ('/versions/'+sys.argv[1]+'/bin/squeal' in exe if sys.argv[1]!='0.1.812' else exe.endswith('/node'))
PY
}
history() {
  python3 - <<'PYDB'
import sqlite3
conn=sqlite3.connect('file:.git/squeal/store.sqlite?mode=ro',uri=True)
print(conn.execute('select id from runs where ended_at is not null order by started_at limit 1').fetchone()[0])
PYDB
}
users='claude codex'
if [[ $ROUTE = beta.* ]]; then
  beta=0.2.0-$ROUTE
  pin "$src/stable" 0.1.812
  sh "$src/stable/install.sh"
  check_version 0.1.812
  SQUEAL_RELEASE_SOURCE="$src/old/$beta" sh "$src/old/$beta/install.sh" --native --version "$beta" --yes --claude --codex
  check_version "$beta"
  squeal start; squeal status --wait 15000 a.test.mjs
  owner "$beta"; first=$(history)
fi
if [[ $ROUTE = update || $ROUTE = refresh || $ROUTE = reinstall || $ROUTE = busy ]]; then
  pin "$src/stable" 0.1.812
  sh "$src/stable/install.sh"
  check_version 0.1.812
  if check_version 0.2.0; then echo 'control accepted old version'; exit 1; fi
  squeal start
  squeal status --wait 15000 a.test.mjs || {
    squeal status --full || true
    find "$w" -name '*.log' -type f |grep -E 'squeal|daemon|runner' |head -10 |while read -r f; do echo "LOG $f"; tail -10 "$f"|cut -c1-260; done
    owner 0.1.812
  }
  owner 0.1.812
  first=$(history); echo "FIRST TS RUN $first"
  if [[ $ROUTE = busy ]]; then
    for tree in b c; do git worktree add -q "$w/$tree"; (cd "$w/$tree" && mkdir node_modules && squeal start && squeal status --wait 15000 a.test.mjs); done
    for tree in project b c; do
      (cd "$w/$tree" && hook claude SessionStart "active-$tree" && cat >a.test.mjs <<EOF
import test from "node:test"; import fs from "node:fs";
test('hold', async ()=>{fs.writeFileSync('$w/$tree.begin',''); await new Promise(resolve=>setTimeout(resolve,16000)); fs.writeFileSync('$w/$tree.done','');});
EOF
      )
    done
    for i in {1..65}; do [[ -f $w/project.begin && -f $w/b.begin && -f $w/c.begin ]] && break; sleep .1; done
    ls "$w"/*.begin
    owner 0.1.812 3
    # 3 open sessions and edits throughout instead of a quiet pause.
    (
      for i in {1..100}; do
        for tree in project b c; do echo "$i" >"$w/$tree/change.txt"; done
        sleep .3
      done
    ) & edits=$!
    date -u
    for tree in project b c; do test ! -f "$w/$tree.done"; done
  fi
fi
pin "$src" 0.2.0
export SQUEAL_INSTALL_SH=file://$w/latest/install.sh SQUEAL_RELEASE_SOURCE=http://127.0.0.1:8766 MIRROR=$w NODE_OPTIONS=--require=$w/local.cjs
case $ROUTE in
  fresh|reinstall|busy) curl -fsSL "$SQUEAL_INSTALL_SH" | sh;;
  update) squeal update;;
  beta.*) squeal update --yes;;
  refresh) claude plugin marketplace update hearsay; claude plugin update squeal@hearsay; codex plugin marketplace upgrade hearsay;;
  plugin|offline) claude plugin marketplace add "$SQUEAL_MARKETPLACE"; claude plugin install squeal@hearsay; users=claude;;
esac
unset NODE_OPTIONS MIRROR
if [[ $ROUTE = busy ]]; then
  date -u
  kill "$edits"
  for tree in project b c; do test -f "$w/$tree.done"; git -C "$w/$tree" restore a.test.mjs; (cd "$w/$tree" && hook claude UserPromptSubmit "active-$tree"); done
fi
if [[ $ROUTE = offline ]]; then
  before=$(clock); SQUEAL_RELEASE_SOURCE="$w/missing" hook claude SessionStart failed | tee "$w/offline"; elapsed=$(( $(clock) - before )); echo "OFFLINE $elapsed ms"; test "$elapsed" -lt 1800
  grep -i 'not watching tests' "$w/offline"; sleep 1; test ! -x "$HOME/.local/bin/squeal"
fi
begin=$(clock)
for h in $users; do
  before=$(clock); hook "$h" SessionStart "after-$h"; elapsed=$(( $(clock) - before )); echo "HOOK $elapsed ms"; test "$elapsed" -lt 1800
  if [[ $h = claude ]]; then
    for i in {1..100}; do test ! -x "$HOME/.local/share/squeal/native/current/bin/squeal" || break; sleep .1; done
    if [[ ! -x $HOME/.local/share/squeal/native/current/bin/squeal ]]; then echo 'did not bootstrap'; sh "$src/install.sh" --bootstrap --version 0.2.0; exit 1; fi
  fi
done
for i in {1..50}; do test ! -e .git/squeal/daemon-lifetime.lock || break; sleep .1; done
echo "FIRST LOCK FILE $(( $(clock) - begin )) ms"
sleep .3
check_version 0.2.0
squeal ps --repo
owner 0.2.0
if owner 0.1.812 >/dev/null 2>&1; then echo 'control accepted old owner'; exit 1; fi
if [[ -n ${first:-} ]]; then echo "FIRST RETAINED RUN $(history)"; test "$first" = "$(history)"; fi
echo "FIRST OWNER $(( $(clock) - begin )) ms"
for h in $users; do hook "$h" UserPromptSubmit "after-$h"; done
squeal status --wait 15000 a.test.mjs || {
  squeal status --full || true
  find "$w" -name '*.log' -type f |grep -E 'squeal|daemon|runner' |head -10 |while read -r f; do echo "LOG $f"; tail -10 "$f"|cut -c1-260; done
  exit 1
}
for phase in fail pass; do
  if [[ $phase = fail ]]; then echo 'import test from "node:test"; test("flip",()=>{throw Error("MARK")});' >a.test.mjs; else git restore a.test.mjs; fi
  sleep 3
  for h in $users; do
    for i in 1 2; do hook "$h" UserPromptSubmit "after-$h" | tee -a "$w/$h-$phase"; done
  done
  owner 0.2.0
done
for h in $users; do
  echo "COUNTS $h: $(grep -o 'PASS -> FAIL' "$w/$h-fail"|wc -l) FAIL $(grep -o 'FAIL -> PASS' "$w/$h-pass"|wc -l) PASS"
  test "$(grep -o 'PASS -> FAIL' "$w/$h-fail"|wc -l)" -eq 1
  test "$(grep -o 'FAIL -> PASS' "$w/$h-pass"|wc -l)" -eq 1
  test "$(grep -c 'FAIL  '  "$w/$h-fail")" -eq 1
  test "$(grep -c 'PASS  ' "$w/$h-pass")" -eq 1
done

if [[ $ROUTE = update || $ROUTE = refresh ]]; then
  echo "Available after $ROUTE:"
  find "$HOME" -path '*/0.1.812/dist/cli/squeal.mjs' -o -path '*/0.1.812/dist/runtime.mjs' -o -path '*/0.1.812/dist/session-start.mjs'
fi
if [[ $ROUTE = fresh ]]; then
  export GITHUB_ENV=$w/github-env; sh "$src/ci/setup.sh"; source "$GITHUB_ENV"; export SQUEAL_CI_NATIVE; test "$("$src/ci/bin/squeal" --version)" = 0.2.0
  test -x "$SQUEAL_CI_NATIVE"; test -f "$SQUEAL_NODE_TEST_REPORTER"; export SQUEAL_NODE_TEST_REPORTER SQUEAL_TEST_SETTLED_MS=-Infinity; "$src/ci/bin/squeal" ci record --shard=1/1 --out "$w/parts" -- sh -c 'exec node --test --test-reporter="$SQUEAL_NODE_TEST_REPORTER" --test-reporter-destination=stderr a.test.mjs'; "$src/ci/bin/squeal" ci export --parts "$w/parts" --out "$w/results.gz"; test -s "$w/results.gz"
fi
if [[ $ROUTE = update || $ROUTE = refresh ]]; then
  export SQUEAL_RELEASE_SOURCE="$w/gone" HTTPS_PROXY=http://127.0.0.1:9 https_proxy=http://127.0.0.1:9
  squeal update --rollback |tee "$w/back"
  grep 'Activated .*0.1.812' "$w/back"
  check_version 0.1.812
  for h in $users; do hook "$h" SessionStart "returned-$h"; done
  squeal status --wait 15000 a.test.mjs || {
    squeal status --full || true
    find "$w" -name '*.log' -type f |grep -E 'squeal|daemon|runner' |head -10 |while read -r f; do echo "LOG $f"; tail -10 "$f"|cut -c1-260; done
    owner 0.1.812
  }
  owner 0.1.812
  test "$first" = "$(history)"
  claude plugin marketplace update hearsay; claude plugin update squeal@hearsay; codex plugin marketplace upgrade hearsay
  for h in $users; do hook "$h" SessionStart "refreshed-$h"; done
  check_version 0.1.812
  owner 0.1.812
  unset HTTPS_PROXY https_proxy
  export SQUEAL_RELEASE_SOURCE=http://127.0.0.1:8766
  squeal update
  check_version 0.2.0
  hook claude SessionStart again
  sleep 2; owner 0.2.0
fi

if [[ $ROUTE = beta.* ]]; then
  export SQUEAL_RELEASE_SOURCE="$w/gone" HTTPS_PROXY=http://127.0.0.1:9 https_proxy=http://127.0.0.1:9
  squeal update --rollback |tee "$w/back"
  grep -F "Activated $beta" "$w/back"
  check_version "$beta"; squeal start; owner "$beta"
  test "$first" = "$(history)"
  unset HTTPS_PROXY https_proxy
  export SQUEAL_RELEASE_SOURCE=http://127.0.0.1:8766
  squeal update --yes; check_version 0.2.0
  squeal start; owner 0.2.0
  if squeal update --version "$beta" --yes --source "$src/old/$beta"; then echo 'failed negative control: accepted lower beta'; exit 1; fi
  check_version 0.2.0; owner 0.2.0
fi
