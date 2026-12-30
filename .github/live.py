import json, os, re, shutil, subprocess as sp, time, uuid
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
cwd=Path.cwd()
tmp=Path(os.environ['TMPDIR'])
node=Path(shutil.which('node')).parent
cases=[[1,0,3,4,5,4,7,8,9,10],[11,12,13,12,15,16,17,18,19,20]]

def check(side):
    root=tmp/side
    root.mkdir()
    home=root/'home'; home.mkdir(mode=0o700)
    rt=root/'run'; rt.mkdir(mode=0o700)
    temp=root/'work'; temp.mkdir(mode=0o700)
    binary=tmp/'bins'/side/'squeal'
    plugin=cwd/'plugins/claude-code'
    env=dict(HOME=str(home),XDG_RUNTIME_DIR=str(rt),TMPDIR=str(temp),PATH=f'{node}:/usr/bin:/bin',GIT_NO_REPLACE_OBJECTS='1',LANG='C.UTF-8',SQUEAL_RUNNER_HOST=str(plugin/'dist/cli/squeal.mjs'))
    a,b=trees=[root/'a',root/'b'];a.mkdir();ids={t:str(uuid.uuid4()) for t in trees}
    def run(t,*args,ok=(0,),msg=None):
        p=sp.run(args,cwd=t,env=env if not msg else dict(env,CLAUDE_PROJECT_DIR=str(t),CLAUDE_PLUGIN_ROOT=str(plugin)),input=msg,text=True,capture_output=True,timeout=45)
        assert p.returncode in ok,(side,t.name,args,p.returncode,p.stdout[-2500:],p.stderr[-1400:]);return p
    def git(*args):run(a,'git','-c','user.name=probe','-c','user.email=probe@example.org',*args)
    def write(n):return f'export default {n};\n'
    git('init','-q')
    for path,text in {
        '.gitignore':'node_modules/\n','package.json':'{"type":"module"}',
        'squeal.config.json':'{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"lint":{"enabled":false}}',
        'vitest.config.mjs':"export default {test:{include:['*.test.mjs'],cache:false,maxWorkers:1}};",
        'source.mjs':write(0),
        'parity.test.mjs':"import {it,expect} from 'vitest';import n from './source.mjs';it('needs even',()=>expect(n%2).toBe(0));",
        'safe.test.mjs':"import {it,expect} from 'vitest';import n from './source.mjs';it('never negative',()=>expect(n).toBeGreaterThanOrEqual(0));"
    }.items(): (a/path).write_text(text)
    git('add','.');git('commit','-qm','first');git('worktree','add','-q','--detach',b)
    for t in trees:
        (t/'node_modules').mkdir();(t/'node_modules/vitest').symlink_to(cwd/'node_modules/vitest')
    time.sleep(2.2)
    news=[];statuses=[]
    def hook(t,kind,tool='Read',**change):
        data=dict(cwd=str(t),session_id=ids[t],hook_event_name=kind)
        inp=dict(file_path=str(t/'source.mjs'),**change)
        if kind=='SessionStart':data.update(source='startup')
        elif kind=='PreToolUse':data.update(tool_name=tool,tool_input=inp)
        else:data.update(tool_calls=[dict(tool_name=tool,tool_input=inp,tool_use_id=str(uuid.uuid4()))])
        cmd={'SessionStart':'session-start','PreToolUse':'pre-tool-use','PostToolBatch':'post-tool-batch'}[kind]
        p=run(t,binary,'hook','claude-code',cmd,msg=json.dumps(data))
        text=(p.stdout+'\n'+p.stderr).strip().replace('\\n','\n').replace('\\"','"')
        for verdict,what in re.findall(r'^\s*(FAIL|PASS)\s\s+([^\n]+)',text,re.M):
            news.append((t.name,verdict,what.strip()));print('TOLD',side,t.name,verdict,what,flush=True)
        if text and (kind=='SessionStart' or not news):print('HOOK',side,t.name,text[:600],flush=True)
    def status(t,n,step):
        p=run(t,binary,'status','--wait','30000','--json','parity.test.mjs','safe.test.mjs',ok=(0,1,3));v=json.loads(p.stdout);s=v['selection']
        fields=sorted((f['path'],f['state'],f.get('verdict')) for f in s['testFiles']);row=(step,t.name,n,p.returncode,s['result'],fields)
        print('STATUS',side,row,'revision',v.get('revision'),flush=True);statuses.append(row)
        expected='fail' if n%2 else 'pass'
        assert p.returncode==s['code']==n%2 and s['result']==expected and fields==[('parity.test.mjs','current',expected),('safe.test.mjs','current','pass')],(row,p.stdout[-3600:],p.stderr)
    try:
        for t in trees:
            print('START',side,t.name,run(t,binary,'start').stdout,flush=True);hook(t,'SessionStart')
        time.sleep(3)
        for t in trees:status(t,0,0);hook(t,'PostToolBatch')
        for i in range(10):
            for j,t in enumerate(trees):
                n=cases[j][i];f=t/'source.mjs';change=dict(old_string=f.read_text(),new_string=write(n));before=len(news)
                hook(t,'PreToolUse','Edit',**change);f.write_text(write(n));hook(t,'PostToolBatch','Edit',**change)
                status(t,n,2*i+j+1)
                for _ in range(6):
                    time.sleep(.45);hook(t,'PostToolBatch')
                    if len(news)>before:break
                hook(trees[1-j],'PostToolBatch')
        time.sleep(1)
        for j,t in enumerate(trees):status(t,cases[j][-1],21);hook(t,'PostToolBatch')
        print('SUMMARY',side,len(news),statuses[-2:],news,flush=True)
        return statuses,news
    finally:
        for t in trees:run(t,binary,'stop',ok=(0,1,2,3))
with ThreadPoolExecutor(max_workers=2) as pool:
    base,head=pool.map(check,['base','head'])
assert base==head,(base,head)
assert len(head[1])==20 and all(t=='ab'[i%2] and state==('FAIL' if (i//2)%2==0 else 'PASS') and 'needs even' in name and 'parity.test.mjs' in name for i,(t,state,name) in enumerate(head[1])),head[1]
print('MATCH 24 status selections, 20 transitions on each side')
