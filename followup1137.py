import review1137 as R
import os, tempfile, pathlib as P, json, collections
ROOT=P.Path(__file__).resolve().parent
bins={'head':[str(ROOT/'bins/head')],'base':[str(ROOT/'bins/base')],'stable':['node','--disable-warning=ExperimentalWarning',str(ROOT/'stable.mjs')]}
# Discriminate the read-only replacement boundary with user documentation, without init.
for label,cmd in bins.items():
 for name,data in [('readonly-fence',b'# User manual\n\n```html\n'+R.B+b'```\n\nKeep this example.\n'),('readonly-plain',b'user\n'),('readonly-standalone',b'user\n\n'+R.B)]:
  with tempfile.TemporaryDirectory(prefix='r1137-readonly-') as td:
   home=P.Path(td).resolve();root=R.repo(home);p=root/'AGENTS.md';p.write_bytes(data);os.chmod(p,0o444)
   before=R.snap(p);result=R.call(cmd,root,home,['remove']);after=R.snap(p)
   R.row(group='readonly',version=label,case=name,before=before,after=after,result=result)
# A second 512-case corpus has no malformed markers or invalid UTF-8: all init/setup requests must succeed.
versions={}
for label,cmd in bins.items():
 with tempfile.TemporaryDirectory(prefix='r1137-valid-') as td:
  home=P.Path(td).resolve();root=R.repo(home);values={};failures=[]
  for i in range(512):
   nl=b'\r\n' if i&1 else b'\n'
   data=(b'\xef\xbb\xbf' if i&2 else b'')+b'# User '+str(i).encode()+nl+b'Preserve this.'
   if i&16:data+=nl+b'> <!-- squeal:begin v1 -->'+nl+b'> an example, not managed'+nl+b'> <!-- squeal:end -->'
   if i&32:data+=nl+b'```html'+nl+b'  <!-- squeal:begin v1 -->'+nl+b'  indented example'+nl+b'  <!-- squeal:end -->'+nl+b'```'
   data+=nl*(i//4%4)
   p=root/f'case-{i:03d}'/['AGENTS.md','CLAUDE.md','CLAUDE.local.md'][i%3];p.parent.mkdir();p.write_bytes(data)
   os.chmod(p,0o640 if i&64 else 0o644)
   if i&128:R.git(root,'add',str(p.relative_to(root)))
   args=['init','--block',str(p.relative_to(root))] if not i&256 else ['setup','--yes','--harness','none','--no-trust','--no-warmup','--block',str(p.relative_to(root))]
   initialized=R.call(cmd,root,home,args)
   if initialized['code']!=0:failures.append({'id':i,'result':initialized})
   values[i]={'before':data.hex(),'path':p,'init_code':initialized['code']}
  removed=R.call(cmd,root,home,['remove']);counts=collections.Counter();results={}
  for i,v in values.items():
   after=R.snap(v['path']);results[i]=after;match=after and after.get('bytes')==v['before']
   if not match:counts['CRLF' if i&1 else 'LF']+=1
   R.row(group='valid-generated',version=label,id=i,before=v['before'],after=after,roundtrip=bool(match),init_code=v['init_code'])
  versions[label]=results
  R.row(group='valid-summary',version=label,files=512,init_failures=failures,remove_code=removed['code'],byte_differences=sum(counts.values()),difference_kinds=dict(counts))
for label in ['head','base']:
 R.row(group='valid-stable-comparison',version=label,differences=sum(versions[label][i]!=versions['stable'][i] for i in range(512)))
(ROOT/'followup.json').write_text(json.dumps(R.OUT))
