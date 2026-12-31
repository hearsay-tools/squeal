"""PROBE ONLY: the hanging cases with the engine's status, on A (sys.argv[1]=='a') or B."""
import sys,subprocess
f='rust/crates/squeal-engine/tests/assembly/known_files.rs'; s=open(f).read()
a="""            until(|| {
                pump(&mut e, now());
                fs::read(t.0.join("ran")).unwrap().len() >= 2
            });
"""
assert s.count(a)==1
s=s.replace(a,"""            let begun = Instant::now();
            let mut last = String::new();
            while begun.elapsed() < Duration::from_secs(40) && fs::read(t.0.join("ran")).unwrap().len() < 2 {
                if let Some(b) = pump(&mut e, now()) { println!("  batch {:?}", b.files.iter().map(|f| (f.decision, f.key.clone())).collect::<Vec<_>>()); }
                let c = e.control();
                let said = format!("ready {} withdrawals {} revision {} pending {} running {} hold {:?} problem {:?} loss {:?} files {:?}", c.ready, c.withdrawals, c.revision, c.pending, c.running, c.hold_until, c.problem, c.last_loss, e.status().files);
                if said != last { println!("  {} {said}", begun.elapsed().as_millis()); last = said; }
                std::thread::sleep(Duration::from_millis(4));
            }
            println!("  ran {}", fs::read(t.0.join("ran")).unwrap().len());
""")
a="""        ("data/a.txt", Outcome::Fail),
"""
assert s.count(a)==1; s=s.replace(a,"")
if sys.argv[1]=='a':
    s=s.replace("e.git_looks()","1u64").replace('            _ => assert!(looks > 1, "{said}"),','            _ => (),').replace('assert!(looks == 1 ||','assert!(looks == 0 ||')
    f2='rust/crates/squeal-engine/tests/assembly.rs'
open(f,'w').write(s)
