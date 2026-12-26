//! 032-699: a comparison that an engine's busy git cut off is no slow one. The
//! next hook with news does not wait to its own end because of it.
use super::*;

/// `x` fails in `fails` of its three tests, and the engine has recorded that by
/// itself. A request for a refresh would measure another comparison.
fn recorded(f: &Fixture, id: &str, fails: usize) {
    let test = |n| {
        let body = if n < fails {
            "throw Error('failed')"
        } else {
            ""
        };
        format!("test('test {n}',()=>{{{body}}});")
    };
    let tests: String = (0..3).map(test).collect();
    let text = format!("import test from 'node:test';{tests}");
    fs::write(f.settings.root.join("x.test.mjs"), text).unwrap();
    wait(|| {
        let request = Request::Status {
            root: f.settings.root.clone(),
            registration: id.into(),
            files: true,
        };
        let v = f.service.dispatch(request, end()).unwrap();
        let file = &v["files"][0];
        v["observation"]["running"].as_bool() == Some(false)
            && looked_again(&v)
            && v["observation"]["ready"].as_bool() == Some(true)
            && file["current"].as_bool() == Some(true)
            && file["known"]["fail"].as_i64() == Some(fails as i64)
    });
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_hook_after_a_wait_for_the_busy_engine_tells_its_failure() {
    // The first hook with news ends its comparison, and that is quick.
    told(1);
}

/// Of a daemon that has just started none has ended.
#[test]
#[ignore = "requires paired Node executables"]
fn a_hook_after_a_first_wait_for_the_busy_engine_tells_its_failure() {
    told(0);
}

/// Three failures. After `quick` of them the engine is busy.
fn told(quick: usize) {
    let (f, id) = live_with(|s| {
        s.git = s.root.parent().unwrap().join("git");
        fs::write(&s.git, GIT).unwrap();
        fs::set_permissions(&s.git, fs::Permissions::from_mode(0o700)).unwrap();
    });
    let busy = format!("{}.busy", f.settings.git.display());
    let start = Origin::Start {
        source: Some("startup".into()),
    };
    lifecycle(&f, Harness::ClaudeCode, "main", start);
    batch(&f, &id).0.expect("the start message");
    recorded(&f, &id, 0);
    batch(&f, &id);
    for fails in [1, 2, 3] {
        recorded(&f, &id, fails);
        if fails > quick {
            fs::write(&busy, "").unwrap();
        }
        let text = batch(&f, &id).0.expect("the failure");
        let recorded = fs::remove_file(&busy).is_ok();
        assert!(text.contains(&format!("test {}", fails - 1)), "{text}");
        assert_eq!(text.contains("Recorded at revision"), recorded, "{text}");
    }
}
