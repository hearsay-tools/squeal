"""Counts the rows that were read; states nothing by itself. usage: sum.py <evidence folder>. Exit 1: an error row, or on head a wrong answer."""
import collections,json,pathlib,re,statistics,sys
rows=[json.loads(l) for f in sorted(pathlib.Path(sys.argv[1]).rglob('*.jsonl')) for l in f.read_text().splitlines()]
bad=0;T=collections.defaultdict(list)
for r in rows: T[(r['cell'],r['side'],r.get('vitest','') if r['cell'][0]!='C' else '')].append(r)
for k,rs in sorted(T.items()):
    ok=[r for r in rs if 'error' not in r];err=[r for r in rs if 'error' in r];bad+=len(err)
    line=dict(rows=len(rs),notRun=len(err))
    if k[0]=='A': line.update(firstResultForBoth=sum(r['firstResultForBoth'] for r in ok),refusedText=dict(collections.Counter(x[:52] for r in ok for x in r['refused'].values())),differs=sum(bool(r['differsFromPlain']) for r in ok),brokenTold=sum(r['brokenTold']['verdict']=='fail' for r in ok),noResultRows=sum(bool(r['noResult']) for r in ok))
    elif k[0][0]=='C': line.update(testFiles=sorted({r['testFiles'] for r in ok}),start=[r['startToResult'] for r in ok],runsStart=[r['runsPerFileStart'] for r in ok],editMedian=round(statistics.median([e['s'] for r in ok for e in r['edits']]),2) if ok else None,edits=[[e['s'] for e in r['edits']] for r in ok],runsEdit=[e['runsPerFile'] for r in ok for e in r['edits']],failing=[[e['failing'] for e in r['edits']] for r in ok],unknown=[r['afterStart']['unknown'] for r in ok])
    elif k[0][0]=='D': line.update(knownJest1075=sum(any(w[0]=='missed name made' and 'jest' in r['cell'] for w in r['wrong']) for r in ok),differs=sum(any(not(w[0]=='missed name made' and 'jest' in r['cell']) for w in r['wrong']) for r in ok),what=sorted({str(w) for r in ok for w in r['wrong']}),none=sum(bool(r['none']) for r in ok))
    elif k[0][0]=='S': line.update(stop=sum(r['stop'] for r in ok),after4s=sum(r.get('stop4s',False) for r in ok),after12s=sum(r.get('stop12s',False) for r in ok),afterEdit=sum(r.get('stopAfterEdit',False) for r in ok))
    elif k[0][0]=='P': line.update(answers=dict(collections.Counter(f"stored {r['stored']}, plain together {r['together']['a.test.mjs']}, alone {'/'.join(r['alone'])}" for r in ok)))
    elif k[0][:2] in('R/','Q/'): line.update(wrongPass=sum(bool(r['wrongPass']) for r in ok),wrongFail=sum(bool(r['wrongFail']) for r in ok),noResult=sum(bool(r['none']) for r in ok),sawItMissing=sum(bool(r.get('naive',r.get('foundThenGone'))) for r in ok))
    elif k[0][:2]=='E/': line.update(runsToFirst=[r['runsToFirst'] for r in ok],wrongPass=sum(bool(r['wrongPass']) for r in ok),wrongFail=sum(bool(r['wrongFail']) for r in ok),noResult=sum(bool(r['none']) for r in ok))
    elif k[0]=='J': line.update(keeps=sum(not r['newRuns'] for r in ok))
    else: line.update(wrongPass=sum(bool(r['wrongPass']) for r in ok),wrongFail=sum(bool(r['wrongFail']) for r in ok),noResult=sum(bool(r['none']) for r in ok),plain=dict(collections.Counter(r['plain']['a.test.mjs'] for r in ok)),naiveWrong=sum(r.get('naiveWouldBeWrong',False) for r in ok),why=dict(collections.Counter(re.sub(r'\(.*?\)|\d\d:\d\d:\d\d','..',str(w))[:110] for r in ok for w in r.get('why',[]))),takenOver=sum(r.get('newRuns')=={} for r in ok))
    if k[1]=='head': bad+=line.get('wrongPass',0)+line.get('wrongFail',0)+(line.get('differs',0))
    print(*k,json.dumps(line))
    for r in err[:2]: print('   not run:',r.get('round'),r['error'][:300])
print('rows',len(rows),'to look at',bad);sys.exit(bool(bad))
