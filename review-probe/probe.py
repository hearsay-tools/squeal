import concurrent.futures as cf
import json
import os
from pathlib import Path
import random
import shutil
import signal
import sqlite3
import subprocess as sp
import sys
import tempfile
import time

VERSION, PART = sys.argv[1], int(sys.argv[2])
SOURCE = Path('source').resolve()
ART = Path('artifact').resolve()
CLI = ([shutil.which('node'), str(ART/'dist/cli/squeal.mjs')] if VERSION == 'stable'
       else [str(ART/'squeal')])
COMMANDS = [
 ['run','--all'], ['run','--all','--wait','900'],
 ['run','--fast','--wait','900'], ['run','--all','--force','--wait','900'],
 ['run','e2e'], ['run','e2e','--wait','900'],
 ['run','e2e','x.test.mjs','--wait','900'],
 ['run','--slow','--wait','900'], ['status'], ['status','--json'],
 ['status','--wait','900'], ['status','--wait','900','x.test.mjs'],
 ['status','--check','--wait','900','x.test.mjs'],
 ['retry','x.test.mjs','--reason','environment'], ['checks'],
 ['why','x.test.mjs'], ['failures'], ['impact','x.test.mjs'], ['reach','x.test.mjs'],
 ['code','x.test.mjs'], ['lint','x.test.mjs'], ['ps'],
 ['hold','--','true'], ['exec','--','true'],
 ['start'], ['warmup','--wait','900'],
 ['hook','claude-code','session-start'], ['hook','claude-code','post-tool-use'],
 ['hook','codex','session-start'], ['hook','codex','post-tool-use'],
 ['hook','antigravity','session-start'], ['hook','antigravity','pre-invocation'],
 ['hook','bind','pi','--phase','open'], ['hook','bind','opencode','--phase','open'],
 ['stop'], ['stop','--until-start'], ['daemon','.'],
 ['proof','x.test.mjs','--base','HEAD'],
 ['status','--at','HEAD','x.test.mjs','--run','--wait','900']]

def emit(**row):
    print(json.dumps(dict(version=VERSION, part=PART, **row)), flush=True)

class Repo:
    def __init__(self, gated=False):
        self.tmp = Path(tempfile.mkdtemp(prefix='rev1139-', dir='/tmp'))
        self.root = self.tmp/'a'; self.root.mkdir()
        self.env = {k:v for k,v in os.environ.items() if k in ['PATH','LD_LIBRARY_PATH']}
        self.env.update(HOME=str(self.tmp), TMPDIR=str(self.tmp), XDG_RUNTIME_DIR=str(self.tmp),
                        GIT_NO_REPLACE_OBJECTS='1', SQUEAL_RUNNER_HOST=str(ART/'dist/cli/squeal.mjs'))
        self.git(['init','-q'])
        self.roots = [self.root]
        self.put(self.root, '.gitignore', 'node_modules/\n')
        self.put(self.root, 'package.json', '{"type":"module"}')
        if gated:
            config = {'checks':[{'name':'e2e','runner':'vitest','tests':['**/*.test.mjs'],'at':'manual'}],
                      'baseline':{'onStart':'lookup-only'},'coverage':{'enabled':False}}
            self.put(self.root, 'vitest.config.mjs', "import fs from 'node:fs'; import path from 'node:path';\n"
                "const gate=path.resolve('..','gate-'+path.basename(process.cwd()));\n"
                "fs.writeFileSync(gate+'.listed','');\n"
                "const end=Date.now()+20000;while(!fs.existsSync(gate)&&Date.now()<end)await new Promise(r=>setTimeout(r,10));\n"
                "export default {test:{include:['*.test.mjs'],maxWorkers:1}};")
        else:
            config = {'nodeTest':[{'name':'app','include':['**/*.test.mjs']}],
                      'checks':[{'name':'e2e','runner':'nodeTest','tests':['**/x.test.mjs'],'at':'manual'}],
                      'slow':{'include':['**/y.test.mjs']},'baseline':{'onStart':'lookup-only'},
                      'coverage':{'enabled':False}}
        self.put(self.root, 'squeal.config.json', json.dumps(config))
        for n in ['x','y']:
            importer = "import {it as test} from 'vitest';" if gated else "import test from 'node:test';"
            self.put(self.root, n+'.test.mjs', importer+"import fs from 'node:fs';import path from 'node:path';"
                "test('ok',()=>fs.appendFileSync(path.resolve('..','ran-'+path.basename(process.cwd())+'-"+n+"'),'1'));")
        self.git(['add','.gitignore','package.json','squeal.config.json','x.test.mjs','y.test.mjs'] + (['vitest.config.mjs'] if gated else []))
        self.git(['-c','user.name=Review','-c','user.email=review@example.org','commit','-qm','fixture'])
        self.modules(self.root)

    def put(self, root, name, data):
        (root/name).write_text(data)

    def modules(self, root):
        (root/'node_modules').symlink_to(SOURCE/'node_modules', target_is_directory=True)

    def git(self, args):
        return sp.run(['git']+args, cwd=self.root, env=self.env, stdout=sp.PIPE, stderr=sp.PIPE, check=True)

    def sibling(self):
        b = self.tmp/'b'
        self.git(['worktree','add','-q','--detach',str(b)])
        self.modules(b); self.roots.append(b)
        return b

    def spawn(self, args, root=None):
        root = root or self.root
        data=json.dumps({'cwd':str(root),'session_id':'review-'+root.name,'tool_name':'Read','tool_input':{'file_path':'x.test.mjs'}})+'\n'
        p=sp.Popen(CLI+args, cwd=root, env=self.env, stdin=sp.PIPE, stdout=sp.PIPE, stderr=sp.PIPE, text=True, start_new_session=True)
        p.stdin.write(data); p.stdin.close(); p.stdin=None
        return p

    def cmd(self, args, root=None, timeout=12):
        t=time.monotonic(); p=self.spawn(args,root)
        try: out,err=p.communicate(timeout=timeout)
        except sp.TimeoutExpired:
            os.killpg(p.pid,signal.SIGKILL);out,err=p.communicate();err+=' [PROBE COMMAND LIMIT]'
        return {'code':p.returncode,'text':out+err,'ms':round((time.monotonic()-t)*1000)}

    def counts(self):
        return {r.name+'-'+n:len((self.tmp/('ran-'+r.name+'-'+n)).read_bytes())
                if (self.tmp/('ran-'+r.name+'-'+n)).exists() else 0 for r in self.roots for n in ['x','y']}

    def gate(self):
        for r in self.roots: (self.tmp/('gate-'+r.name)).touch()

    def wait_listed(self, roots=None):
        roots=roots or self.roots;end=time.monotonic()+15
        while time.monotonic()<end:
            if all((self.tmp/('gate-'+r.name+'.listed')).exists() for r in roots): return True
            time.sleep(.025)
        return False

    def close(self):
        self.gate()
        for r in self.roots: self.cmd(['stop','--until-start'],r,timeout=10)
        # End only processes with this fixture's private HOME before removing it.
        for proc in Path('/proc').iterdir():
            if not proc.name.isdigit(): continue
            try:
                if ('HOME='+str(self.tmp)).encode()+b'\0' in (proc/'environ').read_bytes():
                    os.kill(int(proc.name),signal.SIGKILL)
            except (OSError,ProcessLookupError,PermissionError): pass
        shutil.rmtree(self.tmp)

def matrix():
    for ci,args in enumerate(COMMANDS):
        if ci%4 != PART: continue
        for state in ['marked','unmarked','sibling_mark','just_started']:
            r=Repo()
            try:
                setup=[]
                if state=='marked': setup.append(r.cmd(['stop','--until-start']))
                if state=='sibling_mark':
                    b=r.sibling();setup.append(r.cmd(['stop','--until-start'],b))
                if state=='just_started':setup.append(r.cmd(['start']))
                before=r.counts();result=r.cmd(args,timeout=16 if args[0]=='warmup' else 10)
                time.sleep(.3)
                status=r.cmd(['status','--json'])
                emit(kind='matrix',args=args,state=state,setup=setup,before=before,after=r.counts(),status=status,**result)
            except Exception as e:emit(kind='matrix_error',args=args,state=state,error=repr(e))
            finally:r.close()

def series(i):
    rng=random.Random(1141000+i);r=Repo(gated=True)
    try:
        targets=[r.root]
        if i%2: targets.append(r.sibling())
        starts=[r.cmd(['start'],root) for root in targets]
        listed=r.wait_listed(targets)
        jobs=[]; modes=['timeout','SIGINT','SIGKILL']
        mode=modes[i%3]
        for j,root in enumerate(targets):
            wait=rng.randint(250,1100) if mode=='timeout' else 12000
            args=['run','e2e',('x' if j==0 else 'y')+'.test.mjs','--wait',str(wait)]
            jobs.append((root,args,r.spawn(args,root)))
        delay=rng.uniform(.08,1.25)
        time.sleep(delay)
        if mode!='timeout':
            for _,_,p in jobs:
                if p.poll() is None:p.send_signal(signal.SIGINT if mode=='SIGINT' else signal.SIGKILL)
        answers=[]
        for root,args,p in jobs:
            try: out,err=p.communicate(timeout=4)
            except sp.TimeoutExpired:
                p.kill();out,err=p.communicate();err+=' [PROBE CLIENT LIMIT]'
            answers.append(dict(root=root.name,args=args,code=p.returncode,text=out+err))
        change='none'
        if i%17==0:
            change='deleted';(targets[0]/'x.test.mjs').unlink()
        elif i%19==0:
            change='edited';p=targets[0]/'x.test.mjs';p.write_text(p.read_text()+'\n//changed before listing ended\n')
        r.gate()
        expected={root.name+'-'+('x' if j==0 else 'y'): (0 if change=='deleted' and j==0 else 1) for j,root in enumerate(targets)}
        end=time.monotonic()+14
        while time.monotonic()<end and not all(r.counts()[k]>=v for k,v in expected.items()):time.sleep(.1)
        time.sleep(.4)
        counts=r.counts()
        emit(kind='series',i=i,seed=1141000+i,mode=mode,delay=delay,listed=listed,change=change,starts=starts,answers=answers,
             expected=expected,counts=counts,exact=all(counts[k]==v for k,v in expected.items()))
    except Exception as e:emit(kind='series_error',i=i,error=repr(e))
    finally:r.close()

if __name__=='__main__':
    matrix()
    # 75 per shard, 300 series per version. Two fixtures at once, with private environments.
    with cf.ThreadPoolExecutor(max_workers=2) as pool:list(pool.map(series,range(PART*75,(PART+1)*75)))
