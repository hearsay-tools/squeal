from review1272 import *
def compare(tag,case):
 path={'nested':'out/a/b','link':'out/link'}.get(case,'out'); expected='missing' if case=='new' else 'one'
 p=Project(tag,case,code(path,expected));r=p.root;d=r/path
 if case=='link':
  (r/'out').mkdir();(r/'other').mkdir();d.symlink_to('../other')
 elif case!='new':d.mkdir(parents=True)
 if case!='new':(d/'one').touch()
 p.seed()
 if case=='new':d.mkdir()
 elif case=='gone':d.rename(p.home/'gone')
 elif case=='removed':(d/'one').unlink()
 elif case=='rename':(d/'one').rename(d/'two')
 else:(d/'two').touch()
 log(case,tag,'truth',sorted(x.name for x in d.iterdir()) if d.exists() else 'missing',p.git('status','--porcelain'))
 try:p.gated();p.observe()
 finally:p.finish()
for case in ['added','removed','rename','nested','new','gone','link']:
 for tag in ['base','head']: compare(tag,case)
