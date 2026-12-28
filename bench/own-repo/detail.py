"""Separate diagnostic runs only. Sample immutable runner summaries before retirement."""
import json, os, re, threading, time
from pathlib import Path

def name(path):
    return path if re.fullmatch(r'(?:test|src)/[\w/.-]+\.test\.ts', path) else 'other'

def observe(store, root, side, dest):
    reports = {}
    def monitor():
        last = None; count = 0
        with (dest/'detail.jsonl').open('w') as stream:
            def write(**k): print(json.dumps(k), file=stream, flush=True)
            if side == 'stable': folders = [root/'runs']
            else:
                folders = [p for d in [Path(os.environ['XDG_RUNTIME_DIR']),Path('/tmp')]
                           for p in d.glob('**/owners-*/registration-*') if p.is_dir()]
            write(folders=len(folders))
            while True:
                for folder in folders:
                    for d in folder.glob('*' if side=='stable' else 'run-*'):
                        if d in reports: continue
                        f=d/'report.json'
                        try:
                            at=f.stat().st_mtime_ns//1000000
                            doc=json.loads(f.read_text()); report=doc['report']
                        except (OSError,ValueError,KeyError): continue
                        reports[d]=at
                        entries=report.get('fileDurations') or []
                        slow=sorted(((v['durationMs'],name(v['testFile']['path'])) for v in entries),reverse=True)[:5]
                        write(report=at,completed=[name(x['path']) for x in report['completedFiles']],
                              work=sum(x['durationMs'] for x in entries),duration=report['durationMs'],finished=len(report['completedFiles']),end=report['end'],slow=slow)
                if count%5==0:
                    inv=store('select revision,count(*),count(key) from test_file_keys group by revision order by revision')
                    if inv!=last: write(at=time.time_ns()//1000000,keys=inv); last=inv
                count+=1
                time.sleep(.025)
    threading.Thread(target=monitor,daemon=True).start()
    return reports

def selected(store, start, reports, out):
    for t,b,d,files in store('select started_at, ended_at, log_dir, test_files from runs where started_at>=? order by started_at',start):
        f=json.loads(files); tests=[name(x['path']) for x in f] if len(f)<=4 else []
        out('membership', launch=t, end=b, report=reports.get(Path(d)), count=len(f), tests=tests)

def sample_keys(store, dest, first):
    # Hold the keys in memory only. Compare the nearest snapshots on each
    # side of a run. A changed key is evidence of change, not of its cause.
    snapshots=[]; seen=set()
    def monitor():
        with (dest/'keys.jsonl').open('w') as stream:
            while True:
                before=time.time_ns()//1000000
                states=dict(store('select path,key from test_file_keys where key is not null'))
                if not snapshots or states!=snapshots[-1][1]: snapshots.append((before,states))
                for rid,a,b,d,files in store('select id, started_at, ended_at, log_dir, test_files from runs where started_at>=? and ended_at is not null and json_array_length(test_files)>4',first):
                    if rid in seen: continue
                    seen.add(rid)
                    initial=next((x for at,x in reversed(snapshots) if at<=a and x),snapshots[0][1])
                    selected={x['path'] for x in json.loads(files)}
                    saved={p for p, in store('select distinct test_path from checks c join results r on c.id=r.check_id where r.run_id=?',rid)}
                    moved=selected & initial.keys() & states.keys()
                    moved={p for p in moved if initial[p]!=states[p]}
                    reasons={}
                    for raw, in store("select value from meta where key like 'unknown-files:%' or key='unknown-runs'"):
                        for entry in json.loads(raw):
                            if entry.get('at',0)<a:continue
                            reason=entry.get('reason','').lower()
                            label=next((s for s in ['no result','read','key','changed','cut','cancel','time','unknown'] if s in reason),'other')
                            if 'testFile' in entry: reasons[name(entry['testFile']['path'])]=label
                    row=dict(launch=a,end=b,saved=sorted(map(name,saved)),moved=sorted(map(name,moved)),
                             unkeyed=sorted(map(name,selected-(initial.keys() & states.keys()))),reasons=reasons)
                    print(json.dumps(row),file=stream,flush=True)
                time.sleep(.45)
    threading.Thread(target=monitor,daemon=True).start()
