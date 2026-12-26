//! 032-784. A test looks for names in a folder that it makes and removes
//! itself. No run is refused because the one before it had other names there.
use super::later_names::follows;
use super::scratch::{project, saves, start};
use super::*;

const READS: [&str; 6] = [
    "fs.existsSync(p)",
    "fs.statSync(p)",
    "fs.accessSync(p)",
    "fs.readFileSync(p)",
    "fs.readdirSync(p)",
    "execFileSync(process.execPath,['-e','fs.readFileSync(process.argv[1])',p],{stdio:'ignore'})",
];

/// Reads `d`, then every name in it that is not there, in each of these ways.
fn looks(reads: &[&str], names: usize) -> String {
    let reads: Vec<_> = reads.iter().map(|r| format!("p=>{r}")).collect();
    format!(
        "fs.mkdirSync(d,{{recursive:true}});fs.writeFileSync(d+'/own','1');\
for(const f of [{}])for(let n=0;n<{names};n++)try{{f(d+'/none'+n)}}catch{{}};\
if(fs.readFileSync(d+'/own','utf8')!=='1')throw Error('own');",
        reads.join(",")
    )
}

/// The first run can be refused, once. No later one is, also of a test file that
/// has changed, and its names are no more inputs.
fn stores(t: &Scratch, e: &mut WorktreeEngine) {
    saves(e);
    for n in 0..3 {
        edit(t, e, n);
        let (mut batch, mut taught) = (None, false);
        until(|| {
            let learned = e.learned().map(|v| v["observed"].to_string());
            taught |= learned.is_some_and(|v| v.contains("/none"));
            batch = pump(e, 0);
            batch.is_some()
        });
        assert_eq!(batch.unwrap().files[0].decision, Decision::Accepted, "{n}");
        assert!(!taught, "{n}");
    }
}

fn edit(t: &Scratch, e: &mut WorktreeEngine, n: usize) {
    let text = fs::read_to_string(t.0.join("repo/a.test.mjs")).unwrap();
    t.write("a.test.mjs", &format!("{text}//{n}\n"));
    e.reconcile();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_with_a_new_name_each_time_refuses_no_run() {
    for name in [
        "crypto.randomUUID()",
        "Date.now()",
        "process.pid",
        "(fs.appendFileSync('../count','x'),fs.statSync('../count').size)",
    ] {
        for remove in ["d.slice(0,-2)", "'tmp'"] {
            for reads in READS.iter().map(std::slice::from_ref).chain([&READS[..]]) {
                println!("{name} {remove} {reads:?}");
                let body = format!(
                    "const d='tmp/'+{name}+'/a';{}fs.rmSync({remove},{{recursive:true}});",
                    looks(reads, 30)
                );
                let stood: &[&str] = if remove == "'tmp'" { &[] } else { &["tmp/old"] };
                let t = Scratch::new("own-names");
                let mut e = start(&t, "tmp/\n", &[], stood, &body);
                stores(&t, &mut e);
                e.shutdown().unwrap();
            }
        }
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
    stores(&t, &mut e);
    e.shutdown().unwrap();
}

/// More names than one run alone teaches. The second run asks for them again.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn many_names_in_a_folder_with_a_fixed_name_are_inputs_after_two_runs() {
    let body = format!(
        "const d='tmp';{}fs.rmSync(d,{{recursive:true}});",
        looks(&["{if(fs.existsSync(p))throw Error('found')}"], 30)
            .replace("try{f(d+'/none'+n)}catch{}", "f(d+'/none'+n)")
            .replace("fs.mkdirSync", "fs.existsSync(d)||fs.mkdirSync")
    );
    let t = Scratch::new("own-names-fixed");
    let mut e = start(&t, "tmp/\n", &[], &[], &body);
    saves(&mut e);
    edit(&t, &mut e, 0);
    saves(&mut e);
    let tmp = t.0.join("repo/tmp");
    follows(
        &mut e,
        true,
        || {
            fs::create_dir(&tmp).unwrap();
            fs::write(tmp.join("none29"), "").unwrap();
        },
        || fs::remove_dir_all(&tmp).unwrap_or_default(),
    );
    e.shutdown().unwrap();
}
