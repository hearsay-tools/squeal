//! 032-957. An import by a computed name can mean a file of the project, so
//! Vite's names for it are inputs. The names that were missing refuse no run
//! when they are new each time, and no pass hides one that is there later.
use super::missed_names::{accepted, finds, put};
use super::own_names::stores;
use super::scratch::{git, project};
use super::*;

/// `load(p)` gives what the module at `p` says, and 0 if there is none.
const LOAD: &str = "const load=p=>import(/* @vite-ignore */ p).then(m=>m.default,()=>0);";

fn start(t: &Scratch, body: &str) -> WorktreeEngine {
    project(t, "", &[], &[], &format!("{LOAD}{body}"));
    put(t, "lib/box/index.mjs", "export default 1;");
    git(t, &["add", "-A"]);
    WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap()
}

/// Vite reads `/tmp/x/m.mjs` as a path below the project first. The entries of
/// the worktree itself change too, so its time does not prove that none came.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_module_in_a_new_temporary_folder_refuses_no_run() {
    for folder in [
        "fs.mkdtempSync(tmp+'/x-')",
        "fs.mkdtempSync(fs.mkdtempSync(tmp+'/x-')+'/y-')",
        "(d=>(fs.mkdirSync(d),d))(tmp+'/x-'+crypto.randomUUID())",
    ] {
        for name in ["m.mjs", "m"] {
            println!("{folder} {name}");
            let t = Scratch::new("missed-imports");
            let mut e = start(
                &t,
                &format!(
                    "const tmp=(await import('node:os')).tmpdir();const d={folder};\
fs.mkdirSync('own');fs.rmdirSync('own');\
fs.writeFileSync(d+'/m.mjs','export default 1');\
try{{if(await load(d+'/{name}')!==1)throw Error('v')}}finally{{fs.rmSync(d,{{recursive:true}})}}"
                ),
            );
            stores(&t, &mut e, 0);
            e.shutdown().unwrap();
        }
    }
}

/// What the test imports, what it finds, and the name that changes that.
fn later(t: &Scratch) -> [(String, i32, String); 4] {
    let out = t.0.join("out/m.mjs").display().to_string();
    let inside = out.trim_start_matches('/').to_string();
    [
        // Outside of the project, until the same path is there below it.
        (out, 1, inside),
        ("/gen/deep/m.mjs".into(), 0, "gen/deep/m.mjs".into()),
        ("./lib/none".into(), 0, "lib/none.mjs".into()),
        // Beside the folder that it stands for.
        ("./lib/box".into(), 1, "lib/box.mjs".into()),
    ]
}

fn expects(t: &Scratch, n: usize) -> (WorktreeEngine, String) {
    let (import, finds, name) = later(t)[n].clone();
    println!("{import} {name}");
    put(t, "../out/m.mjs", "export default 1;");
    let body = format!("if(await load('{import}')!=={finds})throw Error('found');");
    (start(t, &body), name)
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_that_an_import_missed_is_an_input() {
    for n in 0..4 {
        for saved in [false, true] {
            let t = Scratch::new("missed-imports-later");
            let (mut e, name) = expects(&t, n);
            let (token, taught) = accepted(&mut e);
            println!("saved {saved} {taught}");
            let key = e.status().files[0].key.clone();
            if saved {
                e.ack(token).unwrap();
                until(|| {
                    e.step(0, 1000).unwrap();
                    e.status().ready
                });
            }
            put(&t, &name, "export default 2;");
            if !saved {
                e.ack(token).unwrap();
            }
            e.reconcile();
            finds(&mut e, &key);
            e.shutdown().unwrap();
        }
    }
}

/// The run itself, or a program that it starts, makes the name after the import
/// has missed it. The next run finds it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_that_the_run_made_after_the_import_is_an_input() {
    for make in [
        "fs.mkdirSync('gen',{recursive:true});fs.writeFileSync('gen/m.mjs','export default 2;');",
        "fs.mkdirSync('gen');execFileSync('/bin/sh',['-c','echo \"export default 2;\" >gen/m.mjs']);",
    ] {
        println!("{make}");
        let t = Scratch::new("missed-imports-made");
        let mut e = start(
            &t,
            &format!("const v=await load('/gen/m.mjs');if(v!==0)throw Error('found');{make}"),
        );
        while result(&mut e, 0).files[0].decision != Decision::Accepted {}
        let file = &e.status().files[0];
        let states = &file.known.as_ref().unwrap().states;
        assert_eq!(format!("{:?}", states[0].summary), "Some(\"found\")");
        e.shutdown().unwrap();
    }
}

/// It is missing before and after, but the second import found it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_that_a_second_import_found_leaves_no_result() {
    let t = Scratch::new("missed-imports-second");
    let mut e = start(
        &t,
        "const v=await load('/gen/m.mjs');\
fs.mkdirSync('gen');execFileSync('/bin/sh',['-c','echo \"export default 2;\" >gen/m.mjs']);\
const w=await load('/gen/m.mjs?2');fs.rmSync('gen',{recursive:true});\
if(v!==0||w!==2)throw Error(v+' '+w);",
    );
    let batch = result(&mut e, 0);
    println!("{:?} {:?}", batch.files[0], e.learned());
    assert_ne!(batch.files[0].decision, Decision::Accepted);
    e.shutdown().unwrap();
}

/// Vite answers the second test from what it keeps for the run, though a file
/// that takes the import over has come since the first one asked.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_file_that_takes_an_import_over_during_the_run_leaves_no_pass() {
    for (import, name) in [
        ("./lib/box", "lib/box.ts"),
        ("./lib/box", "lib/box/package.json"),
        ("./lib/x", "lib/x.mjs"),
        ("./lib/x", "lib/x"),
        // `lnk` stands for `lib`.
        ("./lnk/box", "lib/box.ts"),
        ("./lnk/x", "lib/x.mjs"),
    ] {
        for look in ["load", "(await import('./lib/look.mjs')).load"] {
            println!("{name} {look}");
            let t = Scratch::new("missed-imports-taken");
            let text = match name {
                "lib/box/package.json" => r#"{"main":"other.mjs"}"#,
                _ => "export default 2;",
            };
            put(&t, "lib/x.ts", "export default 1;");
            put(&t, "lib/box/other.mjs", "export default 2;");
            put(
                &t,
                "lib/look.mjs",
                "export const load=p=>import(/* @vite-ignore */ '.'+p).then(m=>m.default,()=>0);",
            );
            std::os::unix::fs::symlink("lib", t.0.join("repo/lnk")).unwrap();
            put(&t, "../text", text);
            // A program puts it there, once, after the first test has asked.
            let first = format!(
                "const v=await {look}('{import}');if(!fs.existsSync('../there')){{\
if(v!==1)throw Error('v '+v);execFileSync('/bin/sh',['-c','while read -r l||[ -n \"$l\" ];do echo \"$l\";done <../text >{name};: >../there'])}}"
            );
            let second = format!(
                "{LOAD}for(let i=0;i<1000&&!fs.existsSync('../there');i++)await new Promise(r=>setTimeout(r,10));\
if(await {look}('{import}')!==1)throw Error('found');"
            );
            super::scratch::spec(&t, "b.test.mjs", &second);
            let mut e = start(&t, &first);
            let states = loop {
                let batch = result(&mut e, 0);
                let mut files = batch.files.into_iter();
                let b = files.find(|f| f.file.path == "b.test.mjs");
                if let Some(b) = b.filter(|b| b.decision == Decision::Accepted) {
                    break b.states;
                }
            };
            assert!(t.0.join("repo").join(name).exists());
            assert_eq!(states[0].outcome, Outcome::Fail, "{name} {look}");
            e.shutdown().unwrap();
        }
    }
}

/// Vite names the served file by its real path, and nothing below a link can be
/// an input. So a file that is there counts where its folder really is.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_import_through_a_link_gets_a_result_if_it_stays_in_the_project() {
    // The link, what it stands for, and what the test imports through it.
    for (link, to, import) in [
        ("lnk", "b2", "./lnk/box"),
        ("b3/box", "../b2/box", "./b3/box"),
        ("lnk", "b2", "./lnk/one"),
        ("lnk", "b2", "./lnk/one.ts"),
        ("lnk", "b2", "./lnk/both"),
        ("lnk", "b2", "./lnk/main"),
        ("b3/two.ts", "../b2/one.ts", "./b3/two"),
        ("b3/two.ts", "../b2/one.ts", "./b3/two.ts"),
        ("b3/two.ts", "../../out.ts", "./b3/two"),
        ("b3/two.ts", "../../out.ts", "./b3/two.ts"),
    ] {
        println!("{link} {import}");
        let t = Scratch::new("missed-imports-link");
        for name in ["box/index.mjs", "one.ts", "both.mjs", "main/m.mjs"] {
            put(&t, &format!("b2/{name}"), "export default 1;");
        }
        put(&t, "b2/both.ts", "export default 2;");
        put(&t, "b2/main/package.json", r#"{"main":"m.mjs"}"#);
        put(&t, "b3/keep", "");
        put(&t, "../out.ts", "export default 1;");
        std::os::unix::fs::symlink(to, t.0.join("repo").join(link)).unwrap();
        let body = format!("if(await load('{import}')!==1)throw Error('found');");
        let mut e = start(&t, &body);
        for n in 0..2 {
            // Nothing tells of an edit outside the project, so no result there (032-880).
            let end = match to.starts_with("../../") {
                true => Decision::Seen,
                false => Decision::Accepted,
            };
            while result(&mut e, 0).files[0].decision != end {}
            let status = e.status();
            let states = &status.files[0].known.as_ref().unwrap().states;
            assert_eq!(states[0].outcome, Outcome::Pass, "{link} {import} {n}");
            let text = fs::read_to_string(t.0.join("repo/a.test.mjs")).unwrap();
            t.write("a.test.mjs", &format!("{text}//{n}\n"));
            e.reconcile();
        }
        e.shutdown().unwrap();
    }
}
