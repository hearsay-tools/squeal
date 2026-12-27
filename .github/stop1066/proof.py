#!/usr/bin/env python3
"""Targeted first Stop: shipping triple entry versus fast-only control.
No store writes or status/run demands. Every daemon log is preserved.
"""
import collections
import json
import os
import re
import subprocess as sp
import time
import traceback
from probe_b import Messages, now, text_of
from project_b import OUT, RUNNER, W, NODE

MODE=os.environ.get('STOP_MODE','pilot')
ARM=os.environ.get('STOP_ARM','trio')
VERSIONS=os.environ['VERSIONS'].split()
HARNESS=os.environ.get('HARNESS','claude-code')
# How long a waiter may still repeat what the Stop has told.
STAY=4


def hook_args(p,entry):
    if p.version=='stable':
        return [NODE,W / 'published/stable/plugins' / HARNESS / 'dist' / f'{entry}.mjs']
    return [*p.bin,'hook',HARNESS,entry]


class Target(Messages):
    def hook(self,session,event='PostToolBatch',edits=()):
        entry={'SessionStart':'session-start','PostToolBatch':'post-tool-batch','PostToolUse':'post-tool-use','Stop':'stop'}[event]
        packet={'session_id':self.sessions[session],'cwd':str(self.root),'hook_event_name':event,
                'tool_calls':[{'tool_name':'Edit'} for _ in edits]}
        if event=='SessionStart':packet['source']='startup'
        if event=='Stop':packet['stop_hook_active']=False
        return self.cmd(hook_args(self,entry),input=json.dumps(packet),timeout=15)


def owed(snapshot,session):
    views={v['path']:v for v in snapshot['views'] if v['session_id']==session}
    return [s for s in snapshot['known'] if s['outcome']=='fail' and s['validity']=='current'
            and (s['path'] not in views or views[s['path']]['outcome']!='fail'
                 or views[s['path']]['fingerprint']!=s['fingerprint'])]


def failure_paths(raw):
    text,decoded=text_of(raw)
    # Keep each rendered FAIL/PASS block independent. A diagnostic belongs only
    # to the paths printed in that block, never to every path in the response.
    starts=list(re.finditer(r'^[ \t]*(FAIL|PASS)[ \t]+(?=\[|tests/|\d)', text, re.M))
    blocks=[]
    for i, match in enumerate(starts):
        block=text[match.start():starts[i+1].start() if i+1<len(starts) else len(text)]
        names=set(re.findall(r'^\s*(?:FAIL|PASS)\s+(?:\[[^]]+\]\s+)?(tests/test_\d{3}\.test\.mjs)\b', block, re.M))
        names.update(re.findall(r'(?m)^\s{2,}(?:\[[^]]+\]\s+)?(tests/test_\d{3}\.test\.mjs)\b', block))
        names=sorted(names)
        value=re.search(r'wrong value (-?\d+)', block)
        blocks.append({'word':match.group(1).lower(),'paths':names,
                       'value':int(value.group(1)) if value else None,
                       'unconfirmed':'not confirmed' in block.lower()})
    paths=sorted({path for block in blocks for path in block['paths']})
    return paths,text,decoded,blocks


def logs(p):
    return {str(f.relative_to(p.root/'.git/squeal')):f.read_text(errors='replace')
            for f in (p.root/'.git/squeal/logs').rglob('*') if f.is_file()}


def batch(p,label,active=False):
    packet=json.dumps({'session_id':p.sessions['A'],'cwd':str(p.root),'hook_event_name':'Stop',
                       'stop_hook_active':active,'tool_calls':[]})
    entries={'trio':['stop','stop-slow']+(['waiter'] if HARNESS=='claude-code' else []),'waiter':['waiter'],'alone':['stop']}[ARM]
    result={'before':p.snapshot(),'packet':json.loads(packet),'before_logs':logs(p),'entries':{},'timeline':[]}
    processes={};handles=[];starts={}
    for entry in entries:
        out=p.home/f'{label}-{entry}.out';err=p.home/f'{label}-{entry}.err'
        handles.extend([out.open('w'),err.open('w')])
        starts[entry]=(now(),time.monotonic())
        proc=sp.Popen(list(map(str,hook_args(p,entry))),cwd=p.root,env=p.env,
                      stdin=sp.PIPE,stdout=handles[-2],stderr=handles[-1],text=True)
        proc.stdin.write(packet);proc.stdin.close()
        p.children.append(proc);processes[entry]=(proc,out,err)
    target={s['path'] for s in owed(result['before'],p.sessions['A'])}
    result['owed_paths']=sorted(target)
    deadline=time.monotonic()+35
    next_snapshot=0
    sync_end=None
    while time.monotonic()<deadline:
        for entry,(proc,out,err) in processes.items():
            if entry not in result['entries'] and proc.poll() is not None:
                raw={'exit':proc.returncode,'out':out.read_text(),'err':err.read_text(),
                     'begin':starts[entry][0],'ended_at':now(),'seconds':time.monotonic()-starts[entry][1]}
                paths,text,decoded,blocks=failure_paths(raw)
                result['entries'][entry]={'raw':raw,'failure_paths':paths,'blocks':blocks,'text':text,'decoded':decoded}
        sync_done=all(e in result['entries'] for e in entries if e!='waiter')
        if sync_done and sync_end is None:sync_end=now()
        heard={path for e in result['entries'].values() for path in e['failure_paths']}
        if sync_done and (now()-sync_end>=STAY*1000 and target<=heard and ARM!='waiter' or len(result['entries'])==len(entries)):
            break
        if time.monotonic()>=next_snapshot:
            s=p.snapshot()
            result['timeline'].append({'at':s['at'],'turns':s.get('turns'),
                'owed':owed(s,p.sessions['A']), 'views':[v for v in s['views'] if v['session_id']==p.sessions['A']]})
            next_snapshot=time.monotonic()+.05
        time.sleep(.01)
    # A waiter remains armed while a spoken Stop keeps the turn going.
    # Cancel only after the observation is complete; retain the real signal exit.
    for entry,(proc,out,err) in processes.items():
        if entry in result['entries']:continue
        proc.terminate();proc.wait(timeout=5)
        raw={'exit':proc.returncode,'out':out.read_text(),'err':err.read_text(),
             'begin':starts[entry][0],'ended_at':now(),'seconds':time.monotonic()-starts[entry][1]}
        paths,text,decoded,blocks=failure_paths(raw)
        result['entries'][entry]={'raw':raw,'failure_paths':paths,'blocks':blocks,'text':text,'decoded':decoded,
            'cancelled_after_observation':True}
    for handle in handles:handle.close()
    result['sync_entries_finished_at']=sync_end
    result['after']=p.snapshot()
    time.sleep(.15)
    result['after_logs']=logs(p)
    result['new_log_lines']=[line for name,text in result['after_logs'].items()
        for line in text[len(result['before_logs'].get(name,'')):].splitlines()]
    result['hook_timing_lines']=[line for line in result['new_log_lines'] if 'hook,' in line]
    heard={path for e in result['entries'].values() for path in e['failure_paths']}
    result['untold_paths']=sorted(target-heard)
    result['waiter_after_sync_ms']=None
    w=result['entries'].get('waiter')
    if w and w['failure_paths'] and sync_end is not None:
        result['waiter_after_sync_ms']=w['raw']['ended_at']-sync_end
    return result


def run(n,version):
    p=Target(version,f'target-{ARM}-{n}')
    if HARNESS=='claude-code':p.env.update(CLAUDE_CODE_SESSION_ATTENDED='1',CLAUDE_CODE_ENTRYPOINT='cli')
    else:
        for k in [k for k in p.env if k.startswith('CLAUDE')]:del p.env[k]
    row={'session':p.sessions['A'],'case':'B-targeted-Stop','runner':RUNNER,'version':version,'round':n,'arm':ARM,'mode':MODE}
    try:
        row['start']=p.start()
        row['register_A']=p.hook('A','SessionStart')
        row['register_B']=p.hook('B','SessionStart')
        if os.environ.get('PROMPT'):
            for who in 'AB':
                packet={'session_id':p.sessions[who],'cwd':str(p.root),'hook_event_name':'UserPromptSubmit','prompt':'go on'}
                row['prompt_'+who]=p.cmd(hook_args(p,'user-prompt-submit'),input=json.dumps(packet),timeout=15)
        row['edit_1_2_at']=now();p.source(1,0);p.source(2,0)
        deadline=time.monotonic()+90
        samples=[]
        while time.monotonic()<deadline:
            snap=p.snapshot()
            samples.append({'at':snap['at'],'owed':owed(snap,p.sessions['A'])})
            if any(s['path'] in (p.path(1),p.path(2)) for s in owed(snap,p.sessions['A'])):break
            time.sleep(.05)
        else:raise RuntimeError('fixture never reached stored current failure with no A view')
        row['owed_wait_samples']=samples
        row['gate_snapshot']=snap
        row['edit_3_at']=now();p.source(3,0)
        time.sleep(.3)
        row['first_stop']=batch(p,'first')
        row['second_stop']=batch(p,'second',active=any(e['text'].strip() for e in row['first_stop']['entries'].values()))
        row['tool_before']=p.snapshot();row['tool']=p.hook('A');row['tool_after']=p.snapshot()
        row['tool_logs']=logs(p)
        row['first_stop']['after_logs']=row['tool_logs']
        row['first_stop']['hook_timing_lines_final']=[line for name,text in row['tool_logs'].items()
             for line in text[len(row['first_stop']['before_logs'].get(name,'')):].splitlines() if 'hook,' in line]
        row['all_logs']=row['tool_logs']
    except Exception:row['error']=traceback.format_exc()
    finally:
        p.close(f'target-{ARM}-{version}-{n}')
        t=__import__('pathlib').Path('/tmp/t1059.log')
        if t.exists():t.rename(OUT/f'trace-{ARM}-{version}-{n}.log')
    return row


TALLY={v:collections.defaultdict(int) for v in VERSIONS}


def news(entry):
    # The list of known failures is no news.
    lines=[l for l in entry['raw']['out'].replace('\\n','\n').splitlines()+entry['raw']['err'].splitlines() if not l.startswith('Known failures:')]
    return sorted(set(re.findall(r'(tests/test_\d{3}\.test\.mjs)','\n'.join(l for l in lines if re.match(r'^\s*(FAIL\s|\[)',l)))))


def tally(r):
    t=TALLY[r['version']];t['rounds']+=1
    if r.get('error'):t['error']+=1;print(r['error']);return
    first,second=r['first_stop'],r['second_stop']
    target={s['path'] for s in owed(r['gate_snapshot'],r['session'])}
    said={k:set(news(v)) for k,v in first['entries'].items()}
    by_stop=target<=said['stop'];waited=target<=said.get('waiter',set())
    t['told by the stop' if by_stop else 'told by the waiter' if waited else 'told by neither']+=1
    all_=[x for e in [*first['entries'].values(),*second['entries'].values()] for x in news(e)]+news({'raw':r['tool']})
    twice=sorted({x for x in all_ if all_.count(x)>1})
    t['twice']+=bool(twice)
    ms=[v['raw']['seconds'] for s in (first,second) for k,v in s['entries'].items() if k=='stop']
    t['over 1.8 s']+=sum(x>1.8 for x in ms)
    print('ROW',r['version'],r['round'],'target',[x[11:14] for x in sorted(target)],{k:[x[11:14] for x in sorted(v)] for k,v in said.items()},'second',{k:[x[11:14] for x in news(v)] for k,v in second['entries'].items()},'tool',[x[11:14] for x in news({'raw':r['tool']})],'twice',twice,'stop s',[round(x,2) for x in ms],'unconfirmed','not confirmed' in first['entries']['stop']['raw']['out'],flush=True)


def main():
    shard=int(os.environ.get('STOP_SHARD','0'))
    rounds=int(os.environ.get('ROUNDS','2'))
    for n in range(shard*rounds+1,(shard+1)*rounds+1):
        shift=(n-1)%len(VERSIONS)
        for version in VERSIONS[shift:]+VERSIONS[:shift]:
            r=run(n,version)
            with (OUT/'rows.jsonl').open('a') as f:f.write(json.dumps(r)+'\n')
            print(json.dumps({k:r[k] for k in ('case','runner','version','round','arm','mode')}|
                  {'error':r.get('error'),'owed':r.get('first_stop',{}).get('owed_paths'),
                   'untold':r.get('first_stop',{}).get('untold_paths'),
                   'entry_seconds':{k:v['raw']['seconds'] for k,v in r.get('first_stop',{}).get('entries',{}).items()}}),flush=True)
            tally(r)
    print('TALLY',json.dumps(TALLY))


if __name__=='__main__':main()
