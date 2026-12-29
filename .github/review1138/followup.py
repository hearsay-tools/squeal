import sys, pathlib
exec(compile((pathlib.Path(__file__).with_name('probe.py')).read_text().split('\nrows=[]\n')[0], 'probe-helpers', 'exec'))

# Retain the five original setup exceptions; compare the unchanged series on base.
seeds=[0,56,147,210,217]
if A.version=='base':
    for seed in seeds: series(seed)

# The clone's listener being live precedes Ready. Complete the root's initial
# comparison before trying to join a sibling after the intentional kill.
original_start=Series.start
def ready_start(self,i=0):
    original_start(self,i)
    p,v=self.status('--wait=15000','x.test.mjs','y.test.mjs',i=i)
    if not self.git('ls-files','-u',i=i):
        assert p.returncode in [0,1],('startup comparison',p.returncode,v.get('selection'))
Series.start=ready_start
for seed in seeds: series(seed,'bootstrap' if False else None)

# The initial run/retry rows tested parser rejection. Exercise their supported
# forms separately rather than presenting those usage errors as hold evidence.
original_run=Series.run
def supported(self,*args,**kw):
    if args==('run','x.test.mjs','--wait=1500'):
        args=('run','tests','x.test.mjs','--wait=1500')
    if args==('retry','x.test.mjs','--wait=1500'):
        args=('retry','x.test.mjs')
    return original_run(self,*args,**kw)
Series.run=supported
for seed,case in [(5014,'run'),(5015,'retry')]: series(seed,case)
