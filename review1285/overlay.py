import sys,pathlib as pl
base=sys.argv[1]=='base';D=pl.Path(__file__).parent
def put(p,needle,s):
 p=pl.Path('crates/squeal-'+p+'.rs');data=p.read_text();assert not needle or data.count(needle)==1;p.write_text(data.replace(needle,s) if needle else data+'\n'+s)
put('engine/src/listing/inspect','',(D/'dirs.rs').read_text())
if base:put('engine/src/listing/inspect','verify(before, fs::fstat(fd))','verify(before, fs::fstat(fd)).map(|()|{#[cfg(test)] review1285::after(path);})')
else:put('engine/src/listing/again','again.folder(path, before)?;','again.folder(path, before)?; #[cfg(test)] super::inspect::review1285::after(path);')
put('remote/src/ssh/mod','','#[cfg(test)] pub(crate) fn test_child(c:&mut Command)->SshChild {SshChild::spawn(c).unwrap()}')
put('remote/src/connect/pump','if progress {\n                continue;\n            }','if progress {continue;} #[cfg(test)] super::channel::review1285::gate();')
pipe=(D/'pipe.rs').read_text().replace('WAKE_ARG','' if base else 'wake,').replace('FILL_WAKE','' if base else 'for _ in 0..4000 {c.state.knock();}').replace('INIT_STATE','let state=State{runner:HostRunner::Vitest,on_loss:Mutex::default(),lost:OnceLock::new(),values:Mutex::default(),exit:Arc::default(),abandoned:AtomicBool::default()};' if base else 'let (state,wake)=State::new(HostRunner::Vitest,Arc::default()).unwrap();')
put('remote/src/connect/channel','',pipe)
put('remote/src/connect/channel','pub fn gate(){let g=', '''thread_local!(static COUNT:std::cell::Cell<u64>=const {std::cell::Cell::new(0)}); pub fn gate(){ COUNT.set(COUNT.get()+1); let g=''')
put('remote/src/connect/channel','let _=end.send(());','eprintln!("REVIEW idle={}", COUNT.get()); let _=end.send(());')
put('engine/tests/assembly/remote/routing','',(D/'burst.rs').read_text())
peer=pl.Path('crates/squeal-engine/tests/assembly/remote/peer.cjs');peer.write_text(peer.read_text().replace('if (m === "run") return run(a, reply, log, id);',r'''if (m === 'run') {
 if (config.depart && !fs.existsSync('departed')) { fs.writeFileSync('departed','1');return setTimeout(()=>{require('node:child_process').spawn('sleep',['2'],{stdio:'inherit'}).unref();process.exit(7)},config.depart); }
 if (config.burst) process.stdout.write((marker+JSON.stringify({ev:'note',text:'msg'})+'\n').repeat(config.burst));
 return run(a, r=>{log('finished '+Date.now()); reply(r)},log,id);
 }'''))
