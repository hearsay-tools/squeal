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
                        write(report=at,duration=report['durationMs'],finished=len(report['completedFiles']),end=report['end'],slow=slow)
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
