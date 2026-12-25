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

/// A runner of a release before the mark: this one, its environments without it.
fn unmarked(t: &Scratch) -> PathBuf {
    let real = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../plugins/claude-code/dist/cli/squeal.mjs"
    );
    let cli = t.0.join("squeal.mjs");
    let body = r#"const write=process.stdout.write.bind(process.stdout);
process.stdout.write=(text,...rest)=>write(String(text).replace(/\\"longerExtensions\\":true,/g,''),...rest);
process.argv[1]='REAL';await import('REAL');"#;
    fs::write(&cli, body.replace("REAL", real)).unwrap();
    cli
}

/// A pass that such a release stored, then this one on the same tree: how
/// often the test ran, and whether its key stayed.
fn updated(name: &str, resolve: &str) -> (usize, bool) {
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
            "export default {{{resolve}test:{{cache:false,include:['*.test.mjs'],maxWorkers:2}}}};"
        ),
    );
    t.write(
        "foo.test.mjs",
        "import {it} from 'vitest';import {appendFileSync} from 'node:fs';
it('x',()=>appendFileSync('../seen','x'));",
    );
    let old = t.reg_cli("/usr/bin/git".into(), unmarked(&t));
    let mut e = WorktreeEngine::start(old, Seed::default(), 0).unwrap();
    let (_, key) = settled(&t, &mut e);
    let seed = crate::owed::seed_of(&e, true);
    e.shutdown().unwrap();
    let mut reg = t.reg();
    reg.incarnation = "updated".into();
    let mut e = WorktreeEngine::start(reg, seed, 0).unwrap();
    let (seen, now) = settled(&t, &mut e);
    e.shutdown().unwrap();
    (seen.len(), now == key)
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_pass_from_before_the_mark_is_not_current_with_a_longer_extension() {
    let resolve = "resolve:{extensions:['.web.mjs','.mjs']},";
    assert_eq!(updated("marked", resolve), (2, false));
}

/// Nobody else pays for it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_pass_stays_current_without_a_longer_extension() {
    assert_eq!(updated("none", ""), (1, true));
    let resolve = "resolve:{extensions:['.mjs','.ts']},";
    assert_eq!(updated("usual", resolve), (1, true));
}
