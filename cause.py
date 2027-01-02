from scene import *
def snapshot(a,s,began):
 with sqlite3.connect(a.db) as c:
  rows=c.execute("SELECT run_id,recorded_at-? FROM results WHERE outcome='fail' AND recorded_at>=? ORDER BY recorded_at",(began,began)).fetchall()
  delivered=c.execute('SELECT last_seen_at-?, last_delivered_at-? FROM consumers WHERE session_id=?',(began,began,s)).fetchone()
 return [delivered,rows]
def trial(a,j,kind,left):
 r=a.roots[0];s='session';label='last_'+kind+'_'+str(j)+'_unique';limit=2400
 a.hook(r,s,'user-prompt-submit')
 if kind=='force':
  path=a.d/label;sock=socket.socket(socket.AF_UNIX);sock.bind(str(path));sock.listen(8);sock.settimeout(12)
  body=f"""import test from 'node:test';import net from 'node:net';
test('manual',async()=>{{let msg='';await new Promise((ok,fail)=>net.connect('{path}').on('data',b=>msg+=b).on('end',ok).on('error',fail));if(msg)throw Error(msg)}});"""
  (a.d/'next').write_text(body);(a.d/'next').replace(r/'x.test.mjs');sock.accept()[0].close();time.sleep(.45);a.hook(r,s,'post-tool-batch');a.cli(r,'run','--fast','--force');peer=sock.accept()[0]
 else:peer,sock=gate(a,r,label)
 a.hook(r,s,'post-tool-batch');stop=a.hook(r,s,'stop')
 epoch=round(time.time()*1000);began=now();child=a.hook(r,s,'waiter','Stop',ms=limit)
 time.sleep(max(0,began+(limit-left)/1000-now()));released=round(1000*(now()-began))
 if kind=='force':peer.sendall(label.encode())
 peer.close();code=child.wait(8);elapsed=round(1000*(now()-began));err=child.stderr.read();out=child.stdout.read();before=snapshot(a,s,epoch)
 time.sleep(.65);ready=snapshot(a,s,epoch);after=a.hook(r,s,'post-tool-batch');delivered=snapshot(a,s,epoch);again=a.hook(r,s,'post-tool-batch');sock.close()
 where=[name for name,text in [('stop',stop),('wait',err),('next',after),('again',again)] if label in text]
 ok=where in [['wait'],['next']] and code==(2 if label in err else 0) and not out
 print('CAUSE',a.v,kind,j,'released',released,'exited',elapsed,code,where,'ok' if ok else 'MISS',before,ready,delivered)
 if not ok:print('BOTH',err[:900],after[:1100])
 return ok,tuple(where)
scenes=[Scene(v,1) for v in ['base','head']];outcomes=collections.defaultdict(list)
for a in scenes:a.open(a.roots[0],'session')
for j,left in enumerate([850,500,360,260,210,145,98,68,25,210]):
 for kind in ['force','auto']:
  for a in scenes:outcomes[a.v,kind].append(trial(a,j,kind,left))
for a in scenes:a.stop()
for key,rows in outcomes.items():print('CAUSE_SUM',key,sum(ok for ok,_ in rows),collections.Counter(where for ok,where in rows))
assert all(ok for rows in outcomes.values() for ok,_ in rows)
