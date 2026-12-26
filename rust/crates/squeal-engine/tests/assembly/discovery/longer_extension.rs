//! 032-700. `./foo` means foo.web.mjs before foo.mjs here. A running Vitest
//! must hear of the longer name when it comes, goes and is given.
use super::*;

/// Everything has run at its key; what `foo.test.mjs` imported, and its key.
fn settled(t: &Scratch, e: &mut WorktreeEngine) -> (String, String) {
    let start = Instant::now();
    until(|| {
        let late = start.elapsed() > Duration::from_secs(11);
        assert!(!late, "{:?}", e.status());
        pump(e, busy::now());
        let s = e.status();
        s.ready && !s.running && s.files.len() == 1 && s.files.iter().all(|f| f.current)
    });
    let seen = fs::read_to_string(t.0.join("seen")).unwrap();
    (seen, e.status().files.remove(0).key)
}

/// Its name, what it does, and what the import means then.
type Step = (&'static str, fn(&Scratch), &'static str);

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_file_with_a_longer_extension_moves_the_import() {
    let t = Scratch::new("longer");
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
    install(&t);
    t.write(
        "squeal.config.json",
        r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#,
    );
    t.write(
        "vitest.config.mjs",
        "export default {resolve:{extensions:['.web.mjs','.mjs']},
  test:{cache:false,include:['*.test.mjs'],maxWorkers:2}};",
    );
    t.write("foo.mjs", "export default 'short';");
    t.write("bar.web.mjs", "export default 'moved';");
    t.write(
        "foo.test.mjs",
        "import {it} from 'vitest';import {writeFileSync} from 'node:fs';
import v from './foo';it('x',()=>writeFileSync('../seen',v));",
    );
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let host = |e: &WorktreeEngine| e.status().hosts[0];
    let (seen, _) = settled(&t, &mut e);
    assert_eq!(seen, "short");
    let running = host(&e);
    let steps: [Step; 4] = [
        (
            "created",
            |t| t.write("foo.web.mjs", "export default 'long';"),
            "long",
        ),
        (
            "deleted",
            |t| fs::remove_file(t.0.join("repo/foo.web.mjs")).unwrap(),
            "short",
        ),
        (
            "renamed to it",
            |t| fs::rename(t.0.join("repo/bar.web.mjs"), t.0.join("repo/foo.web.mjs")).unwrap(),
            "moved",
        ),
        (
            "renamed from it",
            |t| fs::rename(t.0.join("repo/foo.web.mjs"), t.0.join("repo/bar.web.mjs")).unwrap(),
            "short",
        ),
    ];
    for (what, change, want) in steps {
        let before = e.status().revision;
        change(&t);
        e.reconcile();
        busy::settle(&mut e, before);
        let (seen, key) = settled(&t, &mut e);
        assert_eq!(seen, want, "{what}");
        assert_eq!(host(&e), running, "{what}: the same runner");
        let mut fresh = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        assert_eq!(settled(&t, &mut fresh), (seen, key), "{what}");
        fresh.shutdown().unwrap();
    }
    e.shutdown().unwrap();
}

/// A runner of a release before the marks: this one, its environments without them.
fn unmarked(t: &Scratch) -> PathBuf {
    let real = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../plugins/claude-code/dist/cli/squeal.mjs"
    );
    let cli = t.0.join("squeal.mjs");
    let body = r#"const write=process.stdout.write.bind(process.stdout);
process.stdout.write=(text,...rest)=>write(String(text).replace(/\\"(longerExtensions|leadsImports|repeatsSetup)\\":true,/g,''),...rest);
process.argv[1]='REAL';await import('REAL');"#;
    fs::write(&cli, body.replace("REAL", real)).unwrap();
    cli
}

/// The same tree under such a release, this one, that one again and this one
/// again, each with what the one before it stored: how often the test had run
/// by then, and its key.
fn updated(name: &str, resolve: &str, test: &str) -> [(usize, String); 4] {
    let t = Scratch::new(name);
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
    install(&t);
    t.write(
        "squeal.config.json",
        r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#,
    );
    t.write(
        "vitest.config.mjs",
        &format!(
            "export default {{{resolve}test:{{{test}cache:false,include:['*.test.mjs'],maxWorkers:2}}}};"
        ),
    );
    t.write("setup.mjs", "");
    t.write(
        "foo.test.mjs",
        "import {it} from 'vitest';import {appendFileSync} from 'node:fs';
it('x',()=>appendFileSync('../seen','x'));",
    );
    let unmarked = unmarked(&t);
    let mut seed = Seed::default();
    [0, 1, 2, 3].map(|at| {
        let mut reg = match at % 2 {
            0 => t.reg_cli("/usr/bin/git".into(), unmarked.clone()),
            _ => t.reg(),
        };
        reg.incarnation = format!("start-{at}");
        let mut e = WorktreeEngine::start(reg, std::mem::take(&mut seed), 0).unwrap();
        let (seen, key) = settled(&t, &mut e);
        seed = crate::owed::seed_of(&e, true);
        e.shutdown().unwrap();
        (seen.len(), key)
    })
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_pass_from_before_the_mark_is_not_current_with_a_longer_extension() {
    let resolve = "resolve:{extensions:['.web.mjs','.mjs']},";
    let [old, new, back, again] = updated("marked", resolve, "");
    assert_ne!(old.1, new.1);
    assert_eq!((&back.1, &again.1), (&old.1, &new.1));
    // The engine starts with the last result alone, so each start runs it. A
    // result of the other release is never the one it finds.
    assert_eq!([old.0, new.0, back.0, again.0], [1, 2, 3, 4]);
}

/// Row 032-718, alike: settings that can lead an import to any file.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_pass_from_before_the_mark_is_not_current_where_settings_lead_imports() {
    let [old, new, back, again] = updated("led", "resolve:{tsconfigPaths:true},", "");
    assert_ne!(old.1, new.1);
    assert_eq!((&back.1, &again.1), (&old.1, &new.1));
    assert_eq!([old.0, new.0, back.0, again.0], [1, 2, 3, 4]);
}

/// Row 032-788, alike: a setup file that ran for the first test file of a worker
/// only, so another one can have passed without its hooks.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_pass_from_before_the_mark_is_not_current_where_workers_repeat_a_setup_file() {
    let test = "isolate:false,setupFiles:['./setup.mjs'],";
    let [old, new, back, again] = updated("repeats", "", test);
    assert_ne!(old.1, new.1);
    assert_eq!((&back.1, &again.1), (&old.1, &new.1));
    assert_eq!([old.0, new.0, back.0, again.0], [1, 2, 3, 4]);
}

/// Nobody else pays for them.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_pass_stays_current_without_a_mark() {
    for (name, resolve, test) in [
        ("none", "", ""),
        ("usual", "resolve:{extensions:['.mjs','.ts']},", ""),
        ("folder", "resolve:{alias:{'@':'/x/src'}},", ""),
        ("isolated", "", "setupFiles:['./setup.mjs'],"),
        ("shared", "", "isolate:false,"),
        ("vm", "", "pool:'vmThreads',setupFiles:['./setup.mjs'],"),
    ] {
        let starts = updated(name, resolve, test);
        assert!(starts.iter().all(|s| *s == starts[0]), "{name}: {starts:?}");
        assert_eq!(starts[0].0, 1);
    }
}
