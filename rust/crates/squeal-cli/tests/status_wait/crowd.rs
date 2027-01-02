//! 032-1034. A wait for one file, while a whole project runs: it answers soon
//! after the run of that file, not when all the others are done.
use super::*;
use std::time::SystemTime;

const FILES: usize = 200;

/// The one that fails.
const RED: usize = 121;

/// Quick tests, each with a module of its own, on four slots.
fn crowd(files: usize, ms: [usize; 5]) -> Repo {
    let r = Repo::new();
    fs::write(
        r.root.join("squeal.config.json"),
        r#"{"nodeTest":[{"name":"p","include":["*.test.mjs"]}],"runner":{"tierSize":4},"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#,
    )
    .unwrap();
    let ends = r.root.with_file_name("ends");
    let ends = Value::from(ends.to_str().unwrap()).to_string();
    for n in 0..files {
        let ms = ms[n % 5];
        let value = if n == RED { 0 } else { 1 };
        let module = format!("export const N={value};");
        fs::write(r.root.join(format!("m{n}.mjs")), module).unwrap();
        let text = format!(
            "import test from 'node:test';import {{N}} from './m{n}.mjs';import fs from 'node:fs';
test('t',async()=>{{await new Promise(r=>setTimeout(r,{ms}));
fs.appendFileSync({ends},`{n} ${{Date.now()}}\n`);if(N!==1)throw Error('no');}});\n"
        );
        fs::write(r.root.join(format!("t{n}.test.mjs")), text).unwrap();
    }
    r
}

/// When each file ended last, in milliseconds.
fn ends(r: &Repo) -> std::collections::HashMap<usize, u128> {
    let text = fs::read_to_string(r.root.with_file_name("ends")).unwrap_or_default();
    let rows = text.lines().filter_map(|l| l.split_once(' '));
    rows.map(|(n, at)| (n.parse().unwrap(), at.parse().unwrap()))
        .collect()
}

#[test]
fn a_wait_for_one_file_answers_while_the_others_still_run() {
    let r = crowd(FILES, [3, 10, 30, 100, 300]);
    r.run(&["start"], 0);
    let mut told = vec![];
    // The last ones in the queue, each moved up by its wait.
    for files in [&[199][..], &[160], &[RED], &[82, 86]] {
        let asked = SystemTime::now();
        let names: Vec<_> = files.iter().map(|n| format!("t{n}.test.mjs")).collect();
        let mut args = vec!["status", "--wait", "60000"];
        args.extend(names.iter().map(String::as_str));
        let red = files.contains(&RED);
        let text = r.run(&args, red.into());
        assert_eq!(text.contains("  FAIL  "), red, "{text}");
        let now = SystemTime::now();
        let ms = |t: SystemTime| {
            t.duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_millis()
        };
        let ends = ends(&r);
        let since = files.iter().map(|n| ends[n]).max().unwrap().max(ms(asked));
        told.push((files, ms(now) - since, ends.len()));
    }
    r.stop();
    // The files, how long after their own runs they were told, and how many had run.
    assert!(told.iter().all(|t| t.2 < FILES), "{told:?}");
    assert!(told.iter().all(|t| t.1 < 4_000), "{told:?}");
}

/// 032-1395: a result lands in nearly every look, and the answer does not wait for
/// the last of them.
#[test]
fn a_wait_for_one_file_answers_while_results_land_all_the_time() {
    const MANY: usize = 1_500;
    let r = crowd(MANY, [1; 5]);
    r.run(&["start"], 0);
    for (file, red) in [(MANY - 1, false), (RED, true)] {
        let name = format!("t{file}.test.mjs");
        let text = r.run(&["status", "--wait", "120000", &name], red.into());
        assert_eq!(text.contains("  FAIL  "), red, "{text}");
        let ran = ends(&r).len();
        assert!(ran < MANY * 2 / 3, "{file}: {ran} had run");
    }
}
