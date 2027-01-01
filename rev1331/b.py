import f
from f import *
def mark(r,w,i):return r.one('select count(*) from import_rekeys where worktree_id=? and path=? and list!=?',uid(w),name(i),r.initial[(uid(w),name(i))])
def evidence(r,w,i):
    return dict(name=name(i),origin=r.origin(w,i),valid=r.states(w).get(name(i)),matches=r.matches(w,i),taken=mark(r,w,i),takes=r.takes(),local=len(r.local()),runs=r.one('select count(*) from runs'))
def case(v,mode):
    with Clone(v,v+mode,peer=mode.startswith('peer')) as r:
        x,y=r.x,r.y;i=1
        if mode.startswith('peer'):r.stop(y)
        keystore=r.store.parent/'exports';file=next(p for p in keystore.iterdir() if len(p.name)==64)
        if mode=='damage':file.write_bytes(b'broken')
        if mode=='missing':file.rename(r.dir/'dropped')
        if mode=='failed':
            file.rename(r.dir/'dropped');keystore.chmod(0o555)
        t=now();r.edit(x,i,test(i,True,True));print('EDIT',v,mode,evidence(r,x,i))
        if mode=='failed':
            sleep(1.45)
            print('FAULT',v,r.Q("select substr(value,-450) from meta where key like 'notes.%'"),evidence(r,x,i));keystore.chmod(0o755)
            # After repair a second changed list gives a new invitation to take.
            r.edit(x,3,test(3,False,True))
        if mode=='env':
            old=r.one('select hash from worktree_environment_hashes where worktree_id=?',uid(x))
            r.stop(x);conf=x/'squeal.config.json'; initial=conf.read_text();obj=json.loads(initial);obj['env']={'allowlist':['REVIEW_VAR']};conf.write_text(json.dumps(obj));f.env['REVIEW_VAR']='yes'
            r.start(x);sleep(1.8);print('ENV',v,old,r.Q('select hash from worktree_environment_hashes'),r.Q('select refused,count(*) from import_rekeys group by refused'),evidence(r,x,i))
            r.stop(x);conf.write_text(initial);del f.env['REVIEW_VAR'];r.start(x)
        if mode.startswith('peer'):
            sleep(.85);r.stop(x)
            if mode=='peerMode':(y/f'p{i}.mjs').chmod(0o755)
            print('GIT',v,mode,git(y,'diff','--name-status',f.a));t=now();r.start(y);sleep(1.3);print('EARLY',v,mode,evidence(r,y,i))
            wait(lambda:r.matches(y,i) and r.origin(y,i) and mark(r,y,i),38 if v=='head' else 9)
            print('PEER',v,mode,round(now()-t,2),evidence(r,y,i));r.start(x)
        wait(lambda:mark(r,x,i),38 if v=='head' else 10)
        print('TAKE',v,mode,round(now()-t,2),evidence(r,x,i),'kept',file.exists() and hashlib.sha256(file.read_bytes()).hexdigest()==file.name)
        r.edit(x,i,test(i));sleep(.85);print('UNDO',v,mode,evidence(r,x,i),r.states(x)==fresh(x))
        if mode=='rest':sleep(4.5);print('IDLE',v,evidence(r,x,i))
        if mode=='failed':print('FAILRECOVER',v,evidence(r,x,3))

def main():
    with tempfile.TemporaryDirectory(dir=TMP,prefix='rv') as d:
        make(Path(d));errors=0
        for mode in ('rest','peer','peerMode','damage','missing','failed','env'):
            for v in (['base','head','short'] if mode=='peerMode' else ['base','short']):
                try: case(v,mode)
                except Exception:
                    errors+=1;traceback.print_exc()
                    if errors==2 and mode=="rest": raise
        print('FIN B',errors)
if __name__=='__main__':main()
