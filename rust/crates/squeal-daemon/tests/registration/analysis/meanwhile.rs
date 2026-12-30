//! 032-1225: other files are written all the time while oxlint works.
use super::*;

/// Each lint call takes a second.
const TOOL: &str = r#"import { appendFileSync } from "node:fs";
const args = process.argv.slice(2);
const names = args.includes("--") ? args.slice(args.indexOf("--") + 1) : [];
if (args.includes("--print-config")) console.log("{}");
else if (args.includes("--debug")) console.log(names.join("\n"));
else {
  appendFileSync("../starts", names.length + "\n");
  Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 1000);
  console.log(JSON.stringify({ number_of_files: names.length, diagnostics: [] }));
}
"#;
const FILES: usize = 48;

#[test]
#[ignore = "requires paired Node executables"]
fn a_backlog_ends_while_another_file_is_written_five_times_a_second() {
    let repo = Repo::live("import test from 'node:test';test('works',()=>{});", false);
    let root = &repo.root;
    let config = root.join("squeal.config.json");
    let text = fs::read_to_string(&config).unwrap();
    let lint = r#"{"lint":{"enabled":true,"tools":["oxlint"],"include":["src/*.js"]},"#;
    fs::write(&config, text.replacen('{', lint, 1)).unwrap();
    let tool = root.join("node_modules/oxlint");
    fs::create_dir_all(&tool).unwrap();
    fs::write(
        tool.join("package.json"),
        r#"{"version":"1.65.0","bin":"cli.mjs"}"#,
    )
    .unwrap();
    fs::write(tool.join("cli.mjs"), TOOL).unwrap();
    fs::write(root.join("package.json"), "{}").unwrap();
    fs::write(root.join(".oxlintrc.json"), r#"{"rules":{}}"#).unwrap();
    fs::write(root.join("note.txt"), "").unwrap();
    fs::create_dir(root.join("src")).unwrap();
    for i in 0..FILES {
        fs::write(root.join(format!("src/f{i:02}.js")), format!("{i};")).unwrap();
    }
    let keys = || {
        writer::snapshot(&repo.scratch, StoreKind::Lint, |tx| {
            tx.prepare("SELECT judged_key FROM states WHERE outcome='pass'")?
                .query_map([], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<std::collections::HashSet<_>>>()
        })
        .unwrap()
    };
    let (pool, _) = single_slot(&repo);
    let h = pool.start(settings(root)).unwrap();
    h.refresh(false, end()).unwrap();
    wait(|| keys().len() == FILES);
    let old = keys();
    fs::write(root.join(".oxlintrc.json"), r#"{"rules":{"eqeqeq":"off"}}"#).unwrap();
    let began = std::time::Instant::now();
    let mut n = 0;
    while keys().difference(&old).count() < FILES {
        let starts = fs::read_to_string(root.with_file_name("starts")).unwrap();
        assert!(
            began.elapsed().as_secs() < 45,
            "{} of {FILES} after {n} writes, calls {:?}",
            keys().difference(&old).count(),
            starts.lines().collect::<Vec<_>>()
        );
        n += 1;
        fs::write(root.join("note.txt"), n.to_string()).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    assert!(!h.retire(end()).unwrap().failed);
}
