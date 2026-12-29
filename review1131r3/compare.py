"""Recounts rows from the store files alone. A key is a whole set of rows."""
import sqlite3,sys,pathlib,json,shutil,subprocess,collections
out=pathlib.Path(sys.argv[1]);cases=sorted(p for p in out.iterdir() if p.name.isdigit());assert len(cases)>=200
def load(p):
 db=sqlite3.connect(p/'squeal/store.sqlite');k=collections.defaultdict(list)
 for key,rowid,used,at,wt,chk,fid in db.execute('select key,rowid,last_used_at,recorded_at,worktree_id,check_id,failure_id from results'):k[key].append((rowid,used,at,wt,chk,fid))
 live={r[0] for r in db.execute('select k.key from test_file_keys k join worktrees w on w.id=k.worktree_id where k.key is not null')}
 texts={r[0] for r in db.execute('select id from failure_texts')};size=db.execute('SELECT (page_count-freelist_count)*page_size,freelist_count FROM pragma_page_count,pragma_freelist_count,pragma_page_size').fetchone()
 assert db.execute('pragma integrity_check').fetchone()[0]=='ok';db.close();return k,live,texts,size
args=[]
for c in cases:
 j=json.loads((c/'case.json').read_text())
 for name,cap in (('stable',j['cap']),('ageonly',None)):
  shutil.copytree(c/'pre',c/name);args.append(f"{c/name}|{j['now']}|{'null' if cap is None else cap}|")
for i in range(0,len(args),40):subprocess.run(['node',sys.argv[2],*args[i:i+40]],check=True)
tot=collections.Counter()
for c in cases:
 j=json.loads((c/'case.json').read_text());pre,live,_,_=load(c/'pre');r,_,rt,rs=load(c/'rust');s,_,st,ss=load(c/'stable');a,_,_,_=load(c/'ageonly');g,_,_,_=load(c/'again')
 n=lambda k:sum(map(len,k.values()));cap=j['cap'];x={}
 L=live&set(pre)
 x['live_sets']=len(L);x['live_damaged_rust']=sum(len(r.get(k,[]))!=len(pre[k]) for k in L);x['live_damaged_stable']=sum(len(s.get(k,[]))!=len(pre[k]) for k in L)
 x['partial_rust']=sum(0<len(v)<len(pre[k]) for k,v in r.items());x['partial_stable']=sum(0<len(v)<len(pre[k]) for k,v in s.items())
 x['removed_rust']=n(pre)-n(r);x['removed_stable']=n(pre)-n(s);x['rust_more']=max(0,n(s)-n(r))
 x['keys_only_rust_took']=len([k for k in pre if k not in r and len(s.get(k,[]))==len(pre[k])])
 x['aged_only_mismatch']=len([k for k in pre if k not in r and k in a and len(a[k])==len(pre[k])]) if cap is None or cap>=j['before'] else 0
 x['under_cap']=cap is None or rs[0]<=cap;x['stable_under_cap']=cap is None or ss[0]<=cap;left=[k for k in r if k not in live]
 x['missed']=(not x['under_cap']) and bool(left)
 newest={}
 for k,v in pre.items():
  for row in v:
   if row[3]=='m':newest[row[4]]=max(newest.get(row[4],(0,0,'')),(row[2],row[0],k))
 main={v[2] for v in newest.values()}
 # Only what the size took: keys that ageing alone leaves.
 took=[k for k in a if k not in r and len(a[k])==len(pre[k])];tier=lambda k:(k in main,max(z[1] for z in pre[k]),min(z[0] for z in pre[k]))
 x['size_took']=len(took);x['wrong_order']=bool(took and left and max(map(tier,took))>min(map(tier,left)))
 x['dangling_text']=len({z[5] for v in r.values() for z in v if z[5]}-rt);x['orphan_text']=len(rt-{z[5] for v in r.values() for z in v if z[5]})
 x['free_pages']=rs[1];x['second_pass_took']=n(r)-n(g) 
 print('RAW '+json.dumps({**j,**x}),flush=True)
 for k,v in x.items():tot[k]+=int(v)
 tot['stores']+=1;tot['mode_'+('none' if cap is None else 'above' if cap>=j['before'] else 'one' if cap==1 else 'part')]+=1;tot['stores_rust_more']+=x['rust_more']>0;tot['stores_size_took']+=x['size_took']>0
print('TOTAL '+json.dumps(tot))
