//! 032-1220. A test that keeps its scratch in an ignored folder of the project,
//! below a name that it makes up, on a remote machine. Each run named other files,
//! so it got no result, all worktrees listed anew, and it ran again and again.
use super::missed_names::put;
use super::missed_there::{FILES, both, edit, fails, held, keys, repo, there};
use super::scratch::git;
use super::*;

/// It writes and reads one file, and looks for others, also in a child.
fn scratch(dir: &str) -> String {
    format!(
        "const d='fix/.tmp/s-'+{dir};fs.mkdirSync(d,{{recursive:true}});fs.writeFileSync(d+'/f','1');\
read(d+'/f','1');if(fs.existsSync(d+'/none/deep'))throw Error('v');fs.readdirSync(d);\
execFileSync('node',['-e','require(`fs`).existsSync(process.argv[1])',d+'/child']);fs.rmSync(d,{{recursive:true}});"
    )
}
const UUID: &str = "crypto.randomUUID()";
const IGNORE: &str = ".tmp/\n";

/// What the runs of this test file taught, until the engine rests.
fn taught(e: &mut WorktreeEngine, of: &str) -> Vec<String> {
    let mut names = vec![];
    let mut seen = false;
    until(|| {
        for row in e
            .learned()
            .map_or(&[][..], |v| v["observed"].as_array().unwrap())
        {
            if row["testFile"]["path"].as_str() == Some(of) {
                let paths = row["paths"].as_array().unwrap().iter();
                names.extend(paths.filter_map(|p| p.as_str().map(str::to_owned)));
            }
        }
        let batch = pump(e, 0);
        seen |= batch.is_some_and(|b| b.files.iter().any(|f| f.file.path == of));
        seen
    });
    names
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_made_up_folder_costs_a_remote_run_no_second_one() {
    no_second_run("random-there", &scratch(UUID));
}

/// The shortest use of one: write a file there and read it back.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn nor_does_one_that_is_only_written_and_read_back() {
    let body = format!(
        "const d='fix/.tmp/s-'+{UUID};fs.mkdirSync(d,{{recursive:true}});fs.writeFileSync(d+'/f','1');\
read(d+'/f','1');fs.rmSync(d,{{recursive:true}});"
    );
    no_second_run("random-plain", &body);
}

fn no_second_run(name: &str, body: &str) {
    let t = Scratch::new(name);
    repo(&t, IGNORE, body);
    let mut e = there(&t);
    for n in 0..3 {
        // Each file has its result at the first go.
        let names = both(&mut e, Some("fake"));
        let own: Vec<_> = names.iter().filter(|p| p.contains("/.tmp/")).collect();
        assert!(own.is_empty(), "{n} {own:?}");
        // One listing for the edit, and at most two more for the end of the runs.
        let mut listings = 0;
        let before = keys(&e);
        edit(&t, &mut e, n);
        until(|| {
            e.step(0, 1000).unwrap();
            if let Some((id, write)) = e.pending() {
                listings += usize::from(matches!(write, Write::Inventory(_)));
                e.ack(id).unwrap();
            }
            let s = e.status();
            s.ready && !s.running && s.files.iter().all(|f| f.current) && keys(&e) != before
        });
        assert!(listings <= 3, "{n}: {listings}");
        edit(&t, &mut e, n + 10);
    }
    e.shutdown().unwrap();
}

/// The folder that the made-up one is in stays an input: when it comes, or
/// a file in its place, the test runs again.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn what_stands_for_a_made_up_folder_ends_the_pass() {
    let t = Scratch::new("random-above");
    repo(&t, IGNORE, &scratch(UUID));
    let mut e = there(&t);
    both(&mut e, Some("fake"));
    let key = keys(&e);
    put(&t, "fix/.tmp", "a file");
    e.reconcile();
    until(|| {
        pump(&mut e, 0);
        let s = e.status();
        s.ready && !key.contains(&keys(&e)[0])
    });
    e.shutdown().unwrap();
}

/// A file of the repository in the same folder is read like any other.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_tracked_file_beside_the_made_up_folder_fails_the_test_when_it_changes() {
    let t = Scratch::new("random-tracked");
    put(&t, "fix/.tmp/data", "1");
    let body = format!("read('fix/.tmp/data','1');{}", scratch(UUID));
    repo(&t, IGNORE, &body);
    git(&t, &["add", "-f", "fix/.tmp/data"]);
    let mut e = there(&t);
    both(&mut e, Some("fake"));
    put(&t, "fix/.tmp/data", "2");
    e.reconcile();
    fails(&mut e);
    e.shutdown().unwrap();
}

/// Another process made the name, or an earlier run. This run cannot say that
/// nobody else has it, so it stays an input.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_random_name_that_this_run_did_not_make_up_stays_an_input() {
    let name = "0b1f9a52-6a0c-4d53-9c1e-2f3f5a7d8e90";
    for body in [
        // An earlier one, which a file of the repository names.
        "const n=fs.readFileSync('name.txt','utf8');".to_owned(),
        format!("const n=execFileSync('/bin/echo',['-n','{name}'],{{encoding:'utf8'}});"),
    ] {
        let t = Scratch::new("random-other");
        put(&t, "name.txt", name);
        let look = "if(fs.existsSync('fix/.tmp/'+n+'/v'))throw Error('found');";
        repo(&t, IGNORE, &format!("{body}{look}"));
        let mut e = there(&t);
        let names = taught(&mut e, FILES[0]);
        let input = format!("fix/.tmp/{name}/v");
        assert!(names.contains(&input), "{names:?}");
        until(|| {
            pump(&mut e, 0);
            let s = e.status();
            s.ready && s.files.iter().all(|f| f.current)
        });
        let key = keys(&e);
        put(&t, &input, "1");
        e.reconcile();
        until(|| {
            pump(&mut e, 0);
            let s = e.status();
            s.ready && keys(&e)[0] != key[0]
        });
        e.shutdown().unwrap();
    }
}

/// `a` makes the folder and says its name, and `b` reads a file in it. For `b`
/// it is a name like any other, also in the process that made it up. One worker
/// runs `b` after `a`, since Vitest begins with the longer file.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_made_up_folder_of_one_test_is_an_input_of_another() {
    for isolate in [true, false] {
        println!("isolate {isolate}");
        let t = Scratch::new("random-pair");
        let out = t.0.display();
        let a = format!(
            "const d='fix/.tmp/s-'+{UUID};fs.mkdirSync(d,{{recursive:true}});fs.writeFileSync(d+'/f','1');\
fs.writeFileSync('{out}/said',d);/*{}*/",
            "-".repeat(4096)
        );
        repo(&t, IGNORE, &a);
        // `rm` says nothing of what it removes.
        let b = format!(
            "const d=fs.readFileSync('{out}/said','utf8');read(d+'/f','1');execFileSync('rm',['-r',d]);"
        );
        super::scratch::spec(&t, FILES[1], &b);
        let config = format!(
            "export default {{test:{{cache:false,include:['*.test.mjs'],maxWorkers:1,isolate:{isolate}}}}};"
        );
        t.write("vitest.config.mjs", &config);
        git(&t, &["add", "-A"]);
        let mut e = there(&t);
        let names = taught(&mut e, FILES[1]);
        let of_a = |p: &String| p.starts_with("fix/.tmp/s-") && p.ends_with("/f");
        assert!(names.iter().any(of_a), "{names:?}");
        e.shutdown().unwrap();
    }
}

/// The report's word is about the machine. Here the folder comes, or an input
/// changes, while the machine still runs the test.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_change_here_beside_a_made_up_folder_there_leaves_no_pass() {
    for (name, text) in [
        ("fix/.tmp/other", "x"),
        (
            "lib/load.mjs",
            "export const load=()=>{throw Error('new')};load();",
        ),
    ] {
        println!("{name}");
        let t = Scratch::new("random-meanwhile");
        let body = format!("{{{}}}", scratch(UUID));
        repo(&t, IGNORE, &held(&t, &body, &body));
        fs::write(t.0.join("gate"), "").unwrap();
        let mut e = there(&t);
        until(|| {
            assert!(pump(&mut e, 0).is_none());
            t.0.join("entered").exists()
        });
        put(&t, name, text);
        fs::remove_file(t.0.join("gate")).unwrap();
        for file in result(&mut e, 0).files {
            if file.file.path == FILES[0] {
                assert_ne!(file.decision, Decision::Accepted, "{file:?}");
            }
        }
        if name == "lib/load.mjs" {
            fails(&mut e);
        } else {
            until(|| {
                pump(&mut e, 0);
                let s = e.status();
                s.ready && s.files.iter().all(|f| f.current)
            });
        }
        e.shutdown().unwrap();
    }
}
