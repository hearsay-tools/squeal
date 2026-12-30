"""One seed many times on one binary: what each consumer heard at the end. usage: rep.py <label> <seed> <count>"""
import sys,os,tempfile,pathlib,collections; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__))); import news
lab=sys.argv[1]; seed=int(sys.argv[2]); n=int(sys.argv[3]); c=collections.Counter()
with tempfile.TemporaryDirectory(dir=news.BASE,prefix='r-') as t:
    w=news.World(lab,pathlib.Path(t)/lab)
    try:
        for k in range(n):
            r=news.run(w,seed); f=news.judge(r); c[str(f)]+=1
            print(lab,seed,k,f,r['errors'],' '.join(o+':'+('main' if a=='main' else 'b' if a=='b' else 'sub')+('=reg@'+x.split('revision ')[1].split('\n')[0] if x.startswith('SQUEAL · registered') else '=+' if x else '=-') for o,a,x in r['log'] if a and (o in('flush','end_resume','stop_daemon','elsewhere','sub'))),flush=True)
    finally: w.cmd('stop'); print('REP',lab,seed,dict(c))
