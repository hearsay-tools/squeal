#!/usr/bin/python3
import os,sys,pathlib,subprocess,time
P=pathlib.Path
os.chdir(os.environ['HOME'])
cmd=sys.argv[-1]
pool=sys.argv[-2]
with open('pids','a') as f: print(os.getpid(),file=f)
if 'git bundle' not in cmd: os.execl('/bin/sh','sh','-c',cmd)
no=len(list(P('.').glob(pool+'.*.wire')))
mark=P(pool+'.mode')
mode=mark.read_text() if mark.exists() and no==0 else 'ok'
spool=P(os.environ['TMPDIR'])
rows=[]
for p in spool.glob('squeal-git-bundle-*/*.bundle'):
 st=p.stat();rows.append((p.name,st.st_size,st.st_nlink))
with open(pool+'.files','a') as f: print(rows,file=f)
n=524288 if pool=='blue' else 131072
payload=sys.stdin.buffer.read(n)
if mode in ('hold','stop'):
 assert len(payload)==n
 P(pool+'.paused').touch()
 for _ in range(1500):
  if P(pool+'.go').exists():break
  time.sleep(.01)
 else: sys.exit(251)
if mode!='lose': payload+=sys.stdin.buffer.read()
P(f'{pool}.{no}.wire').write_bytes(payload)
if mode=='lose': sys.exit(255)
if mode=='refuse':sys.exit(3)
sys.exit(subprocess.run(['/bin/sh','-c',cmd],input=payload).returncode)
