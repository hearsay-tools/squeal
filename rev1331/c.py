import f
from f import *
def cost(v):
    with Clone(v,v+'cost',False) as r:
        sleep(1)
        start=r.cpu();t0=now();x=r.x;costs=[];takes=[]
        for i in range(30):
            costs.append(r.edit(x,i,test(i,False,True)));sleep(.87);takes.append(r.takes())
        cpu=[n-p for p,n in zip(start,r.cpu())];print('COST',v,'took',round(now()-t0,3),'cpu ms',cpu,'takes',takes,'latencies',costs,'local',len(r.local()),'runs',r.one('select count(*) from runs'))
        print('OBS',v,r.Q("select key,count(*) from meta,json_each(meta.value) n where meta.key like 'observed.%' group by meta.key".replace('select key','select meta.key')))
        print('C_CURRENT',r.states(x)==fresh(x));undo=[];sources=[]
        for i in range(30,35):
            r.edit(x,i,test(i,True,True));sleep(.91)
            t=now(); (x/name(i)).write_text(test(i));wait(lambda:r.states(x).get(name(i))=='pass' and r.key(x,i)!=None)
            undo.append(round((now()-t)*1000));sources.append(r.origin(x,i));sleep(.8)
        print('UNDO5',v,undo,statistics.median(undo),sources,r.states(x)==fresh(x))
if __name__=='__main__':
    with tempfile.TemporaryDirectory(dir=TMP,prefix='rv') as d:
        make(Path(d))
        for v in ('base','head'):cost(v)
