# No product change: feed each candidate as -c text using the same interpreter and venv.
from pathlib import Path
from statistics import median
from time import perf_counter_ns
import json, hashlib, subprocess, sys, sysconfig

source = Path('rust/crates/squeal-engine/src/assembly/host/container/probe.py').read_text()
source += '\nprint(json.dumps(probe({}, "py/pyproject.toml")))'
lazy = source.replace('import ast, hashlib,', 'import hashlib,').replace('def editable(source, mapped):', 'def editable(source, mapped):\n    import ast')
assert lazy != source
root = Path('fixture')
site = Path(sysconfig.get_path('purelib'))
print(sys.version, sys.executable)

def run(text, *flags):
    return subprocess.check_output([sys.executable, '-I', '-S', *flags, '-c', text], cwd=root)

for i,text in enumerate((source, lazy)):
    measured = subprocess.run([sys.executable, '-I','-S','-X','importtime','-c',text], cwd=root, capture_output=True, check=True)
    Path(f'profile{i}.txt').write_bytes(measured.stderr)
    print('profile',i)
    for line in measured.stderr.decode().splitlines():
        if line.split('|')[-1].strip() in ['ast','json','hashlib','urllib.parse','re','pathlib','sysconfig']: print(line)

def compare(label):
    a,b=run(source),run(lazy)
    assert a==b, (label, a, b)
    print(label, 'same bytes', len(a), hashlib.sha256(a).hexdigest())
    return a

original=compare('fixture')
rows=[[],[]]
for j in range(100):
    for i in [j%2,1-j%2]:
        start=perf_counter_ns()
        out=run((source,lazy)[i])
        rows[i].append((perf_counter_ns()-start)/1e6)
        assert out==original
print('median ms, original vs lazy, difference and paired median', median(rows[0]),median(rows[1]),median(rows[0])-median(rows[1]),median(a-b for a,b in zip(*rows)))
Path('samples.json').write_text(json.dumps(rows))
(site/'map_test.pth').write_text('import map_test\n')
for content in ("MAPPING = {'example': 'py/app'}\n", 'MAPPING = {\n'):
    (site/'map_test.py').write_text(content)
    compare('editable '+content.strip())
