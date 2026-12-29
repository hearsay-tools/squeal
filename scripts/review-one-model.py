import random,json
# Abstraction: versioned keys plus queue obligation; a pick reorders only.
# Full-publication drops edit names, never queue obligations. Restore and named
# run preserve obligations. Independent of runner/listing and daemon transport.
def run(seed,head):
 r=random.Random(seed); version=[0]*8; observed=[-1]*8; queue=set(range(8)); changed=set(); pick=None; active=True; due=False; open_=False; orders=[]; events=[]
 for n in range(96):
  event=r.choice(['edit','cut_end','publish','restart','run','scan','scan','finish']);events.append(event)
  if event=='edit':
   i=r.randrange(8);version[i]+=1;queue.add(i);changed.add(i);pick=None;due=True
  elif event=='cut_end': active=False
  elif event=='publish': changed.clear()
  elif event=='restart':pick=None;open_=False;changed=set(queue);due=bool(queue)
  elif event=='run':queue.add(r.randrange(8))
  elif event=='scan':
   waiting=pick;pick=None
   if due or open_:
    due=False; own=set(changed) or (waiting or set())
    if own and active: due=True;pick=own if head else None
    elif own:
     for i in sorted(own & queue):observed[i]=version[i];queue.remove(i);orders.append(i)
  elif event=='finish' and not active:
   # Fresh listing and full queue execution, including left_out.
   for i in sorted(queue): observed[i]=version[i];orders.append(i)
   queue.clear();changed.clear();due=False;pick=None
 active=False
 for i in sorted(queue):observed[i]=version[i]
 assert observed==version,(seed,head,events,observed,version)
 return len(orders)
for head in [False,True]:
 total=sum(run(i,head) for i in range(20000))
 print(json.dumps({'model':'queue-preservation abstraction','side':'head' if head else 'base','seed_first':0,'seed_last':19999,'sequences':20000,'events_per_sequence':96,'drained_final_versions':True,'executions':total}))
