//! Somebody repairs the setup while it starts, and it has changed files itself
//! before. Neither the repair nor a request may be lost then.
use super::*;

const WORKS: &str = "export default ()=>{};";

/// Fails after a second while the import says no, `.env` has no `here` and `up` is
/// not there. The mode says what it writes first.
fn breaks() -> String {
    "import ready from './health.mjs';import fs from 'node:fs';
export default async()=>{
const mode=fs.readFileSync('../mode','utf8');
fs.appendFileSync('../starts',mode+'\\n');
if(mode.includes('log'))fs.appendFileSync('log.txt','x');
if(mode.includes('module'))fs.writeFileSync('made.mjs','export const at='+Date.now());
if(mode==='import')fs.writeFileSync('health.mjs','export default false;//'+Date.now());
if(mode==='env')fs.writeFileSync('.env','VITE_AT='+Date.now());
await new Promise(r=>setTimeout(r,1000));
if(ready||fs.existsSync('../up')||fs.readFileSync('.env','utf8').includes('here'))return;
throw new Error('the database is away');
};"
    .into()
}
fn config(setups: &str) -> String {
    format!(
        "export default {{test:{{cache:false,include:['t*.test.mjs'],globalSetup:[{setups}]}}}};"
    )
}

/// All passed. Then `broken` of its two setups fails, in its first start now.
fn broken(name: &str, mode: &str, broken: &str) -> Setup {
    let mut s = Setup::new(name, ORDINARY, mode);
    fs::write(s.t.0.join("up"), "").unwrap();
    s.all_current();
    s.settles();
    fs::remove_file(s.t.0.join("up")).unwrap();
    fs::remove_file(s.t.0.join("starts")).unwrap();
    s.t.write(".env", "VITE_WORD=away");
    s.t.write("health.mjs", "export default false;");
    for path in ["global.mjs", "second.mjs"] {
        let text = if path == broken {
            breaks()
        } else {
            WORKS.into()
        };
        s.t.write(path, &text);
    }
    s.edit(
        "vitest.config.mjs",
        &config("'./global.mjs','./second.mjs'"),
    );
    s.begins(1);
    s
}

/// The first repair is none. The second one comes during the start for it.
fn repaired_by(name: &str, setup: &str, path: &str, text: &str) {
    for mode in ["log", "module"] {
        let mut s = broken(&format!("{name}-{mode}"), mode, setup);
        s.edit("other.mjs", "export default 1;");
        s.edit(".env", "VITE_WORD=gone");
        s.begins(2);
        s.edit("other.mjs", "export default 2;");
        let told = s.told;
        s.edit(path, text);
        s.edit("other.mjs", "export default 3;");
        s.all_current();
        // The start that the repair overtook is over, and one more is on its way.
        assert_eq!(s.told, told, "{mode}");
        s.e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_repair_of_the_setup_during_its_start_is_not_lost() {
    repaired_by("repair-first", "global.mjs", "global.mjs", WORKS);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_repair_of_the_second_setup_is_not_lost() {
    repaired_by("repair-second", "second.mjs", "second.mjs", WORKS);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_repair_of_what_a_setup_imports_is_not_lost() {
    let up = "export default true;";
    repaired_by("repair-import", "second.mjs", "health.mjs", up);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_repair_of_the_configuration_is_not_lost() {
    let fixed = config("'./second.mjs'");
    repaired_by("repair-config", "global.mjs", "vitest.config.mjs", &fixed);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_repair_of_the_env_file_is_not_lost() {
    repaired_by("repair-env", "global.mjs", ".env", "VITE_WORD=here");
}

/// The reason goes away outside the worktree. Nothing tells of it but a request.
fn asked_after(starts: usize, mode: &str) {
    let mut s = broken(&format!("repair-asked-{mode}"), mode, "global.mjs");
    s.edit("other.mjs", "export default 1;");
    for _ in 0..starts * 5 + 5 {
        s.e.reconcile();
        s.wait(300);
    }
    assert_eq!((s.starts(), s.current()), (starts, 0), "{mode}");
    assert_eq!(s.told, 1, "the last one says why the files wait: {mode}");
    s.mode("nothing");
    fs::write(s.t.0.join("up"), "").unwrap();
    s.ask(8);
    s.all_current();
    assert_eq!(s.starts(), starts + 1, "{mode}");
    s.e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_file_that_somebody_asks_for_starts_whatever_the_setup_wrote() {
    asked_after(1, "log");
    asked_after(1, "module");
}
/// Each start looks like somebody's repair, and that ends.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_setup_that_writes_what_it_imports_ends_and_starts_for_a_request() {
    asked_after(5, "import");
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_setup_that_writes_its_env_file_ends_and_starts_for_a_request() {
    asked_after(5, "env");
}
