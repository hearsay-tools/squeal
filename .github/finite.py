from pathlib import Path
peer=Path('crates/squeal-engine/tests/assembly/remote/peer.cjs')
s=peer.read_text().replace('  // 032-386: which side',r'''  const frame = marker+JSON.stringify({ev:"fileEnded",run:id,testFile:files[0]})+"\n";
  if(config.endless){
    pending.set(id,{stopped:false,finish});
    process.stdout.write(frame.repeat(config.burst),()=>log('all sent'));return;
  }
  // 032-386: which side''')
assert 'config.endless' in s
peer.write_text(s)
