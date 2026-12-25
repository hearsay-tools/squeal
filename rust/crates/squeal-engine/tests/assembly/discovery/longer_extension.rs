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
