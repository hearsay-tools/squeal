#!/usr/bin/env python3
import importlib.util,os,sys,json,time,subprocess,pathlib,fcntl,threading,select,pty,signal,statistics,concurrent.futures
spec=importlib.util.spec_from_file_location('probe',pathlib.Path(__file__).with_name('review-1161.py'))
m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)
P=m.P

def command(h,method,yes=True):
    if method=='shell':return ['sh',m.SUB/'install.sh','--native','--version','0.1.812','--claude-code']+(['--yes'] if yes else [])
    return [m.SUB/'rust/target/debug/squeal','update','--version','0.1.812']+(['--yes'] if yes else [])

def fixture(name):
    h=m.Home(name)
    m.need(h.switch(version='0.2.0-beta.255'),'old beta prep')
    m.need(h.call([h.launch,'start']),'old beta start')
    clones=[]
    for i in range(3):
        q=h.h/('unseen'+str(i));q.mkdir()
        for file in ['a.test.mjs','squeal.config.json','package.json']:(q/file).write_bytes((h.repo/file).read_bytes())
        (q/'node_modules').mkdir()
        for args in [['git','init','-q'],['git','add','.'],['git','-c','user.name=Probe','-c','user.email=probe@example.org','commit','-qm','fixture']]:m.need(h.call(args,cwd=q),'new clone')
        clones.append(q);h.repos.append(q)
    return h,clones

def locked(fd):
    try:fcntl.flock(fd,fcntl.LOCK_SH|fcntl.LOCK_NB)
    except BlockingIOError:return True
    fcntl.flock(fd,fcntl.LOCK_UN);return False

def gate(h,clones,count,proc,events,interrupt=None):
    """The known clone's launch lock pauses pre-stop comparison, not product code."""
    known=os.open(h.repo/'.git/squeal/daemon-launch.lock',os.O_RDONLY)
    directory=os.open(h.h/'native',os.O_RDONLY)
    fcntl.flock(known,fcntl.LOCK_EX)
    ready=threading.Event()
    def work():
        try:
            ready.set()
            for round in range(count):
                end=time.monotonic()+70
                while not locked(directory):
                    if proc.poll() is not None or time.monotonic()>end:return
                    time.sleep(.005)
                if interrupt is not None and round==1:
                    events.append({'round':2,'signal':interrupt});os.killpg(proc.pid,interrupt);return
                r=h.call([h.launch,'start'],cwd=clones[round],timeout=15)
                events.append({'round':round+1,'start':r,'current':os.readlink(h.h/'native/current')})
                fcntl.flock(known,fcntl.LOCK_UN)
                if round==count-1:return
                while locked(directory):
                    if proc.poll() is not None or time.monotonic()>end:return
                    time.sleep(.005)
                fcntl.flock(known,fcntl.LOCK_EX)
        except Exception as e:events.append({'gate_error':str(e)})
        finally:
            fcntl.flock(known,fcntl.LOCK_UN);os.close(known);os.close(directory)
    thread=threading.Thread(target=work);thread.start();ready.wait();return thread

def confirmation(method):
    h,clones=fixture('confirm-'+method)
    master,slave=pty.openpty();proc=None
    try:
        before=os.readlink(h.h/'native/current')
        proc=subprocess.Popen(list(map(str,command(h,method,False))),stdin=slave,stdout=slave,stderr=slave,env=h.env,cwd=h.repo,start_new_session=True)
        os.close(slave);slave=-1
        events=[];thread=gate(h,clones,1,proc,events)
        data=b'';answers=0;end=time.monotonic()+60
        while time.monotonic()<end:
            if select.select([master],[],[],.1)[0]:
                try:block=os.read(master,65536)
                except OSError:break
                data+=block
                prompts=data.count(b'[y/N] ')
                while prompts>answers:
                    os.write(master,b'y\n' if answers==0 else b'n\n');answers+=1
            if proc.poll() is not None:break
        rc=proc.wait(timeout=5);thread.join(5)
        text=data.decode(errors='replace')
        m.emit('1189-confirm',method=method,rc=rc,answers=answers,events=events,text=text,current=os.readlink(h.h/'native/current'),hook=h.hook(0))
        assert answers==2 and rc==1 and os.readlink(h.h/'native/current')==before,(answers,rc,text)
        r=h.call(command(h,method,False));m.emit('1189-no-terminal',method=method,**r)
        assert r['rc']==1 and ('terminal' in r['err'] or 'declined' in r['err']),r
    finally:
        if proc and proc.poll() is None:os.killpg(proc.pid,signal.SIGKILL);proc.wait()
        os.close(master)
        if slave!=-1:os.close(slave)
        h.close()

def limits(method):
    h,clones=fixture('limits-'+method);proc=None
    try:
        before=os.readlink(h.h/'native/current');t=time.monotonic()
        proc=subprocess.Popen(list(map(str,command(h,method))),stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=h.env,cwd=h.repo,start_new_session=True)
        events=[];thread=gate(h,clones,3,proc,events)
        out,err=proc.communicate(timeout=65);thread.join(5)
        text=err.decode(errors='replace');elapsed=time.monotonic()-t
        m.emit('1189-limits',method=method,rc=proc.returncode,ms=round(elapsed*1000,3),out=out.decode(errors='replace'),err=text,events=events,current=os.readlink(h.h/'native/current'),hook=h.hook(0))
        assert proc.returncode==1 and text.count('retrying (')==2 and len(events)==3 and elapsed<=30 and os.readlink(h.h/'native/current')==before,(elapsed,text,events)
    finally:
        if proc and proc.poll() is None:os.killpg(proc.pid,signal.SIGKILL);proc.wait()
        h.close()

def interrupted(method,when,sig):
    h,clones=fixture('interrupt-'+method);proc=None
    try:
        before=os.readlink(h.h/'native/current')
        proc=subprocess.Popen(list(map(str,command(h,method))),stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=h.env,cwd=h.repo,start_new_session=True)
        events=[];thread=gate(h,clones,2 if when=='inside' else 1,proc,events,interrupt=sig if when=='inside' else None)
        if when=='between':
            lines=[];deadline=time.monotonic()+60
            while time.monotonic()<deadline:
                if select.select([proc.stderr],[],[],.2)[0]:
                    line=proc.stderr.readline();lines.append(line)
                    if b'retrying (' in line:os.killpg(proc.pid,sig);break
                if proc.poll() is not None:break
            out,err=proc.communicate(timeout=10);err=b''.join(lines)+err
        else:out,err=proc.communicate(timeout=65)
        thread.join(5)
        hook=h.hook(0)
        m.emit('1189-interrupt',method=method,when=when,signal=sig,rc=proc.returncode,events=events,out=out.decode(errors='replace'),err=err.decode(errors='replace'),current=os.readlink(h.h/'native/current'),hook=hook)
        assert proc.returncode!=0 and os.readlink(h.h/'native/current')==before and hook['rc']==0
        r=h.switch(method=method);m.emit('1189-interrupt-next',method=method,when=when,signal=sig,**r);m.need(r,'next installer after interruption')
    finally:
        if proc and proc.poll() is None:os.killpg(proc.pid,signal.SIGKILL);proc.wait()
        h.close()

def ordinary():
    homes={who:m.Home('ordinary-'+who) for who in ['head','base']}
    try:
        results={who:[] for who in homes}
        for i in range(5):
            for who,h in homes.items():
                r=h.switch(who=who);m.emit('1189-ordinary',who=who,trial=i,**r);m.need(r,'ordinary install');assert 'retrying (' not in r['err'];results[who].append(r['ms'])
        m.emit('1189-ordinary-timing',medians={who:statistics.median(v) for who,v in results.items()})
    finally:
        for h in homes.values():h.close()

try:
    for method in ['shell','cli']:
        confirmation(method);limits(method)
        for when in ['between','inside']:
            for sig in [signal.SIGINT,signal.SIGKILL]:interrupted(method,when,sig)
    ordinary()
except Exception as e:m.emit('probe-error',error=str(e));raise
