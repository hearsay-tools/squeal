//! 032-1196. The test writes a module or a file that Git neither ignores nor
//! tracks, and then loads it. Stable says nothing either of a module that the test
//! imports by a plain name: no report says who wrote that.
use super::*;

const WRITE: &str =
    "fs.mkdirSync('gen',{recursive:true});fs.writeFileSync('gen/m.mjs','export const value=1;');";
/// Only a run tells what this one loads.
const COMPUTED: &str =
    "const p='/gen/m.mjs';const{value}=await import(/* @vite-ignore */ process.cwd()+p);";
const DATA: &str = "const value=fs.readFileSync('gen/m.mjs','utf8').length;";
const FAILS: &str = "if(value)throw Error('broken');";

fn project(t: &Scratch, tracked: &[&str], body: &str) -> WorktreeEngine {
    start(t, "out/\n", tracked, &["gen/old", "src"], body)
}

fn body(parts: &[&str]) -> String {
    parts.concat()
}

/// Runs until it rests. The decisions, and whether the last one told a failure.
fn all(e: &mut WorktreeEngine) -> (Vec<Decision>, bool) {
    let mut seen = vec![];
    loop {
        let batch = result(e, 0);
        assert_eq!(batch.end, End::Completed);
        seen.push(batch.files[0].decision);
        let file = &e.status().files[0];
        if file.phase == Some(Phase::Unknown) || file.current {
            return (seen, failed(&batch.files[0]));
        }
        assert!(seen.len() < 4, "{seen:?}");
    }
}

/// Close the gate and start the test anew with this body.
fn again(t: &Scratch, e: &mut WorktreeEngine, body: &str) {
    let _ = fs::remove_file(t.0.join("entered"));
    fs::write(t.0.join("gate"), "").unwrap();
    spec(t, "a.test.mjs", &format!("{body}/*edited*/"));
    e.reconcile();
    paused(t, e);
    look(e);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn its_failure_is_told_before_and_after_an_edit() {
    for load in [COMPUTED, DATA] {
        println!("{load}");
        let t = Scratch::new("module");
        let text = body(&[WRITE, load, "await pause();", FAILS]);
        let mut e = project(&t, &[], &text);
        let (seen, fails) = all(&mut e);
        assert!(fails && seen.last() == Some(&Decision::Seen), "{seen:?}");
        // The name is an input now, so a look in the run finds that it moved.
        again(&t, &mut e, &text);
        fs::remove_file(t.0.join("gate")).unwrap();
        if load == COMPUTED {
            // Vitest heard of it too, and says itself that the run is in doubt.
            let batch = result(&mut e, 0);
            assert_eq!(batch.files[0].decision, Decision::Unstable);
            assert!(!failed(&batch.files[0]));
        }
        let batch = result(&mut e, 0);
        told(&e, &batch);
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn its_pass_is_refused_and_ends_an_old_failure() {
    for load in [COMPUTED, DATA] {
        println!("{load}");
        let t = Scratch::new("module-pass");
        let mut e = project(&t, &[], &body(&[WRITE, load, FAILS]));
        assert!(all(&mut e).1);
        spec(&t, "a.test.mjs", &body(&[WRITE, load]));
        e.reconcile();
        let (seen, told) = all(&mut e);
        assert!(!told && !seen.contains(&Decision::Seen), "{seen:?}");
        let file = &e.status().files[0];
        let states = &file.known.as_ref().unwrap().states;
        assert!(
            !states.iter().any(|s| s.outcome == Outcome::Fail),
            "{states:?}"
        );
        assert!(!file.current);
        e.shutdown().unwrap();
    }
}

/// Another file that Git does not track, which the test only reads.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_beside_it_refuses_the_failure() {
    for load in [COMPUTED, DATA] {
        println!("{load}");
        let t = Scratch::new("module-edit");
        let text = body(&[
            "fs.readFileSync('src');",
            WRITE,
            load,
            "await pause();",
            FAILS,
        ]);
        let mut e = project(&t, &[], &text);
        assert!(all(&mut e).1);
        again(&t, &mut e, &text);
        t.write("src", "edited");
        e.reconcile();
        fs::remove_file(t.0.join("gate")).unwrap();
        let batch = result(&mut e, 0);
        assert!(!failed(&batch.files[0]), "{batch:?}");
        e.shutdown().unwrap();
    }
}

/// The failure can be of what the person wrote in the file of the project.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_file_that_git_tracks_refuses_the_failure() {
    let write = "fs.writeFileSync('gen/m.mjs','export const value='+Date.now());";
    for load in [COMPUTED, DATA] {
        println!("{load}");
        let t = Scratch::new("module-tracked");
        let mut e = project(&t, &["gen/m.mjs"], &body(&[write, load, FAILS]));
        for _ in 0..3 {
            refused(&result(&mut e, 0));
        }
        e.shutdown().unwrap();
    }
}

/// The test read what the person has repaired meanwhile, and wrote the file too.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_repair_of_that_file_during_the_run_ends_the_failure() {
    let text = "const value=fs.readFileSync('gen/old','utf8');fs.writeFileSync('gen/old',value);\
await pause();if(value!=='good')throw Error('broken');";
    let t = Scratch::new("module-repair");
    let mut e = project(&t, &[], text);
    all(&mut e);
    again(&t, &mut e, text);
    t.write("gen/old", "good");
    e.reconcile();
    fs::remove_file(t.0.join("gate")).unwrap();
    for n in 0.. {
        result(&mut e, 0);
        let states = e.status().files[0].known.as_ref().map(|k| k.states.clone());
        println!("{states:?}");
        if !states.is_some_and(|all| all.iter().any(|s| s.outcome == Outcome::Fail)) {
            break;
        }
        assert!(n < 2, "{:?}", e.status().files[0]);
    }
    e.shutdown().unwrap();
}

/// The module has another text than in the run before, and the Vitest that runs on
/// holds the old one.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn the_old_text_of_the_module_fails_nobody() {
    let text = [
        "const want=fs.readFileSync('src','utf8');fs.mkdirSync('gen',{recursive:true});\
fs.writeFileSync('gen/m.mjs','export const value='+JSON.stringify(want));",
        COMPUTED,
        "if(value!==want)throw Error('old');",
    ];
    for ignore in ["out/\n", "gen/\n"] {
        let t = Scratch::new("module-text");
        let mut e = start(&t, ignore, &[], &["src"], &body(&text));
        assert!(!all(&mut e).1);
        for now in ["new", "newer"] {
            t.write("src", now);
            e.reconcile();
            let (seen, fails) = all(&mut e);
            assert!(!fails && !seen.contains(&Decision::Seen), "{now} {seen:?}");
        }
        e.shutdown().unwrap();
    }
}
