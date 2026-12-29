# No product imports. Fold the raw publications, run records and withdrawals.
import json,sys,collections
counts=collections.Counter();reasons=collections.Counter();first={};steps=0;seeds=0
for line in open(sys.argv[1]):
 e=json.loads(line);kind=e['kind']
 if kind=='begin':
  held={};inputs={};owner={};latest={};runs={};why={};seeds+=1
 elif kind=='publish':
  for f in e['files']:
   slot=(e['wt'],f['path']);held[slot]=f['key'];inputs[slot]=f['inputs'];owner[f['path']]=e['wt'];why[e['wt']]='published'
 elif kind=='run':
  runs[e['id']]=dict(e,valid=True);latest[(e['path'],e['key'])]=e['id']
 elif kind=='invalidate-run':
  assert e['id'] in runs,e;runs[e['id']]['valid']=False;runs[e['id']]['invalid_reason']=e['reason']
 elif kind in ('withdraw','withdraw-all'):
  for slot in held:
   if kind=='withdraw-all' or slot[0]==e['wt']:held[slot]=None;why[slot[0]]=e['reason']
 elif kind=='step':
  step=e
 elif kind=='inspect':
  steps+=1
  for r in e['records']:
   slot=(r['wt'],r['path']);assert held.get(slot)==r['key'],('event/SQL membership disagreement',e['seed'],e['step'],r,held.get(slot))
   k=r['key'];o=owner[r['path']];legacy=k is not None and (o==r['wt'] or held.get((o,r['path']))==k)
   gain=r['trust'] and not legacy
   assert r['measured']==gain,('incomplete independent gain measurement',e['seed'],e['step'],r)
   if not gain:continue
   counts['gains']+=1;reason=why.get(o,'UNEXPLAINED');reasons[reason]+=1
   source=runs.get(latest.get((r['path'],k)))
   matching=source is not None and source['inputs']==inputs[slot]
   expected=bool(source and matching and source['valid'] and source['outcome']=='pass')
   actual=r['pass'] is True
   if source is None:category='no-recorded-run'
   elif not matching:category='inputs-mismatch'
   elif not source['valid']:category=source['invalid_reason']
   elif source['outcome']=='fail':category='later-failure-at-same-key'
   else:category='matching-completed-pass'
   counts[category]+=1;first.setdefault(category,json.loads(json.dumps(dict(seed=e['seed'],step=e['step'],target=r['wt'],path=r['path'],key=k,base_lost_reason=reason,candidate=r,source=source))))
   if actual!=expected:
    counts['UNEXPLAINED']+=1
    print('MISMATCH',json.dumps(dict(seed=e['seed'],step=e['step'],target=r['wt'],path=r['path'],key=k,base_lost_reason=reason,candidate=r,source=source,expected=expected),sort_keys=True),flush=True)
   if actual:
    assert source and source['id']==r['run'] and source['key']==k and source['inputs']==inputs[slot] and source['valid'] and source['outcome']=='pass'
print('SERIES',seeds,'STEPS',steps,'COUNTS',json.dumps(counts,sort_keys=True))
print('WITHDRAWAL_REASONS',json.dumps(reasons,sort_keys=True))
for k,v in first.items():print('RAW',k,json.dumps(v,sort_keys=True))
assert seeds==1000 and steps==60000,(seeds,steps)
assert counts['gains']>0 and counts['matching-completed-pass']>0
assert counts['UNEXPLAINED']==0
assert 'UNEXPLAINED' not in reasons
print('ORACLE PASS: every gain directly measured; zero unexplained pass eligibility')
