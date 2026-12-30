#!/bin/bash
set -euo pipefail
ROUTE=$1
w=$(mktemp -d "$RUNNER_TEMP/default.XXXXXX"); src=$PWD
export HOME=$w/home CODEX_HOME=$w/home/.codex DISABLE_AUTOUPDATER=1 TMPDIR=$w/tmp
mkdir -p "$CODEX_HOME" "$w/bin" "$w/srv" "$w/project" "$w/hub/.claude-plugin" "$w/hub/.agents/plugins" "$w/tool" "$TMPDIR"
ln -s "$src/bundles" "$w/latest"
export PATH="$HOME/.local/bin:$w/bin:$PATH"
for x in claude codex; do ln -s "$RUNNER_TEMP/tools/node_modules/.bin/$x" "$w/bin/$x"; done
git config --global user.email probe@example.com; git config --global user.name probe; git config --global init.defaultBranch main
cd "$w/project"; git init -q
echo '{"nodeTest":[{"name":"probe","include":["*.test.mjs"]}]}' >squeal.config.json
echo 'import test from "node:test"; test("flip",()=>{});' >a.test.mjs
git add .; git commit -qm fixture
for r in tool hub; do git -C "$w/$r" init -q; ln -s "$w/$r/.git" "$w/srv/$r.git"; done
node "$src/docs/specifications/001-core-loop/research/probes/release-hub/git-http.mjs" "$w/srv" 8765 >"$w/http.log" 2>&1 & srv=$!
trap 'set +e; test ! -x "$HOME/.local/bin/squeal" || squeal stop; kill "$srv"; cd "$RUNNER_TEMP"; rm -rf -- "$w"' EXIT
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
const w=process.env.MIRROR;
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
  python3 - "$1" <<'PY'
import os,sys,subprocess,pathlib
root=os.path.realpath('.git/squeal');found=[]
for row in subprocess.check_output(['ps','-axww','-o','pid=,command='],text=True).splitlines():
    if (' daemon ' not in row and ' daemon-' not in row) or os.getcwd() not in row:continue
    pid,cmd=row.strip().split(None,1)
    print('PROC',pid,cmd[:260])
    files=subprocess.run(['lsof','-nP','-p',pid,'-Fn'],capture_output=True,text=True).stdout.splitlines()
    locks=[line for line in files if line.startswith('n'+root+'/locks/') or line=='n'+root+'/daemon-lifetime.lock']
    print('LOCKS',locks)
    if locks:found.append((pid,cmd,locks))
assert len(found)==1,found
pid,cmd,locks=found[0]
assert any(l.endswith('daemon-lifetime.lock') for l in locks)==(sys.argv[1]!='0.1.812'),found
if os.path.exists('/proc/'+pid+'/exe'):
    exe=os.readlink('/proc/'+pid+'/exe'); print('EXE',exe)
    assert ('/versions/'+sys.argv[1]+'/bin/squeal' in exe if sys.argv[1]!='0.1.812' else exe.endswith('/node'))
PY
}
users='claude codex'
if [[ $ROUTE = update || $ROUTE = refresh ]]; then
  pin "$src/stable" 0.1.812
  sh "$src/stable/install.sh"
  check_version 0.1.812
  if check_version 0.2.0; then echo 'control accepted old version'; exit 1; fi
  squeal start
  squeal status --wait 15000 a.test.mjs
  owner 0.1.812
fi
pin "$src" 0.2.0
export SQUEAL_INSTALL_SH=file://$w/latest/install.sh SQUEAL_RELEASE_SOURCE=$w/latest MIRROR=$w NODE_OPTIONS=--require=$w/local.cjs
case $ROUTE in
  fresh) curl -fsSL "$SQUEAL_INSTALL_SH" | sh;;
  update) squeal update;;
  refresh) claude plugin marketplace update hearsay; claude plugin update squeal@hearsay; codex plugin marketplace upgrade hearsay;;
  plugin) claude plugin marketplace add "$SQUEAL_MARKETPLACE"; claude plugin install squeal@hearsay; users=claude;;
esac
begin=$(clock)
for h in $users; do
  before=$(clock); hook "$h" SessionStart "after-$h"; elapsed=$(( $(clock) - before )); echo "HOOK $elapsed ms"; test "$elapsed" -lt 1800
  if [[ $h = claude ]]; then
    for i in {1..100}; do test ! -x "$HOME/.local/share/squeal/native/current/bin/squeal" || break; sleep .1; done
    if [[ ! -x $HOME/.local/share/squeal/native/current/bin/squeal ]]; then echo 'did not bootstrap'; sh "$src/install.sh" --bootstrap --version 0.2.0; exit 1; fi
  fi
done
sleep 1
check_version 0.2.0
squeal ps --repo
owner 0.2.0
echo "FIRST OWNER $(( $(clock) - begin )) ms"
for h in $users; do hook "$h" UserPromptSubmit "after-$h"; done
squeal status --wait 15000 a.test.mjs
for phase in fail pass; do
  if [[ $phase = fail ]]; then echo 'import test from "node:test"; test("flip",()=>{throw Error("MARK")});' >a.test.mjs; else git restore a.test.mjs; fi
  sleep 3
  for h in $users; do
    for i in 1 2; do hook "$h" UserPromptSubmit "after-$h" | tee -a "$w/$h-$phase"; done
  done
  owner 0.2.0
done
for h in $users; do
  test "$(grep -c 'FAIL ' "$w/$h-fail")" = 1
  test "$(grep -c 'PASS ' "$w/$h-pass")" = 1
done
