use super::*;
use squeal_engine::outcomes::End;
fn pump_two(e: &mut WorktreeEngine, now: u64) -> Option<ResultBatch> {
    e.step_with(now, 1_000 + now as i64, |ask| Some(squeal_scheduler::Grant::local(ask.want.min(2))), |_| {}).unwrap();
    let (token, write) = e.pending()?;
    let batch = match write { Write::Results(r) => Some(r.clone()), _ => None };
    e.ack(token).unwrap();
    batch
}

#[test]
#[ignore = "review probe; real Vitest"]
fn review_a_self_writing_import() {
    let kind = std::env::var("PROBE_KIND").unwrap();
    let editing = std::env::var("PROBE_EDIT").unwrap() == "yes";
    let rounds: usize = std::env::var("PROBE_ROUNDS").unwrap_or("5".into()).parse().unwrap();
    let shape = std::env::var("PROBE_SHAPE").unwrap_or("normal".into());
    let filtered = std::env::var("PROBE_FILTERED").is_ok_and(|s| s == "yes");
    for round in 0..rounds {
        println!("A_BEGIN kind={kind} editing={editing} round={round} shape={shape}");
        let t = Scratch::new(&format!("review-a-{kind}-{editing}-{round}"));
        discovery::install(&t);
        fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
        let tier = if shape == "one-1" { 1 } else { 60 };
        t.write("squeal.config.json", &format!(r#"{{"baseline":{{"onStart":"lookup-only"}},"coverage":{{"enabled":false}},"runner":{{"tierSize":{tier},"backlogTierSize":{tier}}}}}"#));
        t.write("vitest.config.mjs", "class Order { async shard(f){return f;} async sort(f){return f.sort((a,b)=>a.moduleId.localeCompare(b.moduleId));} } export default {test:{cache:false,include:['*.test.mjs'],maxWorkers:2,fileParallelism:true,sequence:{sequencer:Order}}};");
        t.write("shared.mjs", if filtered { "export default 1;\r\n" } else { "export default 1;\n" });
        if filtered {
            crate::scratch::git(&t, &["config", "core.autocrlf", "true"]);
            crate::scratch::git(&t, &["config", "filter.review.clean", "/usr/bin/sed s/1/9/g"]);
            crate::scratch::git(&t, &["config", "filter.review.smudge", "/usr/bin/sed s/9/1/g"]);
            t.write(".gitattributes", "shared.mjs text eol=crlf filter=review\n");
            crate::scratch::git(&t, &["add", "shared.mjs", ".gitattributes"]);
            crate::scratch::git(&t, &["-c", "user.name=test", "-c", "user.email=test@example.com", "commit", "-qm", "filtered"]);
            let index = Command::new("/usr/bin/git").args(["show", "HEAD:shared.mjs"]).current_dir(t.0.join("repo")).output().unwrap();
            assert_eq!(index.stdout, b"export default 9;\n");
            assert_eq!(fs::read(t.0.join("repo/shared.mjs")).unwrap(), b"export default 1;\r\n");
            println!("FILTER_RAW crlf=true clean_filter_changes_index=true");
        }
        t.write("edit.mjs", "export default 1;\n");
        for n in 0..60 {
            let writer = match shape.as_str() { "one-1" | "one-60" => n == 0, "twenty" => n < 40 && n % 2 == 1, "newtwenty" => n < 20, _ => n < 8 };
            let delay = if writer && matches!(shape.as_str(), "one-1" | "one-60" | "twenty") { 20_000 } else if shape == "twenty" { 20 } else { 350 };
            let action = if writer { match kind.as_str() {
                "touch" => "const d=new Date();utimesSync('shared.mjs',d,d);",
                "same" if filtered => "writeFileSync('shared.mjs','export default 1;\\r\\n');",
                "same" => "writeFileSync('shared.mjs','export default 1;\\n');",
                "restore50" => "writeFileSync('shared.mjs','export default 2;');await new Promise(r=>setTimeout(r,50));writeFileSync('shared.mjs','export default 1;\\n');",
                "restore500" => "writeFileSync('shared.mjs','export default 2;');await new Promise(r=>setTimeout(r,500));writeFileSync('shared.mjs','export default 1;\\n');",
                "new20" => "writeFileSync('shared.mjs','export default 1; // '+Date.now()+' '+process.pid+' '+Math.random()+'\\n');",
                "restore" => "writeFileSync('shared.mjs','export default 2;');writeFileSync('shared.mjs','export default 1;\\n');",
                _ => panic!("kind"),
            }} else { "" };
            let load = if writer { "const n=1;" } else if n == 59 || (shape == "twenty" && n < 40 && n % 2 == 0) { "import n from './edit.mjs';" } else { "import n from './shared.mjs';" };
            let before = if writer && shape == "twenty" { "await new Promise(r=>setTimeout(r,150));" } else { "" };
            t.write(&format!("t{n:02}.test.mjs"), &format!("import {{it,expect}} from 'vitest';{load}import {{readFileSync,writeFileSync,utimesSync}} from 'node:fs';it('t{n:02}',{{timeout:60000}},async()=>{{{before}{action}await new Promise(r=>setTimeout(r,{delay}));expect(n).toBe(1);}});"));
        }
        let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        let start = Instant::now();
        let now = || start.elapsed().as_millis() as u64;
        until_in(60, || { pump_two(&mut e, now()); assert!(e.control().problem.is_none(), "{:?}", e.status()); e.control().ready });
        let files = e.status().files.into_iter().map(|f| f.file).collect::<Vec<_>>();
        assert_eq!(files.len(), 60);
        e.request_backlog(&files).unwrap();
        let measured = Instant::now();
        let mut cuts = 0;
        let mut accepted = 0;
        let mut wrong = 0;
        let mut edits = 0;
        let mut next_edit = 10_000;
        let mut finished = false;
        let mut reported = 0;
        let mut prior_edit_key = String::new();
        while measured.elapsed() < Duration::from_secs(if shape == "twenty" || kind == "new20" || kind.starts_with("restore5") {900} else if editing {600} else {600}) {
            if editing && measured.elapsed().as_millis() >= next_edit && edits < 12 {
                edits += 1;
                prior_edit_key = e.status().files.into_iter().find(|f| f.file.path == "t59.test.mjs").unwrap().key;
                t.write("edit.mjs", &format!("export default 1; // edit {edits}\n"));
                println!("A_EDIT round={round} edit={edits} ms={}", measured.elapsed().as_millis());
                next_edit += 10_000;
            }
            if let Some(batch) = pump_two(&mut e, now()) {
                if batch.end == End::Cancelled { cuts += 1; }
                for f in &batch.files {
                    if f.decision == Decision::Accepted {
                        accepted += 1;
                        wrong += usize::from(f.states.iter().any(|s| s.outcome != Outcome::Pass));
                    }
                }
                println!("A_DETAILS accepted_names={:?} states={:?}", batch.files.iter().filter(|f| f.decision == Decision::Accepted).map(|f| &f.file.path).collect::<Vec<_>>(), batch.files.first().map(|f| &f.states));
                println!("A_BATCH kind={kind} editing={editing} round={round} ms={} end={:?} accepted={accepted} wrong={wrong}", measured.elapsed().as_millis(), batch.end);
            }
            assert!(e.control().problem.is_none(), "{:?}", e.status());
            let status = e.status();
            let current = status.files.iter().filter(|f| f.current).count();
            if edits > reported && status.files.iter().any(|f| f.file.path == "t59.test.mjs" && f.current && f.key != prior_edit_key) {
                println!("A_EDIT_RESULT round={round} edit={edits} ms={} latency_ms={}", measured.elapsed().as_millis(), measured.elapsed().as_millis().saturating_sub((edits*10000) as u128));
                reported = edits;
            }
            if (!editing || (edits == 12 && reported == 12)) && current == 60 && !status.running && status.ready { finished = true; break; }
            std::thread::sleep(Duration::from_millis(4));
        }
        let ms = measured.elapsed().as_millis();
        let status = e.status();
        let current = status.files.iter().filter(|f| f.current).count();
        let final_wrong = status.files.iter().filter(|f| f.current && f.known.as_ref().is_some_and(|k| k.states.iter().any(|s| s.outcome != Outcome::Pass))).count();
        e.shutdown().unwrap();
        let plain = Command::new(std::env::var("SQUEAL_NODE").unwrap()).args([concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest/vitest.mjs"), "run", "--reporter=json", "--outputFile=../plain.json"]).current_dir(t.0.join("repo")).output().unwrap();
        println!("A_PRE_RAW shape={shape} kind={kind} editing={editing} round={round} ms={ms} cuts={cuts} accepted={accepted} wrong={wrong} current={current} edits={edits} finished={finished}");
        let text = String::from_utf8_lossy(&plain.stdout);
        let stderr = String::from_utf8_lossy(&plain.stderr);
        println!("PLAIN status={} stdout={text} stderr={stderr}",plain.status);
        let report = squeal_json::parse(&fs::read_to_string(t.0.join("plain.json")).unwrap()).unwrap();
        let plain_pass = report["numPassedTests"].as_i64().unwrap_or(0);
        println!("A_RAW shape={shape} kind={kind} editing={editing} round={round} ms={ms} cuts={cuts} accepted={accepted} wrong={wrong} final_wrong={final_wrong} current={current} edits={edits} finished={finished} plain_pass={plain_pass} plain_ok={}",plain.status.success());
        assert!(finished && final_wrong == 0 && plain.status.success() && plain_pass == 60, "unfinished/wrong round");
    }
}
