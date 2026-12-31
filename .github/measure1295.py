import sys,re,glob,collections,os
counts=collections.Counter();operations=collections.Counter()
for f in glob.glob(sys.argv[1]+'.*'):
 for line in open(f,errors='ignore'):
  if '/review1295-' not in line or 'squeal-git-bundle-' not in line: continue
  op=line.split('(')[0]; arg=line.split('(',1)[1]
  if op in ('copy_file_range','splice'):arg=arg.split(', ',2)[-1]
  m=re.match(r'\d+<[^>]*?/review1295-((?:base|head)-(?:short|whole)-(?:cross|same)-\w+|private)-[^/]*/squeal-git-bundle-[^>]*/([^>]+)>',arg)
  if not m:continue
  q=re.search(r' = (\d+)\s*$',line)
  if not q:continue
  counts[m[1]]+=int(q[1]);operations[m[1],op,m[2]]+=int(q[1]);
for k,v in sorted(counts.items()):print('WRITES',k,v)
for k,v in sorted(operations.items()):print('OP',k,v)
