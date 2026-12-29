#[cfg(target_os = "linux")]
#[test]
#[ignore]
fn review_random_clock_jumps() {
    use crate::listing::views::{REUSED, look};
    use std::io::{BufRead, BufReader, Write};
    use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}};
    use std::time::{SystemTime, UNIX_EPOCH};
    struct Clock { child: std::process::Child, out: BufReader<std::process::ChildStdout>, offset: i64, back: u64, forth: u64 }
    impl Clock {
        fn jump(&mut self, r: u64) {
            // log-uniform 1 ms .. 2 h, plus random ns; both directions; never aimed at a stamp
            let ms = (7_200_000f64).powf((r >> 20) as f64 / (1u64 << 44) as f64);
            let mut ns = (ms * 1e6) as i64;
            if r & 1 == 0 { ns = -ns; }
            if (self.offset + ns).abs() > 3 * 3_600_000_000_000 { ns = -ns; }
            self.offset += ns;
            if ns < 0 { self.back += 1 } else { self.forth += 1 }
            writeln!(self.child.stdin.as_mut().unwrap(), "{ns}").unwrap();
            let mut l = String::new(); self.out.read_line(&mut l).unwrap(); assert_eq!(l.trim(), "ok");
        }
    }
    impl Drop for Clock { fn drop(&mut self) { let _ = writeln!(self.child.stdin.as_mut().unwrap(), "end"); let _ = self.child.wait(); } }
    fn next(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; s.wrapping_mul(0x2545_F491_4F6C_DD1D) }
    fn change(root: &Path, r: u64) {
        let dir = root.join(format!("d{}", (r >> 8) % 16));
        let n = dir.join(format!("n{}{}", (r >> 16) % 6, if (r >> 24) % 2 == 0 { ".ignored" } else { "" }));
        match (r >> 32) % 4 {
            0 | 1 => if n.exists() { fs::remove_file(&n).unwrap() } else { fs::write(&n, "a").unwrap() },
            2 => if n.exists() { fs::rename(&n, dir.join(format!("r{}", (r >> 40) % 4))).unwrap() } else { fs::write(&n, "b").unwrap() },
            _ => { let q = dir.join("transient"); fs::write(&q, "t").unwrap(); fs::remove_file(q).unwrap(); }
        }
    }
    let mut t = Tree::new("review-jumps", "*.ignored\n", &["src/input"]);
    let root = t.root();
    for i in 0..16 { put(&root, &format!("d{i}/input")); t.listing.name(&mut t.ledger, &format!("d{i}/")).unwrap(); }
    let mut child = Command::new("sudo").args(["python3", concat!(env!("CARGO_MANIFEST_DIR"), "/../../../review-probes/setclock.py")])
        .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
    let out = BufReader::new(child.stdout.take().unwrap());
    let clock = Arc::new(Mutex::new(Clock { child, out, offset: 0, back: 0, forth: 0 }));
    let (mut looks, mut refused, mut busy, mut compared, mut reused, mut late, mut during) = (0u64, 0u64, 0u64, 0u64, 0usize, 0u64, 0u64);
    // One look; true if it was accepted.
    let mut pass = |t: &mut Tree| -> bool {
        let at = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64;
        let batch = Batch { paths: vec![], reconcile: true, lost: None };
        let kept = REUSED.get();
        let r = t.listing.stage(&mut t.ledger, &mut t.watch, &batch, 1, at);
        match r {
            Ok(p) => { t.listing.accept(&mut t.ledger, p).unwrap(); reused += REUSED.get() - kept; true }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => false,
            Err(e) => panic!("look: {e}"),
        }
    };
    let mut s = 0x9e37_79b9_7f4a_7c15u64;
    let steps = 2500;
    for step in 0..steps {
        let r = next(&mut s);
        if r % 3 != 0 { change(&root, next(&mut s)); }
        if (r >> 4) % 2 == 0 { clock.lock().unwrap().jump(next(&mut s)); }
        if (r >> 6) % 3 == 0 { change(&root, next(&mut s)); }
        if (r >> 8) % 4 == 0 {
            // changes and jumps while the look runs
            let stop = Arc::new(AtomicBool::new(false));
            let (st, ro, cl, mut s2) = (stop.clone(), root.clone(), clock.clone(), next(&mut s));
            let h = std::thread::spawn(move || {
                let mut n = 0u64;
                while !st.load(Ordering::Relaxed) && n < 6 {
                    std::thread::sleep(Duration::from_micros(next(&mut s2) % 4000));
                    if n % 2 == 0 { change(&ro, next(&mut s2)); } else { cl.lock().unwrap().jump(next(&mut s2)); }
                    n += 1;
                }
                n
            });
            busy += 1;
            if !pass(&mut t) { refused += 1; }
            stop.store(true, Ordering::Relaxed);
            during += h.join().unwrap();
        }
        // Quiet now: this look must equal the disk.
        let mut ok = false;
        for _ in 0..5 { if pass(&mut t) { ok = true; break; } }
        if !ok { late += 1; continue; }
        looks += 1;
        let disk = Root::open(&root).unwrap();
        for (dir, got) in &t.listing.views {
            let name = crate::listing::views::bare(&t.ledger, *dir).unwrap();
            let (full, _) = look(&disk, name).unwrap();
            compared += 1;
            assert!(got.as_ref().is_some_and(|g| *g == full), "JUMPS stale digest at step {step} {name}");
        }
    }
    let c = clock.lock().unwrap();
    eprintln!("JUMPS FINAL steps={steps} looks={looks} compared={compared} reused_folders={reused} busy_looks={busy} busy_refused={refused} actions_during={during} never_settled={late} jumps_back={} jumps_forward={}", c.back, c.forth);
    drop(c);
    assert!(reused > 1000 && late == 0);
}
