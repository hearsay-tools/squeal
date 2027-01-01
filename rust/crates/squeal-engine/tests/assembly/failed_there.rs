//! 032-1337. An import that fails, of a module in a new folder outside the project, on a
//! remote machine. Its names below the project were new in each run, so neither this test
//! nor any other that reaches the same import had a result.
use super::missed_names::put;
use super::missed_there::{FILES, both, edit, fails, held, keys, made, repo, runs, there, top};
use super::scratch::git;
use super::*;

/// What the test makes in its new folder `d`, and what it imports there.
const FORMS: [(&str, &str, &str); 7] = [
    ("no syntax", "w('x/i.mjs','export default (;');", "x/i.mjs"),
    ("no file", "w('x/other','');", "x/i.mjs"),
    ("no folder", "", "x/y/i.mjs"),
    ("no index", "w('x/other','');", "x"),
    ("throws", "w('x/i.mjs','throw Error(1)');", "x/i.mjs"),
    (
        "no neighbour",
        "w('x/i.mjs','import \"./none.mjs\"');",
        "x/i.mjs",
    ),
    ("loads", "w('x/i.mjs','export default 0');", "x/i.mjs"),
];

/// Outside the project, as the system's folder for temporary files is.
fn outside(t: &Scratch) -> String {
    let dir = t.0.join("beside");
    fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap().to_str().unwrap().to_owned()
}
fn body(dir: &str, make: &str, name: &str, leave: bool) -> String {
    let leave = if leave {
        ""
    } else {
        "fs.rmSync(d,{recursive:true});"
    };
    format!(
        "const d=fs.mkdtempSync('{dir}/p-');const w=(n,s)=>{{fs.mkdirSync(d+'/x',{{recursive:true}});fs.writeFileSync(d+'/'+n,s)}};\
{make}const v=await load(d+'/{name}');{leave}if(v!==0)throw Error(v);"
    )
}
fn here(t: &Scratch) -> WorktreeEngine {
    WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap()
}

/// The first run of each of the two gives its result, and so after an edit.
fn first_run(dir: impl Fn(&Scratch) -> String, leave: bool) {
    let mut refused = vec![];
    for (form, make, name) in FORMS {
        for (start, machine) in [
            (here as fn(&Scratch) -> WorktreeEngine, None),
            (there, Some("fake")),
        ] {
            let t = Scratch::new("failed-there");
            repo(&t, "", &body(&dir(&t), make, name, leave));
            let mut e = start(&t);
            let first = runs(&mut e, |_| ());
            println!("{form} {machine:?} {first:?}");
            if first != [Decision::Accepted] {
                refused.push((form, machine, first));
                e.shutdown().unwrap();
                continue;
            }
            until(|| {
                pump(&mut e, 0);
                e.status().files.iter().all(|f| f.current)
            });
            edit(&t, &mut e, 1);
            let taught = both(&mut e, machine);
            let top = top(&dir(&t)[1..]).to_owned();
            let below = |p: &&String| p.starts_with(&format!("{top}/"));
            assert_eq!(taught.iter().find(below), None, "{form}");
            e.shutdown().unwrap();
        }
    }
    assert!(refused.is_empty(), "{refused:?}");
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_failed_import_from_a_new_folder_costs_no_second_run() {
    first_run(outside, false);
}

/// As `/tmp` on a Mac.
fn linked(t: &Scratch) -> String {
    outside(t);
    let link = t.0.join("via");
    if !link.exists() {
        std::os::unix::fs::symlink("beside", &link).unwrap();
    }
    link.to_str().unwrap().to_owned()
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn nor_does_one_behind_a_link() {
    first_run(linked, false);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn nor_does_one_from_a_folder_that_stays() {
    first_run(linked, true);
}

/// What is missing outside is looked for in the project first. Once it is there the
/// test finds it, and the pass that it had ends.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn the_same_name_in_the_project_ends_the_pass() {
    for start in [here as fn(&Scratch) -> WorktreeEngine, there] {
        let t = Scratch::new("failed-comes");
        let name = format!("{}/none.mjs", outside(&t));
        let load = format!("if(await load('{name}')!==0)throw Error('found');");
        repo(&t, "", &load);
        let mut e = start(&t);
        assert_eq!(runs(&mut e, |_| ()), [Decision::Accepted]);
        let key = keys(&e);
        put(&t, &name[1..], "export default 2;");
        e.reconcile();
        fails(&mut e);
        assert_ne!(keys(&e)[0], key[0]);
        e.shutdown().unwrap();
    }
}

/// It comes here while the machine runs the test, which cannot see it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn the_same_name_that_comes_during_the_run_leaves_no_pass() {
    let t = Scratch::new("failed-meanwhile");
    let name = format!("{}/none.mjs", outside(&t));
    let load = format!("if(await load('{name}')!==0)throw Error('found');");
    repo(&t, "", &held(&t, &load, ""));
    fs::write(t.0.join("gate"), "").unwrap();
    let mut e = there(&t);
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        t.0.join("entered").exists()
    });
    put(&t, &name[1..], "export default 2;");
    fs::remove_file(t.0.join("gate")).unwrap();
    for file in result(&mut e, 0).files {
        assert_ne!(file.decision, Decision::Accepted, "{file:?}");
    }
    fails(&mut e);
    e.shutdown().unwrap();
}

/// On the machine the name comes after the import has missed it, and goes again. The test
/// passes only for that.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn the_same_name_that_the_machine_had_leaves_no_pass() {
    for look in ["import", "exists"] {
        let t = Scratch::new("failed-guest");
        let name = format!("{}/none.mjs", outside(&t));
        let (make, gone) = made(&name[1..]);
        let finds = match look {
            "import" => format!("await load('{name}?2')===2"),
            _ => format!("fs.existsSync('{}')", &name[1..]),
        };
        let body = format!(
            "if(await load('{name}')!==0)throw Error('found');{make}const ok={finds};{gone}if(!ok)throw Error('v');"
        );
        repo(&t, "", &body);
        let mut e = there(&t);
        let first = runs(&mut e, |_| ());
        println!("{look} {first:?}");
        assert_ne!(first[0], Decision::Accepted, "{look}");
        e.shutdown().unwrap();
    }
}

/// A name that is missing outside too, where no more of it is there than in the project,
/// can be meant for the project. It stays an input by its full name.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_of_the_project_stays_an_input() {
    let t = Scratch::new("failed-project");
    repo(
        &t,
        "",
        "if(await load('/gen-1337/m.mjs')!==0)throw Error('found');",
    );
    git(&t, &["add", "-A"]);
    let mut e = there(&t);
    let taught = both_taught(&mut e);
    assert!(taught.contains(&"gen-1337/m.mjs".to_owned()), "{taught:?}");
    e.shutdown().unwrap();
}
fn both_taught(e: &mut WorktreeEngine) -> Vec<String> {
    let mut taught = vec![];
    until(|| {
        for row in e
            .learned()
            .map_or(&[][..], |v| v["observed"].as_array().unwrap())
        {
            let paths = row["paths"].as_array().unwrap().iter();
            taught.extend(paths.filter_map(|p| p.as_str().map(str::to_owned)));
        }
        pump(e, 0);
        let s = e.status();
        s.ready && s.files.len() == FILES.len() && s.files.iter().all(|f| f.current)
    });
    taught
}

/// The new folder is outside, but a link in it leads to a file of the project. That file is why
/// the import fails, so the pass ends with its repair, though the folder is gone (the review).
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_repair_of_the_file_that_a_link_led_to_ends_the_pass() {
    let forms = [
        ("file", "ln('lib/broken.mjs','i.mjs');", "i.mjs", "broken"),
        ("folder", "ln('lib','x');", "x/broken.mjs", "broken"),
        ("missing", "ln('lib','x');", "x/none.mjs", "none"),
        (
            "through a module",
            "ln('lib','x');fs.writeFileSync(d+'/i.mjs','export {default} from \"./x/broken.mjs\"');",
            "i.mjs",
            "broken",
        ),
        (
            "missing through a module",
            "ln('lib','x');fs.writeFileSync(d+'/i.mjs','export {default} from \"./x/none.mjs\"');",
            "i.mjs",
            "none",
        ),
    ];
    let mut kept = vec![];
    for (form, make, name, repaired) in forms {
        for start in [here as fn(&Scratch) -> WorktreeEngine, there] {
            let t = Scratch::new("failed-linked");
            let dir = outside(&t);
            let body = format!(
                "const d=fs.mkdtempSync('{dir}/p-');const ln=(to,n)=>fs.symlinkSync(import.meta.dirname+'/'+to,d+'/'+n);\
{make}const v=await load(d+'/{name}');fs.rmSync(d,{{recursive:true}});if(v!==0)throw Error(v);"
            );
            repo(&t, "", &body);
            put(&t, "lib/broken.mjs", "export default (;");
            git(&t, &["add", "-A"]);
            let mut e = start(&t);
            both_taught(&mut e);
            let key = keys(&e);
            put(&t, &format!("lib/{repaired}.mjs"), "export default 2;");
            e.reconcile();
            until(|| {
                pump(&mut e, 0);
                e.status().ready
            });
            let place = if e.remote().is_some() {
                "remote"
            } else {
                "here"
            };
            if keys(&e)[0] == key[0] {
                kept.push((form, place));
            } else {
                fails(&mut e);
            }
            e.shutdown().unwrap();
        }
    }
    assert!(kept.is_empty(), "{kept:?}");
}
