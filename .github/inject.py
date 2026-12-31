from pathlib import Path
peer=Path('crates/squeal-engine/tests/assembly/remote/peer.cjs')
s=peer.read_text().replace('  // 032-386: which side',r'''  const frame = marker+JSON.stringify({ev:"fileEnded",run:id,testFile:files[0]})+"\n";
  if(config.endless){
    pending.set(id,{stopped:false,finish});log('streaming');const block=frame.repeat(128);
    function push(){if(!pending.has(id)||fs.existsSync('drain'))return;
      if(process.stdout.write(block))setImmediate(push);else process.stdout.once('drain',push)}
    push();return;
  }
  process.stdout.write(frame.repeat(Math.max(0,config.burst??0)));
  // 032-386: which side''')
assert 'config.endless' in s
peer.write_text(s)
p=Path('crates/squeal-engine/src/assembly/run/poll.rs');s=p.read_text();text='''_ => { if f.owned.is_some() && self.reg.env.home().join("seam").exists(){
                std::fs::remove_file(self.reg.env.home().join("seam")).unwrap();
                std::fs::remove_file(self.reg.env.home().join("hold-run-a.test.mjs")).unwrap();
                std::thread::sleep(std::time::Duration::from_millis(300));
             } f.advance'''
s=s.replace('_ => f\n                        .advance',text).replace('f.draining = true;', 'eprintln!("SECOND_DRAIN full"); f.draining = true;').replace('Ok(done)\n                        }),','Ok(done)\n                        })},')
assert 'join("seam")' in s and '})},' in s
p.write_text(s)
