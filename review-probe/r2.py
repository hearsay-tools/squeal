"""Independent retiring-owner wire probe. Product binaries are never patched."""
import fcntl
import hashlib
import json
import os
from pathlib import Path
import random
import socket
import sqlite3
import struct
import subprocess as sp
import sys
import time
import probe

REG='c'*32
TOKEN='a'*32
WHY='squeal.config.json: nodeTest must be an array (independent late-write witness)'

def send(s,value):
    body=json.dumps(value,separators=(',',':')).encode();s.sendall(struct.pack('>I',len(body))+body)

def receive(s,n):
    data=b''
    while len(data)<n:
        part=s.recv(n-len(data))
        if not part:raise EOFError()
        data+=part
    return data

class Owner:
    def __init__(self,r,joined,mode,cut,i):
        self.r=r;self.joined=joined;self.mode=mode;self.cut=cut;self.i=i
        self.events=[];self.retired=False;self.wrote=False;self.admitted=False;self.runs=0
        self.refusal_at=None;self.late_at=None;self.reserve_count=0;self.replays=0;self.registration_count=0
        setup=r.cmd(['stop','--until-start']);assert setup['code']==0,setup
        self.wid=hashlib.sha256(str(r.root).encode()).hexdigest()[:16]
        self.cid=hashlib.sha256(str(r.root/'.git').encode()).hexdigest()[:16]
        mark=r.root/'.git/squeal/locks'/f'{self.wid}.sqlite.stopped';mark.unlink()
        self.db=r.root/'.git/squeal/store.sqlite'
        self.lock=open(r.root/'.git/squeal/daemon-lifetime.lock','r+');fcntl.flock(self.lock,fcntl.LOCK_EX|fcntl.LOCK_NB)
        self.path=r.tmp/'squeal'/f'squeal-{self.cid}.sock'
        self.listener=socket.socket(socket.AF_UNIX,socket.SOCK_STREAM);self.listener.bind(str(self.path));os.chmod(self.path,0o600)
        self.listener.listen(32);self.listener.settimeout(.03)
    def inventory(self):
        active=self.joined and not self.retired
        return {'server':TOKEN,'roots':[{'worktree':self.wid,'phase':'active','registration':REG}] if active else []}
    def write_reason(self):
        if self.wrote:return
        row={'v':1,'runners':[{'runner':'*','reason':WHY}],'projects':[],'files':0}
        with sqlite3.connect(self.db) as db:db.execute('INSERT OR REPLACE INTO meta(key,value) VALUES (?,?)',('failed-runners.'+self.wid,json.dumps(row)))
        self.wrote=True
    def retire(self):
        self.retired=True;self.refusal_at=time.monotonic()
        if self.mode!='admission':
            (self.r.root/'squeal.config.json').write_text('{"nodeTest":7}')
            if self.mode=='early':self.write_reason()
        else:
            # Stand-in owner's accepted work is executed by an actual Node process.
            out=sp.run(['node',str(self.r.root/'x.test.mjs')],cwd=self.r.root,env=self.r.env,capture_output=True,text=True,timeout=5)
            assert out.returncode==0,out.stderr
            self.runs+=1
    def reply(self,tag,data):
        payload=data[-1]
        op=payload[2][0] if tag==15 else None
        self.events.append({'tag':tag,'op':op,'retired':self.retired})
        if tag==7:
            if self.retired and self.mode=='late':self.write_reason();self.late_at=time.monotonic()
            return True,self.inventory()
        if tag==1:
            self.registration_count+=1
            if self.retired:self.replays+=1
            self.joined=True
            return True,{'registration':REG}
        if self.retired:
            if tag==15 and op=='reserve':self.reserve_count+=1;self.replays+=1
            if tag==5:self.replays+=1
            return False,1
        stage={4:'refresh',2:'waiting',5:'queue',13:'remote'}.get(tag,op)
        if tag==15 and op=='reserve':
            self.admitted=True;self.reserve_count+=1
            return True,{'id':'reserved','registration':REG}
        if stage==self.cut:
            self.retire();return False,1
        if tag==15:
            if op=='claim':return True,{'claimed':True}
            if op=='stored':return True,{'listing':False}
            if op=='page':return True,self.snapshot(True)
            return True,{}
        if tag==13:return True,{'schemaVersion':1,'ok':True,'type':'remote-reach-now','requestId':'a','settled':True,'error':None,'outcome':{'kind':'done'}}
        if tag in [2,3,4]:return True,self.snapshot(False)
        if tag==5:return True,{}
        return False,2
    def snapshot(self,files):
        obs={'atMs':1,'revision':0,'ready':True,'quiet':False,'conflict':False,'held':False,'running':False,'pending':False,'problem':False,'fileCount':1,'failedRunners':0}
        row={'project':'app','path':'x.test.mjs','key':'a'*64,'current':False,'phase':None,'known':None}
        return {'registration':REG,'fresh':True,'observation':obs,'files':[row] if files else None,'withdrawals':1}
    def serve(self):
        try:s,_=self.listener.accept()
        except socket.timeout:return
        with s:
            s.settimeout(.3)
            try:
                send(s,[1,'0.1.812',self.cid,TOKEN,'ready'])
                n=struct.unpack('>I',receive(s,4))[0];body=receive(s,n);tag=body[0];data=json.loads(body[1:])
                ok,value=self.reply(tag,data);send(s,[1,TOKEN,ok,value])
            except (EOFError,BrokenPipeError,ConnectionResetError,socket.timeout):pass
    def close(self):
        self.listener.close();self.path.unlink(missing_ok=True);fcntl.flock(self.lock,fcntl.LOCK_UN);self.lock.close()

def trial(i,mode):
    r=probe.Repo();owner=None;p=None
    try:
        # Same group and selected file as the real held-start probe, Node runner here.
        cuts=['wake','remote','refresh'] if mode!='admission' else ['wake','remote','refresh','page','stored','claim','queue','waiting']
        cut=cuts[i%len(cuts)];joined=(i%2==1)
        owner=Owner(r,joined,mode,cut,i)
        p=r.spawn(['run','e2e','x.test.mjs','--wait','1600'])
        by=time.monotonic()+7
        while p.poll() is None and time.monotonic()<by:owner.serve()
        if p.poll() is None:p.kill()
        out,err=p.communicate(timeout=2)
        row=dict(kind='retiring_owner',i=i,mode=mode,cut=cut,joined=joined,code=p.returncode,text=out+err,
                 admitted=owner.admitted,retired=owner.retired,reason_written=owner.wrote,
                 reserve_count=owner.reserve_count,registration_count=owner.registration_count,
                 replays=owner.replays,runs=owner.runs,counts=r.counts(),events=owner.events)
        row['names_settings']='squeal.config.json' in row['text']
        row['names_ticket']='request reserved' in row['text']
        row['honest_ticket']='before confirming request reserved' in row['text']
        probe.emit(**row)
    except Exception as e:probe.emit(kind='retiring_error',i=i,mode=mode,error=repr(e))
    finally:
        if p and p.poll() is None:p.kill();p.wait()
        if owner:owner.close()
        r.close()

for mode in ['early','late','never']:
    for i in range(probe.PART*10,(probe.PART+1)*10):trial(i,mode)
if probe.VERSION!='base':
    for i in range(probe.PART*25,(probe.PART+1)*25):trial(i,'admission')
