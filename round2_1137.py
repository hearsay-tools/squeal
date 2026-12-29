import review1137 as R
import os, tempfile, pathlib as P, json, collections, time, subprocess as S
ROOT=P.Path(__file__).resolve().parent
BINS={'head':[str(ROOT/'bins/head')],'stable':['node','--disable-warning=ExperimentalWarning',str(ROOT/'stable.mjs')]}
FENCE=b'# User manual\n\n```html\n'+R.B+b'```\n\nKeep this example.\n'
issues=[]
def check(ok,label,case,what):
 if not ok:issues.append({'version':label,'case':case,'failure':what})
def times(p):
 s=p.stat();return {'atime_ns':s.st_atime_ns,'mtime_ns':s.st_mtime_ns,'ctime_ns':s.st_ctime_ns}
def samewrite(a,b):return all(a[k]==b[k] for k in ['mtime_ns','ctime_ns'])
def run_cases(label,cmd):
 assert os.geteuid()!=0,'read-only proof requires an unprivileged user'
 for case in ['readonly-fence','mixed-protected-first','mixed-writable-first','block-only-0444','readonly-link','replacement-fails','write-open-alone']:
  with tempfile.TemporaryDirectory(prefix='r1137-r2-') as td:
   home=P.Path(td).resolve();root=R.repo(home);p=root/'AGENTS.md';other=None;protected=p;sticky=None
   try:
    p.write_bytes(FENCE)
    if case.startswith('mixed-'):
     q=root/'CLAUDE.md';q.write_bytes(b'writable\n\n'+R.B)
     if case=='mixed-writable-first':p.write_bytes(b'writable\n\n'+R.B);q.write_bytes(FENCE);protected=q
     other=q if protected==p else p
    if case=='block-only-0444':p.write_bytes(R.B)
    if case=='readonly-link':
     protected=root/'shared.md';p.rename(protected);p.symlink_to('shared.md')
    if case=='replacement-fails':
     p.unlink();sticky=root/'docs';sticky.mkdir();p=sticky/'AGENTS.md';p.write_bytes(b'writable\n\n'+R.B);protected=p
     # Write permission on a root-owned target, but sticky-parent replacement is denied.
     S.run(['sudo','chown','0:0',str(sticky),str(p)],check=True)
     S.run(['sudo','chmod','1777',str(sticky)],check=True)
     S.run(['sudo','chmod','0666',str(p)],check=True)
    elif case=='write-open-alone':os.chmod(protected,0o644)
    else:os.chmod(protected,0o444)
    before=R.snap(protected);before_link=os.readlink(root/'AGENTS.md') if case=='readonly-link' else None
    t0=times(protected)
    opened=None
    if case in ['replacement-fails','write-open-alone']:
     fd=os.open(protected,os.O_WRONLY|os.O_NOFOLLOW);os.close(fd);opened=True
     topen=times(protected)
     check(topen==t0,label,case,'opening write-only without truncation changed timestamps')
     check(R.snap(protected)==before,label,case,'opening write-only changed bytes or mode')
    else:topen=None
    if case=='write-open-alone':result={'code':0,'text':'direct O_WRONLY | O_NOFOLLOW open only; no remove'}
    else:result=R.call(cmd,root,home,['remove'])
    t1=times(protected) if protected.exists() else None
    after=R.snap(protected)
    after_other=R.snap(other) if other else None
    record={'group':'round2-case','version':label,'case':case,'result':result,'before':before,'after':after,'other_after':after_other,'times_before':t0,'times_after_open':topen,'times_after':t1,'direct_write_open_succeeded':opened,'link_before':before_link,'link_after':os.readlink(root/'AGENTS.md') if case=='readonly-link' else None,'tmp_files':[x.name for x in protected.parent.glob('.squeal-*.tmp')]}
    R.row(**record)
    if case=='block-only-0444':
     check(result['code']==0 and after is None,label,case,'read-only block-only file was not deleted')
    elif case=='write-open-alone':pass
    elif case=='replacement-fails':
     if label=='head':
      check(result['code']==3,label,case,'replacement failure was not reported with exit 3')
      check(after==before,label,case,'failed replacement changed original')
      check(samewrite(t0,t1),label,case,'failed replacement changed mtime or ctime')
      check(not record['tmp_files'],label,case,'failed replacement left temporary files')
     else:check(result['code']==0 and after['bytes']==b'writable\n'.hex(),label,case,'stable in-place control did not succeed')
    else:
     check(result['code']==1,label,case,'write refusal did not exit 1')
     check(after==before,label,case,'protected user text changed')
     check(samewrite(t0,t1),label,case,'protected file mtime or ctime changed')
     if other:
      expected=b'writable\n' if label=='head' or case=='mixed-writable-first' else b'writable\n\n'+R.B
      check(after_other['bytes']==expected.hex(),label,case,'writable companion outcome differs from accepted contract')
     if case=='readonly-link':check(record['link_before']==record['link_after'],label,case,'symlink changed')
     check(not record['tmp_files'],label,case,'refused edit left temporary files')
   finally:
    if sticky:
     S.run(['sudo','chown',f'{os.getuid()}:{os.getgid()}',str(sticky),str(p)],check=True)
     os.chmod(sticky,0o755)

versions={}
for label,cmd in BINS.items():run_cases(label,cmd)
for label,cmd in BINS.items():
 with tempfile.TemporaryDirectory(prefix='r1137-r2-valid-') as td:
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
   R.row(group='round2-generated',version=label,id=i,before=v['before'],after=after,roundtrip=bool(match),init_code=v['init_code'])
  versions[label]=results
  R.row(group='round2-summary',version=label,files=512,init_failures=failures,remove_code=removed['code'],byte_differences=sum(counts.values()),difference_kinds=dict(counts))
  check(not failures,label,'corpus','init/setup refusal')
  check(removed['code']==0,label,'corpus','remove did not exit 0')
differences=sum(versions['head'][i]!=versions['stable'][i] for i in range(512))
R.row(group='round2-stable-comparison',differences=differences)
check(differences==0,'head','corpus','head/stable final snapshots differ')
R.row(group='round2-assertions',failures=issues,count=len(issues))
(ROOT/'round2.json').write_text(json.dumps(R.OUT))
raise SystemExit(bool(issues))
