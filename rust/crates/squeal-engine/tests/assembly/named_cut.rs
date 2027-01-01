//! 032-1353. The run of a named check gives way to an edit of what it still
//! runs, as a run without the check does.
use super::scratch::{project, spec};
use super::*;

/// `b` waits as long as a file is there, and nobody removes it. `a` ends.
fn an_edit_cuts(check: &str, there: bool) {
    let t = Scratch::new("named-cut");
    project(&t, "", &[], &[], "fs.appendFileSync('DIR/a','x')");
    t.write(
        "squeal.config.json",
        &format!(
            r#"{{"checks":[{check}],"baseline":{{"onStart":"lookup-then-run-missing"}},"coverage":{{"enabled":false}}}}"#
        ),
    );
    let dir = t.0.to_str().unwrap().to_owned();
    spec(
        &t,
        "a.test.mjs",
        &format!("fs.appendFileSync('{dir}/a','x')"),
    );
    spec(
        &t,
        "b.test.mjs",
        &format!(
            "fs.writeFileSync('{dir}/entered','');while(fs.existsSync('{dir}/gate'))await new Promise(r=>setTimeout(r,10))"
        ),
    );
    fs::write(t.0.join("gate"), "").unwrap();
    let mut e = if there {
        remote::loopback(&t, "vitest", "remote")
    } else {
        WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap()
    };
    let clock = Instant::now();
    let pumps = |e: &mut WorktreeEngine| pump(e, clock.elapsed().as_millis() as u64);
    until_in(30, || {
        pumps(&mut e);
        t.0.join("entered").exists() && t.0.join("a").exists()
    });
    // The worker says that `a` has ended a moment after its body.
    let since = Instant::now();
    until(|| {
        pumps(&mut e);
        since.elapsed() > Duration::from_millis(500)
    });
    spec(&t, "b.test.mjs", "");
    let since = Instant::now();
    until_in(15, || {
        pumps(&mut e);
        let s = e.status();
        s.files.len() == 2 && s.files.iter().all(|f| f.current)
    });
    println!("{check} {there}: {:?}", since.elapsed());
    for f in e.status().files {
        assert_eq!(f.known.unwrap().states[0].outcome, Outcome::Pass);
    }
    // A machine can ask for the tree once more, and `a` runs with it again.
    if !there {
        assert_eq!(fs::read_to_string(t.0.join("a")).unwrap(), "x");
    }
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_cuts_the_run_of_a_named_check() {
    an_edit_cuts(r#"{"name":"suite","runner":"vitest","at":"edit"}"#, false);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_cuts_the_run_of_a_named_check_there() {
    an_edit_cuts(r#"{"name":"suite","runner":"vitest","at":"edit"}"#, true);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_cuts_a_run_without_a_named_check_there() {
    an_edit_cuts("", true);
}
/// How it always was.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_cuts_a_run_without_a_named_check() {
    an_edit_cuts("", false);
}
