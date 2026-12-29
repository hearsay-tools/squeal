import json,os,subprocess,time
import live
from live import Fixture,row
case=os.environ.get('CASE','pause-group');f=Fixture()
try:
 if case=='pause-group':
  f.cfg.pop('slow',None);f.cfg['checks']=[{'name':'paused','runner':'nodeTest','project':'app','tests':[f.test],'at':'pause'}]
  (f.root/'squeal.config.json').write_text(json.dumps(f.cfg));f.git(['add','squeal.config.json']);f.git(['-c','user.name=Review','-c','user.email=review@example.invalid','commit','-qm','pause group'])
  f.start();row(phase='warmup',result=f.calls(['warmup']),marks=f.marks())
 elif case=='setup':
  f.start();row(phase='before',result=f.calls(['warmup']),marks=f.marks());(f.root/'flag.dat').write_text('1')
  row(phase='setup',result=f.calls(['setup','--yes','--harness','none','--block','none','--slow','none']),marks=f.marks())
 elif case=='remote-asleep':
  (f.root/'node_modules').unlink()
  # Execute remote SSH commands in a different HOME. Provider lifecycle is real;
  # this isolates remote planning and sleep/wake without provisioning a machine.
  bin=f.home/'bin';bin.mkdir();ssh=bin/'ssh'
  ssh.write_text('''#!/bin/sh
set -eu
for cmd; do :; done
printf '%s\\n' "$cmd" >> "$HOME/ssh.log"
HOME="$HOME/there"
export HOME
mkdir -p "$HOME"
cd "$HOME"
exec sh -c "$cmd"
''');ssh.chmod(0o700);f.env['PATH']=str(bin)+':'+f.env['PATH']
  cfgdir=f.home/'.config/squeal';cfgdir.mkdir(parents=True)
  remote={'provider':'command','providerConfig':{'acquire':['/bin/sh','-c','echo acquire >> "$HOME/wakes"; echo \'{"v":1,"id":"box","destination":"reviewlocal","sleepOnIdle":true}\''],'wake':['/bin/sh','-c','echo wake >> "$HOME/wakes"; rm -f "$HOME/asleep"'],'sleep':['/bin/sh','-c','touch "$HOME/asleep"']},'runners':['node-test'],'lanes':'all','planning':'remote','environmentMode':'remote-key','whenLost':'not-run','diskCheck':{'enabled':False}}
  (cfgdir/'pools.json').write_text(json.dumps({'repositories':{str(f.root):remote}}))
  (f.root/f.test).write_text("import {test} from 'node:test';import fs from 'node:fs';test('remote',()=>{if(Number(fs.readFileSync('value.txt','utf8'))!==0)throw Error('remote truth mismatch')})")
  f.git(['add',f.test]);f.git(['-c','user.name=Review','-c','user.email=review@example.invalid','commit','-qm','remote fixture'])
  f.start();row(phase='first-warmup',result=f.calls(['warmup'],timeout=60));row(phase='sleep',result=f.calls(['pools','sleep']))
  row(phase='asleep',asleep=(f.home/'asleep').exists(),wakes=(f.home/'wakes').read_text() if (f.home/'wakes').exists() else '')
  # No tracked edit: a warmup must wake and force a fresh remote run itself.
  row(phase='asleep-warmup',result=f.calls(['warmup'],timeout=60),wakes=(f.home/'wakes').read_text() if (f.home/'wakes').exists() else '')
  row(phase='sleep-again',result=f.calls(['pools','sleep']));(f.root/'value.txt').write_text('1')
  row(phase='changed-warmup',result=f.calls(['warmup'],timeout=60),wakes=(f.home/'wakes').read_text() if (f.home/'wakes').exists() else '')
except Exception as e:row(phase='probe-error',error=repr(e));raise
finally:f.close()
