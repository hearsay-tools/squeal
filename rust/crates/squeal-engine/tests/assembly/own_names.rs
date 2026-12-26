//! 032-784. A test looks for names in a folder that it makes and removes
//! itself. No run is refused because the one before it had other names there.
use super::scratch::{paused, project, saves, start};
use super::*;

const READS: [&str; 6] = [
    "each(fs.existsSync)",
    "each(fs.statSync)",
    "each(fs.accessSync)",
    "each(fs.readFileSync)",
    "each(fs.readdirSync)",
    // One child for all names. A child for each took most of this module's time.
    "ps=>execFileSync(process.execPath,['-e','for(const p of process.argv.slice(1))try{fs.readFileSync(p)}catch{}',...ps],{stdio:'ignore'})",
];

/// Reads `d`, then every name in it that is not there, in each of these ways.
fn looks(reads: &[&str], names: usize) -> String {
    format!(
        "fs.mkdirSync(d,{{recursive:true}});fs.writeFileSync(d+'/own','1');\
const ps=Array.from({{length:{names}}},(_,n)=>d+'/none'+n),each=f=>ps=>ps.map(p=>{{try{{f(p)}}catch{{}}}});\
for(const f of [{}])f(ps);if(fs.readFileSync(d+'/own','utf8')!=='1')throw Error('own');",
        reads.join(",")
    )
}

/// Each run is stored at the first go, also one of a test file that has changed.
/// It teaches no more than `inputs` names or folders of its own.
pub(super) fn stores(t: &Scratch, e: &mut WorktreeEngine, inputs: usize) {
    for n in 0..4 {
        let (mut batch, mut own, mut seen) = (None, 0, String::new());
        until(|| {
            if let Some(learned) = e.learned() {
                seen = learned.to_string();
                let paths = learned["observed"][0]["paths"].as_array().unwrap();
                let names = paths.iter().filter_map(|p| p.as_str());
                own = names.filter(|p| p.starts_with("tmp/")).count();
            }
            batch = pump(e, 0);
            batch.is_some()
        });
        assert_eq!(batch.unwrap().files[0].decision, Decision::Accepted, "{n}");
        assert!(own <= inputs, "{n} {own} {seen}");
        edit(t, e, n);
    }
}

fn edit(t: &Scratch, e: &mut WorktreeEngine, n: usize) {
    let mut names = ["a.test.mjs", "a.test.cjs"].into_iter();
    let name = names.find(|name| t.0.join("repo").join(name).exists());
    let text = fs::read_to_string(t.0.join("repo").join(name.unwrap())).unwrap();
    t.write(name.unwrap(), &format!("{text}//{n}\n"));
    e.reconcile();
}

/// With both ways to clean up: the folder goes, or the one above it as well.
fn refuses_none(name: &str, reads: &[&str], inputs: usize) {
    for remove in ["d.slice(0,-2)", "'tmp'"] {
        println!("{name} {remove} {reads:?}");
        let body = format!(
            "const d='tmp/'+{name}+'/a';{}fs.rmSync({remove},{{recursive:true}});",
            looks(reads, 30)
        );
        let stood: &[&str] = if remove == "'tmp'" { &[] } else { &["tmp/old"] };
        let t = Scratch::new("own-names");
        let mut e = start(&t, "tmp/\n", &[], stood, &body);
        stores(&t, &mut e, inputs);
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_with_a_new_name_each_time_refuses_no_run() {
    for (name, inputs) in [
        ("crypto.randomUUID()", 0),
        ("'a-'+crypto.randomUUID().slice(0,8)", 0),
        ("Date.now()", 1),
        ("process.pid", 1),
        (
            "(fs.appendFileSync('../count','x'),fs.statSync('../count').size)",
            1,
        ),
    ] {
        refuses_none(name, &READS, inputs);
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn no_single_way_to_look_in_a_folder_with_a_new_name_refuses_a_run() {
    for read in READS {
        refuses_none("crypto.randomUUID()", &[read], 0);
    }
}

/// It reports only what it loaded: nothing of the folder is an input.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn node_test_stores_a_run_with_a_folder_of_its_own() {
    let t = Scratch::new("own-names-node");
    project(&t, "tmp/\n", &[], &["tmp/old"], "");
    fs::remove_file(t.0.join("repo/vitest.config.mjs")).unwrap();
    t.write(
        "squeal.config.json",
        r#"{"nodeTest":[{"name":"node","include":["*.test.mjs"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#,
    );
    t.write(
        "a.test.mjs",
        &format!(
            "import test from 'node:test';import fs from 'node:fs';import {{execFileSync}} from 'node:child_process';\n\
test('works',async()=>{{const d='tmp/'+crypto.randomUUID()+'/a';{}fs.rmSync(d.slice(0,-2),{{recursive:true}})}});\n",
            looks(&READS, 30)
        ),
    );
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    stores(&t, &mut e, 0);
    e.shutdown().unwrap();
}

/// What a test did not find in a folder that it made comes later, from outside.
/// The review's cases of 032-784-b first: many names, beside random ones, and
/// names that only some runs ask for.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_a_run_made_is_an_input_for_all_names_in_it() {
    let many = "const many=(d,n)=>{fs.mkdirSync(d,{recursive:true});for(let i=0;i<n;i++)\
if(fs.existsSync(d+'/n'+i))throw Error('found');fs.rmSync(d,{recursive:true})};";
    let flag = "const on=fs.readFileSync('flag','utf8')=='on';";
    for (body, flagged, name) in [
        (
            "many('tmp/many',14);fs.existsSync('tmp/absent-'+crypto.randomUUID());".to_owned(),
            false,
            "tmp/many/n13",
        ),
        (
            format!("{flag}if(on)many('tmp/many',14);else many('tmp/other'+Date.now(),14);"),
            true,
            "tmp/many/n13",
        ),
        (
            format!("{flag}if(on)many('tmp/one',1);else many('tmp/many',14);"),
            true,
            "tmp/one/n0",
        ),
        (
            "many('tmp/12345678-9abc-4def-8123-456789abcdef',3);".to_owned(),
            false,
            "tmp/12345678-9abc-4def-8123-456789abcdef/n2",
        ),
        (
            "fs.mkdirSync('tmp/l');let l=0;try{l=fs.readdirSync('tmp/l/no')}catch{}\
fs.rmSync('tmp/l',{recursive:true});if(l)throw Error('found');"
                .to_owned(),
            false,
            "tmp/l/no/x",
        ),
        // Two folders that nothing has are above the one with a random name.
        (
            "fs.mkdirSync('tmp/a/b/'+crypto.randomUUID(),{recursive:true});\
if(fs.existsSync('tmp/a/b/f'))throw Error('found');fs.rmSync('tmp/a',{recursive:true});"
                .to_owned(),
            false,
            "tmp/a/b/f",
        ),
        (
            "const d='tmp/a/b/'+crypto.randomUUID();fs.mkdirSync(d,{recursive:true});fs.existsSync(d+'/no');\
if(fs.readdirSync('tmp/a/b').length>1)throw Error('found');fs.rmdirSync(d);fs.rmdirSync('tmp/a/b');fs.rmdirSync('tmp/a');"
                .to_owned(),
            false,
            "tmp/a/b/f",
        ),
    ] {
        for stood in [&["tmp/old"][..], &[]] {
            println!("{stood:?} {body}");
            let t = Scratch::new("own-names-later");
            let make = if stood.is_empty() {
                "fs.mkdirSync('tmp',{recursive:true});"
            } else {
                ""
            };
            let last = if stood.is_empty() {
                "fs.rmdirSync('tmp');"
            } else {
                ""
            };
            let body = format!("{make}{many}{body}{last}");
            let mut e = start(&t, "tmp/\n", &["flag"], stood, &body);
            saves(&mut e);
            if flagged {
                for n in 0..2 {
                    edit(&t, &mut e, n);
                    saves(&mut e);
                }
                t.write("flag", "on");
                e.reconcile();
                saves(&mut e);
            }
            let at = t.0.join("repo").join(name);
            let top = match stood {
                [] => t.0.join("repo/tmp"),
                _ => {
                    let part = name.split('/').nth(1).unwrap();
                    t.0.join("repo/tmp").join(part)
                }
            };
            let key = e.status().files[0].key.clone();
            fs::create_dir_all(at.parent().unwrap()).unwrap();
            fs::write(&at, "").unwrap();
            e.reconcile();
            until(|| {
                pump(&mut e, 0);
                let file = &e.status().files[0];
                let known = file.known.as_ref();
                known.is_some_and(|k| k.states[0].outcome != Outcome::Pass)
                    || file.current && file.key != key
            });
            assert_ne!(e.status().files[0].key, key, "{name}");
            let _ = fs::remove_dir_all(&top);
            e.shutdown().unwrap();
        }
    }
}

/// The folder stands for a while, and the engine looks meanwhile. Two tests
/// that make folders beside each other do not end each other's results.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_stands_only_while_a_run_lasts_moves_no_result() {
    for name in ["'a'", "crypto.randomUUID()", "process.hrtime.bigint()"] {
        let t = Scratch::new("own-names-beside");
        let body = format!(
            "const d='tmp/'+{name};fs.mkdirSync(d,{{recursive:true}});if(fs.existsSync(d+'/no'))throw Error('no');\
await new Promise(r=>setTimeout(r,700));fs.rmSync(d,{{recursive:true}});try{{fs.rmdirSync('tmp')}}catch{{}}"
        );
        project(&t, "tmp/\n", &[], &[], &body);
        t.write("squeal.config.json", r#"{"runner":{"tierSize":1},"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
        let text = fs::read_to_string(t.0.join("repo/a.test.mjs")).unwrap();
        for other in ["b", "c"] {
            let text = text.replace("'a'", &format!("'{other}'"));
            t.write(&format!("{other}.test.mjs"), &text);
        }
        let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        let begun = Instant::now();
        let (mut runs, mut looked) = (0, Instant::now());
        until(|| {
            if looked.elapsed() > Duration::from_millis(300) {
                e.reconcile();
                looked = Instant::now();
            }
            let batch = pump(&mut e, begun.elapsed().as_millis() as u64);
            runs += batch.map_or(0, |b| b.files.len());
            e.status().ready && e.status().files.iter().all(|f| f.current)
        });
        println!("{name} {runs}");
        assert!(runs <= 6, "{name} {runs}");
        e.shutdown().unwrap();
    }
}

/// (a) A random name that a run keeps in a file is a fixed one for the next run.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_random_name_that_a_later_run_reads_from_a_file_is_an_input() {
    for keep in ["tmp/name", "name"] {
        println!("{keep}");
        let t = Scratch::new("own-names-kept");
        let body = format!(
            "let id;try{{id=fs.readFileSync('{keep}','utf8')}}catch{{id=crypto.randomUUID();fs.writeFileSync('{keep}',id)}}\
fs.mkdirSync('tmp/'+id,{{recursive:true}});if(fs.existsSync('tmp/'+id+'/no'))throw Error('no');fs.rmSync('tmp/'+id,{{recursive:true}});"
        );
        let mut e = start(&t, "tmp/\nname\n", &[], &["tmp/old"], &body);
        until(|| {
            pump(&mut e, 0);
            e.status().ready && e.status().files[0].current
        });
        let key = e.status().files[0].key.clone();
        let id = fs::read_to_string(t.0.join("repo").join(keep)).unwrap();
        let folder = t.0.join("repo/tmp").join(id);
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("no"), "").unwrap();
        e.reconcile();
        until(|| {
            pump(&mut e, 0);
            e.status().files[0].key != key
        });
        e.shutdown().unwrap();
    }
}

/// (b) Somebody else makes the folder while the run lasts, and it stays.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_somebody_else_makes_during_the_run_leaves_no_result() {
    let t = Scratch::new("own-names-other");
    fs::write(t.0.join("gate"), "").unwrap();
    let body = "fs.mkdirSync('tmp/x',{recursive:true});if(fs.existsSync('tmp/x/no'))throw Error('no');\
fs.rmSync('tmp/x',{recursive:true});await pause();";
    let mut e = start(&t, "tmp/\n", &[], &["tmp/old"], body);
    paused(&t, &mut e);
    let at = t.0.join("repo/tmp/x");
    fs::create_dir(&at).unwrap();
    fs::write(at.join("no"), "").unwrap();
    fs::remove_file(t.0.join("gate")).unwrap();
    let batch = result(&mut e, 0);
    assert_ne!(batch.files[0].decision, Decision::Accepted, "{batch:?}");
    e.shutdown().unwrap();
}
