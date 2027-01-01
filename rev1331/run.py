from f import *
import f
with tempfile.TemporaryDirectory(dir=TMP,prefix='rv') as d:
    make(Path(d))
    with Clone('head','smoke') as r:
        print('clone',r.cpu(),r.origin(r.x,1),r.key(r.x,1),r.states(r.y)==fresh(r.y))
        print('edit',r.edit(r.x,1,test(1,True,True)));sleep(1);print(r.takes(),r.local(),r.cpu(),r.Q('select test_files from runs'))
        print('undo',r.edit(r.x,1,test(1)));sleep(1);print(r.takes(),r.local(),r.origin(r.x,1),r.key(r.x,1),r.matches(r.x,1),r.cpu())
