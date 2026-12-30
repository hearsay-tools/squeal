#!/usr/bin/env python3
"""Independent installer probes. Only disposable inputs below RUNNER_TEMP."""
import argparse, concurrent.futures, fcntl, hashlib, json, os, pathlib, shutil, signal, sqlite3, statistics, subprocess, tarfile, tempfile, threading, time, traceback
P=pathlib.Path
ROOT=P(__file__).resolve().parents[1]
SUB=ROOT
BASE=ROOT/'control'
OUT=ROOT/'evidence'
OUT.mkdir(exist_ok=True)
START=time.monotonic()
RAW=[]
LOCK=threading.Lock()
def emit(kind, **v):
    row=dict(kind=kind,elapsed=round(time.monotonic()-START,3),**v)
    with LOCK:
        RAW.append(row)
        with (OUT/'observations.jsonl').open('a') as f: f.write(json.dumps(row)+'\n')
        print(json.dumps(row),flush=True)
def run(cmd,env=None,cwd=None,timeout=90):
    t=time.monotonic()
    try:
        r=subprocess.run(list(map(str,cmd)),env=env,cwd=cwd, input=b'' ,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=timeout)
        return dict(rc=r.returncode,ms=round((time.monotonic()-t)*1000,3),out=r.stdout.decode(errors='replace'),err=r.stderr.decode(errors='replace'))
    except subprocess.TimeoutExpired as e:
        return dict(rc=124,ms=round((time.monotonic()-t)*1000,3),out=(e.stdout or b'').decode(errors='replace'),err=(e.stderr or b'').decode(errors='replace'))
def need(r,what):
    if r['rc']: raise RuntimeError(what+': '+json.dumps(r))
    return r
class Home:
    def __init__(self,name):
        self.h=P(tempfile.mkdtemp(prefix=name+'-',dir=os.environ['TMPDIR'])).resolve()
        self.env={k:v for k,v in os.environ.items() if k in ['PATH','LANG','LC_ALL','SHELL']}
        self.env.update(HOME=str(self.h),GIT_NO_REPLACE_OBJECTS='1')
        dirs={'TMPDIR':'tmp','XDG_DATA_HOME':'data space','XDG_CONFIG_HOME':'config space','XDG_STATE_HOME':'state space','XDG_CACHE_HOME':'cache space','XDG_RUNTIME_DIR':'run','CODEX_HOME':'codex','CLAUDE_CONFIG_DIR':'claude','SQUEAL_BIN_DIR':'bin','SQUEAL_NATIVE_HOME':'native','PI_CODING_AGENT_DIR':'pi'}
        for k,v in dirs.items():
            (self.h/v).mkdir(mode=0o700)
            self.env[k]=str(self.h/v)
        self.env['SQUEAL_RELEASE_SOURCE']=str(ROOT/'assets-head')
        self.launch=self.h/'bin/squeal'
        self.plugin=self.h/'claude/plugins/cache/hearsay/squeal/0.1.812'
        shutil.copytree(ROOT/'stable/plugins/claude-code',self.plugin,symlinks=True)
        # The installed release needs its optional watcher, as a normal installation has.
        (self.plugin/'node_modules').symlink_to(SUB/'node_modules',target_is_directory=True)
        reg=self.h/'claude/plugins/installed_plugins.json'
        reg.write_text(json.dumps({'version':2,'plugins':{'squeal@hearsay':[{'scope':'user','installPath':str(self.plugin),'version':'0.1.812'}]}}))
        self.launch.write_text('#!/bin/sh\n# squeal-launcher format 10\nexec '+shlex_quote(shutil.which('node'))+' --disable-warning=ExperimentalWarning '+shlex_quote(str(self.plugin/'dist/cli/squeal.mjs'))+' "$@"\n')
        self.launch.chmod(0o755)
        self.repos=[]
        self.repo=self.h/'r';self.repo.mkdir()
        self.repos=[self.repo]
        cfg={'nodeTest':[{'name':'app','include':['**/*.test.mjs']}],'baseline':{'onStart':'lookup-then-run-missing'},'coverage':{'enabled':False}}
        (self.repo/'squeal.config.json').write_text(json.dumps(cfg))
        (self.repo/'package.json').write_text('{"type":"module"}')
        (self.repo/'a.test.mjs').write_text("import test from 'node:test';import assert from 'node:assert/strict';test('independent-check',()=>assert.equal(1,1));\n")
        (self.repo/'node_modules').mkdir()
        need(self.call(['git','init','-q']),'init')
        need(self.call(['git','add','.']),'add')
        need(self.call(['git','-c','user.name=Probe','-c','user.email=probe@example.org','commit','-qm','fixture']),'commit')
    def call(self,cmd,cwd=None,timeout=90,extra=None):
        return run(cmd,env=self.env| (extra or {}),cwd=cwd or self.repo,timeout=timeout)
    def switch(self,who='head',method='shell',back=False,version=None,extra=None):
        source=SUB if who=='head' else BASE
        assets=ROOT/('assets-head' if who=='head' else 'assets-base')
        if version=='0.2.0-beta.255': assets=ROOT/'assets-beta'
        if method=='shell':
            cmd=['sh',source/'install.sh','--yes']+(['--rollback'] if back else ['--native','--version',version or '0.1.812','--claude-code'])
        else:
            cmd=[source/'rust/target/debug/squeal','update','--yes']+(['--rollback'] if back else ['--version',version or '0.1.812'])
        return self.call(cmd,extra={'SQUEAL_RELEASE_SOURCE':str(assets)}| (extra or {}))
    def stop(self):
        for q in self.repos:
            self.call([self.launch,'stop'],cwd=q,timeout=15)
            self.call([SUB/'rust/target/debug/squeal','stop'],cwd=q,timeout=15)
            self.call(['node','--disable-warning=ExperimentalWarning',self.plugin/'dist/cli/squeal.mjs','stop'],cwd=q,timeout=15)
    def close(self):
        self.stop()
        shutil.rmtree(self.h)
def shlex_quote(s):
    return "'"+s.replace("'","'\\''")+"'"

def check(mode, i):
    h=Home('a')
    try:
        if mode in ['immediate','stable-shell']:
            need(h.call([h.launch,'start']),'stable start')
            r=h.switch(method='cli' if mode=='immediate' else 'shell')
            emit(mode,i=i,**r);need(r,mode)
            assert 'TS daemon PID' in r['out']+r['err']
        else:
            need(h.switch(version='0.2.0-beta.255'),'old beta prep')
            need(h.call([h.launch,'start']),'old beta start')
            if mode=='mixed':
                r=h.switch(method='cli');emit(mode,i=i,**r);need(r,mode)
                assert 'native clone daemon PID' in r['out']
            else:
                new=h.h/'unseen';need(h.call(['git','clone','-q',h.repo,new]),'clone'); h.repos.append(new)
                (new/'node_modules').mkdir()
                before=h.launch.read_bytes(); target=os.readlink(h.h/'native/current')
                kill='' if mode=='unseen' else ['between','scan2','between','scan4','scan3'][i%5]
                r=h.switch(extra={'NODE_OPTIONS':'--require='+str(ROOT/'scripts/again.cjs'),'UNSEEN':str(new),'KILL':kill})
                emit(mode,i=i,kill=kill,**r)
                need(json.loads((h.h/'seam').read_text()),'unseen launch')
                if kill:
                    assert r['rc']!=0 and (h.h/'interrupted').read_text()==kill
                    assert not (h.h/'native/pending.json').exists()
                    assert before==h.launch.read_bytes() and target==os.readlink(h.h/'native/current')
                    r=h.switch();emit('normal-after-kill',i=i,**r);need(r,'normal after kill')
                else:
                    need(r,'unseen'); assert r['err'].count('retrying')==1
                assert str(new) in r['err']
        assert os.readlink(h.h/'native/current')=='versions/0.1.812'
    finally:
        h.close()
import sys
failed=[]
for arg in sys.argv[1:]:
    mode, n=arg.split(':')
    for i in range(int(n)):
        try: check(mode,i)
        except Exception as e:
            traceback.print_exc(); failed.append((mode,i))
            if i==1 and (mode,0) in failed: break
    print('SERIES',mode,sum(k==mode for k,_ in failed),'failed in',i+1,flush=True)
assert not failed, failed
