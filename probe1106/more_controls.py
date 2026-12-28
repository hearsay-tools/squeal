import os,subprocess as sp
from pathlib import Path
os.environ['SQUEAL_NODE']=sp.check_output(['which','node'],text=True).strip()
root=Path('rust/crates/squeal-engine/src');writer=root/'assembly/writer.rs';test=Path('rust/crates/squeal-engine/tests/assembly/remote/routing/listings.rs')
source=writer.read_text();original=test.read_text()
test.write_text(original+r'''
#[test]
#[ignore = "review1106 native watch loss control"]
fn review1106_lost_watch_refuses_grown_reader() {
    let t = Scratch::new("review1106-loss");
    let mut e = held_reader(&t, array![]);
    let root=t.0.join("repo");let moved=t.0.join("away");
    fs::rename(&root,&moved).unwrap();fs::rename(&moved,&root).unwrap();
    for _ in 0..100 { pump(&mut e,0);std::thread::sleep(Duration::from_millis(3)); }
    println!("WATCH1106 loss={:?}",e.status().last_loss);
    lanes::release(&t,"b.test.mjs");
    let mut b=result(&mut e,0);
    while b.files[0].file.path!="b.test.mjs" {b=result(&mut e,0);}
    println!("WATCH1106 result={b:?}");
    assert_ne!(b.files[0].decision,Decision::Accepted);
    e.shutdown().unwrap();
}
''')
def run(name,t):
 print('MUTATION',name,'test',t,flush=True)
 r=sp.run(['cargo','test','--locked','-j','4','-p','squeal-engine','--test','assembly',t,'--','--ignored','--nocapture','--test-threads=1'],cwd='rust',timeout=150)
 print('MUTATION_RESULT',name,'exit',r.returncode,'RED' if r.returncode else 'GREEN',flush=True)
try:
 run('watch-head-control','review1106_lost_watch_refuses_grown_reader')
 begin=source.index('        if let Some(loss) = &batch.lost {');end=source.index('        self.listing.set_moving',begin)
 writer.write_text(source[:begin]+source[end:]);run('ignore-native-watch-loss','review1106_lost_watch_refuses_grown_reader');writer.write_text(source)
 begin=source.index('            for launch in self\n                .flights');end=source.index('            {\n                launch.moved',begin)
 writer.write_text(source[:begin]+'            for launch in self.outcomes.launches()\n'+source[end:]);run('no-in-flight-launch-movement-hook','a_grown_listing_must_stand_through_every_pass')
finally:writer.write_text(source);test.write_text(original)
