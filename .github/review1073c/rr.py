"""Four r.py side by side on one machine, each its own daemon and seed. usage: rr.py <job> <seconds> <where> <side> <form>"""
import os,subprocess,sys
ps=[subprocess.Popen([sys.executable,'-B','/probe/r.py',*sys.argv[2:]],env=dict(os.environ,SEED=f'{sys.argv[1]}-{i}')) for i in range(4)]
sys.exit(max(p.wait() for p in ps))
