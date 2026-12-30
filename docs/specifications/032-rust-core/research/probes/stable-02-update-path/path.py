"""S1. Only on disposable runners without other installations."""
import hashlib, json, os, platform, shlex, shutil, subprocess as sp, sys, tempfile, time, uuid
from pathlib import Path as P

case = sys.argv[1]
ref = 'https://github.com/hearsay-tools/squeal'
commits = {'812':'ace84ed8f3eb094a23aca0bf28fb20aa36366dfe',
           '249':'7d905cfe298deee942edbaad7e9ffe1c092964e2', '250':'3ab06e7d31395b13d673e9908b27e013a5d097a5',
           '254':'5afa62868097b2ba60f5457ecf6d85dfffbaf186', '255':'cd67d09146002c60db4092edb2645aa9b73f8d60'}
stable = '0.1.812'
def v(k): return '0.2.0-beta.' + k

def fetch(k):
    version = stable if k == '812' else v(k)
    tag = 'squeal--v' + version
    sp.run(['git','fetch','--no-tags','--depth=1',ref,'refs/tags/'+tag],check=True)
    assert sp.check_output(['git','rev-parse','FETCH_HEAD^{commit}'],text=True).strip() == commits[k]
    d = root/k; d.mkdir()
    if k == '812':
        content = sp.check_output(['git','archive',commits[k],'plugins/claude-code'])
        sp.run(['tar','xf','-','-C',str(d),'--strip-components=2'],input=content,check=True)
        return d
    (d/'install.sh').write_bytes(sp.check_output(['git','show',commits[k]+':install.sh']))
    asset = 'squeal-' + ('darwin-arm64' if platform.system() == 'Darwin' else 'linux-x64')
    for suffix in ('.sha256.json','.tar.gz'):
        name = asset + suffix
        sp.run(['curl','-fsSL','--retry','2',ref+'/releases/download/'+tag+'/'+name,'-o',d/name],check=True)
    desc = json.loads((d/(asset+'.sha256.json')).read_text())
    sha = hashlib.sha256((d/name).read_bytes()).hexdigest()
    assert desc['commit'] == commits[k] and desc['sha256'] == sha and desc['version'] == version
    if k == '255' and asset.endswith('linux-x64'):
        assert sha == 'dcb2e99334222151be859da99049716fbebddfbb3b1baeb7c45c7e85a6adfdce'
    print('package',version,sha)
    return d

def run(*args, data='', ok=(0,), extra={}, brief=False):
    p = sp.run(args,cwd=w,env={**env,**extra},input=data,text=True,capture_output=True,timeout=100)
    text = (p.stdout+' '+p.stderr).strip().replace(str(root),'$R').replace('\\n','\n')
    print('>', P(args[0]).name, *[str(x).replace(str(root),'$R') for x in args[1:4]],'rc',p.returncode, text[:400 if brief else 1300])
    if ok is not None: assert p.returncode in ok, text[-500:]
    return text

def hook(kind, old='', new=''):
    data = dict(cwd=str(w),session_id=sid,hook_event_name=kind)
    change = dict(file_path=str(w/'a.test.mjs'),old_string=old,new_string=new)
    if kind=='SessionStart': data['source']='startup'
    if kind=='SessionEnd': data['reason']='other'
    if kind=='PreToolUse': data.update(tool_name='Edit',tool_input=change)
    if kind=='PostToolBatch': data['tool_calls']=[dict(tool_use_id=str(uuid.uuid4()), tool_name='Edit' if old else 'Read',tool_input=change)]
    e = json.loads(hooks.read_text())['hooks'][kind][0]['hooks'][0]
    assert not e.get('asyncRewake')
    cmd = e['command']
    args = ['sh','-c',cmd] if cmd.startswith('if ') else [s.replace('${CLAUDE_PLUGIN_ROOT}',str(plugin)) for s in shlex.split(cmd)+e.get('args',[])]
    return run(*args,data=json.dumps(data),extra=dict(CLAUDE_PLUGIN_ROOT=str(plugin),CLAUDE_PROJECT_DIR=str(w)),brief=True)

def state(tag):
    info=sp.check_output([sys.executable,'-c','''
import json,sqlite3,sys
c=sqlite3.connect('file:.git/squeal/store.sqlite?mode=ro',uri=True)
q=lambda sql:c.execute(sql).fetchall()
print(json.dumps([q("select c.test_path,k.validity,k.outcome from known_states k join checks c on c.id=k.check_id where c.kind='test' order by 1"),q("select c.test_path,substr(r.key,1,7),r.outcome,substr(r.run_id,-7) from results r join checks c on c.id=r.check_id where c.kind='test' order by r.recorded_at"),q("select revision,end_state,test_files from runs order by started_at"),q('select daemon_version from worktrees')]))
'''],cwd=w,env=env,text=True)
    print(tag,info.strip()); return json.loads(info)

def start():
    global sid
    sid=str(uuid.uuid4()); hook('SessionStart'); time.sleep(2); hook('UserPromptSubmit')

def install(k):
    d=root/k
    run('sh',d/'install.sh','--prerelease','--version',v(k),'--release-source',d,'--claude-code','--yes')
    assert run(cli,'--version')==v(k)

def cycle(tag):
    f=w/'a.test.mjs'
    for n,broken in enumerate([True,False]):
        old=f.read_text(); new=old.split('//')[0].replace('1,1','1,2') if broken else old.split('//')[0].replace('1,2','1,1')
        new+='//'+tag+str(n)+'\n'
        hook('PreToolUse',old,new); f.write_text(new)
        msgs=[hook('PostToolBatch',old,new)]
        word='FAIL  ' if broken else 'PASS  '
        for i in range(10):
            time.sleep(1); msgs.append(hook('PostToolBatch'))
            if word in ''.join(msgs): break
        msgs.append(hook('PostToolBatch')); print('heads',tag,word,''.join(msgs).count(word))
        state(tag); run(cli,'status','a.test.mjs',ok=None,brief=True)

def main():
    shutil.copytree(fetch('812'),plugin); cli.parent.mkdir(parents=True)
    (home/'.claude/plugins/installed_plugins.json').write_text(json.dumps({'version':2,'plugins':{'squeal@hearsay':[dict(scope='user',version=stable,installPath=str(plugin))]}}))
    shutil.copy(plugin/'bin/squeal-launcher',cli); fetch('255')
    assert run(cli,'--version')==stable
    run('git','init','-q'); (w/'squeal.config.json').write_text(json.dumps({'nodeTest':[{'name':'unit','include':['*.test.mjs']}]}))
    for name in 'abc':
        (w/(name+'.test.mjs')).write_text(f"import test from 'node:test'; import assert from 'node:assert'; test('s1-{name}',()=>assert.equal(1,1));\n")
    run('git','add','.'); run('git','-c','user.name=S1','-c','user.email=s1@example.org','commit','-qm','seed')
    start(); run(cli,'run','--all','--wait','30000'); state('seed'); hook('SessionEnd')
    run(cli,'update','--prerelease','--version',v('255'),ok=None)
    install('255'); start(); state('first'); cycle('beta'); hook('SessionEnd')
    run(cli,'update','--rollback','--yes'); assert run(cli,'--version')==stable
    start(); state('back'); hook('SessionEnd'); run(cli,'stop')

with tempfile.TemporaryDirectory(dir=os.environ['TMPDIR'],prefix='s1-') as tmp:
    root=P(tmp).resolve(); w=root/'w'; home=root/'h'; cli=home/'.local/bin/squeal'
    plugin=home/'.claude/plugins/cache/hearsay/squeal'/stable; hooks=plugin/'hooks/hooks.json'
    env=dict(PATH=os.environ['PATH'],HOME=str(home),LANG='C.UTF-8',GIT_NO_REPLACE_OBJECTS='1',TMPDIR=str(root/'t'),XDG_RUNTIME_DIR=str(root/'r'))
    for d in (w,root/'t',root/'r'): d.mkdir(mode=0o700)
    main()
