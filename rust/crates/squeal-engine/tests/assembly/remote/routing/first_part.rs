//! 032-560: a pool that no work had woken starts its listing at the edit.
use super::*;
use squeal_engine::assembly::Standing;
use squeal_scheduler::Kind;

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_lane_that_an_edit_wakes_runs_the_edits_own_test_before_it_lists_the_rest() {
    first_part(false);
}
/// Its files were listed here for the results that are stored already.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_first_part_after_a_listing_without_the_lane() {
    first_part(true);
}

/// A dormant lane, and ten tests of `n.mjs`.
fn dormant(name: &str, listed: bool) -> (Scratch, WorktreeEngine, Vec<String>) {
    let t = Scratch::new(name);
    let importers: Vec<_> = (0..9).map(|n| format!("c{n:02}.test.mjs")).collect();
    let mut files = importers.clone();
    files.push("n.test.mjs".into());
    for name in &files {
        t.write(
            name,
            "import './n.mjs';import test from 'node:test';test('works',()=>{})",
        );
    }
    t.write("n.mjs", "export default 1;");
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
    t.write(
        "squeal.config.json",
        r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"baseline":{"onStart":"lookup-only"},"coverage":{"enabled":false}}"#,
    );
    let git = |args: &[&str]| {
        let mut git = Command::new("git");
        let git = git.args(["-c", "user.name=T", "-c", "user.email=t@example.org"]);
        let out = git
            .args(args)
            .current_dir(t.0.join("repo"))
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
    };
    // Changed code at the start would wake the lane.
    git(&["add", "."]);
    git(&["commit", "-qm", "base"]);
    let names = |files: &[String]| Value::Array(files.iter().map(|f| f.as_str().into()).collect());
    let peer = object! {"files"=>names(&files),"imports"=>true,"trace"=>true,"answers"=>1,"graph"=>object!{"n.mjs"=>names(&files)}};
    let entry = object! {"target"=>"box","runners"=>"all","planning"=>"remote","whenLost"=>"not-run","lanes"=>"all","environmentMode"=>if listed {"match-local"} else {"remote-key"},"start"=>"on-demand","listWhenDormant"=>listed,"diskCheck"=>object!{"enabled"=>false}};
    let mut reg = t.reg();
    reg.whole_listing = 3;
    let mut e = configured(&t, entry, peer, None, reg);
    until(|| {
        pump(&mut e, 0);
        e.ledger().head().is_some() && (!listed || e.status().files.len() == files.len())
    });
    assert!(e.remote().unwrap().dormant());
    (t, e, importers)
}

fn first_part(listed: bool) {
    let (t, mut e, importers) = dormant("first", listed);
    t.write("n.mjs", "export default 2;");
    e.reconcile();
    let mut tiers = vec![];
    let mut kind = None;
    until(|| {
        kind = e.active_tier().map(|t| t.kind).or(kind);
        if tiers.is_empty() && e.partial_inventory() {
            let view = e.status_view();
            assert!(!view.control().ready && view.refining());
            assert_eq!(view.control().standing, Standing::No);
            assert!(e.status().files.iter().all(|f| f.file.path == "n.test.mjs"));
        }
        if let Some(batch) = pump(&mut e, 0) {
            let mut paths: Vec<_> = batch.files.into_iter().map(|r| r.file.path).collect();
            paths.sort();
            // The listing of the rest cannot have been answered yet.
            let first = tiers.is_empty();
            assert_eq!(e.partial_inventory(), first, "{paths:?}");
            tiers.push((kind, paths));
        }
        e.control().ready && e.status().files.iter().take(4).all(|f| f.current)
    });
    assert_eq!(tiers[0], (Some(Kind::Edit), vec!["n.test.mjs".into()]));
    // The lane is still asked what the edit reaches: the edit's own files and
    // the shortest importers are its work, and the first part is not run again.
    let mut own: Vec<_> = tiers[1..]
        .iter()
        .filter(|t| t.0 == Some(Kind::Edit))
        .collect();
    let own: Vec<_> = own.drain(..).flat_map(|t| t.1.clone()).collect();
    assert_eq!(own, importers[..4]);
    assert_eq!(e.status().files.len(), 10);
    e.shutdown().unwrap();
}

/// 032-715. A lane lists the rest for seconds, on a large repository.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_first_part_answers_until_its_lane_says_something_else_of_it() {
    let cases = [
        ("same", None),
        // Another configuration, or no such file, without an edit here.
        ("resolved", Some(("resolved", "{\"other\":1}"))),
        ("unlisted", Some(("unlisted", "n.test.mjs"))),
        ("elsewhere", Some(("unlisted", "c05.test.mjs"))),
    ];
    for (name, change) in cases {
        let (t, mut e, _) = dormant(name, false);
        t.write("n.mjs", "export default 2;");
        e.reconcile();
        until(|| pump(&mut e, 0).is_some());
        assert_eq!(e.control().first, Standing::Yes, "{name}");
        // The walk of another file keeps the listing of the rest open.
        fs::write(t.0.join("hold-c00.test.mjs"), "").unwrap();
        if let Some((file, text)) = change {
            fs::write(t.0.join(file), text).unwrap();
        }
        let answers = matches!(name, "same" | "elsewhere");
        let walks = || {
            fs::read_to_string(t.0.join("calls"))
                .unwrap()
                .matches("closure")
                .count()
        };
        let before = walks();
        until(|| {
            pump(&mut e, 0);
            walks() > before + 1
        });
        assert!(e.partial_inventory(), "{name}");
        let end = Instant::now() + Duration::from_secs(5);
        let mut answer = None;
        until(|| {
            answer = e.poll_confirm_named(1_000, end).unwrap();
            answer.is_some()
        });
        assert_eq!(answer, Some(answers), "{name}");
        let current =
            |f: squeal_engine::assembly::FileView<'_>| f.current.then(|| f.path.to_owned());
        let current: Vec<_> = e.named_view().files().filter_map(current).collect();
        assert_eq!(current == ["n.test.mjs"], answers, "{name}: {current:?}");
        // Another scan of the same lane does not take that back.
        e.reconcile();
        pump(&mut e, 0);
        assert!(answers || e.control().first == Standing::No, "{name}");
        fs::remove_file(t.0.join("hold-c00.test.mjs")).unwrap();
        until(|| {
            pump(&mut e, 0);
            e.control().ready
        });
        e.shutdown().unwrap();
    }
}
