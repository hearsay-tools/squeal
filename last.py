from scene import *
def trial(a,j,kind,left):
 r=a.roots[0];s='session';label='last_'+kind+'_'+str(j)+'_unique';limit=2400
 a.hook(r,s,'user-prompt-submit');peer,sock=gate(a,r,label);a.hook(r,s,'post-tool-batch');stop=''
 if kind=='idle':stop=a.hook(r,s,'stop')
 epoch=round(time.time()*1000);began=now();child=a.hook(r,s,'waiter','Stop' if kind=='idle' else 'UserPromptSubmit',ms=limit)
 if kind=='turn':
  time.sleep(1.43);stop=a.hook(r,s,'stop')
 time.sleep(max(0,began+(limit-left)/1000-now()));released=round(1000*(now()-began));peer.close()
 code=child.wait(8);elapsed=round(1000*(now()-began));err=child.stderr.read();out=child.stdout.read()
 time.sleep(.65);after=a.hook(r,s,'post-tool-batch');again=a.hook(r,s,'post-tool-batch');sock.close()
 with sqlite3.connect(a.db) as c:recorded=c.execute("SELECT MAX(recorded_at) FROM results WHERE outcome='fail'").fetchone()[0]
 where=[name for name,text in [('stop',stop),('wait',err),('next',after),('again',again)] if label in text]
 ok=where in [['wait'],['next']] and code==(2 if label in err else 0) and not out
 print('LAST',a.v,kind,j,'released',released,'recorded',recorded-epoch if recorded else None,'exited',elapsed,code,where,'ok' if ok else 'MISS','' if ok else (err[:100],after[:100],again[:100]))
 return ok,tuple(where)
scenes=[Scene(v,1) for v in ['base','head']];outcomes=collections.defaultdict(list)
for a in scenes:a.open(a.roots[0],'session')
for j,left in enumerate([850,670,530,360,260,210,145,98,68,25]):
 for kind in ['idle','turn']:
  for a in scenes:outcomes[a.v,kind].append(trial(a,j,kind,left))
for a in scenes:a.stop()
for key,rows in outcomes.items():print('LAST_SUM',key,sum(ok for ok,_ in rows),collections.Counter(where for ok,where in rows))
assert all(ok for rows in outcomes.values() for ok,_ in rows)
