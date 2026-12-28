import json,sys,glob,os,collections
t=collections.defaultdict(lambda: collections.Counter())
for f in sorted(glob.glob(sys.argv[1]+'/*/summary.json')):
    s=json.load(open(f))
    if not isinstance(s,dict): continue
    lab='head' if not s['commit'].startswith('859935') else 'base'
    k=(lab,s['version'],s['mode']); t[k]['jobs']+=1
    for a,b in s['total'].items(): t[k][a]+=b
    if s['status']!='completed': print(os.path.basename(os.path.dirname(f)),k,s['status'],s.get('error','')[:400])
    if '-v' in sys.argv: print(k,s['seed'],s.get('first'),s.get('walks'))
for k,v in sorted(t.items()): print(*k,dict(v))
for f in sorted(glob.glob(sys.argv[1]+'/*/rounds.jsonl')):
    s=json.load(open(os.path.dirname(f)+'/summary.json'))
    lab='head' if not s['commit'].startswith('859935') else 'base'
    for l in open(f):
        r=json.loads(l)
        if 'error' in r: print('ERR',lab,s['version'],s['mode'],s['seed'],r['round'],r['error'][:300].replace('\n',' ')); continue
        if '-r' in sys.argv: print(lab,s['version'],s['mode'],s['seed'],r['round'],r.get('kind',''),'v',r['value'],'taken',r.get('taken'),'valid',r['valid'],r['ms'],[d['feature']+':'+d['change'] for d in r['drawn']],r.get('live'),'keys',len(r['compare']['keys']),'in',len(r['compare']['inputs']),'/',r['compare']['inputRows'],'now',len(r['wrongNow']),'live',len(r.get('wrongLive',[])),r.get('liveMoved'),'after',len(r['wrongAfter']),r.get('moved'),'fresh',len(r['freshWrong']))
