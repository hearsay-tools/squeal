import sys, subprocess, json, os
from pathlib import Path
mod=Path('crates/squeal-daemon/src/panics.rs')
original=mod.read_text()
if sys.argv[1]=='mask':
    # Use the actual hook (including the cap). Only the disk sink is replaced.
    Path('mask.rs').write_text(r'''
mod scratch {
    #[derive(Clone)] pub struct Scratch;
    impl Scratch {
        pub fn is_live(&self)->bool {true}
        pub fn log_panicked(&self,text:&str) {println!("{text}")}
    }
}
#[path="crates/squeal-daemon/src/panics.rs"] mod panics;
fn main(){
    let _watch=panics::watch(&scratch::Scratch);
    panic!("{}",std::env::args().nth(1).unwrap());
}
''')
    subprocess.run(['rustc','--edition=2024','mask.rs'],check=True)
    token='Canary1093'
    data=[]
    for path in ['/srv/Canary1093/x', '/srv/first Canary1093/x','/srv/first,Canary1093/x',r'C:\Users\Canary1093\x',r'\\share\Canary1093\x', 'C:/Dir/Canary1093/x','/srv/élève/Canary1093/🦀']:
        for form in ['read {}', 'read "{}"',"read '{}'", 'read `{}`', 'Err({})', 'read={}', 'read={} and /opt/test']:
            data.append(form.format(path))
        data.append(json.dumps(dict(path=path),ensure_ascii=False))
    data.extend([r'{"file":"\/srv\/Canary1093\/x"}',r'{"file":"/srv/first\"Canary1093/x"}', 'path: /srv/first\nCanary1093/x', 'account=Canary1093', 'value: Err("Canary1093")', 'byte index 1 is not a char boundary; it is inside `é` (bytes 0..2) of `éCanary1093`'])
    def run(x):
        p=subprocess.run(['./mask',x],capture_output=True,encoding='utf-8'); assert p.returncode==101 and p.stdout.count('\n')==1, p
        return p.stdout.rstrip('\n').split(': ',1)[1]
    leaks=0
    for i,x in enumerate(data):
        out=run(x); leak=token in out; leaks+=leak
        print('B',i,'retained' if leak else 'hidden',repr(x),'=>',repr(out))
        normalized=x.replace('\n',' ').replace('\r',' ')
        cut=next((i for i,c in enumerate(normalized) if c in '/\\'),None)
        want=normalized[:cut]+'<path>' if cut is not None else normalized
        assert out==want,(x,out,want)
        assert leak==(i>=59),(x,out)
    print('B repaired',len(data),'retained',leaks,'of which paths 0')
