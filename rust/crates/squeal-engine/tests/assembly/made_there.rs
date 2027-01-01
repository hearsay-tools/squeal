//! 032-1308. A test that keeps its scratch in an ignored folder of the project, by a
//! name of any kind, on a remote machine. Only a `mkdir` that made the folder says that
//! what is in it is the run's own.
use super::missed_names::put;
use super::missed_there::{FILES, both, edit, held, keys, repo, there};
use super::*;

const IGNORE: &str = ".tmp/\n";

/// It writes and reads one file, and looks for others.
fn scratch(make: &str) -> String {
    format!(
        "{make};fs.writeFileSync(d+'/f','1');read(d+'/f','1');if(fs.existsSync(d+'/none/deep'))throw Error('v');\
fs.readdirSync(d);fs.rmSync(d,{{recursive:true}});"
    )
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_new_folder_of_any_name_costs_a_remote_run_no_second_one() {
    for (n, make) in [
        "const d='fix/.tmp/s-'+Date.now();fs.mkdirSync(d,{recursive:true})",
        "const d='fix/.tmp/s-'+Math.random();await new Promise((r)=>fs.mkdir(d+'/in',{recursive:true},r))",
        "const d='fix/.tmp/fixed';fs.mkdirSync('fix/.tmp',{recursive:true});fs.mkdirSync(d)",
        // 032-1329
        "const d='fix/.tmp/s-'+Date.now();await fs.promises.mkdir(d+'/in',{recursive:true})",
        "const d='fix/.tmp/fixed';await fs.promises.mkdir('fix/.tmp',{recursive:true});await fs.promises.mkdir(d)",
    ]
    .into_iter()
    .enumerate()
    {
        println!("{make}");
        let t = Scratch::new(&format!("made-{n}"));
        repo(&t, IGNORE, &scratch(make));
        let mut e = there(&t);
        for n in 0..3 {
            // Each file has its result at the first go.
            both(&mut e, Some("fake"));
            edit(&t, &mut e, n);
        }
        both(&mut e, Some("fake"));
        e.shutdown().unwrap();
    }
}

/// No name that git ignores below a folder that the run wrote is an input, as on the
/// stable release: the lane leaves it out (`remote/proof.rs`). So a folder that comes
/// here later leaves the pass. After a run here it would end it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_comes_later_leaves_the_pass_as_on_the_stable() {
    let t = Scratch::new("made-comes");
    let make = "const d='fix/.tmp/fixed';fs.mkdirSync(d,{recursive:true})";
    repo(&t, IGNORE, &scratch(make));
    let mut e = there(&t);
    let taught = both(&mut e, Some("fake"));
    assert!(!taught.iter().any(|p| p.contains(".tmp")), "{taught:?}");
    let key = keys(&e);
    put(&t, "fix/.tmp/fixed/none/deep", "1");
    e.reconcile();
    for ready in [false, true] {
        until(|| {
            assert!(pump(&mut e, 0).is_none());
            e.status().ready == ready
        });
    }
    assert_eq!(keys(&e), key);
    assert!(e.status().files.iter().all(|f| f.current));
    e.shutdown().unwrap();
}

/// What a run left on the other machine is there for the next one, and nothing
/// here says so. No run that found it counts.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_an_earlier_run_left_there_is_not_new() {
    for remade in ["", "fs.rmSync(d,{recursive:true});fs.mkdirSync(d);"] {
        println!("remade: {remade}");
        let t = Scratch::new("made-left");
        let out = t.0.display();
        let body = format!(
            "const d='fix/.tmp/out';const had=fs.existsSync(d+'/f');fs.mkdirSync(d,{{recursive:true}});\
if(had){{{remade}}}execFileSync('/bin/sh',['-c','echo 1 > '+d+'/f']);fs.appendFileSync('{out}/had',had?'1':'0');"
        );
        repo(&t, IGNORE, &body);
        let mut e = there(&t);
        let had = || fs::read_to_string(t.0.join("had")).unwrap_or_default();
        let mut round = 0;
        until(|| {
            let batch = pump(&mut e, 0);
            for file in batch.into_iter().flat_map(|b| b.files) {
                if file.file.path == FILES[0] && had().ends_with('1') {
                    assert_ne!(file.decision, Decision::Accepted, "{} {file:?}", had());
                }
            }
            if had().len() > round {
                round = had().len();
                edit(&t, &mut e, round);
            }
            had().ends_with("11")
        });
        e.shutdown().unwrap();
    }
}

/// The folder comes here while the machine still runs the test.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_comes_here_beside_the_run_there_leaves_no_pass() {
    let t = Scratch::new("made-meanwhile");
    let make = "const d='fix/.tmp/fixed';fs.mkdirSync(d,{recursive:true})";
    let body = format!("{{{}}}", scratch(make));
    repo(&t, IGNORE, &held(&t, &body, &body));
    fs::write(t.0.join("gate"), "").unwrap();
    let mut e = there(&t);
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        t.0.join("entered").exists()
    });
    put(&t, "fix/.tmp/fixed/other", "x");
    fs::remove_file(t.0.join("gate")).unwrap();
    for file in result(&mut e, 0).files {
        if file.file.path == FILES[0] {
            assert_ne!(file.decision, Decision::Accepted, "{file:?}");
        }
    }
    e.shutdown().unwrap();
}
