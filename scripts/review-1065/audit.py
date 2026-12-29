"""Audit all emitted check headings against each trial's delivery contract."""
import collections,json,pathlib,re,sys
source=pathlib.Path(sys.argv[1])
counts=collections.Counter();errors=[];restarts=collections.Counter()
for p in source.glob('*/samples.jsonl'):
    for line in p.open():
        x=json.loads(line);case=x['scenario'];group=x['group'];runner=x['runner']
        file='test_x.py' if runner=='pytest' else 'x.test.js'
        other='test_y.py' if runner=='pytest' else 'y.test.js'
        expected=[('FAIL',file)]
        if case in ['rename','delete']:expected += [('RESOLVED',file)]
        elif case=='other':expected += [('PASS',file),('FAIL',other)]
        elif case=='second-break':expected += [('FAIL',file)]
        elif case not in ['undo','consent']:expected += [('PASS',file)]
        heard=[]
        for m in x.get('messages',[]):heard.extend(re.findall(r'^(PASS|FAIL|RESOLVED)  \[app\] (.*?) >',m['text'],re.M))
        counts['trials']+=1;counts['headings']+=len(heard);counts['expected_headings']+=len(expected)
        counts['headings_match']+=collections.Counter(heard)==collections.Counter(expected)
        token=f"first-{group}-{case}-{x['round']}-{x['side']}"
        n=sum(token in m['text'] for m in x.get('messages',[]))
        counts['first_failure_once']+=n==1
        counts['survivors']+=len(x.get('survivors',[]))
        counts['survivors_after_5s']+=len(x.get('survivorsAfterFiveSeconds',[]))
        if case=='restarted':
            restarts[(runner,x['side'],'raced' if x.get('restartRace') else 'completed')]+=1
        if collections.Counter(heard)!=collections.Counter(expected) or n!=1:
            errors.append({'runner':runner,'group':group,'scenario':case,'side':x['side'],'round':x['round'],'headings':heard,'expected':expected,'first_failure_messages':n})
result={'counts':dict(counts),'restarts':[{'runner':r,'side':s,'outcome':o,'n':n}for(r,s,o),n in sorted(restarts.items())],'errors':errors}
print(json.dumps(result,indent=2))
if errors:sys.exit(1)
