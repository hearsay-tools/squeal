"""How a reader's piece size decides whether one read of /proc/locks can skip a held lock."""
import fcntl,json,os,subprocess,sys,tempfile,time
T=tempfile.mkdtemp()
open(T+'/r.rs','w').write('''
use std::io::Read;
fn main(){let a:Vec<String>=std::env::args().collect();let held:Vec<String>=a[2].split(',').map(|i|format!(":{i} ")).collect();
for mode in ["fs_read","one_buffer"]{let mut bad=0;let n=20000;let mut size=0;
for _ in 0..n{let b=if mode=="fs_read"{std::fs::read("/proc/locks").unwrap()}else{
let mut f=std::fs::File::open("/proc/locks").unwrap();let mut b=vec![0u8;1<<20];let mut at=0;loop{let k=f.read(&mut b[at..]).unwrap();if k==0{break}at+=k}b.truncate(at);b};
size=size.max(b.len());let t=String::from_utf8_lossy(&b).into_owned();if held.iter().any(|h|!t.contains(h.as_str())){bad+=1}}
println!("RESULT locks={} rust {mode}: {bad} of {n} reads skip a held lock, table up to {size} bytes",a[1]);}}
''')
subprocess.check_call(['rustc','-O','-o',T+'/r',T+'/r.rs'])
open(T+'/r.mjs','w').write('''import fs from "node:fs";
const [,,label,ids]=process.argv;const held=ids.split(",").map(i=>`:${i} `);let bad=0;const n=20000;
for(let k=0;k<n;k++){const t=fs.readFileSync("/proc/locks","utf8");if(held.some(h=>!t.includes(h)))bad++}
console.log(`RESULT locks=${label} node readFileSync: ${bad} of ${n} reads skip a held lock`);''')
churn="""
import sqlite3,sys,time
db=sqlite3.connect(sys.argv[1],timeout=5); db.execute('create table t(k integer primary key,v)'); k=0
while True: db.execute('insert or replace into t values(1,?)',(k,)); db.commit(); k+=1; time.sleep(.0005)
"""
busy=[subprocess.Popen([sys.executable,'-c',churn,f'{T}/{i}.db']) for i in range(4)]
try:
 held=[]
 for total in (1,32,200):
  while len(held)<total:
   f=open(f'{T}/h{len(held)}','w'); fcntl.lockf(f,fcntl.LOCK_EX); held.append(f)
  ids=','.join(str(os.fstat(f.fileno()).st_ino) for f in held)
  subprocess.check_call([T+'/r',str(total),ids]); subprocess.check_call(['node',T+'/r.mjs',str(total),ids])
 assert all(b.poll() is None for b in busy)
finally:
 for b in busy: b.kill()
