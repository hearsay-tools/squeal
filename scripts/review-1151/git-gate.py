#!/usr/bin/python3
"""One-shot install change after genuine rev-parse inside shared_stands."""
import pathlib,subprocess,sys,json
r=subprocess.run(['/usr/bin/git',*sys.argv[1:]],capture_output=True)
root=pathlib.Path.cwd();gate=root.with_name(root.name+'-gate.json')
if sys.argv[1:]==['rev-parse','--verify','HEAD'] and gate.exists():
 gate.unlink()
 lock=root/('node_modules/.package-lock.json' if (root/'node_modules/.package-lock.json').exists() else 'node_modules/.pnpm/lock.yaml')
 lock.write_text(lock.read_text().replace('1.0.0','2.0.0'))
 p=root/'node_modules/p'
 value=json.loads((p/'package.json').read_text());value['version']='2.0.0';(p/'package.json').write_text(json.dumps(value));(p/'index.cjs').write_text('module.exports=2;\n')
 root.with_name(root.name+'-fired.json').write_text(json.dumps(dict(git=sys.argv[1:],changed=['selected installed lock','package version','package bytes'],point='real rev-parse HEAD output captured before return from shared_stands same_checkout; install replay already completed')))
sys.stdout.buffer.write(r.stdout);sys.stderr.buffer.write(r.stderr);sys.exit(r.returncode)
