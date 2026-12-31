import sys,pathlib as pl
with open('crates/squeal-engine/tests/assembly/remote/routing.rs','a') as f:f.write((D/'burst.rs').read_text())
peer=pl.Path('crates/squeal-engine/tests/assembly/remote/peer.cjs');peer.write_text(peer.read_text().replace('if (m === "run") return run(a, reply, log, id);',r'''if (m === 'run') {
 if (config.depart && !fs.existsSync('departed')) { fs.writeFileSync('departed','1');return setTimeout(()=>{require('node:child_process').spawn('sleep',['2'],{stdio:'inherit'}).unref();process.exit(7)},config.depart); }
 if (config.burst) process.stdout.write((marker+JSON.stringify({ev:'note',text:'msg'})+'\n').repeat(config.burst));
 return run(a, r=>{log('finished '+Date.now()); reply(r)},log,id);
 }'''))
