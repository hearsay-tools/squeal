#!/usr/bin/python3
"""A genuine git command, then a one-shot install change during shared_stands."""
import os,pathlib,subprocess,sys,json
r=subprocess.run(['/usr/bin/git',*sys.argv[1:]],capture_output=True)
root=pathlib.Path.cwd();gate=root.with_name(root.name+'-gate.json')
if 'status' in sys.argv and gate.exists():
 gate.unlink()
 p=root/'node_modules/p';p.unlink();p.symlink_to('../packages/other')
 root.with_name(root.name+'-fired.json').write_text(json.dumps(dict(git=sys.argv[1:],changed='node_modules/p',point='after real git status output captured; before returning from shared_stands same_checkout; install replay already completed')))
sys.stdout.buffer.write(r.stdout);sys.stderr.buffer.write(r.stderr);sys.exit(r.returncode)
