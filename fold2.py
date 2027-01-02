# by thread name; perf script on stdin: tree of calls with at least 2.5 % of the samples
import sys,re,collections
T=lambda:{'n':0,'c':{}};root=T();st=[];tot=0
inc=collections.Counter();leaf=collections.Counter()
def add(st):
 global tot
 if not st:return
 tot+=1;n=root;leaf[st[0]]+=1;inc.update(set(f for f in st if 'squeal' in f and 'branch<' not in f))
 for f in reversed(st):
  if n is not root and f==last:continue
  last=f;n=n['c'].setdefault(f,T());n['n']+=1
def clean(s):
 s=re.sub(r'::h[0-9a-f]{16}$','',s);s=re.sub(r'\+0x[0-9a-f]+','',s);return re.sub(r'<(.*?) as (.*?)>',r'\1',s)[:110]
last=None
who=''
for l in sys.stdin:
 if not l.strip():
  if who:add(st+['THREAD '+who])
  st=[];who=''
 elif l[0] not in '\t ' or not who and not re.match(r'\s+[0-9a-f]+ ',l):who=re.sub(r'-[0-9a-f]{6,}.*','',l.split()[0])
 elif l[0] in '\t ' :
  m=re.match(r'\s+[0-9a-f]+ (.*) \(.*\)$',l)
  if m:st.append(clean(m[1]))
print('samples',tot)
def show(n,d):
 for k,c in sorted(n['c'].items(),key=lambda x:-x[1]['n']):
  if c['n']<tot*.008:continue
  # skip chains with one child of the same weight
  if len(c['c'])==1 and next(iter(c['c'].values()))['n']==c['n']:show(c,d);continue
  print('%5.1f %s%s'%(100*c['n']/tot,' '*d,k));show(c,d+1)
show(root,0)

print('--- own functions, inclusive');[print('%5.1f %s'%(100*n/tot,f)) for f,n in inc.most_common(90)]
print('--- leaves');[print('%5.1f %s'%(100*n/tot,f)) for f,n in leaf.most_common(30)]
