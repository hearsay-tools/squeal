"""One broken runner beside one working runner, with unchanged install identity."""
from probe import *
from installs import setup
from seams_common import fake_vitest,both_runners


def daemon_pid(f):
    expected=str(f.root/'.git').encode();found=[]
    for p in Path('/proc').iterdir():
        if not p.name.isdigit():continue
        try:
            args=(p/'cmdline').read_bytes().split(b'\0')
            native=expected in args and any(a in args for a in [b'--serve-live',b'--serve-live-inherited'])
            stable=str(f.root).encode() in args and b'daemon' in args
            if native or stable:found.append(int(p.name))
        except (OSError,PermissionError):pass
    if len(found)>1:raise RuntimeError(dict(pids=found))
    return found[0] if found else None


def cpu(pid):
    try:
        rest=(Path('/proc')/str(pid)/'stat').read_text().split(') ',1)[1].split()
        return (int(rest[11])+int(rest[12]))/os.sysconf('SC_CLK_TCK')
    except FileNotFoundError:return None


fixtures=[]
try:
    for side in ['base','head','stable']:
        f,shared=setup(side);fixtures.append(f)
        link,manifest=fake_vitest(f,shared)
        if RUNNER=='vitest':both_runners(f)
        f.seed();time.sleep(1);f.stop()
        (link/'broken.mjs').write_text("throw Error('REVIEW_PERMANENT_VITEST_FAILURE');")
        m=json.loads(manifest);m['exports']={'.':'./broken.mjs','./node':'./broken.mjs','./config':'./broken.mjs','./runners':'./broken.mjs'}
        (link/'package.json').write_text(json.dumps(m))
        began=len(f.calls);start=f.cli('start');time.sleep(5)
        before=f.cli('status','--json');pid=daemon_pid(f);first=cpu(pid);at=time.monotonic()
        duration=20 if PHASE=='pilot' else 300
        time.sleep(duration)
        last=cpu(pid);elapsed=time.monotonic()-at;after=f.cli('status','--json')
        probe=call(['node','--input-type=module','-e',"await import('vitest/node')"],f.root,f.env)
        f.stop();config=json.loads((f.root/'squeal.config.json').read_text());config['daemon']={'idleExitMinutes':.05,'unusedExitMinutes':.05};f.put('squeal.config.json',json.dumps(config))
        idle_start=f.cli('start');ended_at=time.monotonic();idle_pid=daemon_pid(f)
        while idle_pid and (Path('/proc')/str(idle_pid)/'exe').exists() and time.monotonic()-ended_at<30:time.sleep(.05)
        ended=not idle_pid or not (Path('/proc')/str(idle_pid)/'exe').exists()
        save(dict(type='idle',side=side,start=start,before=before,after=after,pid=pid,cpu_before=first,cpu_after=last,cpu_seconds=last-first if first is not None and last is not None else None,elapsed=elapsed,remained_alive=last is not None,broken_probe=probe,oracle_ok=probe['code']==1 and 'REVIEW_PERMANENT_VITEST_FAILURE' in probe['err'],idle_start=idle_start,idle_pid=idle_pid,idle_ended=ended,idle_end_seconds=time.monotonic()-ended_at,calls=f.calls[began:]))
except Exception as e:save(dict(type='error',error=str(e),error_trace=traceback.format_exc()))
finally:
    for f in fixtures:f.close()
rows=[r for r in ROWS if r['type']=='idle'];summary=dict(type='summary',n=len(rows),errors=sum(r['type']=='error' for r in ROWS),figures=[dict(side=r['side'],cpu_seconds=r['cpu_seconds'],elapsed=r['elapsed'],alive=r['remained_alive'],idle_ended=r['idle_ended'],idle_end_seconds=r['idle_end_seconds'],oracle_ok=r['oracle_ok']) for r in rows])
by_side={r['side']:r for r in rows}
summary['match']=len(rows)==3 and not summary['errors'] and all(r['oracle_ok'] for r in rows) and all(by_side['head'][key]==by_side['base'][key] for key in ['idle_ended','remained_alive']);save(summary);raise SystemExit(0 if summary['match'] else 1)
