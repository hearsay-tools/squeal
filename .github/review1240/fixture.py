from pathlib import Path
import sys
crate=Path('rust/crates/squeal-engine')
t=crate/'tests/assembly/remote'
peer=t/'peer.cjs'
js=peer.read_text().replace('  before(m, log, a);', '''  if(config.review && (m==='testFiles'||m==='affected'||m==='closure')) {
    config.files=fs.readdirSync('repo').filter(p=>p.endsWith('.test.mjs')).sort();
    config.graph={};
    for(const f of config.files){
      const dep=fs.readFileSync('repo/'+f,'utf8').split("'")[1].slice(2);
      (config.graph[dep]??=[]).push(f);
    }
  }
  before(m, log, a);''')
peer.write_text(js)
with (t/'routing/regrow.rs').open('a') as h:h.write(Path('.github/review1240/seed.rs').read_text())
if sys.argv[1]=='head':
 p=crate/'src/assembly/remote/discover.rs';s=p.read_text();i=s.rindex('}');p.write_text(s[:i]+Path('.github/review1240/memory.rs').read_text()+s[i:])
a=crate/'tests/assembly.rs'
a.write_text(a.read_text().replace('PathBuf::from(env!("CARGO_TARGET_TMPDIR"))','std::env::temp_dir()'))
with (t/'routing/after_run.rs').open('a') as f: f.write('''
#[test]
#[ignore]
fn review_two() {
    for first in 0..2 {
        let (t,mut w)=remote("pair",JS);
        let gates=JS.map(|p| t.0.join(format!("hold-{p}")));
        for g in &gates {fs::write(g,"").unwrap();}
        let before=calls(&t).len();
        for p in JS {t.write(p,"2");}
        w.e.reconcile();
        w.until("two open walks",|_|calls(&t)[before..].iter().filter(|(_,l)|l=="there closure").count()>=2);
        fs::remove_file(&gates[first]).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        let old=w.e.status().revision;
        fs::write(t.0.join("fails"),JS[first]).unwrap();
        t.write(JS[first],"3");w.e.reconcile();
        w.until("overtaken",|w|w.e.status().revision>old);
        assert!(!w.e.control().ready);
        fs::remove_file(&gates[1-first]).unwrap();
        w.settled();
        println!("PAIR first={} a={:?} v={:?}",JS[first],w.said(JS[0]),w.said(JS[1]));
        assert_eq!(w.said(JS[first]),[PASS,FAIL]);assert_eq!(w.said(JS[1-first]),[PASS,PASS]);
        w.e.shutdown().unwrap();
    }
}
''')
