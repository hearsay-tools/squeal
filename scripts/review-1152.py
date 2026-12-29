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
OUT = Path(os.environ['RUNNER_TEMP']) / ('rows-' + LABEL + '.jsonl')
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
    h = Path(tempfile.mkdtemp(prefix='rev1152-', dir=Path('/tmp').resolve())).resolve()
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

def random_series(shell):
    for seed in range(300):
        r=random.Random(seed)
        h=machine()
        model={p:user(json.loads((h/p).read_text()),p,h) for p in PATHS}
        errors=[]
        actions=[('install','0.2.0-beta.104'),('install','0.2.0-beta.105'),('install','0.2.0-beta.106'),('rollback',None),('install','0.2.0-beta.107'),('uninstall',None)]
        for step,(action,version) in enumerate(actions):
            if step:
                for p in PATHS:
                    doc=json.loads((h/p).read_text())
                    doc['user']['edit'+str(step)]=[r.randrange(100000),r.choice(['astral \U0001f600','x\ny','quote "',''])]
                    model[p]=user(doc,p,h)
                    text=json.dumps(doc,ensure_ascii=r.choice([True,False]),indent=r.choice([None,2,4]))
                    if r.choice([True,False]): text=text.replace('\n','\r\n')
                    if r.choice([True,False]): text+='\n'
                    put(h,p,text).chmod(r.choice([0o600,0o640,0o644]))
            modes={p:(h/p).stat().st_mode & 0o777 for p in PATHS}
            code,output=run(h,True if action=='uninstall' else shell,action,version or '0.2.0-beta.104')
            losses=[]
            for p in PATHS:
                try:
                    got=user(json.loads((h/p).read_text()),p,h)
                    if got!=model[p]: losses.append(dict(path=p,expected=model[p],actual=got))
                    if (h/p).stat().st_mode & 0o777 != modes[p]: losses.append(dict(path=p,mode='changed'))
                except Exception as e: losses.append(dict(path=p,error=str(e)))
            if code or losses:
                errors.append(dict(step=step,action=action,code=code,losses=losses,output=output[-2500:]))
                break
        row(group='random',shell=shell,seed=seed,pass_=not errors,errors=errors)
        shutil.rmtree(h)

def targeted(shell,case):
    h=machine()
    if case=='secondary-options':
        (h/PATHS[3]).unlink()
        put(h,'.config/opencode/config.json','{"plugin":["other"]}')
    code,out=run(h,shell)
    if code:
        row(group='targeted',shell=shell,case=case,stage='setup',code=code,output=out[-2500:])
        shutil.rmtree(h)
        return
    p=h/( '.config/opencode/config.json' if case=='secondary-options' else PATHS[2])
    text=p.read_text()
    if case=='secondary-options':
        doc=json.loads(text)
        doc['plugin']=[[x,{'mine':7}] if isinstance(x,str) and x.startswith('file:') else x for x in doc['plugin']]
        text=json.dumps(doc)
    elif case=='duplicate': text=text.replace('{','{"mine":1,"mine":2,',1)
    elif case=='large-number': text=text.replace('{','{"mine":9007199254740993,',1)
    elif case=='bom': text='\ufeff'+text
    elif case=='invalid': text='invalid JSON'
    elif case=='newline': text=text.rstrip('\n')
    p.write_text(text)
    check_code,check_output=run(h,False,'check')
    code,out=run(h,False,'rollback')
    after=p.read_text() if p.exists() else '<missing>'
    row(group='targeted',shell=shell,case=case,check_code=check_code,check_output=check_output[-1500:],code=code,output=out[-2000:],before=text,after=after)
    shutil.rmtree(h)

def aliases(shell):
    h=machine()
    put(h,'other/plugins/custom/bin/squeal',TS)
    put(h,'outside/bin/squeal',TS)
    (h/'claude/plugins').symlink_to('../other/plugins')
    put(h,'other/plugins/installed_plugins.json',json.dumps({'plugins':{'squeal@hearsay':[{'installPath':str(h/p)} for p in ['other/plugins/custom','claude/plugins/custom','outside']]}}))
    code,out=run(h,shell)
    row(group='A',shell=shell,code=code,outside_unchanged=(h/'outside/bin/squeal').read_text()==TS,switched='format 11' in (h/'other/plugins/custom/bin/squeal').read_text(),output=out[-1500:])
    shutil.rmtree(h)

def crashes():
    for direction in ['install','rollback']:
        # Debug hook enumerates each committed switch write (not inner temp writes).
        for point in range(40):
            h=machine()
            if direction=='rollback':
                code,out=run(h,False)
                if code:
                    row(group='crash',direction=direction,point=point,setup_code=code,output=out[-1500:]); break
            code,out=run(h,False,direction,extra={'SQUEAL_TEST_CRASH_AT':str(point)})
            if code==0:
                row(group='crash-end',direction=direction,first_nonkill=point)
                shutil.rmtree(h); break
            pending=h/'native/pending.json'
            killed=code==-9 and pending.exists()
            # Keep current user edits while recovery chooses finish or undo.
            p=h/PATHS[2]
            doc=json.loads(p.read_text()); doc['crash_user']=point; p.write_text(json.dumps(doc))
            c,o=run(h,False,'install' if point%2==0 else 'rollback')
            kept=json.loads(p.read_text()).get('crash_user')==point
            row(group='crash',direction=direction,point=point,killed=killed,recovery_code=c,user_kept=kept,pending=pending.exists(),output=o[-1500:])
            shutil.rmtree(h)

def restarts(shell, deterministic=False, script=None):
    h=machine()
    repo=h/'repo'
    repo.mkdir()
    put(h,'repo/a.test.mjs',"import test from 'node:test';test('works',()=>{});")
    put(h,'repo/squeal.config.json',json.dumps({'nodeTest':[{'name':'app','include':['**/*.test.mjs']}],'coverage':{'enabled':False}}))
    subprocess.run(['git','init','-q',str(repo)],check=True)
    version=subprocess.check_output([str(BIN),'--version'],text=True).strip()
    arch='aarch64' if platform.machine() in ('aarch64','arm64') else 'x86_64'
    target=arch+('-unknown-linux-musl' if sys.platform=='linux' else '-apple-darwin')
    pack=subprocess.run(['node','--import','tsx','scripts/package-rust-bundle.ts','--binary',str(BIN),'--target',target,'--version',version,'--out',str(h/'assets')],cwd=ROOT,env=environment(h),capture_output=True,timeout=120)
    args=['sh',str(ROOT/'install.sh'),'--claude'] if shell else [str(BIN),'update']
    first=subprocess.run([*args,'--yes','--version',version],cwd=repo,env=environment(h),capture_output=True,timeout=120) if pack.returncode==0 else pack
    if first.returncode:
        row(group='C',shell=shell,setup_code=first.returncode,output=(first.stdout+first.stderr).decode(errors='replace')[-2500:]); return
    subprocess.run([str(h/'bin/squeal'),'start'],cwd=repo,env=environment(h),capture_output=True,timeout=40)
    before=subprocess.run([str(BIN),'update','--check','--version',version],cwd=repo,env=environment(h),capture_output=True,timeout=40)
    extra={}
    if deterministic:
        match=re.search(r'native clone daemon PID (\d+):',before.stdout.decode())
        if not match:
            row(group='C-forced',shell=shell,setup='no daemon');return
        hookfile=put(h,'restart.cjs',r'''
const cp=require('node:child_process'),fs=require('node:fs');
const exec=cp.execFileSync,{HOME,OLD_PID}=process.env;
function alive(){try{process.kill(Number(OLD_PID),0);if(process.platform==='linux' && /\) [ZXx] /.test(fs.readFileSync('/proc/'+OLD_PID+'/stat','utf8')))return false;return true;}catch{return false;}}
cp.execFileSync=(cmd,args,...rest)=>{
 if(cmd==='ps' && !fs.existsSync(HOME+'/restarted') && !alive()){
  const opts={cwd:HOME+'/repo',timeout:20000,encoding:'utf8',env:{...process.env,NODE_OPTIONS:''}};
  const run=(...argv)=>exec(HOME+'/bin/squeal',argv,opts);
  run('start');run('status','--wait','15000','a.test.mjs');
  const report=run('update','--check');
  if(!report.includes('native clone daemon PID') || report.includes('PID '+OLD_PID+':'))throw Error(report);
  fs.writeFileSync(HOME+'/restarted',report);
 }
 return exec(cmd,args,...rest);
};
''')
        extra={'NODE_OPTIONS':'--require '+str(hookfile),'OLD_PID':match[1]}
    done=threading.Event()
    counts=[]
    def hook():
        while not done.is_set():
            try:
                p=subprocess.run([str(h/'bin/squeal'),'hook','claude-code','session-start'],input=json.dumps({'session_id':'review-loop','cwd':str(repo)}).encode(),cwd=repo,env=environment(h),capture_output=True,timeout=30)
                counts.append(p.returncode)
            except subprocess.TimeoutExpired: counts.append(124)
            done.wait(.2)
    thread=threading.Thread(target=hook)
    thread.start()
    time.sleep(.8)
    started=time.monotonic()
    code,out=run(h,shell,extra=extra,script=script)
    done.set(); thread.join(35)
    after=subprocess.run([str(BIN),'update','--check','--version','0.2.0-beta.104'],cwd=repo,env=environment(h),capture_output=True,timeout=40)
    report=(after.stdout+after.stderr).decode(errors='replace')
    row(group='C-forced' if deterministic else 'C',shell=shell,mutant=bool(script),code=code,seconds=time.monotonic()-started,hooks=counts,restarted=(h/'restarted').exists(),had_daemon='native clone daemon PID' in before.stdout.decode(),old_daemon_left='native clone daemon PID' in report,output=out[-2500:],after=report[-2500:])
    subprocess.run([str(BIN),'stop','--until-start'],cwd=repo,env=environment(h),capture_output=True,timeout=40)
    shutil.rmtree(h)

def shell_crashes():
    for direction in ['install','rollback']:
        for point in range(120):
            h=machine()
            if direction=='rollback':
                code,out=run(h,True)
                if code:
                    row(group='shell-crash',direction=direction,point=point,setup_code=code,output=out[-1500:]); return
            hook=put(h,'crash.cjs',r'''
const fs=require('node:fs');let step=-1;
for(const name of ['renameSync','unlinkSync','rmSync','rmdirSync']) {
 const real=fs[name];fs[name]=(...args)=>{
  if(step>=0 && step++===Number(process.env.REVIEW_CRASH)) process.kill(process.pid,'SIGKILL');
  if(step<0 && name==='renameSync' && /\/(pending\.json|versions\/[^/]+)$/.test(args[1])) step=0;
  return real(...args);
 };
}
''')
            code,out=run(h,True,direction,extra={'NODE_OPTIONS':'--require '+str(hook),'REVIEW_CRASH':str(point)})
            if code==0:
                row(group='shell-crash-end',direction=direction,first_nonkill=point)
                shutil.rmtree(h);break
            pending=h/'native/pending.json'
            killed=code in [-9,137] and pending.exists()
            p=h/PATHS[2]
            doc=json.loads(p.read_text());doc['crash_user']=point;p.write_text(json.dumps(doc))
            recovery='install' if point%2==0 else 'rollback'
            c,o=run(h,True,recovery)
            kept=json.loads(p.read_text()).get('crash_user')==point
            row(group='shell-crash',direction=direction,point=point,killed=killed,recovery=recovery,recovery_code=c,user_kept=kept,pending=pending.exists(),output=o[-1500:])
            shutil.rmtree(h)

def mutations():
    original=(ROOT/'install.sh').read_text()
    cases=[
      ('external-containment',"if (real.startsWith(plugins+'/'))",'if (true)','outside'),
      ('whole-owned-fingerprint',"check(fingerprint(value)===installed || reinstalled(path,original,value),'modified since installation: '+path);","check(true,'modified since installation: '+path);",'owned'),
      ('user-entry-removal','if (present && !present.size) return;','if (false) return;','removed'),
      ('document-contents','JSON.parse(content(node)) : {};','{} : {};','contents'),
      ('mode-preservation','before?.mode ?? 0o600','0o600','mode'),
      ('newline-preservation',"+(raw.endsWith('\\n')?'\\n':'')","+'\\n'",'newline'),
    ]
    for name,before,after,scenario in cases:
        h=machine()
        if before not in original:
            row(group='mutation',guard=name,result='not-applied');shutil.rmtree(h);continue
        mutant=put(h,'mutant.sh',original.replace(before,after,1))
        if scenario=='outside':
            put(h,'outside/bin/squeal',TS)
            put(h,'claude/plugins/installed_plugins.json',json.dumps({'plugins':{'squeal@hearsay':[{'installPath':str(h/'outside')}]}}))
            code,out=run(h,True,script=mutant)
            caught=code==0 and (h/'outside/bin/squeal').read_text()!=TS
        elif scenario=='owned':
            code,out=run(h,True)
            put(h,'bin/squeal','user-owned-edited-launcher')
            code,out=run(h,True,'rollback',script=mutant)
            caught=code==0 and (h/'bin/squeal').read_text()!='user-owned-edited-launcher'
        elif scenario=='removed':
            code,out=run(h,True)
            put(h,PATHS[2],'{"user":{"seed":1}}')
            code,out=run(h,True,'install','0.2.0-beta.105',script=mutant)
            caught=code==0 and bool(json.loads((h/PATHS[2]).read_text()).get('packages'))
        else:
            p=h/PATHS[2]
            text=p.read_text().rstrip('\n')
            p.write_text(text);p.chmod(0o640)
            code,out=run(h,True,script=mutant)
            caught=code==0 and (not json.loads(p.read_text()).get('user') if scenario=='contents' else (p.stat().st_mode & 0o777)!=0o640 if scenario=='mode' else p.read_text().endswith('\n'))
        row(group='mutation',guard=name,result='killed' if caught else 'survived',code=code,output=out[-1500:])
        shutil.rmtree(h)

def native_mutations(mutant):
    global BIN
    original_bin=BIN
    for guard in ['containment','fingerprint','settings-link','removed','secondary','dedup','mode','newline','cas']:
        h=machine()
        setup=0
        if guard=='containment':
            put(h,'outside/bin/squeal',TS)
            put(h,'claude/plugins/installed_plugins.json',json.dumps({'plugins':{'squeal@hearsay':[{'installPath':str(h/'outside')}]}}))
        elif guard=='secondary':
            (h/PATHS[3]).unlink();put(h,'.config/opencode/config.json','{"plugin":["other"]}')
            setup,_=run(h,True)
        elif guard in ['fingerprint','settings-link','removed','cas']:
            setup,_=run(h,False)
            if guard=='fingerprint':put(h,'bin/squeal','user-owned-edited-launcher')
            elif guard=='settings-link':
                put(h,'user-config.json',(h/PATHS[2]).read_text())
                (h/PATHS[2]).unlink();(h/PATHS[2]).symlink_to(h/'user-config.json')
            elif guard=='removed':put(h,PATHS[2],'{"user":{"seed":1}}')
        elif guard=='dedup':
            doc=json.loads((h/PATHS[2]).read_text())
            doc['packages'].append('../../data/squeal/pi/another')
            put(h,PATHS[2],json.dumps(doc))
        elif guard in ['mode','newline']:
            p=h/PATHS[2];p.write_text(p.read_text().rstrip('\n'));p.chmod(0o640)
        if setup:
            row(group='native-mutation',guard=guard,result='setup-failed',code=setup);shutil.rmtree(h);continue
        BIN=mutant
        extra={'REVIEW_GUARD_MUTANT':guard}
        if guard=='cas':extra['REVIEW_EDIT_BEFORE_COMMIT']=str(h/PATHS[2])
        code,out=run(h,False,'rollback' if guard in ['fingerprint','settings-link','cas'] else 'install','0.2.0-beta.105',extra=extra)
        BIN=original_bin
        p=h/PATHS[2]
        if guard=='containment':caught=code==0 and (h/'outside/bin/squeal').read_text()!=TS
        elif guard=='fingerprint':caught=code==0 and (h/'bin/squeal').read_text()!='user-owned-edited-launcher'
        elif guard=='settings-link':caught=code==0
        elif guard=='removed':caught=code==0 and bool(json.loads(p.read_text()).get('packages'))
        elif guard=='secondary':caught=code==0 and (h/PATHS[3]).exists()
        elif guard=='dedup':caught=code==0 and sum(isinstance(v,str) and 'data/squeal/pi/current' in v for v in json.loads(p.read_text())['packages'])>1
        elif guard=='mode':caught=code==0 and (p.stat().st_mode & 0o777)!=0o640
        elif guard=='newline':caught=code==0 and p.read_text().endswith('\n')
        else:caught=code==0 and not json.loads(p.read_text()).get('user_new_edit')
        row(group='native-mutation',guard=guard,result='killed' if caught else 'survived',code=code,output=out[-1500:])
        shutil.rmtree(h)

if len(sys.argv)>4 and sys.argv[4]=='mutations':
    native_mutations(Path(sys.argv[5]).resolve())
else:
    # Run 3 fills only invalid/missing native paths. The confirmed rare
    # large-number and duplicate-key faults are deliberately not repeated.
    aliases(False)
    for case in ['newline','bom','invalid']:
        targeted(False,case)
    restarts(False)
    restarts(True, deterministic=True)
    if LABEL=='head':
        original=(ROOT/'install.sh').read_text()
        mutant=Path(tempfile.mkdtemp(prefix='rev1152-stop-',dir=Path('/tmp').resolve()))/'mutant.sh'
        mutant.write_text(original.replace('let next = await scan();','let next = await scan(); return;',1))
        restarts(True, deterministic=True, script=mutant)
        shutil.rmtree(mutant.parent)
        crashes()
        random_series(False)
