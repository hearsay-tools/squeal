import os,time,json,re
from pathlib import Path
import live
from live import Fixture,row
for pair in range(3):
 for engine in ['base-perf','head-perf'] if pair%2==0 else ['head-perf','base-perf']:
  live.ENGINE=engine;live.BIN=live.ROOT/'review-bin'/engine
  f=Fixture()
  try:
   # 30,000 real Git-listed files, sixty declared input patterns.
   for i in range(60):
    d=f.root/'data'/str(i);d.mkdir(parents=True)
    for j in range(500):(d/str(j)).write_text('0')
   f.cfg['inputs']=[f'data/{i}/**' for i in range(60)]
   (f.root/'squeal.config.json').write_text(json.dumps(f.cfg));f.git(['add','data','squeal.config.json']);f.git(['-c','user.name=Review','-c','user.email=review@example.invalid','commit','-qm','large fixture'])
   f.start();row(pair=pair,phase='seed',result=f.calls(['warmup'],timeout=90))
   def cpu():
    s=Path(f'/proc/{f.daemon.pid}/stat').read_text().rsplit(')',1)[1].split();return (int(s[11])+int(s[12]))/os.sysconf('SC_CLK_TCK')
   for edit in range(5):
    log=f.logs[-1];log.flush();before=Path(log.name).read_text().count('REVIEW_GLOBS');startcpu=cpu();start=time.monotonic()
    (f.root/'data/0/0').write_text(str(edit+1));result=f.calls(['status',f.test,'--wait','45000','--json'],timeout=60)
    elapsed=time.monotonic()-start;delta=cpu()-startcpu;log.flush();lines=Path(log.name).read_text().splitlines();counts=[line for line in lines if 'REVIEW_GLOBS' in line][before:]
    row(pair=pair,edit=edit,phase='perf',cpu_seconds=round(delta,4),wall_seconds=round(elapsed,4),glob_rows=counts,result=result)
  finally:f.close()
