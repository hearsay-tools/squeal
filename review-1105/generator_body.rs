use super::*;

fn next(r: &mut u64) -> usize {
    *r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    (*r >> 32) as usize
}

fn advance(e: &mut WorktreeEngine, log: &mut Log, whole: bool, allow: bool) {
    let mut saw = false;
    until(|| {
        if allow || whole || e.partial_inventory() {
            saw = true;
            log.step(e);
        } else {
            e.step_with(0, 1000, |_| None, |_| {}).unwrap();
            if let Some((token, w)) = e.pending() {
                if matches!(w, Write::Inventory(_)) { saw = true; }
                e.ack(token).unwrap();
            }
        }
        if allow { saw = true; }
        (whole && e.control().ready && !e.partial_inventory())
            || (!whole && saw && (e.partial_inventory() || e.control().ready))
    });
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn drawn_sequences_review_1105() {
    for warm in [false, true] {
        let t = Scratch::new(if warm { "gen-warm" } else { "gen-lookup" });
        fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
        let mode = if warm { "lookup-then-run-missing" } else { "lookup-only" };
        t.write("squeal.config.json", &format!(r#"{{"nodeTest":[{{"name":"app","include":["**/*.test.mjs"]}}],"baseline":{{"onStart":"{mode}"}},"coverage":{{"enabled":false}},"runner":{{"tierSize":2}}}}"#));
        t.write("package.json", r#"{"name":"x"}"#);
        t.write("wide.mjs", "export default 0;");
        let mut values = [0usize; 14];
        let body = |n: usize, v: usize| format!("import test from 'node:test';import './t{n:02}.mjs';import './wide.mjs';test('x',()=>{{{} }});", if v == 2 { "throw Error('drawn fail');" } else { "" });
        for n in 0..14 {
            t.write(&format!("t{n:02}.mjs"), "export default 0;");
            t.write(&test(n), &body(n,0));
        }
        let mut reg=t.reg(); reg.whole_listing=3;
        let mut e=WorktreeEngine::start(reg, Seed::default(),0).unwrap();
        let mut log=Log::default();log.rest(&mut e);
        println!("PILOT mode={mode} initial={:?}", e.status().files.iter().map(|f|(&f.file.path, f.current, f.phase)).collect::<Vec<_>>());
        let mut r=1105u64;
        for seq in 0..160 {
            let len=3+next(&mut r)%6;
            for i in 0..len {
                let a=next(&mut r)%9; let n=next(&mut r)%14;
                println!("INPUT mode={mode} seq={seq} step={i} action={a} file={n}");
                match a {
                    0|1 => {
                        values[n]=if a==0 {1+(next(&mut r)%2)} else {0};
                        t.write(&format!("t{n:02}.mjs"), &format!("export default {};",values[n]));
                        t.write(&test(n), &body(n,values[n]));
                        e.reconcile();
                    },
                    2 => { t.write("unrelated.txt", &format!("new {seq}-{i}")); e.reconcile(); },
                    3 => { t.write("wide.mjs", &format!("export default {};",next(&mut r)%3)); e.reconcile(); },
                    4 => advance(&mut e,&mut log,false,false),
                    5 => advance(&mut e,&mut log,true,false),
                    6 => { log.step(&mut e); },
                    7 => { log.step(&mut e); println!("CUT mode={mode} seq={seq} active={}",e.active_tiers().count()); e.cancel().unwrap(); },
                    _ => { t.write("other.txt", &format!("new {seq}-{i}")); edit(&t,&mut e,&format!("t{n:02}.mjs")); advance(&mut e,&mut log,false,false); },
                }
            }
            log.rest(&mut e);
            let mut rows=e.status().files; rows.sort_by(|a,b|a.file.path.cmp(&b.file.path));
            for f in rows {
                let verdict=f.known.as_ref().and_then(|k|k.states.first()).map(|s|format!("{:?}",s.outcome)).unwrap_or_else(||"none".into());
                let n=f.file.path[1..3].parse::<usize>().unwrap();
                let want=if values[n]==2 { "Fail" } else { "Pass" };
                if f.current { assert_eq!(verdict,want,"mode={mode} seq={seq} path={}",f.file.path); }
                let count=log.runs.iter().flatten().filter(|p|**p==f.file.path).count();
                println!("COMPARE mode={mode} seq={seq} path={} key={} current={} queued={} phase={:?} runs={count} verdict={verdict} want={want}",f.file.path,f.key,f.current,f.phase==Some(Phase::Queued),f.phase);
            }
        }
        e.shutdown().unwrap();
    }
}
