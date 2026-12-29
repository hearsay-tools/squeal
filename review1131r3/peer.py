"""Asks for the write lock every half millisecond; prints how long it was held."""
import sqlite3,sys,time,pathlib,json
db=sqlite3.connect(sys.argv[1],isolation_level=None,timeout=0);stop=pathlib.Path(sys.argv[2])
held=[];since=None;got=0
while not stop.exists():
 t=time.monotonic()
 try:
  db.execute('BEGIN IMMEDIATE');db.execute('ROLLBACK');got+=1
  if since is not None:held.append((time.monotonic()-since)*1000);since=None
 except sqlite3.OperationalError as e:
  if 'locked' not in str(e):raise
  if since is None:since=t
 time.sleep(.0005)
held.sort();q=lambda p:round(held[min(len(held)-1,int(len(held)*p))],1) if held else None
print('RAW '+json.dumps(dict(part='lock-held',side=sys.argv[3],spans=len(held),free_asks=got,p50=q(.5),p99=q(.99),max=q(1),top=[round(x,1) for x in held[-8:]],over100=sum(x>100 for x in held))),flush=True)
