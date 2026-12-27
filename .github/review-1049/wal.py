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
   # A setup-only private meta marker creates a WAL end mark before pinning.
   # No product row or schema is changed; it is outside measured edits.
   with sqlite3.connect(self.db) as seed:seed.execute("INSERT OR REPLACE INTO meta(key,value) VALUES ('dev.review1049.pin','1')")
   self.pin=sqlite3.connect(f'file:{db}?mode=ro',uri=True);self.pin.execute('BEGIN');self.pin.execute('select count(*) from known_states').fetchone()
   with sqlite3.connect(self.path) as dst:self.pin.backup(dst)
   raw=self.wal.read_bytes();self.header=raw[:32];magic,_,self.size=struct.unpack('>III',raw[:12]);assert magic in [0x377f0682,0x377f0683],hex(magic)
   self.order='<' if magic==0x377f0682 else '>';self.salt=raw[16:24];self.crc=checksum(raw[:24],self.order);assert self.crc==struct.unpack('>II',raw[24:32])
   while self.pos+24+self.size<=len(raw):
    frame=raw[self.pos:self.pos+24+self.size];self.crc=self.verify(frame,self.crc);self.pos+=24+self.size
   assert self.pos==len(raw),('initial partial WAL',self.pos,len(raw))
  finally:os.kill(pid,signal.SIGCONT)
  self.previous=self.snapshot()
 def verify(self,frame,crc):
  assert frame[8:16]==self.salt,'WAL reset despite pinned reader'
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
   assert wal.read(32)==self.header,'WAL generation changed'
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
