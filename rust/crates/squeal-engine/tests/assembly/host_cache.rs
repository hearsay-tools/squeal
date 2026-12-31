//! 032-1311. A test host of this machine starts with Node's compile cache in
//! Squeal's own folder. Its tests, what they start and the keys see nothing of
//! it, as with 0.1.812.
use super::*;
use squeal_engine::assembly::compile_cache;

/// The real host, which notes what it was started with.
const HOST: &str = "import fs from 'node:fs';import {pathToFileURL} from 'node:url';
const e=process.env;
fs.appendFileSync(`${import.meta.dirname}/hosts`,`${e.NODE_COMPILE_CACHE??'none'} ${e.SQUEAL_OWN_COMPILE_CACHE??'none'}\\n`);
process.argv[1]=bundle;await import(pathToFileURL(bundle));";

/// What a test sees, and what a program that it starts sees.
const TEST: &str = "import fs from 'node:fs';import {execFileSync} from 'node:child_process';import {getCompileCacheDir} from 'node:module';
it('sees',()=>{
  const seen='[process.env.NODE_COMPILE_CACHE,process.env.SQUEAL_OWN_COMPILE_CACHE].map(v=>v??\"none\").join(\" \")';
  const child=execFileSync(process.execPath,['-p',seen],{encoding:'utf8'}).trim();
  fs.writeFileSync('../seen',`${eval(seen)} ${getCompileCacheDir()??'none'}, ${child}`);
});";

struct Seen {
    host: String,
    test: String,
    keys: Vec<(String, String)>,
}

/// One start of an engine in this shell, up to the result of the one test.
fn seen(t: &Scratch, shell: &[(&str, &str)]) -> Seen {
    for name in ["hosts", "seen"] {
        let _ = fs::remove_file(t.0.join(name));
    }
    let cli = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../plugins/claude-code/dist/cli/squeal.mjs"
    );
    let host = t.0.join("host.mjs");
    fs::write(&host, format!("const bundle={cli:?};\n{HOST}")).unwrap();
    let reg = t.reg_as("/usr/bin/git".into(), host, shell);
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    until(|| {
        pump(&mut e, 0);
        let s = e.status();
        assert!(s.problem.is_none(), "{s:?}");
        !s.running && !s.files.is_empty() && s.files.iter().all(|f| f.current)
    });
    let files = e.status().files;
    let keys = files.iter().map(|f| (f.file.path.clone(), f.key.clone()));
    let keys = keys.collect();
    e.shutdown().unwrap();
    let hosts = fs::read_to_string(t.0.join("hosts")).unwrap();
    let mut hosts: Vec<_> = hosts.lines().map(str::to_owned).collect();
    hosts.dedup();
    assert_eq!(hosts.len(), 1, "{hosts:?}");
    Seen {
        host: hosts.remove(0),
        test: fs::read_to_string(t.0.join("seen")).unwrap(),
        keys,
    }
}

/// Both variables are part of the keys here, if anything sees them.
fn project(runner: &str) -> Scratch {
    let t = Scratch::new(if runner == "vitest" { "vitest" } else { "node" });
    let tests = if runner == "vitest" {
        super::discovery::install(&t);
        t.write(
            "vitest.config.mjs",
            "export default {test:{cache:false,include:['a.test.mjs']}};",
        );
        ""
    } else {
        r#""nodeTest":[{"name":"app","include":["a.test.mjs"]}],"#
    };
    let env = r#""env":{"allowlist":["NODE_COMPILE_CACHE","SQUEAL_OWN_COMPILE_CACHE"]}"#;
    t.write(
        "squeal.config.json",
        &format!(r#"{{{tests}{env},"baseline":{{"onStart":"lookup-then-run-missing"}},"coverage":{{"enabled":false}}}}"#),
    );
    t.write(
        "a.test.mjs",
        &format!("import {{it}} from '{runner}';{TEST}"),
    );
    fs::create_dir(t.0.join("home")).unwrap();
    t
}

const NONE: &str = "none none none, none none";

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_host_starts_with_it_and_its_tests_do_not_see_it() {
    for runner in ["vitest", "node:test"] {
        let t = project(runner);
        let home = t.0.join("home");
        let dir = home.join(".cache/squeal/host-cache");
        let with = seen(&t, &[("HOME", home.to_str().unwrap())]);
        assert_eq!(with.host, format!("{} 1", dir.display()), "{runner}");
        assert_eq!(with.test, NONE, "{runner}");
        // Node made its own folder there, and filled it.
        let version = fs::read_dir(&dir).unwrap().next().unwrap().unwrap();
        let files = || fs::read_dir(version.path()).unwrap().count();
        assert!(files() > 0);
        // The clean-up knows every name that this Node gives.
        compile_cache::trim(&dir, 0, || false).unwrap();
        assert_eq!(files(), 0, "{runner}");

        // A folder that is no use costs the cache and nothing else.
        fs::remove_dir_all(home.join(".cache")).unwrap();
        fs::write(home.join(".cache"), "").unwrap();
        let without = seen(&t, &[("HOME", home.to_str().unwrap())]);
        assert_eq!(without.host, "none none", "{runner}");
        assert_eq!(without.test, NONE, "{runner}");
        assert_eq!(with.keys, without.keys, "{runner}");
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_cache_of_the_users_own_stays_as_it_is() {
    let t = project("node:test");
    let (home, own) = (t.0.join("home"), t.0.join("own"));
    let shell = [
        ("HOME", home.to_str().unwrap()),
        ("NODE_COMPILE_CACHE", own.to_str().unwrap()),
    ];
    let user = seen(&t, &shell);
    let own = own.display();
    assert_eq!(user.host, format!("{own} none"));
    assert!(user.test.starts_with(&format!("{own} none {own}")));
    assert!(user.test.ends_with(&format!(", {own} none")));
    assert!(!home.join(".cache").exists());
    let other = seen(&t, &shell[..1]);
    assert_ne!(
        user.keys, other.keys,
        "it is not keyed, so this proves nothing"
    );
}

/// It runs before Squeal hides the cache, and could hand the folder on.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_preload_of_the_user_finds_no_cache() {
    let t = project("node:test");
    let home = t.0.join("home");
    let (preload, found) = (t.0.join("preload.cjs"), t.0.join("found"));
    let text = "require('fs').appendFileSync(FOUND,`${require('module').getCompileCacheDir()??'none'}\\n`)";
    fs::write(&preload, text.replace("FOUND", &format!("{found:?}"))).unwrap();
    let start = |options: &str| {
        let shell = [("HOME", home.to_str().unwrap()), ("NODE_OPTIONS", options)];
        seen(&t, &shell)
    };
    let with = start(&format!("--no-warnings --require={}", preload.display()));
    assert_eq!((&*with.host, &*with.test), ("none none", NONE));
    let found = fs::read_to_string(found).unwrap();
    assert!(
        !found.is_empty() && found.lines().all(|line| line == "none"),
        "{found}"
    );
    // Another option is no reason.
    assert!(
        start("--no-warnings")
            .host
            .ends_with("/squeal/host-cache 1")
    );
}
