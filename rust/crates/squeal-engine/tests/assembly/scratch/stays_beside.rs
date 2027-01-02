//! 032-1424. A test that leaves a folder behind whose name it takes from the time or the
//! number of its process.
use super::*;

const NAME: &str = "const n='run-'+process.pid+'-'+Date.now();";
const NEW: &str = "fs.writeFileSync(d+'/f','1');fs.mkdirSync(d+'/a');read(d+'/f','1');\
if(fs.existsSync(d+'/none'))throw Error('there');";

fn begin(body: &str) -> (Scratch, WorktreeEngine) {
    println!("{body}");
    let t = Scratch::new("beside");
    let e = start(&t, "out/\n", &[], &["out/a/old"], body);
    (t, e)
}

/// The first run is not saved, the second is, and nothing runs after it.
fn second_saves(body: &str) {
    let (t, mut e) = begin(body);
    for edit in ["", "// edited\n"] {
        if !edit.is_empty() {
            let file = t.0.join("repo/a.test.mjs");
            let text = fs::read_to_string(&file).unwrap();
            fs::write(&file, edit.to_owned() + &text).unwrap();
            e.reconcile();
        }
        let first = result(&mut e, 0).files[0].decision;
        assert_ne!(first, Decision::Accepted);
        let second = result(&mut e, 0).files[0].decision;
        assert_eq!(second, Decision::Accepted);
        assert!(e.status().files[0].current);
    }
    e.reconcile();
    for _ in 0..50 {
        assert!(pump(&mut e, 0).is_none());
        std::thread::sleep(Duration::from_millis(4));
    }
    assert!(e.status().files[0].current);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_from_the_time_is_saved_after_the_second_run() {
    for make in [
        "const d='out/'+n;fs.mkdirSync(d);",
        "fs.mkdirSync('out',{recursive:true});const d='out/'+n;fs.mkdirSync(d);",
        "const d='out/a/'+n;fs.mkdirSync(d);",
        "const d='out/'+n+'/in';fs.mkdirSync(d,{recursive:true});",
    ] {
        second_saves(&format!("{NAME}{make}{NEW}"));
    }
}

/// Each finds what the last run left, or can have found it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_that_the_test_can_have_chosen_by_what_is_there_is_never_saved() {
    let count = |next: &str| format!("let i=0;{next}const d='out/'+i;");
    for (make, more) in [
        (
            count("while(fs.existsSync('out/'+i))i++;") + "fs.mkdirSync(d);",
            "",
        ),
        (
            count("for(;;i++)try{fs.statSync('out/'+i)}catch{break}") + "fs.mkdirSync(d);",
            "",
        ),
        (
            count("for(;;i++)try{fs.closeSync(fs.openSync('out/'+i))}catch{break}")
                + "fs.mkdirSync(d);",
            "",
        ),
        (
            count("for(;;i++)try{fs.mkdirSync('out/'+i);break}catch{}"),
            "",
        ),
        (
            count("for(;;i++)try{await fs.promises.mkdir('out/'+i);break}catch{}"),
            "",
        ),
        (
            count("i=fs.readdirSync('out').length;") + "fs.mkdirSync(d);",
            "",
        ),
        (
            count("fs.mkdirSync('out',{recursive:true});i=fs.readdirSync('out').length;")
                + "fs.mkdirSync(d);",
            "",
        ),
        // Made by a program, which may have looked first.
        (
            format!("{NAME}const d='out/'+n;execFileSync('/bin/mkdir',[d]);"),
            "",
        ),
        // The test's own, but a program can have looked.
        (
            format!("{NAME}const d='out/'+n;fs.mkdirSync(d);"),
            "execFileSync('/bin/ls',['out']);",
        ),
    ] {
        let (_t, mut e) = begin(&format!("{make}{NEW}{more}"));
        for _ in 0..3 {
            let batch = result(&mut e, 0);
            assert_ne!(batch.files[0].decision, Decision::Accepted);
        }
        e.shutdown().unwrap();
    }
}
