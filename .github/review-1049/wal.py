"""Read-only pin on the real fixture store; replay every checksummed WAL commit."""
import os,struct,sqlite3,signal,time,shutil,json
from pathlib import Path

def checksum(data,byteorder,state=(0,0)):
 words=struct.unpack(byteorder+str(len(data)//4)+'I',data);a,b=state
 for i in range(0,len(words),2):a=(a+words[i]+b)&0xffffffff;b=(b+words[i+1]+a)&0xffffffff
 return a,b

class Wal:
 def __init__(self,db,out,pid):
  self.db=Path(db);self.wal=Path(str(db)+'-wal');self.out=Path(out);self.out.mkdir(parents=True,exist_ok=True);self.path=self.out/'replay.sqlite';self.pos=32;self.pages=[];self.commits=0;self.frames=0
  os.kill(pid,signal.SIGSTOP)
  try:
   # Read-mark zero pins the main DB when the old WAL is fully backfilled.
   # It permits ONE reset of that old generation, then prevents backfill of
   # all new commits. A reader of unbackfilled frames prevents any reset.
   shm=Path(str(db)+'-shm').read_bytes()
   mx=struct.unpack_from('<I',shm,16)[0];backfill=struct.unpack_from('<I',shm,96)[0]
   self.may_reset=mx==backfill
   self.pin=sqlite3.connect(f'file:{db}?mode=ro',uri=True);self.pin.execute('BEGIN');self.pin.execute('select count(*) from known_states').fetchone()
   with sqlite3.connect(self.path) as dst:self.pin.backup(dst)
   raw=self.wal.read_bytes();self.header=None
   if len(raw)>=32:
    self.begin(raw[:32])
    committed=32+mx*(24+self.size)
    while self.pos+24+self.size<=committed:
     frame=raw[self.pos:self.pos+24+self.size];self.crc=self.verify(frame,self.crc);self.pos+=24+self.size
    assert self.pos==committed,('initial committed WAL',self.pos,committed)
  finally:os.kill(pid,signal.SIGCONT)
  self.previous=self.snapshot()
 def begin(self,header):
  self.header=header;magic,_,self.size=struct.unpack('>III',header[:12]);assert magic in [0x377f0682,0x377f0683],hex(magic)
  self.order='<' if magic==0x377f0682 else '>';self.salt=header[16:24];self.crc=checksum(header[:24],self.order);assert self.crc==struct.unpack('>II',header[24:32])
 def verify(self,frame,crc):
  if frame[8:16]!=self.salt:raise ValueError('end of reused WAL allocation')
  new=checksum(frame[:8]+frame[24:],self.order,crc)
  if new!=struct.unpack('>II',frame[16:24]):raise ValueError('incomplete/checksum frame')
  return new
 def snapshot(self):
  with sqlite3.connect(f'file:{self.path}?immutable=1',uri=True) as db:
   db.row_factory=sqlite3.Row
   rows=lambda q:[dict(r) for r in db.execute(q)]
   return {'revisions':rows('select worktree_id,max(number) as revision from revisions group by worktree_id'),
    'keys':rows('select * from test_file_keys'),
    'states':rows("select k.*,c.kind,c.test_path,c.full_name,c.project from known_states k join checks c on c.id=k.check_id where c.kind in ('test','file')"),
    'hashes':rows('select worktree_id,path,hash from file_hashes'),
    'reruns':rows("select key,value from meta where key like 'reruns:%'"),
    'worktrees':rows('select id,root from worktrees')}
 def scan(self):
  with self.wal.open('rb') as wal:
   header=wal.read(32)
   if self.header is None:
    if len(header)<32:return []
    self.begin(header)
   if header!=self.header:
    assert self.may_reset and self.commits==0,'WAL generation changed after captured commit'
    self.begin(header);self.pos=32;self.pages=[];self.may_reset=False
   wal.seek(self.pos);data=wal.read()
  snapshots=[];offset=0
  while offset+24+self.size<=len(data):
   frame=data[offset:offset+24+self.size]
   try:new=self.verify(frame,self.crc)
   except ValueError:break
   page,count=struct.unpack('>II',frame[:8]);self.pages.append((page,frame[24:]));self.crc=new;offset+=24+self.size;self.pos+=24+self.size;self.frames+=1
   if count:
    with self.path.open('r+b') as out:
     for number,body in self.pages:out.seek((number-1)*self.size);out.write(body)
     out.truncate(count*self.size)
    self.pages=[];self.commits+=1;now=self.snapshot()
    changed={}
    for table,primary in [('states',['worktree_id','check_id']),('keys',['worktree_id','project','path'])]:
     index=lambda records:{tuple(r[k] for k in primary):r for r in records}
     old=index(self.previous[table]);cur=index(now[table]);changed[table]=sum(old.get(k)!=cur.get(k) for k in old.keys()|cur.keys())
    now['commit']=self.commits;now['frame']=self.frames;now['changed_rows']=changed;self.previous=now;snapshots.append(now)
  return snapshots
 def close(self):
  self.pin.rollback();self.pin.close()
