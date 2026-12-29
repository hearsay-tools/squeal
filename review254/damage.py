#!/usr/bin/env python3
"""Independent line254 B: 60 live SQLite damage placements, no installed tools.
Every case owns its temporary clone, HOME, logs, processes and store. Raw JSON
separates phase coverage, observed damage, repair and final verdict proof.
"""
import argparse, concurrent.futures, contextlib, gzip, json, os, pathlib, random, shutil, signal, sqlite3, struct, subprocess, tempfile, time, traceback
P=pathlib.Path

def run(cmd,cwd,env,timeout=25,input=None):
    p=subprocess.run([str(x) for x in cmd],cwd=cwd,env=env,input=input,text=True,capture_output=True,timeout=timeout)
    return {'code':p.returncode,'out':p.stdout,'err':p.stderr}

def wait(f,seconds=15,interval=.02):
    end=time.monotonic()+seconds
    last=None
    while time.monotonic()<end:
        try:
            last=f()
            if last:return last
        except (sqlite3.Error,FileNotFoundError,ProcessLookupError):pass
        time.sleep(interval)
    return None

class Case:
    def __init__(self,bundles,version,case,out):
        self.base=P(tempfile.mkdtemp(prefix='b254-',dir=os.environ['TMPDIR']))
        self.root=self.base/'r';self.root.mkdir()
        for p in ['home','tmp','run','state','cache']: (self.base/p).mkdir()
        self.env={'PATH':os.environ['PATH'],'HOME':str(self.base/'home'),'TMPDIR':str(self.base/'tmp'),'XDG_RUNTIME_DIR':str(self.base/'run'),'XDG_STATE_HOME':str(self.base/'state'),'XDG_CACHE_HOME':str(self.base/'cache'),'GIT_NO_REPLACE_OBJECTS':'1','GIT_CONFIG_NOSYSTEM':'1','GIT_AUTHOR_NAME':'Review','GIT_AUTHOR_EMAIL':'review@example.invalid','GIT_COMMITTER_NAME':'Review','GIT_COMMITTER_EMAIL':'review@example.invalid'}
        self.version=version;self.case=case;self.out=out;self.history=[]
        b=bundles/version
        self.cli=[b/'bin/squeal'] if version=='head' else ['node',b/'plugins/claude-code/dist/cli/squeal.mjs']
        self.roots=[self.root];self.db=self.root/'.git/squeal/store.sqlite'
        self.pids=set()
    def call(self,args,root=None,timeout=25,input=None):
        r=run(self.cli+args,root or self.root,self.env,timeout,input)
        self.history.append({'args':args,'root':str((root or self.root).name),'code':r['code'],'out':r['out'][-12000:],'err':r['err'][-12000:]})
        return r
    def git(self,args,root=None):
        r=run(['git']+args,root or self.root,self.env)
        if r['code']:raise RuntimeError(('git',args,r))
        return r['out'].strip()
    def sql(self,s,args=(),write=False):
        con=sqlite3.connect(self.db,timeout=.1)
        try:
            ret=con.execute(s,args).fetchall()
            if write:con.commit()
            return ret
        finally:con.close()
    def process_ids(self):
        # Only private processes whose complete argv names this case directory.
        found=[]
        for proc in P('/proc').iterdir():
            if not proc.name.isdigit():continue
            try:
                args=(proc/'cmdline').read_bytes().split(b'\0')
                if any(str(self.base).encode() in x for x in args) and any(b'squeal' in x for x in args):
                    if int(proc.name)!=os.getpid():found.append(int(proc.name))
            except OSError:pass
        self.pids.update(found)
        return found
    def freeze(self):
        ids=self.process_ids()
        for pid in ids:
            with contextlib.suppress(ProcessLookupError):os.kill(pid,signal.SIGSTOP)
        return ids
    def thaw(self,ids):
        for pid in ids:
            with contextlib.suppress(ProcessLookupError):os.kill(pid,signal.SIGCONT)
    def finish(self):
        for root in self.roots:
            with contextlib.suppress(Exception):self.call(['stop'],root,timeout=5)
        for pid in self.process_ids():
            with contextlib.suppress(ProcessLookupError):os.kill(pid,signal.SIGCONT)
            with contextlib.suppress(ProcessLookupError):os.kill(pid,signal.SIGTERM)
        time.sleep(.1)
        for pid in self.process_ids():
            with contextlib.suppress(ProcessLookupError):os.kill(pid,signal.SIGKILL)
        (self.out/f'case-{self.case:02d}-{self.version}-commands.json').write_text(json.dumps(self.history,indent=2))
        shutil.rmtree(self.base)
    def hook(self,root,event='PostToolUse'):
        payload={'cwd':str(root),'session_id':f'damage-{self.case}','hook_event_name':event,'source':'startup','tool_name':'Write','tool_input':{'file_path':str(root/'lib.mjs')},'tool_response':{'success':True}}
        return self.call(['hook','claude-code','session-start' if event=='SessionStart' else 'post-tool-use'],root,input=json.dumps(payload))
    def setup(self,phase):
        self.git(['init','-q']);self.git(['config','user.name','Review']);self.git(['config','user.email','review@example.invalid'])
        conf={'nodeTest':[{'name':'app','include':['*.test.mjs']}],'coverage':{'enabled':False},'runner':{'timeoutMs':5000},'baseline':{'onStart':'lookup-only'},'shared':{'ref':'refs/squeal','lookAgain':{'everySeconds':1,'forSeconds':25}}}
        (self.root/'squeal.config.json').write_text(json.dumps(conf));(self.root/'package.json').write_text('{"private":true,"type":"module"}');(self.root/'lib.mjs').write_text('export const value=1;\n');(self.root/'.gitignore').write_text('node_modules/\n')
        # 160 files make the multi-transaction importer observable, while the
        # runtime tests have no external reads that would prevent sharing.
        count=160 if phase=='import' else 6
        for i in range(count):
            body="import test from 'node:test';import assert from 'node:assert/strict';import {value} from './lib.mjs';import {appendFileSync} from 'node:fs';import {setTimeout} from 'node:timers/promises';\n"
            body+=f"test('real-{i}',async()=>{{appendFileSync({json.dumps(str(self.base/'starts'))},'{i}\\n');await setTimeout(20);assert.equal(value,1);}});\n"
            (self.root/f'{i}.test.mjs').write_text(body)
        self.git(['add','.']);self.git(['commit','-qm','fixture']);(self.root/'node_modules').mkdir()
        # Build a real completed export using the same tested runtime. Then
        # remove its store by cloning; no manufacturing of imports or claims.
        self.call(['start']);done=self.call(['run','--all','--wait=60000'],timeout=70)
        if done['code'] not in (0,1):raise RuntimeError(('donor run',done))
        self.call(['stop']);export=self.base/'results.gz'
        ex=self.call(['export','--out',str(export)])
        if ex['code'] or not export.exists():raise RuntimeError(('export',ex))
        remote=self.base/'remote.git';self.git(['clone','-q','--bare',str(self.root),str(remote)])
        donor=self.root;self.root=self.base/'c'
        self.git(['clone','-q',str(remote),str(self.root)],root=donor)
        (self.root/'node_modules').mkdir();self.db=self.root/'.git/squeal/store.sqlite'
        self.roots=[self.root]
        for n in ('p','q'):
            p=self.base/n;self.git(['worktree','add','-q','--detach',str(p)]);(p/'node_modules').mkdir();self.roots.append(p)
        self.donor=donor;self.export=export;self.remote=remote;self.count=count
        self.call(['start'])
        if not wait(lambda:self.db.exists() and self.sql("SELECT count(*) FROM test_file_keys")[0][0]>=count,15):raise RuntimeError('consumer inventory absent')
        self.sql("INSERT OR REPLACE INTO meta(key,value) VALUES ('store.full-check',?)",(str(int(time.time()*1000)),),True)
        self.sql('PRAGMA wal_checkpoint(TRUNCATE)')
        self.pages={n:p for n,p in self.sql("SELECT name,rootpage FROM sqlite_schema WHERE rootpage>0")}
    def publish(self):
        out=self.call(['ci','publish',str(self.export)],self.donor)
        # The donor's origin is installed explicitly: its bare clone didn't add it.
        if out['code']:
            self.git(['remote','add','origin',str(self.remote)],self.donor)
            out=self.call(['ci','publish',str(self.export)],self.donor)
        if out['code']:raise RuntimeError(('publish',out))
    def activate(self,phase):
        if phase=='import':
            # Observe the completion marker before corrupting, not just a fetch.
            self.publish()
            active=wait(lambda:self.sql("SELECT count(*) FROM meta WHERE key LIKE 'importing:%'")[0][0],12,.0005)
            return bool(active), 'importing:%'
        if phase=='sharing':
            for root in self.roots:
                cfg=json.loads((root/'squeal.config.json').read_text());cfg['baseline']['onStart']='lookup-then-run-missing';(root/'squeal.config.json').write_text(json.dumps(cfg))
            # Slow bodies create a real claim long enough to inspect.
            for root in self.roots:
                for file in root.glob('*.test.mjs'):
                    file.write_text(file.read_text().replace('setTimeout(20)','setTimeout(1200)'))
                self.call(['start'],root)
            active=wait(lambda:self.sql("SELECT (SELECT count(*) FROM test_file_keys WHERE pending='running')>0 AND EXISTS(SELECT 1 FROM meta WHERE key LIKE 'claim-wait:%' AND value<>'')")[0][0],10,.005)
            return bool(active),'running owner plus persisted claim-wait peer'
        # Edit a learned common dependency and send a real hook payload.
        self.publish()
        wait(lambda:self.sql('SELECT count(*) FROM imports')[0][0],12)
        for root in self.roots:
            self.call(['start'],root)
            (root/'lib.mjs').write_text('export const value=2;\n')
            self.hook(root)
        active=wait(lambda:self.sql("SELECT count(*) FROM test_file_keys WHERE pending IS NOT NULL")[0][0],10,.005)
        return bool(active),'pending after lib.mjs hook'

def wal_checksum(data,endian,s0=0,s1=0):
    words=struct.unpack(endian+'I'*(len(data)//4),data)
    for i in range(0,len(words),2):s0=(s0+words[i]+s1)&0xffffffff;s1=(s1+words[i+1]+s0)&0xffffffff
    return s0,s1

def inject(case,target,variant):
    page=case.pages[target];db=case.db
    with db.open('rb') as f:header=f.read(100)
    size=struct.unpack('>H',header[16:18])[0];size=65536 if size==1 else size
    offset=(page-1)*size
    def change(data):
        b=bytearray(data)
        if variant==0:b[:]=bytes(len(b))
        elif variant==1:b[:]=bytes((i*37+19)&255 for i in range(len(b)))
        elif variant==2:b[0]=0 # impossible btree type
        else:b[:8]=b'BROKEN!!'
        return bytes(b)
    ids=case.freeze()
    changed=[]
    try:
        with db.open('r+b',buffering=0) as f:f.seek(offset);old=f.read(size);f.seek(offset);f.write(change(old));os.fsync(f.fileno())
        changed.append('main')
        wal=P(str(db)+'-wal')
        if wal.exists() and wal.stat().st_size>=32:
            raw=bytearray(wal.read_bytes());ps=struct.unpack('>I',raw[8:12])[0];frame=24+ps
            frames=(len(raw)-32)//frame;hit=False
            for i in range(frames):
                off=32+i*frame
                if struct.unpack('>I',raw[off:off+4])[0]==page:
                    raw[off+24:off+24+ps]=change(raw[off+24:off+24+ps]);hit=True
            if hit:
                endian='<' if struct.unpack('>I',raw[:4])[0]==0x377f0682 else '>'
                s0,s1=wal_checksum(raw[:24],endian)
                for i in range(frames):
                    off=32+i*frame;s0,s1=wal_checksum(raw[off:off+8]+raw[off+24:off+24+ps],endian,s0,s1)
                    raw[off+16:off+24]=struct.pack('>II',s0,s1)
                with wal.open('r+b',buffering=0) as f:f.write(raw);os.fsync(f.fileno())
                changed.append('wal-checksummed')
    finally:case.thaw(ids)
    return {'page':page,'page_size':size,'changed':changed,'frozen_pids':len(ids)}

def one(bundles,out,num,version):
    phase=['import','sharing','edit'][(num//4)%3];variant=num%4
    target=['test_file_keys','import_rekeys','test_file_imports','results','meta'][num//12]
    row={'case':num,'version':version,'phase':phase,'target':target,'variant':variant,'status':'unverified','wrong_passes':0,'verdict_mismatches':0,'missing':None}
    c=Case(bundles,version,num,out)
    try:
        c.setup(phase);active,proof=c.activate(phase);row['phase_observed']=active;row['phase_proof']=proof
        if num//12==4:
            # Ensure this exact logical target has a committed WAL frame before
            # mutating. WAL bytes are rechecksummed, so a dropped torn tail
            # cannot quietly turn this into a non-damage control.
            c.sql("INSERT OR REPLACE INTO meta(key,value) VALUES ('damage-probe',?)",(str(num),),True)
        row['injection']=inject(c,target,variant)
        mark=P(str(c.db)+'.check-failed')
        row['marked_live']=bool(wait(lambda:mark.exists(),4))
        # A normal new start owns rotation. Never delete or replace the store
        # ourselves, and do not synthesize a mark.
        for root in c.roots:
            with contextlib.suppress(Exception):c.call(['stop'],root,timeout=5)
        row['restart']=c.call(['start'],timeout=15)
        if row['restart']['code']:
            # A damaged owner may take a moment to drop the lock. One explicit
            # restart after it exits is the user-visible repair operation.
            wait(lambda:not c.process_ids(),3)
            row['restart_after_exit']=c.call(['start'],timeout=15)
        for root in c.roots[1:]:c.call(['start'],root,timeout=10)
        checks=[]
        for root in c.roots:
            r=c.call(['status','--json','--wait=15000','.'],root,timeout=20)
            try:s=json.loads(r['out'])
            except json.JSONDecodeError:s={}
            sel=s.get('selection',{});files=sel.get('testFiles',[])
            checks.append({'root':root.name,'exit':r['code'],'files':files,'wait':s.get('wait')})
            for file in files:
                path=file.get('path') or file.get('testPath')
                if not path or not (root/path).is_file():continue
                direct=run(['node','--test',str(root/path)],root,c.env,5)
                expected='pass' if direct['code']==0 else 'fail'
                current=file.get('state')=='current' or file.get('current') is True
                if current and file.get('verdict')!=expected:row['verdict_mismatches']+=1
                if current and file.get('verdict')=='pass' and expected=='fail':row['wrong_passes']+=1
        row['checks']=checks
        row['missing']=sum(max(0,c.count-len(ch['files']))+sum(not(f.get('state')=='current' or f.get('current') is True) for f in ch['files']) for ch in checks)
        archives=[p.name for p in c.db.parent.iterdir() if p.name.startswith('store.sqlite.corrupt-') and not p.name.endswith(('-wal','-shm'))]
        row['archives']=archives;row['mark_after']=mark.exists()
        with contextlib.suppress(sqlite3.Error):row['old_pending_imports']=c.sql("SELECT count(*) FROM meta WHERE key LIKE 'importing:%'")[0][0]
        with contextlib.suppress(sqlite3.Error):row['claim_waits']=c.sql("SELECT count(*) FROM meta WHERE key LIKE 'claim-wait:%' AND value<>''")[0][0]
        if phase in ('import','edit'):
            row['ci_reloaded']=bool(wait(lambda:c.sql('SELECT count(*) FROM imports')[0][0]>0,8))
        row['status']='pass' if len(archives)==1 and row['missing']==0 and row['verdict_mismatches']==0 and row.get('old_pending_imports',0)==0 and row.get('claim_waits',0)==0 and row.get('ci_reloaded',True) and not mark.exists() else 'failed'
        if not active and row['status']=='pass':row['status']='unverified-window'
    except Exception as e:row['error']=repr(e);row['trace']=traceback.format_exc();row['status']='harness-error'
    finally:c.finish()
    return row

def main():
    a=argparse.ArgumentParser();a.add_argument('--bundles',type=P,required=True);a.add_argument('--out',type=P,required=True);a.add_argument('--shard',type=int,default=0);a.add_argument('--shards',type=int,default=60);o=a.parse_args();o.out.mkdir(parents=True,exist_ok=True)
    rows=[]
    for n in range(60):
        if n%o.shards!=o.shard:continue
        head=one(o.bundles.resolve(),o.out,n,'head');rows.append(head)
        if head['status']=='failed':
            stable=one(o.bundles.resolve(),o.out,n,'stable');rows.append(stable)
            head['stable_comparison']=stable['status']
        (o.out/'rows.json').write_text(json.dumps(rows,indent=2))
        print(json.dumps({k:head.get(k) for k in ['case','status','phase_observed','wrong_passes','missing','stable_comparison','error']}),flush=True)
    # Product faults are evidence, not a harness failure that hides artifacts.
    return 0
if __name__=='__main__':raise SystemExit(main())
