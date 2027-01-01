
/// Probe: two files are written while the folder is away.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn probe_two_lost() {
    let t = &Scratch::new("pending-two");
    let root = t.0.join("repo");
    t.write("note.txt", "0");
    fs::create_dir(root.join("sub")).unwrap();
    t.write("sub/in.txt", "0");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    result(&mut e, 0);
    let mut now = 0;
    until(|| {
        pump(&mut e, now);
        e.control().ready && !e.control().running && e.pending().is_none()
    });
    let away = t.0.join("away");
    fs::rename(&root, &away).unwrap();
    fs::write(away.join("note.txt"), "7").unwrap();
    fs::write(away.join("sub/in.txt"), "7").unwrap();
    fs::rename(&away, &root).unwrap();
    let began = std::time::Instant::now();
    let mut told = vec![];
    while began.elapsed().as_secs() < 4 {
        now += 25;
        e.step(now, 1000).unwrap();
        if let Some((token, write)) = e.pending() {
            let count = match &write {
                Write::Revision(r) => r.updates().len(),
                _ => 0,
            };
            if count > 0 {
                let names = e.pending_writes().map(|p| p.join("+"));
                told.push(format!("{}ms:{count}:{names:?}", began.elapsed().as_millis()));
            }
            e.ack(token).unwrap();
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    println!("TWO {}", told.join(" | "));
    e.shutdown().unwrap();
}
