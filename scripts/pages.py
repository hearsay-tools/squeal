# Standalone SQL reproduction: count b-tree page visits, not logical bytes or disk traffic.
import re, pathlib, sqlite3,ctypes as c,tempfile
schema=pathlib.Path('src/core/store/schema.ts').read_text()
src=pathlib.Path('rust/crates/squeal-daemon/src/registration/drive/claims.rs').read_text()
statements=[re.search('const '+name+r': &str = "(.*?)";',src,re.S)[1] for name in ['STORED','RUNNING']]
print('SQLite',sqlite3.sqlite_version)
with tempfile.TemporaryDirectory() as d:
 db=sqlite3.connect(d+'/pages')
 for name in ['worktrees','test_file_keys','results']:
    db.executescript(re.search('CREATE TABLE '+name+r' \(.*?\) STRICT;[^\n]*\n(?:CREATE INDEX .*?;\n)*',schema,re.S)[0])
 # Ten roots, 500 files each; 200 stored, 10 running. 10000 other results.
 key=lambda i:f'{i:064x}'
 for r in range(10):
    db.execute('insert into worktrees values(?,?,?,0,1,null,null,null,null,null)',(key(r),'root','common'))
    db.executemany("insert into test_file_keys values(?,'unit',?,?,1,?)",[(key(r),str(i)+'.test.js',key(i),'running' if r==1 and 200<=i<210 else None) for i in range(500)])
 db.executemany("insert into results(check_id,key,outcome,duration_ms,worktree_id,revision,dirty,run_id,recorded_at,last_used_at) values(?,?,'pass',0,?,1,0,?,0,0)",[(i,key(i),key(1),key(i)) for i in [*range(200),*range(500,10500)]])
 db.commit()
 for sql,params in zip(statements,[(key(0),),(key(0),key(0),10000,2)]):
    print(*db.execute('explain query plan '+sql,params));assert not any('SCAN ' in row[3] for row in db.execute('explain query plan '+sql,params))
 db.close()
 lib=c.CDLL('libsqlite3.so.0'); handle=c.c_void_p(); assert not lib.sqlite3_open((d+'/pages').encode(),c.byref(handle))
 def pages():
    result=[]
    for what in [7,8]:
        n=c.c_int(); h=c.c_int(); assert not lib.sqlite3_db_status(handle,what,c.byref(n),c.byref(h),1);result.append(n.value)
    return result
 def sql(q):
    assert not lib.sqlite3_exec(handle,q.encode(),None,None,None)
 sql('begin immediate');sql('select count(*) from sqlite_schema;')
 for kind,start in [('free',300),('running',200),('stored',100)]:
    for width in [1,4,10]:
        for temp in ['first','warm']:
            if temp=='first': sql('pragma shrink_memory')
            pages()
            for i in range(start,start+width):
                sql(statements[0].replace('?',repr(key(i))))
                if kind!='stored':sql(statements[1].replace('?1',repr(key(i))).replace('?2',repr(key(0))).replace('?3','10000').replace('?4','2'))
            print('tier',kind,width,temp,'statements',width*(1 if kind=='stored' else 2),'page hits/misses',pages())
 lib.sqlite3_close(handle)
