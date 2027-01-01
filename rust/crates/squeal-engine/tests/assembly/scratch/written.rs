//! 032-1324. A file that stays behind in an old ignored folder, and that the
//! test wrote before it asked for it.
use super::*;

const NEW: &str = "const f='out/a/s'+Date.now();";

fn engine(t: &Scratch, body: &str) -> WorktreeEngine {
    start(t, "out/\n", &[], &["out/a/old"], body)
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn what_the_test_wrote_itself_keeps_the_result() {
    for body in [
        // A new name each time, and one that stands from then on.
        "const f='out/a/s'+Date.now();fs.writeFileSync(f,'1');read(f,'1');",
        "const f='out/a/s';fs.writeFileSync(f,String(Date.now()));fs.readFileSync(f);fs.readFileSync(f);",
        "const f='out/a/s'+Date.now();await fs.promises.writeFile(f,'1');await fs.promises.readFile(f);fs.existsSync(f);",
        "const f='out/a/s';fs.writeFileSync(f,'1');read(f,'1');fs.unlinkSync(f);",
    ] {
        println!("{body}");
        let t = Scratch::new("wrote");
        let mut e = engine(&t, body);
        saves(&mut e);
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn what_it_did_not_write_first_does_not() {
    for body in [
        "if(!fs.existsSync(f))fs.writeFileSync(f,'1');read(f,'1');",
        "execFileSync('/bin/sh',['-c','echo 1 > '+f]);fs.readFileSync(f);",
        "fs.readFileSync('out/a/old');fs.writeFileSync('out/a/old',''+Date.now());",
        // What was there before is a part of what it reads, or can be.
        "fs.appendFileSync('out/a/old','1');fs.readFileSync('out/a/old');",
        "fs.writeFileSync(f,'1');fs.renameSync(f,'out/a/old');fs.readFileSync('out/a/old');",
        // A helper writes the same file beside it.
        "const {spawn}=await import('node:child_process');const c=spawn('/bin/sh',['-c','echo 2 > '+f]);\
         fs.writeFileSync(f,'1');await new Promise(r=>c.on('close',r));fs.readFileSync(f);",
    ] {
        println!("{body}");
        let t = Scratch::new("asked");
        let mut e = engine(&t, &[NEW, body].concat());
        gives_up(&mut e, "");
        e.shutdown().unwrap();
    }
}

/// Between the start of the run and the first read.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn what_somebody_else_wrote_meanwhile_does_not() {
    for (name, body) in [
        ("over", "fs.writeFileSync('out/a/s','1');await pause();"),
        ("only", "await pause();"),
    ] {
        println!("{body}");
        let t = Scratch::new(name);
        fs::write(t.0.join("gate"), "").unwrap();
        let mut e = engine(&t, &[body, "read('out/a/s','2');"].concat());
        paused(&t, &mut e);
        t.write("out/a/s", "2");
        fs::remove_file(t.0.join("gate")).unwrap();
        assert_ne!(result(&mut e, 0).files[0].decision, Decision::Accepted);
        e.shutdown().unwrap();
    }
}

/// The same run says pass until the file is another one, and then it runs again.
fn runs_again(t: &Scratch, e: &mut WorktreeEngine, name: &str, text: &str) -> ResultBatch {
    t.write(name, text);
    e.reconcile();
    result(e, 0)
}

fn outcome(batch: &ResultBatch) -> Outcome {
    batch.files[0].states[0].outcome
}

/// It writes the old file only if the flag says so. On the other way the file is
/// what somebody else left there.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_file_written_on_one_way_only_is_an_input_of_the_other() {
    let t = Scratch::new("ways");
    fs::create_dir_all(t.0.join("repo/out/a")).unwrap();
    t.write("out/a/s", "good");
    t.write("flag", "write");
    let body = "if(fs.readFileSync('flag','utf8')==='write')fs.writeFileSync('out/a/s','good');\
                read('out/a/s','good');";
    let mut e = engine(&t, body);
    saves(&mut e);
    // The run says the same whatever the file was before.
    t.write("out/a/s", "bad");
    e.reconcile();
    for _ in 0..100 {
        assert!(pump(&mut e, 0).is_none());
        std::thread::sleep(Duration::from_millis(4));
    }
    assert!(e.status().files[0].current);
    let batch = runs_again(&t, &mut e, "flag", "leave");
    let batch = match batch.files[0].decision {
        Decision::Accepted => batch,
        _ => result(&mut e, 0),
    };
    assert_eq!(outcome(&batch), Outcome::Fail, "{batch:?}");
    for (text, says) in [("good", Outcome::Pass), ("bad", Outcome::Fail)] {
        let batch = runs_again(&t, &mut e, "out/a/s", text);
        assert_eq!(batch.files[0].decision, Decision::Accepted);
        assert_eq!(outcome(&batch), says, "{text}");
    }
    e.shutdown().unwrap();
}

/// For the test that wrote it the file is no input, for another one it is.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_file_that_another_test_reads_runs_that_one() {
    let t = Scratch::new("reader");
    fs::create_dir_all(t.0.join("repo/out/a")).unwrap();
    t.write("out/a/s", "1");
    let mut e = engine(&t, "fs.writeFileSync('out/a/s','1');read('out/a/s','1');");
    saves(&mut e);
    spec(&t, "b.test.mjs", "read('out/a/s','1');");
    e.reconcile();
    let current = |e: &WorktreeEngine, name: &str| {
        let files = e.status().files;
        files.iter().any(|f| f.file.path == name && f.current)
    };
    until(|| {
        pump(&mut e, 0);
        current(&e, "b.test.mjs")
    });
    for (text, says) in [("2", Outcome::Fail), ("1", Outcome::Pass)] {
        let batch = runs_again(&t, &mut e, "out/a/s", text);
        assert_eq!(batch.files[0].file.path, "b.test.mjs");
        assert_eq!(outcome(&batch), says);
    }
    e.shutdown().unwrap();
}
