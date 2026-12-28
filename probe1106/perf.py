from pathlib import Path
p=Path('rust/crates/squeal-engine/src/listing/scratch/tests.rs')
p.write_text(p.read_text()+r'''
#[test]
fn review1106_launch_cost() {
    let files: Vec<_> = (0..2000).map(|i|format!("d{:03}/t{i}.test.mjs",i/4)).collect();
    let refs: Vec<_> = files.iter().map(String::as_str).collect();
    let mut t=Tree::new("review1106-perf", "", &refs);
    git(&t.root(), &["add", "."]);
    git(&t.root(), &["commit", "-qm", "fixture"]);
    for i in 0..500 { t.listing.name(&mut t.ledger,&format!("d{i:03}/")).unwrap(); }
    t.pass(1).unwrap();
    let mut times=vec![];
    for _ in 0..65 {
        let at=std::time::Instant::now();
        let launch=t.listing.launch_there(&t.ledger,t.ledger.epoch()).unwrap();
        let took=at.elapsed().as_secs_f64()*1000.;
        let held=(0..500).filter(|i|{let n=format!("d{i:03}");let id=t.ledger.paths().lookup(n.as_bytes()).unwrap();let h=t.listing.hash(&t.ledger,&format!("{n}/")).unwrap();launch.held(id,h)}).count();
        assert_eq!(held,500);times.push(took);
    }
    let raw=times.clone();times.sort_by(f64::total_cmp);
    println!("PERF1106 tests=2000 folders=500 samples=65 medianMs={} p95Ms={} maxMs={} rawMs={raw:?}",times[32],times[61],times[64]);
}
''')
