import os, sys, json, pathlib as P, subprocess as S, tempfile, hashlib, stat, collections, shutil, resource, signal
ROOT=P.Path(__file__).resolve().parent
B=b'<!-- squeal:begin v1 -->\nmanaged\n<!-- squeal:end -->\n'
OUT=[]
def row(**kw):
    OUT.append(kw); print(json.dumps(kw,sort_keys=True),flush=True)
def snap(p):
    if p.is_symlink(): return {'link':os.readlink(p),'bytes':p.read_bytes().hex() if p.exists() and p.is_file() else None}
    if not p.exists(): return None
    if not p.is_file(): return {'kind':'other'}
    return {'bytes':p.read_bytes().hex(),'mode':stat.S_IMODE(p.stat().st_mode),'links':p.stat().st_nlink}
def env(home):
    return dict(PATH=os.environ['PATH'],HOME=str(home),TMPDIR=str(home),XDG_RUNTIME_DIR=str(home),GIT_CONFIG_NOSYSTEM='1',GIT_CONFIG_GLOBAL='/dev/null',GIT_NO_REPLACE_OBJECTS='1')
def call(cmd,root,home,args,extra=None,limit=None):
    e=env(home);e.update(extra or {})
    def limits():
        if limit:
            signal.signal(signal.SIGXFSZ,signal.SIG_IGN);resource.setrlimit(resource.RLIMIT_FSIZE,(limit,limit))
    try:
        p=S.run(cmd+args,cwd=root,env=e,stdout=S.PIPE,stderr=S.PIPE,timeout=25,preexec_fn=limits if limit else None)
        text=(p.stdout+p.stderr).decode('utf-8','replace').replace(str(root),'<repo>').replace(str(home),'<sandbox>')
        return {'code':p.returncode,'text':text}
    except S.TimeoutExpired:return {'code':'timeout','text':''}
def git(root,*args):
    return S.run(['git',*args],cwd=root,stdout=S.PIPE,stderr=S.PIPE,check=True)
def repo(home):
    root=home/'repo';root.mkdir();git(root,'init','-q');(root/'squeal.config.json').write_text('{}\n');return root

def corpus(cmd,label):
    vals={};counts=collections.Counter();init_fail=0
    with tempfile.TemporaryDirectory(prefix='r1137-generated-') as td:
        home=P.Path(td).resolve();root=repo(home)
        for i in range(512):
            ending=b'\r\n' if i&1 else b'\n'
            body=(b'\xef\xbb\xbf' if i&2 else b'')+b'# User '+str(i).encode()+ending+b'Preserve this.'
            body+=ending*(i//4%4)
            if i&16: body+=ending+b'```md'+ending+B.replace(b'\n',ending)+b'```'+ending
            if i&32: body+=ending+b'> <!-- squeal:begin v1 -->'+ending+b'> quoted'+ending+b'> <!-- squeal:end -->'+ending
            if i&64: body+=ending+B.replace(b'\n',ending)+b'text between'+ending+B.replace(b'\n',ending)+b'tail'
            if i&128: body+=ending+b'<!-- squeal:begin v1 -->'+ending+b'unterminated user example'
            if i&256: body+=b'\xff'
            path=root/f'case-{i:03d}'/['AGENTS.md','CLAUDE.md','CLAUDE.local.md'][i%3];path.parent.mkdir();path.write_bytes(body)
            os.chmod(path,0o640 if i%2 else 0o644)
            if i%3==0:git(root,'add',str(path.relative_to(root)))
            args=['init','--block',str(path.relative_to(root))] if i%2==0 else ['setup','--yes','--harness','none','--no-trust','--no-warmup','--block',str(path.relative_to(root))]
            result=call(cmd,root,home,args)
            init_fail+=result['code']!=0
            vals[i]={'before':body.hex(),'init':result,'installed':snap(path),'path':path}
        removed=call(cmd,root,home,['remove'])
        for i,v in vals.items():
            after=snap(v.pop('path'));v['after']=after
            match=after is not None and after.get('bytes')==v['before']
            kind=('invalid-utf8' if i&256 else 'unterminated' if i&128 else 'multiple' if i&64 else 'fence' if i&16 else 'plain')
            if not match:counts[kind]+=1
            row(group='generated',version=label,id=i,kind=kind,init_code=v['init']['code'],before=v['before'],installed=v['installed'],after=after,roundtrip=match)
        row(group='generated-summary',version=label,files=512,init_failures=init_fail,byte_differences=sum(counts.values()),difference_kinds=dict(counts),remove=removed)
    return vals

CASES=['plain','block-only','user-empty','lf','crlf','no-final-newline','bom','invalid-utf8','before-after','between-blocks','missing-end','double-end','fenced','quoted','readonly','tracked','mode','alias','outside-relative','outside-absolute','outside-parent','dotgit','hardlink','ignored-root','ignored-nested','nested','dangling','directory','fifo','help','config-kept','config-removed','sibling-worktree','home-file','file-size-limit','tmp-collision']
def edges(cmd,label,selected=None,log=True):
    results={}
    for case in selected or CASES:
        with tempfile.TemporaryDirectory(prefix='r1137-edge-') as td:
            home=P.Path(td).resolve();root=repo(home);p=root/'AGENTS.md';data=b'user\n\n'+B
            p.write_bytes(data);outside=home/'outside.md';outside.write_bytes(b'outside\n\n'+B)
            extra={};limit=None;args=['remove'];other=None
            if case=='plain':p.write_bytes(b'user\n')
            if case=='block-only':p.write_bytes(B)
            if case=='user-empty':p.write_bytes(b'')
            if case=='lf':p.write_bytes(b'user\n\n'+B)
            if case=='crlf':p.write_bytes((b'user\n\n'+B).replace(b'\n',b'\r\n'))
            if case=='no-final-newline':p.write_bytes((b'user\n\n'+B).rstrip(b'\n'))
            if case=='bom':p.write_bytes(b'\xef\xbb\xbfuser\n\n'+B)
            if case=='invalid-utf8':p.write_bytes(b'user\xff\n\n'+B)
            if case=='before-after':p.write_bytes(b'before\r\n'+B+b'after-no-final-newline')
            if case=='between-blocks':p.write_bytes(B+b'between\n'+B+b'after\n')
            if case=='missing-end':p.write_bytes(b'user\n<!-- squeal:begin v1 -->\nkeep\n')
            if case=='double-end':p.write_bytes(b'user\n'+B+b'<!-- squeal:end -->\ntail\n')
            if case=='fenced':p.write_bytes(b'```html\n'+B+b'```\n')
            if case=='quoted':p.write_bytes(b'> '+B.replace(b'\n',b'\n> ')+b'\n')
            if case=='readonly':os.chmod(p,0o444)
            if case=='tracked':git(root,'add','AGENTS.md')
            if case=='mode':os.chmod(p,0o751)
            if case=='alias':(root/'CLAUDE.md').write_bytes(B+b'between\n'+B);p.unlink();p.symlink_to('CLAUDE.md');other=root/'CLAUDE.md'
            if case.startswith('outside-'):
                p.unlink()
                if case=='outside-relative':p.symlink_to('../outside.md')
                if case=='outside-absolute':p.symlink_to(outside)
                if case=='outside-parent':(root/'.claude').symlink_to('..');(home/'CLAUDE.md').write_bytes(data);other=home/'CLAUDE.md'
            if case=='dotgit':p.unlink();(root/'.git'/'instructions').write_bytes(data);p.symlink_to('.git/instructions');other=root/'.git'/'instructions'
            if case=='hardlink':(root/'hard.md').hardlink_to(p);other=root/'hard.md'
            if case=='ignored-root':(root/'.gitignore').write_text('AGENTS.md\n')
            if case in ['ignored-nested','nested']:
                p.unlink();(root/'docs').mkdir();p=root/'docs'/'AGENTS.md';p.write_bytes(data)
                if case=='ignored-nested':(root/'.gitignore').write_text('docs/\n')
            if case=='dangling':p.unlink();p.symlink_to('missing')
            if case=='directory':p.unlink();p.mkdir()
            if case=='fifo':p.unlink();os.mkfifo(p)
            if case=='help':args=['remove','--help']
            if case=='config-removed':args=['remove','--config']
            if case=='sibling-worktree':
                git(root,'-c','user.name=Review','-c','user.email=review@example.invalid','commit','--allow-empty','-qm','fixture')
                git(root,'worktree','add','--detach',str(home/'sibling'));other=home/'sibling'/'AGENTS.md';other.write_bytes(data)
            if case=='home-file':other=home/'AGENTS.md';other.write_bytes(data)
            if case=='file-size-limit':p.write_bytes(b'x'*8192+b'\n\n'+B);limit=1024
            if case=='tmp-collision':
                # Predict exec pid without a race by having a shell leave its pid in the temp name.
                cmd_before=cmd
                wrapper=home/'run.sh';wrapper.write_text('#!/bin/sh\nprintf sentinel > ".squeal-$$.tmp"\nexec "$@"\n');wrapper.chmod(0o755);cmd=[str(wrapper),*cmd]
            before=snap(p) if case!='fifo' else {'kind':'fifo'}
            result=call(cmd,root,home,args,extra,limit)
            if case=='tmp-collision':cmd=cmd_before
            after=snap(p) if case!='fifo' else {'kind':'fifo'}
            record={'result':result,'before':before,'after':after,'outside':snap(outside),'other':snap(other) if other else None,'config_exists':(root/'squeal.config.json').exists(),'tmp_files':sorted(x.read_bytes().hex() for x in root.glob('.squeal-*.tmp'))}
            # Avoid path-sized output for the large file, while keeping byte equality and lengths explicit.
            if case=='file-size-limit':
                for field in ['before','after']:
                    v=record[field]
                    if v and 'bytes' in v:
                        raw=bytes.fromhex(v.pop('bytes'));v.update(sha256=hashlib.sha256(raw).hexdigest(),length=len(raw))
            results[case]=record
            if log:row(group='edge',version=label,case=case,**record)
    return results

def faults(cmd,label):
    if sys.platform!='linux':return
    lib=str(ROOT/'fault.so')
    for fault in ['space','kill','race']:
        with tempfile.TemporaryDirectory(prefix='r1137-fault-') as td:
            home=P.Path(td).resolve();root=repo(home);p=root/'AGENTS.md';p.write_bytes(b'user\n\n'+B);before=snap(p)
            result=call(cmd,root,home,['remove'],{'LD_PRELOAD':lib,'REVIEW_FAULT':fault,'REVIEW_TARGET':str(p)})
            after=snap(p);retry=call(cmd,root,home,['remove']);final=snap(p)
            row(group='fault',version=label,fault=fault,before=before,after=after,result=result,retry=retry,final=final)

def main():
    bins={'head':[str(ROOT/'bins/head')],'base':[str(ROOT/'bins/base')],'stable':['node','--disable-warning=ExperimentalWarning',str(ROOT/'stable.mjs')]}
    vals={v:corpus(c,v) for v,c in bins.items()}
    for v in ['head','base']:
        diffs=collections.Counter()
        for i,x in vals[v].items():
            y=vals['stable'][i]
            if x['after']!=y['after']:
                k=('invalid-utf8' if i&256 else 'unterminated' if i&128 else 'multiple' if i&64 else 'fence' if i&16 else 'plain');diffs[k]+=1
        row(group='stable-comparison',version=v,differences=sum(diffs.values()),kinds=dict(diffs))
    baseline={v:edges(c,v) for v,c in bins.items()}
    for v,c in bins.items():faults(c,v)
    (ROOT/'baseline.json').write_text(json.dumps(baseline))
    (ROOT/'raw.json').write_text(json.dumps(OUT))
if __name__=='__main__':main()
