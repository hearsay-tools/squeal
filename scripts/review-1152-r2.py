"""Disposable independent review probes. Runs only on a GitHub runner."""
import base64
import gzip
import hashlib
import io
import json
import os
from pathlib import Path
import platform
import random
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import threading
import time

assert os.environ.get('GITHUB_ACTIONS') == 'true', 'GitHub only'
ROOT = Path(sys.argv[1]).resolve()
BIN = Path(sys.argv[2]).resolve()
LABEL = sys.argv[3]
OUT = Path(os.environ['TMPDIR']) / ('rows-' + LABEL + '.jsonl')
INVENTORY = (ROOT / 'rust/crates/squeal-cli/src/update/inventory.txt').read_text().splitlines()
TS = '#!/bin/sh\n# squeal-launcher format 10\necho old\n'
PATHS = ['claude/settings.json', 'codex/hooks.json', '.pi/agent/settings.json', '.config/opencode/opencode.json', '.gemini/antigravity-cli/hooks.json']

def row(**data):
    data.update(label=LABEL, os=platform.system())
    text = json.dumps(data, ensure_ascii=True)
    print(text, flush=True)
    with OUT.open('a') as f:
        f.write(text + '\n')

def put(h, p, text):
    p = h / p
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(text)
    return p

def asset(h, version):
    system = 'linux' if sys.platform == 'linux' else 'darwin'
    arch = 'arm64' if platform.machine() in ('aarch64', 'arm64') else 'x64'
    stem = system + '-' + arch
    target = ('aarch64' if arch == 'arm64' else 'x86_64') + ('-unknown-linux-musl' if system == 'linux' else '-apple-darwin')
    binary = ('#!/bin/sh\nif [ "$1" = --version ]; then echo ' + version + '; else echo native; fi\n').encode()
    sha = lambda b: hashlib.sha256(b).hexdigest()
    files = {p: (binary if p == 'bin/squeal' else p.encode(), 493 if p == 'bin/squeal' else 420) for p in INVENTORY if p != 'bundle.json'}
    manifest = dict(schemaVersion=1, version=version, platform=stem, target=target, commit='a'*40, files=[dict(path=p,sha256=sha(b),size=len(b),mode=m) for p,(b,m) in files.items()])
    # Native verification pins the manifest's JSON.stringify(..., null, 2)
    # bytes, including the final newline, as well as its parsed values.
    files['bundle.json'] = ((json.dumps(manifest, indent=2)+'\n').encode(), 420)
    tar = io.BytesIO()
    with tarfile.open(fileobj=tar, mode='w', format=tarfile.USTAR_FORMAT) as t:
        for p,(b,m) in sorted(files.items()):
            info = tarfile.TarInfo(p)
            info.size, info.mode = len(b), m
            t.addfile(info, io.BytesIO(b))
    # Squeal's closed tar format permits exactly two end blocks, without
    # Python tarfile's extra padding to a 10 KiB record boundary.
    end = sum(512 + ((len(b)+511)//512)*512 for b,m in files.values()) + 1024
    archive = gzip.compress(tar.getvalue()[:end])
    desc = dict(schemaVersion=1,version=version,tag='squeal--v'+version,platform=stem,target=target,commit='a'*40,asset='squeal-'+stem+'.tar.gz',size=len(archive),sha256=sha(archive),binarySize=len(binary),binarySha256=sha(binary))
    put(h, 'assets/'+desc['asset'], '') .write_bytes(archive)
    put(h, 'assets/squeal-'+stem+'.sha256.json', json.dumps(desc))

def machine():
    h = Path(tempfile.mkdtemp(prefix='rev1152-', dir=Path(os.environ['TMPDIR']).resolve())).resolve()
    for p in ['tmp','run','bin','data/squeal/pi/old/dist/cli','data/squeal/opencode']:
        (h/p).mkdir(parents=True, exist_ok=True)
    put(h,'data/squeal/pi/old/dist/cli/squeal.mjs','')
    put(h,'bin/squeal',TS).chmod(0o755)
    for p in PATHS:
        doc = {'user':{'seed':1}}
        if p == PATHS[2]: doc['packages'] = ['../../data/squeal/pi/old','other']
        if p == PATHS[3]: doc['plugin'] = ['other']
        put(h,p,json.dumps(doc)+'\n')
    return h

def environment(h, extra=None):
    env = dict(PATH=os.environ['PATH'], HOME=str(h), GIT_NO_REPLACE_OBJECTS='1')
    for k,p in dict(TMPDIR='tmp',XDG_DATA_HOME='data',XDG_CONFIG_HOME='.config',XDG_STATE_HOME='state',XDG_CACHE_HOME='cache',XDG_RUNTIME_DIR='run',CODEX_HOME='codex',CLAUDE_CONFIG_DIR='claude',SQUEAL_BIN_DIR='bin',SQUEAL_NATIVE_HOME='native',SQUEAL_RELEASE_SOURCE='assets').items(): env[k]=str(h/p)
    env.update(extra or {})
    return env

def run(h, shell, action='install', version='0.2.0-beta.104', extra=None, script=None):
    args = ['sh', str(script or ROOT/'install.sh')] if shell else [str(BIN),'update']
    if action=='install':
        asset(h,version)
        args += ['--yes','--version',version]
        if shell: args += ['--pi','--opencode','--claude','--codex','--antigravity']
    elif action=='check': args += ['--check','--version',version]
    else: args += ['--'+action,'--yes']
    try:
        p=subprocess.run(args,cwd=h,env=environment(h,extra),stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=90)
        return p.returncode,(p.stdout+p.stderr).decode(errors='replace')
    except subprocess.TimeoutExpired:
        return 124,'timeout 90s'

def user(doc,p,h):
    doc=json.loads(json.dumps(doc))
    key='packages' if p==PATHS[2] else 'plugin' if p==PATHS[3] else None
    if key:
        doc[key]=[v for v in doc.get(key,[]) if not (isinstance(v,str) and ('data/squeal/' in v))]
    else:
        hooks=doc.get('hooks',{})
        for k,items in list(hooks.items()):
            hooks[k]=[v for v in items if str(h/'native') not in json.dumps(v)]
            if not hooks[k]: del hooks[k]
        if not hooks: doc.pop('hooks',None)
    return doc


def snapshot(h):
    out={}
    for p in h.rglob('*'):
        rel=p.relative_to(h)
        if rel.parts[0] in ('assets','tmp','run','state','cache','repo'): continue
        if p.is_symlink(): out[str(rel)]=['link',os.readlink(p)]
        elif p.is_file(): out[str(rel)]=['file',p.stat().st_mode & 0o777,hashlib.sha256(p.read_bytes()).hexdigest()]
    return out

def changed(a,b):
    return sorted(k for k in set(a)|set(b) if a.get(k)!=b.get(k))

def edit(h,path,field):
    p=h/path
    text=p.read_text()
    p.write_text(text.replace('{','{'+field+',',1))

def invoke(h,shell,action,version='0.2.0-beta.105',mutant=None):
    return run(h,shell,action,version,extra={'REVIEW_MUTANT':mutant} if mutant else None,
               script=Path(os.environ['SHELL_MUTANT']) if mutant and shell else None)

LOSSY=[('large',PATHS[2],'"mine":9007199254740993'),
       ('duplicate',PATHS[2],'"mine":1,"mine":2'),
       ('escaped-duplicate',PATHS[0],'"mine":{"x":1,"\\u0078":2}'),
       ('rounded-decimal',PATHS[3],'"mine":[1.0000000000000001]'),
       ('codex-duplicate',PATHS[1],'"mine":1,"mine":2')]

def b1(shell):
    for case,path,field in LOSSY:
        for action in ('install','rollback','reinstall'):
            h=machine()
            code,output=run(h,True)
            if code: raise RuntimeError(('b1 setup',code,output))
            edit(h,path,field)
            before=snapshot(h)
            ver='0.2.0-beta.104' if action=='reinstall' else '0.2.0-beta.105'
            code,output=invoke(h,shell,'install' if action=='reinstall' else action,ver)
            delta=changed(before,snapshot(h))
            row(group='B1',shell=shell,case=case,action=action,code=code,named=path in output,unchanged=not delta,changed=delta,output=output[-1800:])
            shutil.rmtree(h)

def b2(shell,mutant=None):
    for filename in ('config.json','opencode.jsonc'):
        for action in (('rollback',) if mutant else ('install','rollback','reinstall')):
            h=machine()
            (h/PATHS[3]).unlink()
            path='.config/opencode/'+filename
            put(h,path,'{"plugin":["other"],"user":{"seed":1}}')
            code,output=run(h,True)
            if code: raise RuntimeError(('b2 setup',code,output))
            p=h/path
            doc=json.loads(p.read_text())
            for i,v in enumerate(doc['plugin']):
                if isinstance(v,str) and v.startswith('file:'):doc['plugin'][i]=[v,{'mine':7,'deep':[True,'option']}]
            p.write_text(json.dumps(doc))
            ver='0.2.0-beta.104' if action=='reinstall' else '0.2.0-beta.105'
            code,output=invoke(h,shell,'install' if action=='reinstall' else action,ver,mutant)
            after=json.loads(p.read_text())
            kept=after==doc if action!='rollback' else after=={'plugin':['other'],'user':{'seed':1}}
            rollback_code=None;rollback_kept=None
            if action!='rollback' and code==0:
                rollback_code,ro=invoke(h,shell,'rollback',mutant=mutant)
                rollback_kept=json.loads(p.read_text())=={'plugin':['other'],'user':{'seed':1}}
            row(group='B2' if not mutant else 'mutation',guard=mutant,shell=shell,file=filename,action=action,code=code,correct=kept,rollback_code=rollback_code,rollback_correct=rollback_kept,before=doc,after=after,primary_created=(h/PATHS[3]).exists(),output=output[-1800:])
            shutil.rmtree(h)

SPELLINGS=['1.0','1e3','0.1','-0','1.25e+2','1.5e-6','5e-324','1e21',
           '[1,[2.0,{"nested":"\\u0061\\ud83d\\ude00"}]]',
           '"quote \\\"x\\\":999 and colon :"','0.000','-1.25e-3']

def ordinary(shell):
    for seed in range(150):
        h=machine(); r=random.Random(seed)
        comment='// user comment and URL https://example.invalid\r\n{"plugin":["other"]}\r\n'
        commented=put(h,'.config/opencode/opencode.jsonc',comment) if seed%3==0 else None
        code,output=run(h,shell)
        if code: raise RuntimeError(('ordinary setup',code,output))
        steps=[]
        actions=[('install','0.2.0-beta.105'),('install','0.2.0-beta.105'),('rollback','0.2.0-beta.105'),('install','0.2.0-beta.106')]
        for step,(action,version) in enumerate(actions):
            models={};before_files={};modes={}
            case=(seed+step)%15
            for i,path in enumerate(PATHS):
                p=h/path
                try:doc=json.loads(p.read_text())
                except json.JSONDecodeError:doc={}
                doc.pop('ordinary',None)
                doc['user_edit']=[seed,step,i]
                text=json.dumps(doc,ensure_ascii=r.choice([True,False]),indent=r.choice([None,2]))
                raw=SPELLINGS[case%len(SPELLINGS)]
                text=text.replace('{','{"ordinary":'+raw+',',1)
                if case==12 and i==2:text=''
                if case==13 and i==2:text='{}'
                if case==14:text=text.replace('\n','\r\n')
                if case%2:text+='\n'
                p.write_bytes(text.encode());p.chmod(r.choice([0o600,0o640,0o644]))
                models[path]=user(json.loads(text),path,h) if text.strip() else None
                modes[path]=p.stat().st_mode & 0o777
                before_files[path]=p.read_bytes()
            code,output=run(h,shell,action,version)
            losses=[]
            for path in PATHS:
                p=h/path
                if models[path] is None:
                    if p.read_bytes()!=before_files[path]:losses.append(path+':empty changed')
                else:
                    try:
                        if user(json.loads(p.read_text()),path,h)!=models[path]:losses.append(path+':user content')
                    except Exception:losses.append(path+':unreadable')
                if p.stat().st_mode & 0o777!=modes[path]:losses.append(path+':mode')
            if commented and commented.read_bytes()!=comment.encode():losses.append('commented JSONC changed')
            steps.append(dict(step=step,case=case,spelling=SPELLINGS[case%len(SPELLINGS)],action=action,code=code,lossless=not losses,losses=losses,output=output[-1200:] if code or losses else ''))
        row(group='ordinary',shell=shell,seed=seed,steps=steps)
        shutil.rmtree(h)

def live_refusals(shell):
    h=machine();repo=h/'repo';repo.mkdir()
    put(h,'repo/a.test.mjs',"import test from 'node:test';test('works',()=>{});")
    put(h,'repo/squeal.config.json',json.dumps({'nodeTest':[{'name':'app','include':['**/*.test.mjs']}],'coverage':{'enabled':False}}))
    subprocess.run(['git','init','-q',str(repo)],check=True)
    version=subprocess.check_output([str(BIN),'--version'],text=True).strip()
    arch='aarch64' if platform.machine() in ('aarch64','arm64') else 'x86_64'
    target=arch+('-unknown-linux-musl' if sys.platform=='linux' else '-apple-darwin')
    pack=subprocess.run(['node','--import','tsx','scripts/package-rust-bundle.ts','--binary',str(BIN),'--target',target,'--version',version,'--out',str(h/'assets')],cwd=ROOT,env=environment(h),capture_output=True,timeout=120)
    if pack.returncode:raise RuntimeError(('pack live',pack.stdout,pack.stderr))
    setup=subprocess.run(['sh',str(ROOT/'install.sh'),'--yes','--version',version,'--pi','--claude','--opencode','--codex'],cwd=repo,env=environment(h),capture_output=True,timeout=120)
    if setup.returncode:raise RuntimeError(('install live',setup.stdout,setup.stderr))
    start=subprocess.run([str(h/'bin/squeal'),'start'],cwd=repo,env=environment(h),capture_output=True,timeout=40)
    status=subprocess.run([str(h/'bin/squeal'),'status','--wait','15000','a.test.mjs'],cwd=repo,env=environment(h),capture_output=True,timeout=40)
    check=subprocess.run([str(BIN),'update','--check','--version',version],cwd=repo,env=environment(h),capture_output=True,timeout=40)
    match=re.search(rb'native clone daemon PID (\d+):',check.stdout)
    if not match:raise RuntimeError(('no live PID',start.stdout,status.stdout,check.stdout,check.stderr))
    pid=int(match[1]);edit(h,PATHS[2],'"mine":9007199254740993')
    for action in ('install','rollback','reinstall'):
        before=snapshot(h)
        code,output=invoke(h,shell,'install' if action=='reinstall' else action,version if action=='reinstall' else '0.2.0-beta.105')
        after=snapshot(h)
        try:os.kill(pid,0);alive=True
        except ProcessLookupError:alive=False
        if sys.platform=='linux' and alive:
            alive=') Z ' not in Path('/proc/'+str(pid)+'/stat').read_text()
        check=subprocess.run([str(BIN),'update','--check','--version',version],cwd=repo,env=environment(h),capture_output=True,timeout=40)
        pids=sorted(set(int(x) for x in re.findall(rb'native clone daemon PID (\d+):',check.stdout)))
        row(group='refusal-live',shell=shell,action=action,code=code,named=PATHS[2] in output,changed=changed(before,after),same_daemon=alive and pids==[pid],pid=pid,after_pids=pids,output=output[-1800:])
    subprocess.run([str(BIN),'stop','--until-start'],cwd=repo,env=environment(h),capture_output=True,timeout=40)
    shutil.rmtree(h)

def mutations(shell):
    global BIN
    original=BIN
    if not shell:BIN=Path(os.environ['NATIVE_MUTANT'])
    for guard,field in [('number','"mine":9007199254740993'),('duplicate','"mine":{"x":1,"\\u0078":2}'),('decimal','"mine":1.0')]:
        h=machine();code,output=run(h,True)
        if code:raise RuntimeError(('mutation setup',output))
        edit(h,PATHS[2],field);before=(h/PATHS[2]).read_bytes()
        code,output=invoke(h,shell,'rollback',mutant=guard)
        caught=(code==0 and (h/PATHS[2]).read_bytes()!=before) if guard!='decimal' else code!=0
        row(group='mutation',shell=shell,guard=guard,code=code,killed=caught,output=output[-1600:])
        shutil.rmtree(h)
    b2(shell,'source')
    BIN=original

if os.environ.get('MUTATION_RUN')=='1':
    mutations(True);mutations(False)
else:
    for shell in (True,False):
        b1(shell);b2(shell)
        if LABEL=='head':live_refusals(shell)
        if sys.platform=='linux':ordinary(shell)
