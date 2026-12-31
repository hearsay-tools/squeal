from probe import *
import copy
shas=['33b','e0a']
def check(doc,cold,pre):
 problems=[]; c=cold['before'] or {}; prev=pre['before'] or {}; s=doc['before'] or {}
 if doc['error'] or not current(s):problems.append('incomplete')
 if not current(c) or not current(prev):problems.append('no-oracle')
 for name in ['keys','state']:
  if s.get(name)!=c.get(name):problems.append(name)
 if [(c,m[:1]) for c,m in cli(doc['result'])[:3]]!=[(c,m[:1]) for c,m in cli(cold['result'])[:3]]:problems.append('cli')
 if doc['before']!=doc['after']:problems.append('read-moved')
 wanted=c.get('rows',[]); old=prev.get('rows',[])
 for row in s.get('rows',[]):
  if row not in wanted+old:problems.append('novel-result')
  if row[-1]=='pass' and any(r[:2]==row[:2] and r[-1]=='fail' for r in wanted):problems.append('wrong-pass')
 if not all(row in s.get('rows',[]) for row in wanted):problems.append('missing')
 trace=[a.split()[-1] for a in doc['trace'] if doc['runs'] and float(a.split()[0])>doc['runs'][0][0]]
 if 'drop-' in doc['id'] and not ('loss' in trace and 'attach' in trace):problems.append('loss-unconfirmed')
 return sorted(set(problems))
def repeated(doc):
 a=doc['runs'];return sum(x[3]==y[3] for x,y in zip(a,a[1:]))
def trial(runner,remote,case):
 pre=one('e0a',runner,remote,case,'pre');cold=one('e0a',runner,remote,case,'cold')
 if case=='edit' and current(cold['before']):
  # Deliberately plant a pass at the failed key in a private copy of the results.
  planted=copy.deepcopy(cold);s=planted['before'];db=T/f'planted-{runner}-{remote}.sqlite';conn=sqlite3.connect(db)
  conn.execute('CREATE TABLE results(full_name TEXT,key TEXT,outcome TEXT)');conn.executemany('INSERT INTO results VALUES(?,?,?)',s['rows']);conn.execute("UPDATE results SET outcome='pass' WHERE outcome='fail'");conn.commit();s['rows']=conn.execute('select * from results').fetchall();conn.close()
  problems=check(planted,cold,pre);print('PLANTED',problems,flush=True)
  assert 'wrong-pass' in problems
 for phase in (['during','after','fence'] if case=='raw' and remote else ['during','after'] if case=='raw' else phases+(['crowd-fence'] if case in ('edit','glob','env','rename') else [])):
  docs=[one(sha,runner,remote,case,phase) for sha in shas]
  report=[check(d,cold,pre) for d in docs]
  print('CMP',runner,remote,case,phase,'runs',*[len(d['runs']) for d in docs],'repeats',*[repeated(d) for d in docs],'git',*[d['looks'] for d in docs],json.dumps(report),flush=True)
with concurrent.futures.ThreadPoolExecutor(int(os.environ.get('WIDTH',2))) as pool:
 for f in concurrent.futures.as_completed([pool.submit(trial,r,m,c) for c in cases+['raw'] for m in (True,False) for r in ('vitest','node-test') if (m==(r=='vitest'))==bool(int(os.environ['PART'])) and (c!='raw' or r=='node-test')]):
  try:f.result()
  except Exception:traceback.print_exc()
