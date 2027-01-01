
const PROBE: &str = r#"import { appendFileSync } from "node:fs";
const args = process.argv.slice(2);
const names = args.includes("--") ? args.slice(args.indexOf("--") + 1) : [];
if (args.includes("--print-config")) console.log('{"jsPlugins":["./plugin.mjs"]}');
else if (args.includes("--debug")) console.log(names.join("\n"));
else {
  const { look } = await import("../../plugin.mjs");
  const nap = () => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 1000);
  appendFileSync("../starts", names.length + "\n");
  let text;
  if (LATE) { nap(); text = look(); } else { text = look(); nap(); }
  const diagnostics = text.startsWith("bad")
    ? names.map((filename) => ({ message: "bad", code: "p(r)", severity: "error", filename, labels: [{ span: { line: 1, column: 1 } }] }))
    : [];
  console.log(JSON.stringify({ number_of_files: names.length, diagnostics }));
}
"#;

/// Probe: a file that the plugin reads is written during the call, while the
/// folder is away, beside a file that the call does not read.
#[test]
#[ignore = "requires paired Node executables"]
fn probe_away() {
    let late = std::env::var("PROBE_LATE").unwrap();
    let how = std::env::var("PROBE_HOW").unwrap();
    let away = how.starts_with("away");
    let repo = Repo::live("import test from 'node:test';test('works',()=>{});", false);
    let root = repo.root.clone();
    let config = root.join("squeal.config.json");
    let text = fs::read_to_string(&config).unwrap();
    let lint = r#"{"lint":{"enabled":true,"tools":["oxlint"],"include":["src/*.js"]},"#;
    fs::write(&config, text.replacen('{', lint, 1)).unwrap();
    let tool = root.join("node_modules/oxlint");
    fs::create_dir_all(&tool).unwrap();
    let package = r#"{"version":"1.65.0","bin":"cli.mjs"}"#;
    fs::write(tool.join("package.json"), package).unwrap();
    fs::write(tool.join("cli.mjs"), PROBE.replace("LATE", &late)).unwrap();
    let put = |path: &str, text: &str| fs::write(root.join(path), text).unwrap();
    put("package.json", "{}");
    put(".oxlintrc.json", r#"{"jsPlugins":["./plugin.mjs"]}"#);
    put(
        "plugin.mjs",
        "import { readFileSync } from 'node:fs'; export const look = () => readFileSync('rule.txt', 'utf8');",
    );
    put("rule.txt", "ok");
    put("note.txt", "");
    fs::create_dir(root.join("src")).unwrap();
    for i in 0..4 {
        put(&format!("src/f{i}.js"), &format!("{i};"));
    }
    let (pool, _) = single_slot(&repo);
    let h = pool.start(settings(&root)).unwrap();
    h.refresh(false, end()).unwrap();
    let states = || -> Vec<(String, String)> {
        writer::snapshot(&repo.scratch, StoreKind::Lint, |tx| {
            tx.prepare("SELECT outcome, coalesce(judged_key,'') FROM states ORDER BY check_id")?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()
        })
        .unwrap()
    };
    let all = |s: &[(String, String)], outcome: &str| s.len() == 4 && s.iter().all(|s| s.0 == outcome);
    let until = |outcome: &str, secs: u64| {
        let began = std::time::Instant::now();
        while began.elapsed().as_secs() < secs {
            if all(&states(), outcome) {
                return Some(began.elapsed().as_millis());
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        None
    };
    until("pass", 60).expect("settled");
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let old: Vec<String> = states().into_iter().map(|s| s.1).collect();
    let starts = root.with_file_name("starts");
    fs::write(&starts, "").unwrap();
    for i in 0..4 {
        put(&format!("src/f{i}.js"), &format!("'new {i}';"));
    }
    let calls = || fs::read_to_string(&starts).unwrap().lines().count();
    let began = std::time::Instant::now();
    while calls() == 0 {
        assert!(began.elapsed().as_secs() < 30, "no call");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    std::thread::sleep(std::time::Duration::from_millis(300));
    if how == "away2" {
        put("note.txt", "6");
    }
    if away {
        let there = root.with_file_name("away");
        fs::rename(&root, &there).unwrap();
        fs::write(there.join("note.txt"), "7").unwrap();
        fs::write(there.join("rule.txt"), "bad").unwrap();
        fs::rename(&there, &root).unwrap();
    } else if how == "control" {
        // The detector has to see this pass: only later is the rule another one.
        put("note.txt", "7");
    } else {
        put("note.txt", "7");
        put("rule.txt", "bad");
    }
    // A pass of the new text from a call that read the old rule.
    let began = std::time::Instant::now();
    let mut stale: Option<(u128, u128)> = None;
    let mut right: Option<u128> = None;
    let mut line: Vec<String> = vec![];
    let mut before = String::new();
    while right.is_none() && began.elapsed().as_secs() < 30 {
        let s = states();
        if how == "control" && began.elapsed().as_secs() >= 5 && fs::read_to_string(root.join("rule.txt")).unwrap() == "ok" {
            put("rule.txt", "bad");
        }
        let shown: Vec<_> = (s.iter()).map(|s| format!("{}{}", &s.0[..2], if old.contains(&s.1) { "-" } else { "+" })).collect();
        let p = h.last().unwrap().analysis[1];
        let told = format!("{} pending={} rev={:?} wake={} problem={}", shown.join(""), p.pending, p.revision, p.wake_at.is_some(), p.problem);
        if told != before {
            line.push(format!("{}ms {told}", began.elapsed().as_millis()));
            before = told;
        }
        if s.iter().any(|s| s.0 == "pass" && !old.contains(&s.1)) {
            let at = began.elapsed().as_millis();
            stale = Some(stale.map_or((at, at), |(a, _)| (a, at)));
        }
        if all(&s, "fail") {
            right = Some(began.elapsed().as_millis());
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let stays = all(&states(), "fail");
    let count = calls();
    put("rule.txt", "ok");
    let back = until("pass", 30);
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let end_ok = all(&states(), "pass");
    println!("AWAY stale_pass={stale:?} right={right:?} stays={stays} calls={count} back={back:?} end_ok={end_ok} starts={:?} || {}", fs::read_to_string(&starts).unwrap().split_whitespace().collect::<Vec<_>>(), line.join(" ; "));
    let _ = h.retire(end());
}
