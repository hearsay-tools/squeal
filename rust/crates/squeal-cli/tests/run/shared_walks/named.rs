//! 032-1413. An import leads elsewhere after a commit that no daemon saw, and no file
//! of the old list changed.
use super::*;

/// `../rates` is a folder whose manifest leads out of it, until `rates.mjs` comes.
#[test]
#[ignore = "requires pnpm install"]
fn a_new_file_that_takes_an_import_over_is_found_by_the_next_daemon() {
    let r = Repo::new();
    r.only_vitest("globals:false", "");
    for folder in ["rates", "lib", "tests"] {
        fs::create_dir(r.root.join(folder)).unwrap();
    }
    for (path, text) in [
        (
            "vitest.config.mjs",
            "export default {test:{cache:false,include:['tests/*.test.mjs'],maxWorkers:1}};",
        ),
        (
            "rates/package.json",
            r#"{"name":"rates","main":"../lib/defaults.mjs"}"#,
        ),
        ("lib/defaults.mjs", "export default 1;"),
        ("lib/price.mjs", "export {default} from '../rates';"),
        (
            "tests/invoice.test.mjs",
            "import {test,expect} from 'vitest';import price from '../lib/price.mjs';test('invoice',()=>expect(price).toBe(1));",
        ),
        (
            "tests/control.test.mjs",
            "import {test} from 'vitest';test('control',()=>{});",
        ),
    ] {
        r.put(path, text);
    }
    let commit = || {
        let user = ["-c", "user.name=T", "-c", "user.email=t@example.org"];
        for args in [
            &["add", "-A"][..],
            &[&user[..], &["commit", "-qm", "x"]].concat(),
        ] {
            assert!(r.cmd("git").args(args).status().unwrap().success());
        }
    };
    commit();
    let _ = fs::remove_dir_all(r.root.join("node_modules"));
    packages(&r.root);
    let squeal = r.root.join(".git/squeal");
    let run = ["run", "--all", "--wait", "60000"];
    let (code, said) = cli(&r, &r.root, &run);
    assert_eq!(code, Some(0), "{said}");
    until(|| logs(&squeal).contains("of 2 marked as made here"));
    assert_eq!(cli(&r, &r.root, &["stop"]).0, Some(0));
    r.put("rates.mjs", "export default 2;");
    commit();
    assert_eq!(cli(&r, &r.root, &["start"]).0, Some(0));
    let invoice = "tests/invoice.test.mjs";
    let asked = |name: &str, code: i32| {
        let ask = ["status", "--wait", "30000", name];
        let (now, said) = cli(&r, &r.root, &ask);
        assert_eq!(now, Some(code), "{name}: {said} {}", logs(&squeal));
    };
    for (name, code) in [
        (invoice, 1),
        ("lib/price.mjs", 1),
        ("rates.mjs", 1),
        ("tests/control.test.mjs", 0),
    ] {
        asked(name, code);
    }
    // At rest too, and for a request to run.
    std::thread::sleep(Duration::from_secs(1));
    asked(invoice, 1);
    let run = ["run", "tests", invoice, "--wait", "30000"];
    let (code, said) = cli(&r, &r.root, &run);
    assert_eq!(code, Some(1), "{said} {}", logs(&squeal));
}
