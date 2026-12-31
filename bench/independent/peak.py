import time,os,subprocess,re
for edit in ['test/bench/beta-check-takeover.test.ts','src/core/fs/json.ts']:
    rows=[]
    for side in ['base','head']:
        print('BEGIN',edit,side)
        peak=0
        with open(os.environ['TMPDIR']+'/times','w+') as f:
            with subprocess.Popen([os.environ['TMPDIR']+'/'+side+'.bin','--ignored','--nocapture','whole_plans'],env=dict(os.environ,K1313_EDIT=edit),stdout=f) as proc:
                while proc.poll() is None:
                    try:
                        with open(f'/proc/{proc.pid}/status') as status:
                            m=re.search(r'RssAnon:\s+(\d+)',status.read());peak=max(peak,int(m.group(1))) if m else peak
                    except (FileNotFoundError,ProcessLookupError):pass
                    time.sleep(.01)
            f.seek(0); lines=f.readlines();print(''.join(lines)); print('PEAK KiB',peak);assert proc.returncode==0
            rows.append([s.strip() for s in lines if s.strip().startswith('keys ')])
    print('MATCH',len(rows[0]),rows[0]==rows[1]);assert len(rows[0])==9 and rows[0]==rows[1]
