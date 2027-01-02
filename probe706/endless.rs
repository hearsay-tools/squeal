//! PROBE ONLY: an ignored file takes an import over, and the edit is of another import of the same file.
use super::*;

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn endless() {
    for (n, (edited, text)) in [("src/all.mjs", "export default 11;"), ("src/core.ts", "export const one=1;// edited")].into_iter().enumerate() {
        let (t, store) = (worktree(&format!("endless-{n}")), Arc::new(Store::default()));
        t.write(".gitignore", "node_modules\nsrc/*.js\n");
        t.write("src/core.ts", "export const one=1;");
        t.write("src/s0.mjs", "import './all.mjs';import v from './built';export default v;");
        t.write("src/built.ts", "import {one} from './core';export default one;");
        let (mut e, said) = start(&t, Some(&store));
        settled(&mut e);
        t.write("src/built.js", "export default 2;");
        std::thread::sleep(Duration::from_millis(200));
        t.write(edited, text);
        std::thread::sleep(Duration::from_millis(200));
        e.reconcile();
        let began = Instant::now();
        let (mut runs, mut last, mut keys) = (0, 0, vec![]);
        while began.elapsed() < Duration::from_secs(40) {
            // The clock of the engine goes on, as in the product.
            let now = u64::try_from(began.elapsed().as_millis()).unwrap();
            if let Some(batch) = pump(&mut e, now) {
                runs += 1;
                if runs < 8 {
                    println!("edit {edited}: {now} ms: run {runs}: {:?} {:?} {:?}", batch.end, batch.failure, batch.files);
                }
            }
            let key = e.status().files.into_iter().find(|f| f.file.path == "t0.test.mjs").unwrap().key;
            if keys.last() != Some(&key) {
                keys.push(key);
            }
            if began.elapsed().as_secs() / 5 > last {
                last = began.elapsed().as_secs() / 5;
                let s = e.status();
                let t0 = s.files.iter().find(|f| f.file.path == "t0.test.mjs").map(|f| (f.current, format!("{:?} {:?}", f.phase, f.known)));
                println!("edit {edited}: {} s: ready {} running {} problem {:?}, {runs} runs, {} keys of t0, t0 {t0:?}, current {}", last * 5, s.ready, s.running, s.problem, keys.len(), s.files.iter().filter(|f| f.current).count());
            }
            std::thread::sleep(Duration::from_millis(4));
        }
        println!("edit {edited}: rests {:?}, {:?}", e.quiet(), said.all());
        e.shutdown().unwrap();
    }
}
