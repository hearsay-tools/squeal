"""silent.py PRODUCT : are failures told in a worktree whose runs stable's clean-up has dropped? Exit 1 if not (row 764).
1 w1 and main have the same state, w1 has runs of its own there; 2 main: `squeal run --all --force`; 3 clean-up, 8 days on: the runs of w1 go
4 a source of w1 breaks, is right, breaks; a restart; it breaks, is right. After each: the tool hook, the turn end and the status."""
from bed import *
prod=sys.argv[1]; b=Bed(f'{H}/r/silent-{prod}-{os.getpid()}',prod); a=b.make(2); c=b.add('w1')
for w in (a,c): b.cli(w,'start')
for w in (a,c): b.settle(w)
sid,_=b.start_session(c); b.tool(c,sid); G=['vt/v0.test.mjs','nt/n0.test.mjs']
b.src(c,0,1); b.settle(c); b.src(a,0,1); b.settle(a); b.tool(c,sid); b.cli(a,'run','--all','--force','--wait','60000'); b.settle(a)
r=sp.run([f'{ND}/node','node_modules/tsx/dist/cli.mjs','src/prune-probe.ts',os.path.realpath(f'{a}/.git'),'8'],cwd=f'{H}/src/ts',env=b.env,capture_output=True,text=True); b.log('runs of w1',b.db('SELECT count(*) FROM runs WHERE worktree_id=?',(b.wid(c),)))
quietly=0
def step(l,v):
    global quietly
    b.src(c,0,v); b.quiet(c,G,8); T=[b.tool(c,sid) for _ in range(2) if not time.sleep(.7)]; S=b.hook(c,'Stop',sid,stop_hook_active=False,last_assistant_message='x')
    quietly+=not any(T)
    st=[l for l in b.cli(c,'status').stdout.splitlines() if 'Known' in l or 'Note' in l or 'error' in l.lower()][:2]
    print(prod,l,'| red',sum(1 for p,k,q,o,v,*_ in b.told(c) if k=='test' and o=='fail' and v=='current'),'| tool hook',[x[:110] for x in T if x],'| stop',S[:110],'| status',st,flush=True)
step('red 1',5); step('green',1); step('red 2',6); b.cli(c,'stop'); b.cli(c,'start'); b.settle(c,15); step('red after restart',7); step('green after restart',1); print('RESULT',json.dumps(dict(prod=prod,steps=5,silent=quietly,exe=b.exe()))); b.close(); sys.exit(bool(quietly))
