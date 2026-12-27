
/// TEMPORARY (032-1051): a start with nothing changed, `node_modules` linked or not.
#[test]
#[ignore = "a measurement"]
fn linked_restart() {
    let mut shown = 0;
    for fresh in 0..16 {
        let link = true;
        let pause = fresh % 2 * 1500;
        let repo = project();
        let shared = if link { repo.runtime.join("shared") } else { repo.root.join("node_modules") };
        let dep = shared.join("dep");
        fs::create_dir_all(&dep).unwrap();
        fs::write(dep.join("index.js"), "export default 1;").unwrap();
        fs::write(dep.join("package.json"), r#"{"name":"dep","version":"1.0.0","type":"module"}"#).unwrap();
        fs::write(shared.join(".package-lock.json"), r#"{"packages":{"node_modules/dep":{"version":"1.0.0"}}}"#).unwrap();
        if link {
            std::os::unix::fs::symlink(&shared, repo.root.join("node_modules")).unwrap();
        }
        fs::write(repo.root.join(".gitignore"), "node_modules\n").unwrap();
        fs::write(repo.root.join("a.test.mjs"), "import test from 'node:test'; import n from 'dep'; test('a',()=>{if(n!==1)throw Error('wrong')});").unwrap();
        let ask = ["status", "--wait", "20000", "a.test.mjs"];
        assert_eq!(say(&mut repo.cli(), &["start"]).0, Some(0));
        assert_eq!(say(&mut repo.cli(), &ask).0, Some(0));
        std::thread::sleep(std::time::Duration::from_millis(pause));
        let rows = |sql: &str| {
            let db = rusqlite::Connection::open(repo.root.join(".git/squeal/store.sqlite")).unwrap();
            let mut q = db.prepare(sql).unwrap();
            let n = q.column_count();
            let all = q.query_map([], |r| {
                Ok((0..n).map(|i| match r.get_ref(i).unwrap() {
                    rusqlite::types::ValueRef::Text(t) => String::from_utf8_lossy(t).into_owned(),
                    v => format!("{v:?}"),
                }).collect::<Vec<_>>().join(" "))
            });
            all.unwrap().map(|r| r.unwrap()).collect::<Vec<_>>()
        };
        for (round, how) in ["stop", "kill", "stop"].into_iter().enumerate() {
            let state = "SELECT path,key,pending,revision FROM test_file_keys UNION ALL SELECT key,substr(value,1,900),NULL,NULL FROM meta WHERE key NOT LIKE '%schema%'";
            let before = (rows("SELECT * FROM runs"), rows(state));
            if how == "stop" {
                assert_eq!(say(&mut repo.cli(), &["stop"]).0, Some(0));
            } else {
                let (layout, owner) = repo.ready();
                let pid = call(&layout, &owner, Request::Stats)["pid"].as_i64().unwrap();
                Command::new("kill").args(["-9", &pid.to_string()]).status().unwrap();
                while std::path::Path::new(&format!("/proc/{pid}/exe")).exists() {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            }
            let stopped = (rows("SELECT * FROM runs"), rows(state));
            let (_, text) = say(&mut repo.cli(), &["start"]);
            let why = say(&mut repo.cli(), &["why", "a.test.mjs"]).1;
            std::thread::sleep(std::time::Duration::from_millis(300));
            assert_eq!(say(&mut repo.cli(), &ask).0, Some(0));
            let after = (rows("SELECT * FROM runs"), rows(state));
            let known = text.lines().find(|l| l.starts_with("Known")).unwrap_or("-").to_owned();
            println!(
                "LINKED pause={pause} round={round} {how}: runs {}/{}/{} | {known}",
                before.0.len(), stopped.0.len(), after.0.len()
            );
            if (!known.contains("all 1 test file current") || after.0.len() != before.0.len()) && shown < 3 {
                shown += 1;
                println!("DETAIL pause={pause} round={round}\n{text}\nWHY {why}\nBEFORE {before:#?}\nSTOPPED {stopped:#?}\nAFTER {after:#?}");
                let logs = Command::new("sh").args(["-c", "find .git/squeal -name '*.log' | xargs tail -n 60"]).current_dir(&repo.root).output().unwrap();
                println!("{}\nENDDETAIL", String::from_utf8_lossy(&logs.stdout));
            }
        }
        assert_eq!(say(&mut repo.cli(), &["stop"]).0, Some(0));
    }
}
