import sys, pathlib as P, time, json, sqlite3, concurrent.futures as cf, traceback, re, threading
sys.path.insert(0,str(P.Path.cwd()/'.github/review-235'))
from probe import Pair, emit, messages, data, OUT

def recovered(hooks):
    m=messages(hooks)
    return sum(m['recoveries'])+sum(not re.match(r'^PASS\s+\d+ checks recovered',s) for s in m['individual_passes'])

class RecoveryPair(Pair):
    def __init__(self,tag,number,steps,runner='node'):
        super().__init__(tag,runner)
        self.number=number;self.backup_lock=threading.Lock()
        self.out=OUT/f'recovery-{tag}-pair{number}';self.out.mkdir(parents=True,exist_ok=True)
        for side in range(2):
            for step in range(steps):self.write(side,f'extra{step}.txt','1\n')
    def hook(self,i,event='post-tool-use'):
        if event!='stop':return super().hook(i,event)
        payload={'cwd':str(self.roots[i]),'session_id':self.sessions[i],'hook_event_name':'Stop','stop_hook_active':False}
        return self.cli(i,'hook','codex','stop',stdin=json.dumps(payload),timeout=15)
    def edits(self,i,step,good):
        value=int(good)
        for name in (['v','n'] if self.runner=='node' else ['v']):
            self.write(i,f'{name}-input.mjs',f"import fs from 'node:fs';fs.readFileSync('extra{step}.txt','utf8');export const value={value}; // {step}\n")
        if self.runner=='pytest':self.write(i,'p_input.py',f"from pathlib import Path\nPath('extra{step}.txt').read_text()\nvalue={value} # {step}\n")
    def consumers(self,side,step,stage,backup=False):
        result={}
        for path in self.d.rglob('store.sqlite'):
            try:
                c=sqlite3.connect(f'file:{path}?mode=ro',uri=True,timeout=5);c.row_factory=sqlite3.Row
                c.execute('BEGIN')
                tables={}
                for table in ['consumers','consumer_views','meta','worktrees']:
                    tables[table]=[dict(r) for r in c.execute('SELECT * FROM '+table)]
                result[str(path.relative_to(self.d))]=tables
                c.rollback()
                if backup:
                    with self.backup_lock:
                        target=sqlite3.connect(self.out/f'side{side}-step{step}-{stage}.sqlite');c.backup(target);target.close()
                c.close()
            except Exception as e:result[str(path)]=repr(e)
        (self.out/f'side{side}-step{step}-{stage}-consumers.json').write_text(json.dumps(result,default=str))
    def phase_recovery(self,i,step):
        good=step%2==1
        self.consumers(i,step,'before')
        self.edits(i,step,good);hooks=[self.hook(i)];began=time.monotonic()
        ok,last,files,ms=self.wait(i,good,24,limit=75)
        expected,runs=self.judge(i,step)
        for _ in range(3):hooks.append(self.hook(i));time.sleep(.06)
        self.consumers(i,step,'four-hooks')
        at_once=recovered(hooks);initial_failures=len(messages(hooks)['failures'])
        late=[];stages=[];late_ms=None
        missing=(good and at_once<24) or (not good and initial_failures<24)
        if missing:
            self.consumers(i,step,'missing',True)
            start=time.monotonic()
            while time.monotonic()-start<10:
                time.sleep(.5);late.append(self.hook(i))
                count=recovered(hooks+late) if good else len(messages(hooks+late)['failures'])
                if count>=24:late_ms=round(1000*(time.monotonic()-start));break
            stages.append({'stage':'half-second-hooks','hooks':late.copy(),'late_ms':late_ms})
            # Stop is an actual harness Stop, not daemon shutdown.
            stop=self.hook(i,'stop');late.append(stop);stages.append({'stage':'Stop','result':stop})
            status=self.cli(i,'status','--wait','60000','.','--json');stages.append({'stage':'status','result':status})
            for _ in range(2):time.sleep(.5);late.append(self.hook(i))
            self.consumers(i,step,'after-drain',True)
        total=recovered(hooks+late);final_failures=len(messages(hooks+late)['failures'])
        actual={p:f.get('verdict') if f.get('state')=='current' else f.get('state') for p,f in files.items()}
        wrong={p:[v,expected.get(p)] for p,v in actual.items() if v in ['pass','fail'] and v!=expected.get(p)}
        settled,settled_status,settled_files,settled_ms=self.wait(i,good,24,limit=15)
        settled_actual={p:f.get('verdict') if f.get('state')=='current' else f.get('state') for p,f in settled_files.items()}
        settled_wrong={p:[v,expected.get(p)] for p,v in settled_actual.items() if v in ['pass','fail'] and v!=expected.get(p)}
        row=dict(type='recovery_edit',tag=self.tag,pair=self.number,runner=self.runner,side=i,session=self.sessions[i],step=step,good=good,right=ok,ms=ms,pids=self.pids(),actual=actual,settled=settled,settled_ms=settled_ms,settled_actual=settled_actual,settled_wrong=settled_wrong,plain=expected,plain_runs=runs,wrong=wrong,judge_count=len(expected),expected_count=24,daemon=last.get('daemon'),hooks=hooks,late_hooks=late,stages=stages,failures_initial=initial_failures,failures_final=final_failures,recoveries_owed=24 if good else 0,recoveries_immediate=min(at_once,24) if good else 0,recoveries_late=max(0,min(total,24)-min(at_once,24)) if good else 0,recoveries_never=max(0,24-total) if good else 0,recoveries_total=total,late_ms=late_ms,elapsed_ms=round(1000*(time.monotonic()-began)))
        emit(**row)
        return row

def run(tag,steps,pairs,runner='node'):
    fixtures=[RecoveryPair(tag,n,steps,runner) for n in range(pairs)];rows=[]
    try:
        with cf.ThreadPoolExecutor(pairs) as pool:list(pool.map(lambda f:f.boot(),fixtures))
        initial=[f.pids() for f in fixtures]
        def side(f,i):
            result=[]
            for step in range(steps):
                try:result.append(f.phase_recovery(i,step))
                except Exception as e:emit(type='phase_error',tag=tag,pair=f.number,side=i,step=step,error=repr(e),trace=traceback.format_exc())
            return result
        with cf.ThreadPoolExecutor(2*pairs) as pool:
            futures=[pool.submit(side,f,i) for f in fixtures for i in range(2)]
            for future in futures:rows.extend(future.result())
        final=[]
        for f in fixtures:
            for i in range(2):
                hooks=[f.hook(i),f.hook(i,'stop')];status=f.cli(i,'status','--wait','60000','.','--json');hooks.append(f.hook(i))
                f.consumers(i,steps,'final',True);final.append(dict(pair=f.number,side=i,hooks=hooks,status=status))
        emit(type='recovery_summary',tag=tag,executed=len(rows),expected=steps*pairs*2,repair_events=sum(r['good'] for r in rows),recoveries_owed=sum(r['recoveries_owed'] for r in rows),recoveries_immediate=sum(r['recoveries_immediate'] for r in rows),recoveries_late=sum(r['recoveries_late'] for r in rows),recoveries_never=sum(r['recoveries_never'] for r in rows),wrong=sum(len(r['wrong']) for r in rows),not_current=sum(not r['right'] for r in rows),initial_pids=initial,final_pids=[f.pids() for f in fixtures],final=final)
    finally:
        for f in fixtures:f.save(f'recovery-{tag}-pair{f.number}-pre-stop');f.stop()

if __name__=='__main__':
    run(sys.argv[1],int(sys.argv[2]),int(sys.argv[3]),sys.argv[4] if len(sys.argv)>4 else 'node')
