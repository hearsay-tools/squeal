#!/usr/bin/env python3
"""Independent line254 B2: isolated-I/O crash/reopen damage probes.

This is deliberately NOT a live SQLite-error-observation test: after a live
phase is witnessed and the fixture is frozen, damage is injected and all
known holders are killed. A child SQLite oracle must prove the corrupted
logical image before and after the kill. The exact native-created corrupted
store, WAL and SHM bytes are restored at the same paths for a stable control
only when the head fails. Every damage case also has a no-damage control with
the same SQL reads, raw audits, freeze, crash, restart and passive settlement.
"""
import argparse, contextlib, hashlib, json, os, pathlib, re, shutil, signal, socket, sqlite3, struct, subprocess, sys, tempfile, time, traceback
P=pathlib.Path

# SQLite connections never coexist in a process with raw store descriptors.
SQL_CHILD=r'''
import json,sqlite3,sys,urllib.parse
p=json.loads(sys.stdin.read());db=None
try:
    path=p['path'];read=p.get('readonly',True)
    db=sqlite3.connect('file:'+urllib.parse.quote(path)+'?mode=ro',uri=True,timeout=.25) if read else sqlite3.connect(path,timeout=.25)
    db.execute('PRAGMA busy_timeout=250')
    if p.get('oracle'):
        integrity=db.execute('PRAGMA integrity_check').fetchall()
        rows=db.execute('SELECT count(*) FROM "'+p['target'].replace('"','""')+'"').fetchall()
        print(json.dumps({'ok':integrity==[('ok',)],'integrity':integrity,'target_rows':rows}))
    else:
        rows=db.execute(p['sql'],p.get('args',[])).fetchall()
        if p.get('write'):db.commit()
        print(json.dumps({'rows':rows}))
except Exception as e:
    print(json.dumps({'ok':False,'error':str(e),'sqlite_code':getattr(e,'sqlite_errorcode',None),'sqlite_name':getattr(e,'sqlite_errorname',None)}))
finally:
    if db is not None:db.close()
'''

# All raw reads/writes, checksum changes and snapshot/restore happen here,
# in a fresh child with no SQLite import or database connection.
RAW_CHILD=r'''
import hashlib,json,os,pathlib,re,shutil,stat,struct,sys
P=pathlib.Path;p=json.loads(sys.stdin.read());db=P(p['db']);folder=db.parent

def hashes():
    names=['store.sqlite','store.sqlite-wal','store.sqlite-shm','store.sqlite.check-failed']
    return {n:hashlib.sha256((folder/n).read_bytes()).hexdigest() if (folder/n).is_file() else None for n in names}

def copytree(src,dst):
    dst.mkdir(parents=True,exist_ok=True);skipped=[]
    for path in src.rglob('*'):
        info=path.lstat();out=dst/path.relative_to(src)
        if stat.S_ISDIR(info.st_mode):out.mkdir(parents=True,exist_ok=True)
        elif stat.S_ISREG(info.st_mode):out.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(path,out);os.chmod(out,stat.S_IMODE(info.st_mode))
        else:skipped.append(str(path.relative_to(src)))
    return skipped

def checksum(data,endian,s0=0,s1=0):
    words=struct.unpack(endian+'I'*(len(data)//4),data)
    for i in range(0,len(words),2):s0=(s0+words[i]+s1)&0xffffffff;s1=(s1+words[i+1]+s0)&0xffffffff
    return s0,s1

op=p['op'];out={}
if op=='snapshot':
    dst=P(p['snapshot']);skipped=copytree(folder,dst);out={'hashes':hashes(),'skipped_nonregular':skipped}
elif op=='restore':
    # The caller killed all case-owned holders and verified their absence.
    src=P(p['snapshot'])
    if folder.exists():shutil.rmtree(folder)
    skipped=copytree(src,folder);out={'hashes':hashes(),'skipped_nonregular':skipped}
elif op=='audit':
    mark=folder/'store.sqlite.check-failed';current=False;problem=None
    if mark.exists():
        try:
            note=json.loads(mark.read_text());info=db.stat();current=note.get('file',{}).get('dev')==info.st_dev and note.get('file',{}).get('ino')==info.st_ino
        except Exception as e:problem=str(e)
    out={'hashes':hashes(),'archives':[f.name for f in folder.iterdir() if re.fullmatch(r'store\.sqlite\.corrupt-\d+(?:-[0-9a-f]{32}|-\d+)?',f.name)],'mark':current,'mark_exists':mark.exists(),'mark_invalid':problem,'stale_mark':mark.exists() and not current}
elif op=='inject':
    before=hashes();page=p['page'];variant=p['variant'];noop=p.get('noop',False)
    with db.open('rb') as f:header=f.read(100)
    size=struct.unpack('>H',header[16:18])[0];size=65536 if size==1 else size
    def change(data):
        b=bytearray(data)
        if noop:return bytes(b)
        if variant==0:b[:]=bytes(len(b))
        elif variant==1:b[:]=bytes((i*37+19)&255 for i in range(len(b)))
        elif variant==2:b[0]=0
        else:b[:8]=b'BROKEN!!'
        return bytes(b)
    changed=[]
    with db.open('r+b',buffering=0) as f:
        f.seek((page-1)*size);old=f.read(size)
        if len(old)!=size:raise RuntimeError('target page absent from main store')
        if not noop:f.seek((page-1)*size);f.write(change(old));os.fsync(f.fileno());changed.append('main')
    wal=P(str(db)+'-wal')
    if wal.exists() and wal.stat().st_size>=32:
        raw=bytearray(wal.read_bytes());ps=struct.unpack('>I',raw[8:12])[0];frame=24+ps
        frames=(len(raw)-32)//frame;hit=False
        for i in range(frames):
            at=32+i*frame
            if struct.unpack('>I',raw[at:at+4])[0]==page:
                raw[at+24:at+24+ps]=change(raw[at+24:at+24+ps]);hit=True
        if hit and not noop:
            endian='<' if struct.unpack('>I',raw[:4])[0]==0x377f0682 else '>'
            s0,s1=checksum(raw[:24],endian)
            for i in range(frames):
                at=32+i*frame;s0,s1=checksum(raw[at:at+8]+raw[at+24:at+24+ps],endian,s0,s1)
                raw[at+16:at+24]=struct.pack('>II',s0,s1)
            with wal.open('r+b',buffering=0) as f:f.write(raw);os.fsync(f.fileno())
            changed.append('wal-checksummed')
    out={'page':page,'page_size':size,'changed':changed,'before':before,'after':hashes(),'noop':noop}
else:raise RuntimeError('unknown operation')
print(json.dumps(out))
'''

def run(cmd,cwd,env,timeout=25,input=None):
    p=subprocess.run([str(x) for x in cmd],cwd=cwd,env=env,input=input,text=True,capture_output=True,timeout=timeout)
    return {'code':p.returncode,'out':p.stdout,'err':p.stderr}

def child(code,payload,env,timeout=15):
    r=run([sys.executable,'-c',code],None,env,timeout,json.dumps(payload))
    if r['code']:raise RuntimeError(('I/O child failed',r))
    return json.loads(r['out'])

def wait(f,seconds=15,interval=.1):
    end=time.monotonic()+seconds
    while time.monotonic()<end:
        try:
            value=f()
            if value:return value
        except (sqlite3.Error,FileNotFoundError,ProcessLookupError):pass
        time.sleep(interval)
    return None

class Case:
    def __init__(self,bundles,num,out,label):
        self.base=P(tempfile.mkdtemp(prefix='b2-',dir=os.environ['TMPDIR']))
        self.root=self.base/'r';self.root.mkdir()
        for p in ['home','tmp','run','state','cache','snapshots']:(self.base/p).mkdir()
        self.env={'PATH':os.environ['PATH'],'HOME':str(self.base/'home'),'TMPDIR':str(self.base/'tmp'),'XDG_RUNTIME_DIR':str(self.base/'run'),'XDG_STATE_HOME':str(self.base/'state'),'XDG_CACHE_HOME':str(self.base/'cache'),'GIT_NO_REPLACE_OBJECTS':'1','GIT_CONFIG_NOSYSTEM':'1','GIT_AUTHOR_NAME':'Review','GIT_AUTHOR_EMAIL':'review@example.invalid','GIT_COMMITTER_NAME':'Review','GIT_COMMITTER_EMAIL':'review@example.invalid'}
        self.bundles=bundles;self.num=num;self.out=out;self.label=label;self.version='head';self.roots=[self.root];self.db=self.root/'.git/squeal/store.sqlite';self.history=[]
    def command(self):
        return [self.bundles/'head/bin/squeal'] if self.version=='head' else ['node',self.bundles/'stable/plugins/claude-code/dist/cli/squeal.mjs']
    def call(self,args,root=None,timeout=25,input=None):
        try:r=run(self.command()+args,root or self.root,self.env,timeout,input)
        except subprocess.TimeoutExpired as e:
            self.history.append({'version':self.version,'args':args,'root':str((root or self.root).name),'code':'timeout','timeout':timeout});raise
        self.history.append({'version':self.version,'args':args,'root':str((root or self.root).name),'code':r['code'],'out':r['out'][-14000:],'err':r['err'][-14000:]})
        return r
    def git(self,args,root=None):
        r=run(['git']+args,root or self.root,self.env)
        if r['code']:raise RuntimeError(('git',args,r))
        return r['out'].strip()
    def sql_details(self,s,args=(),write=False):
        return child(SQL_CHILD,{'path':str(self.db),'sql':s,'args':args,'write':write,'readonly':not write},self.env)
    def sql(self,s,args=(),write=False):
        value=self.sql_details(s,args,write)
        if 'error' in value:raise sqlite3.OperationalError(json.dumps(value))
        return value['rows']
    def oracle(self,target):
        return child(SQL_CHILD,{'path':str(self.db),'oracle':True,'target':target},self.env)
    def raw(self,op,**kwargs):
        return child(RAW_CHILD,dict(op=op,db=str(self.db),**kwargs),self.env)
    def inode_holders(self):
        images={}
        for path in self.db.parent.iterdir():
            if path.is_file():
                st=path.stat();images[(st.st_dev,st.st_ino)]=path.name
        found=[]
        for proc in P('/proc').iterdir():
            if not proc.name.isdigit():continue
            try:
                for fd in (proc/'fd').iterdir():
                    try:
                        st=fd.stat();name=images.get((st.st_dev,st.st_ino))
                        if name:found.append({'pid':int(proc.name),'fd':fd.name,'store_file':name})
                    except OSError:pass
            except OSError:pass
        return found
    def socket_owners(self):
        found=[]
        for path in (self.base/'run').rglob('*'):
            if not path.is_socket():continue
            try:
                with socket.socket(socket.AF_UNIX) as peer:
                    peer.settimeout(.3);peer.connect(str(path));pid,uid,gid=struct.unpack('3i',peer.getsockopt(socket.SOL_SOCKET,socket.SO_PEERCRED,12))
                    found.append({'pid':pid,'uid':uid,'gid':gid,'socket':str(path)})
            except OSError:pass
        return found
    def process_details(self):
        found=[];holders={p['pid'] for p in self.inode_holders()}
        for p in P('/proc').iterdir():
            if not p.name.isdigit() or int(p.name)==os.getpid():continue
            try:
                args=(p/'cmdline').read_bytes().split(b'\0')
                env=(p/'environ').read_bytes().split(b'\0')
                private_env=(b'HOME='+str(self.base/'home').encode()) in env
                private_argv=any(str(self.base).encode() in x for x in args)
                cwd=os.readlink(p/'cwd')
                private_cwd=cwd==str(self.base) or cwd.startswith(str(self.base)+'/')
                if private_env or private_argv or private_cwd or int(p.name) in holders or int(p.name) in getattr(self,'verified_owners',set()):
                    fields=(p/'stat').read_text().rsplit(')',1)[1].split()
                    found.append({'pid':int(p.name),'private_home':private_env,'private_argv':private_argv,'private_cwd':private_cwd,'inode_holder':int(p.name) in holders,'state':fields[0],'parent':int(fields[1]),'starttime':fields[19],'argv':[os.fsdecode(a) for a in args if a]})
            except OSError:pass
        return found
    def process_ids(self):return [p['pid'] for p in self.process_details()]
    def freeze(self):
        self.owner_proof=self.socket_owners();self.verified_owners={p['pid'] for p in self.owner_proof}
        if not self.owner_proof:raise RuntimeError('unverified-socket-owner')
        self.inodes_at_freeze=self.inode_holders();ids=set()
        for _ in range(5):
            details=self.process_details()
            for p in details:
                ids.add(p['pid'])
                with contextlib.suppress(ProcessLookupError):os.kill(p['pid'],signal.SIGSTOP)
            time.sleep(.025)
            if all(p['state'] in ('T','t','Z') for p in self.process_details()):break
        self.holders_at_freeze=self.process_details()
        if not self.holders_at_freeze or any(p['state'] not in ('T','t','Z') for p in self.holders_at_freeze):raise RuntimeError(('unverified-freeze',self.holders_at_freeze))
        return sorted(ids)
    def crash(self,ids=None):
        before=self.process_details();ids=set(ids or ())|{p['pid'] for p in before}
        for pid in ids:
            with contextlib.suppress(ProcessLookupError):os.kill(pid,signal.SIGKILL)
        gone=bool(wait(lambda:not self.process_ids(),5,.05))
        return {'signalled_pids':len(ids),'no_fixture_holders':gone,'before':before,'after':self.process_details(),'remaining_inode_holders':self.inode_holders()}
    def hook(self,root):
        payload={'cwd':str(root),'session_id':f'damage2-{self.num}','hook_event_name':'PostToolUse','tool_name':'Write','tool_input':{'file_path':str(root/'lib.mjs')},'tool_response':{'success':True}}
        return self.call(['hook','claude-code','post-tool-use'],root,input=json.dumps(payload))
    def setup(self,phase):
        self.git(['init','-q']);self.git(['config','user.name','Review']);self.git(['config','user.email','review@example.invalid'])
        conf={'nodeTest':[{'name':'app','include':['*.test.mjs']}],'coverage':{'enabled':False},'baseline':{'onStart':'lookup-only'},'shared':{'ref':'refs/squeal','lookAgain':{'everySeconds':1,'forSeconds':90}}}
        (self.root/'squeal.config.json').write_text(json.dumps(conf));(self.root/'package.json').write_text('{"private":true,"type":"module"}');(self.root/'lib.mjs').write_text('export const value=1;\n');(self.root/'.gitignore').write_text('node_modules/\n')
        self.count=160 if phase=='import' else 6
        for i in range(self.count):
            body="import test from 'node:test';import assert from 'node:assert/strict';import {value} from './lib.mjs';import {appendFileSync} from 'node:fs';import {setTimeout} from 'node:timers/promises';\n"
            body+=f"test('real-{i}',async()=>{{appendFileSync({json.dumps(str(self.base/'starts'))},'{i}\\n');await setTimeout(20);assert.equal(value,1);}});\n"
            (self.root/f'{i}.test.mjs').write_text(body)
        self.git(['add','.']);self.git(['commit','-qm','fixture']);(self.root/'node_modules').mkdir()
        self.call(['start']);done=self.call(['run','--all','--wait=60000'],timeout=70)
        if done['code']!=0:raise RuntimeError(('donor run failed',done))
        self.call(['stop']);self.export=self.base/'results.gz'
        ex=self.call(['export','--out',str(self.export)])
        if ex['code'] or not self.export.exists():raise RuntimeError(('export failed',ex))
        self.remote=self.base/'remote.git';self.git(['clone','-q','--bare',str(self.root),str(self.remote)])
        self.donor=self.root;self.git(['remote','add','origin',str(self.remote)],self.donor)
        self.root=self.base/'c';self.git(['clone','-q',str(self.remote),str(self.root)],self.donor)
        (self.root/'node_modules').mkdir();self.db=self.root/'.git/squeal/store.sqlite';self.roots=[self.root]
        for name in ['p','q']:
            peer=self.base/name;self.git(['worktree','add','-q','--detach',str(peer)]);(peer/'node_modules').mkdir();self.roots.append(peer)
        self.call(['start'])
        if not wait(lambda:self.sql('SELECT count(*) FROM test_file_keys')[0][0]>=self.count,15):raise RuntimeError('consumer inventory absent')
        # Keep the independent daily checker out of the selected-path probe.
        # A dormant corrupt page is unverified-access, not an observed error.
        self.sql("INSERT OR REPLACE INTO meta(key,value) VALUES ('store.full-check',?)",(str(int(time.time()*1000)),),True)
        checkpoint=self.sql('PRAGMA wal_checkpoint(TRUNCATE)',write=True)
        self.pages={n:p for n,p in self.sql('SELECT name,rootpage FROM sqlite_schema WHERE rootpage>0')}
        self.history.append({'checkpoint':checkpoint,'pages':self.pages})
    def publish(self):
        out=self.call(['ci','publish',str(self.export)],self.donor)
        if out['code']:raise RuntimeError(('publish failed',out))
    def active_sql(self,phase):
        if phase=='import':return "SELECT count(*) FROM meta WHERE key LIKE 'importing:%'"
        if phase=='sharing':return "SELECT (SELECT count(*) FROM test_file_keys WHERE pending='running')>0 AND EXISTS(SELECT 1 FROM meta WHERE key LIKE 'claim-wait:%' AND value<>'')"
        return "SELECT count(*) FROM test_file_keys WHERE pending IS NOT NULL"
    def activate(self,phase):
        if phase=='import':self.publish()
        elif phase=='sharing':
            for root in self.roots:
                cfg=json.loads((root/'squeal.config.json').read_text());cfg['baseline']['onStart']='lookup-then-run-missing';(root/'squeal.config.json').write_text(json.dumps(cfg))
                for file in root.glob('*.test.mjs'):file.write_text(file.read_text().replace('setTimeout(20)','setTimeout(1800)'))
                self.call(['start'],root)
        else:
            self.publish();wait(lambda:self.sql('SELECT count(*) FROM imports')[0][0],15)
            for root in self.roots:
                # After a repair an edited worktree must run its missing keys.
                cfg=json.loads((root/'squeal.config.json').read_text());cfg['baseline']['onStart']='lookup-then-run-missing';(root/'squeal.config.json').write_text(json.dumps(cfg));self.call(['start'],root)
            for root in self.roots:
                (root/'lib.mjs').write_text('export const value=2;\n');self.hook(root)
        return bool(wait(lambda:self.sql(self.active_sql(phase))[0][0],15,.005))
    def passive_settle(self,phase,version):
        self.version=version
        starts=[]
        # Two explicit registration rounds cover the documented first start
        # that discovers damage and exits, then the next owner that repairs.
        for attempt in range(2):
            for root in self.roots:
                try:r=self.call(['start'],root,timeout=15)
                except subprocess.TimeoutExpired:r={'code':'timeout','out':'','err':''}
                starts.append({'root':root.name,'round':attempt,**r})
            if attempt==0:time.sleep(1)
        # No status --wait, run, retry or warmup: these samples cannot ask for
        # missing runs and cannot convert a late import into an early failure.
        begun=time.monotonic();last=[];settled=False
        while time.monotonic()-begun<60:
            last=[]
            for root in self.roots:
                try:r=self.call(['status','--json','.'],root,timeout=5)
                except subprocess.TimeoutExpired:r={'code':'timeout','out':'','err':''}
                try:s=json.loads(r['out'])
                except (json.JSONDecodeError,TypeError):s={}
                files=s.get('selection',{}).get('testFiles',[])
                last.append({'root':root.name,'exit':r['code'],'files':files,'revision':s.get('revision'),'refinedRevision':s.get('refinedRevision'),'selection':{k:v for k,v in s.get('selection',{}).items() if k!='testFiles'}})
            complete=all(s['exit'] in (0,1) and s['selection'].get('complete') is True and len(s['files'])==self.count and all(f.get('state')=='current' or f.get('current') is True for f in s['files']) for s in last)
            try:
                pending=self.sql("SELECT count(*) FROM meta WHERE key LIKE 'importing:%'")[0][0]
                imported=self.sql('SELECT count(*) FROM imports')[0][0]
            except sqlite3.Error:pending=None;imported=0
            if complete and pending==0 and (phase=='sharing' or imported>0):settled=True;break
            time.sleep(.25)
        return {'starts':starts,'settled':settled,'passive_seconds':round(time.monotonic()-begun,3),'checks':last}
    def verdicts(self,settlement):
        wrong=0;mismatch=0;direct_count=0;missing=0
        for root,s in zip(self.roots,settlement['checks']):
            bypath={f.get('path') or f.get('testPath'):f for f in s['files']}
            # Enumerating actual fixture files catches omitted named entries.
            for path in sorted(root.glob('*.test.mjs')):
                f=bypath.get(path.name)
                if not f or not(f.get('state')=='current' or f.get('current') is True):missing+=1
                direct=run(['node','--test',str(path)],root,self.env,8);direct_count+=1
                if direct['code'] not in (0,1) or not re.search(r'^# tests \d+',direct['out'],re.M):raise RuntimeError(('unverified-direct',direct))
                expected='pass' if direct['code']==0 else 'fail'
                if f and (f.get('state')=='current' or f.get('current') is True):
                    if f.get('verdict')!=expected:mismatch+=1
                    if f.get('verdict')=='pass' and expected=='fail':wrong+=1
        return {'wrong_passes':wrong,'verdict_mismatches':mismatch,'missing':missing,'fresh_direct_runs':direct_count}
    def evaluate(self,phase,version,expect_archive):
        row=self.passive_settle(phase,version);row.update(self.verdicts(row));row['audit']=self.raw('audit')
        try:row['old_pending_imports']=self.sql("SELECT count(*) FROM meta WHERE key LIKE 'importing:%'")[0][0]
        except sqlite3.Error as e:row['old_pending_imports']=None;row['pending_error']=str(e)
        try:row['claim_waits']=self.sql("SELECT count(*) FROM meta WHERE key LIKE 'claim-wait:%' AND value<>''")[0][0]
        except sqlite3.Error:row['claim_waits']=None
        try:row['imports']=self.sql('SELECT count(*) FROM imports')[0][0]
        except sqlite3.Error:row['imports']=None
        archive_ok=len(row['audit']['archives'])==(1 if expect_archive else 0)
        reimport_ok=phase=='sharing' or bool(row['imports'])
        row['status']='pass' if row['settled'] and row['missing']==0 and row['verdict_mismatches']==0 and archive_ok and not row['audit']['mark'] and row['old_pending_imports']==0 and row['claim_waits']==0 and reimport_ok else 'failed'
        return row
    def finish(self):
        for root in self.roots:
            with contextlib.suppress(Exception):self.call(['stop'],root,timeout=4)
        self.crash()
        (self.out/f'case-{self.num:02d}-{self.label}-commands.json').write_text(json.dumps(self.history,indent=2));shutil.rmtree(self.base)

def proven_damage(oracle):
    code=oracle.get('sqlite_code')
    if isinstance(code,int) and code&255 in (11,26):return True
    integrity=oracle.get('integrity')
    return isinstance(integrity,list) and bool(integrity) and integrity!=[['ok']]

def probe(bundles,out,num,control=False):
    phase=['import','sharing','edit'][(num//4)%3];variant=num%4
    target=['test_file_keys','import_rekeys','test_file_imports','results','meta'][num//12]
    row={'case':num,'phase':phase,'target':target,'variant':variant,'control':control,'mode':'freeze-crash-reopen','live_error_observation':False,'status':'unverified'}
    c=Case(bundles,num,out,'control' if control else 'damage')
    try:
        c.setup(phase);row['phase_observed']=c.activate(phase)
        if num//12==4:c.sql("INSERT OR REPLACE INTO meta(key,value) VALUES ('damage-probe',?)",(str(num),),True)
        ids=c.freeze();row['frozen_holders']=len(ids);row['holders_at_freeze']=c.holders_at_freeze;row['socket_owners']=c.owner_proof;row['store_inode_holders']=c.inodes_at_freeze
        row['phase_at_freeze']=c.sql_details(c.active_sql(phase))
        row['oracle_before']=c.oracle(target)
        if not row['oracle_before'].get('ok'):row['status']='unverified-already-damaged';return row
        row['injection']=c.raw('inject',page=c.pages[target],variant=variant,noop=control)
        row['oracle_frozen_after']=c.oracle(target)
        row['crash']=c.crash(ids)
        row['oracle_reopen_after']=c.oracle(target)
        row['damaged_start_input']=c.raw('snapshot',snapshot=str(c.base/'snapshots/input'))
        if not row['crash']['no_fixture_holders'] or row['crash']['remaining_inode_holders']:row['status']='unverified-holders-remain';return row
        if control:
            if not row['oracle_frozen_after'].get('ok') or not row['oracle_reopen_after'].get('ok'):row['status']='control-damaged-by-instrumentation';return row
        elif not all(proven_damage(row[k]) for k in ['oracle_frozen_after','oracle_reopen_after']):
            row['status']='unverified-oracle-or-injection';return row
        # If no ref was published during sharing, publish after the crash so
        # the import-bookkeeping target is actually read after reopening too.
        if phase=='sharing':c.publish()
        row['head']=c.evaluate(phase,'head',not control)
        row['status']=row['head']['status']
        active_frozen=row['phase_at_freeze'].get('rows',[[0]])[0][0]
        if row['status']=='pass' and not(row['phase_observed'] and active_frozen):row['status']='unverified-window'
        if not control and row['head']['status']=='failed':
            row['head_holders_stopped']=c.crash()
            restored=c.raw('restore',snapshot=str(c.base/'snapshots/input'))
            row['stable_prestart_oracle']=c.oracle(target)
            # Even a read-only SQLite connection may update SHM read marks.
            # Restore again after the oracle so stable's first product call
            # sees exactly the captured main/WAL/SHM bytes, not its probe's.
            restored=c.raw('restore',snapshot=str(c.base/'snapshots/input'))
            row['stable_restore']=restored
            row['same_start_input_hashes']=restored['hashes']==row['damaged_start_input']['hashes']
            # Same path, same native-created file bytes, same sidecars, same
            # settings/tests/ref, same stopped-holder state. No stable fixture.
            row['stable']=c.evaluate(phase,'stable',True)
            if not row['same_start_input_hashes']:row['comparison']='unverified-bytes-differ'
            else:
                fields=['settled','missing','wrong_passes','verdict_mismatches','claim_waits','old_pending_imports','imports']
                row['comparison_fields']={k:{'head':row['head'].get(k),'stable':row['stable'].get(k)} for k in fields}
                row['comparison']='head-failed-stable-settled' if row['stable']['settled'] and row['stable']['missing']==0 and row['stable']['verdict_mismatches']==0 else 'both-incomplete-review-fields'
                row['stable_aggregate_status']=row['stable']['status']
    except Exception as e:row['error']=repr(e);row['trace']=traceback.format_exc();row['status']='harness-error'
    finally:c.finish()
    return row

def main():
    a=argparse.ArgumentParser();a.add_argument('--bundles',type=P,required=True);a.add_argument('--out',type=P,required=True);a.add_argument('--shard',type=int,default=0);a.add_argument('--shards',type=int,default=60);a.add_argument('--no-controls',action='store_true');o=a.parse_args();o.out.mkdir(parents=True,exist_ok=True);rows=[]
    for n in range(60):
        if n%o.shards!=o.shard:continue
        control=None
        if not o.no_controls:
            control=probe(o.bundles.resolve(),o.out,n,True);rows.append(control)
            (o.out/'rows.json').write_text(json.dumps(rows,indent=2))
        row=probe(o.bundles.resolve(),o.out,n,False);rows.append(row)
        if control is not None:
            row['healthy_control_status']=control['status']
            if control['status']!='pass':row['damage_status']=row['status'];row['status']='unverified-control'
        (o.out/'rows.json').write_text(json.dumps(rows,indent=2))
        print(json.dumps({k:row.get(k) for k in ['case','status','comparison','healthy_control_status','phase_observed','error']}),flush=True)
    return 0
if __name__=='__main__':raise SystemExit(main())
