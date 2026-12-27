import concurrent.futures
from common import World,emit
for leg in ['base','head']:
 edits=0
 for runner in ['node','vitest']:
  for trees in [2,3]:
   w=World(leg,runner,trees,f'A-{runner}-{trees}')
   try:
    w.check_all('initial')
    for n in range(1,14):
     a=w.roots[(n-1)%trees];b=w.roots[n%trees]
     # A new read first becomes shared from one root; the other root then uses it.
     before=w.stamp();w.change_test(a,n);edits+=1;w.check_all(f'{n}-growth');after=w.stamp();emit('growth-stamp',leg=leg,runner=runner,trees=trees,n=n,before=before,after=after);assert after>before,('NEW_READ_NOT_RECORDED',runner,n,before,after)
     w.change_test(b,n);edits+=1;w.check_all(f'{n}-peer-read')
     w.write_dep(b,n,True);edits+=1;w.check_all(f'{n}-peer-break')
     w.write_dep(b,n,False);edits+=1;w.check_all(f'{n}-peer-fix')
     if n%4==0:
      with concurrent.futures.ThreadPoolExecutor(trees) as pool:list(pool.map(lambda root:w.write_dep(root,n,True),w.roots))
      edits+=trees;w.check_all(f'{n}-simultaneous-break')
      with concurrent.futures.ThreadPoolExecutor(trees) as pool:list(pool.map(lambda root:w.write_dep(root,n,False),w.roots))
      edits+=trees;w.check_all(f'{n}-simultaneous-fix')
    emit('A-cell-complete',leg=leg,runner=runner,trees=trees)
   finally:w.close()
 assert edits>=200
 emit('A-complete',leg=leg,edits=edits)
