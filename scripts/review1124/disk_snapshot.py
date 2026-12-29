"""400 KiB diagnostic: equal input, quiescent complete SQLite set, stable x3."""
from compare import *
import gc,socket,struct
HEAD=COMMANDS['head'][:]

def stat_process(pid):
    try:
        fields=(Path('/proc')/str(pid)/'stat').read_text().rsplit(')',1)[1].split()
        return int(fields[1]),fields[19]
    except (OSError,ValueError,IndexError):return None

def holders(f):
    result=[]
    prefix=str(f.store)+'/'
    for proc in Path('/proc').iterdir():
        if not proc.name.isdigit():continue
        try:
            for fd in (proc/'fd').iterdir():
                try:
                    if os.readlink(fd).startswith(prefix):
                        result.append(int(proc.name));break
                except OSError:pass
        except OSError:pass
    return result

def owner(f):
    runtime=Path(f.env['XDG_RUNTIME_DIR'])
    for path in list((runtime/'squeal').glob('*.sock'))+list(runtime.glob('*.sock')):
        try:
            with socket.socket(socket.AF_UNIX) as s:
                s.settimeout(.3);s.connect(str(path))
                pid,_,_=struct.unpack('3i',s.getsockopt(socket.SOL_SOCKET,socket.SO_PEERCRED,12))
                if pid in holders(f):return pid,stat_process(pid)
                # Stable's front desk delegates SQLite to a store process.
                s.sendall(b'{"type":"ping"}\n');answer=s.recv(65536)
                value=json.loads(answer)
                if value.get('root')==str(f.root) and value.get('pid')==pid:return pid,stat_process(pid)
        except (OSError,ValueError):pass
    return None

def end_owner(f,owned):
    gc.collect()
    root=owned[0] if owned else None
    table={int(p.name):stat_process(int(p.name)) for p in Path('/proc').iterdir() if p.name.isdigit()}
    chosen=set(holders(f))-{os.getpid()}
    if root and table.get(root)==owned[1]:chosen.add(root)
    for _ in range(8):
        children={p for p,st in table.items() if st and st[0] in chosen}
        if children<=chosen:break
        chosen|=children
    for pid in chosen:
        if stat_process(pid)==table.get(pid):
            try:os.kill(pid,signal.SIGKILL)
            except ProcessLookupError:pass
    end=time.monotonic()+3
    while time.monotonic()<end:
        gc.collect()
        if not holders(f):break
        time.sleep(.05)
    return holders(f)

def header(f):
    path=f.store/'store.sqlite';data=path.read_bytes()[:100];size=path.stat().st_size
    page=int.from_bytes(data[16:18],'big') if len(data)>=18 else None
    if page==1:page=65536
    count=int.from_bytes(data[28:32],'big') if len(data)>=32 else None
    return {'size':size,'first100_hex':data.hex(),'magic':data[:16].decode('ascii',errors='replace'),
            'page_size':page,'header_page_count':count,'page_count_times_page_size':page*count if page is not None and count is not None else None,
            'files':{p.name:p.stat().st_size for p in f.store.iterdir() if p.is_file() and p.name in ['store.sqlite','store.sqlite-wal','store.sqlite-shm']}}

