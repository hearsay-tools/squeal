import json, statistics, subprocess, time, sys, pathlib
probe = pathlib.Path('/in/probe.py').read_text()
imports = probe.split('# The digest holds')[0]
full = probe + '\nprint(json.dumps(probe({}, "py/pyproject.toml")[0]))'
cases = {'pass': ['-I','-c','pass'], 'isolated':['-I','-S','-c','pass'], 'imports':['-I','-S','-c',imports], 'full':['-I','-S','-c',full]}
rows = {k: [] for k in cases}
print(sys.version, sys.executable)
for i in range(100):
    for key in list(cases)[::1 if i%2==0 else -1]:
        start = time.perf_counter_ns()
        out = subprocess.check_output([sys.executable,*cases[key]])
        rows[key].append((time.perf_counter_ns()-start)/1e6)
        if key == 'full': assert json.loads(out)[0] == '9.2.0'
for k,v in rows.items(): print(k,len(v),statistics.median(v),sorted(v)[50],statistics.mean(v))
print(json.dumps(rows))
