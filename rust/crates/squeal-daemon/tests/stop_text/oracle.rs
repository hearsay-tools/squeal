use super::*;
use squeal_json::{JsString, object};
use std::{io::Write, path::PathBuf, process::Stdio};

// Feed the same synthetic header, ordered files and clock to the TypeScript owners.
// Compare complete reports, including the status fallback. No store on the TS side.
const ORACLE: &str = r#"
import {readFileSync} from 'node:fs';
import {stepReason} from './src/harness/shared/stop-required.ts';
import {statusText, fullSuiteReason} from './src/harness/shared/text.ts';
import {lintFindingsReason} from './src/harness/shared/stop-lint.ts';
import {withLastHold} from './src/harness/shared/stop-text.ts';
const {header, stopped, command, news} = JSON.parse(readFileSync(0,'utf8'));
const tests = [ ['later', 'a'], ['earlier', 'b'] ].map(([group,path]) =>
    ({group,ref:{project:'app',path}}));
const lint = [{group:'last', tool:'oxlint', path:'new.js'}];
const required = {groups:['earlier','later'],groupTexts:true,
    after: g=>g==='later'?['earlier']:[], ownerOf: f=>f.path==='b'?'earlier':'later'};
const read = {header,states:[],keys:tests.map(({ref})=>({testFile:ref,key:'K',pending:'queued'}))};
const step = {kind:'open',open:{tests,lint,refining:true}};
const fast = stepReason(step,required,read,{command,last:false});
const slow = stepReason(step,required,read,{command,last:true,waitedMs:1250});
const finding = lintFindingsReason(stopped.revision,[{group:'last', names:['file6.js (oxlint)']}]);
const status = statusText(header,[],command);
process.stdout.write(JSON.stringify([
    fast+'\n\n'+news,
    fullSuiteReason(header,command)+'\n'+fast+'\n\n'+status,
    slow+'\n\n'+status,
    slow+'\n\n'+news,
    withLastHold(finding,['last'],command,true)+'\n\n'+statusText(stopped,[],command),
]));
"#;

#[test]
#[ignore = "requires pnpm install and an explicit Node executable"]
fn whole_reports_match_typescript() {
    let rig = Rig::new();
    rig.sql(
        StoreKind::Lint,
        "INSERT INTO checks VALUES(10,'new.js','oxlint');
        INSERT INTO states VALUES ('@id',10,'pending',NULL,NULL,NULL,NULL,NULL,0,NULL,100);",
    );
    let news = js!["SQUEAL · news 🧪", JsString::from_utf16(vec![0xd800])];
    let mut reports = vec![];
    let mut header = None;
    rig.inspect(false, |f, s, d| {
        header = Some(s.raw.clone());
        let mut r = report(f, true);
        reports.push(stop_text::fast(&r, f, s, d, Some(&news)).unwrap());
        r.news = false;
        r.reasons.insert(0, stop::Reason::FullSuite);
        reports.push(stop_text::fast(&r, f, s, d, None).unwrap());
        let hold = waited(f, 1);
        let decided = || stop_text::slow(&hold, f, s, d, &[]).unwrap();
        reports.push(decided().finish(None));
        reports.push(decided().finish(Some((1, &news))));
    });
    // Leave the sixth failure required but disable the separate lint.blocking reason.
    fs::write(
        rig.env.root().join("squeal.config.json"),
        CHECKS.replace("\"blocking\":true", "\"blocking\":false"),
    )
    .unwrap();
    reasons::lint(&rig);
    let mut stopped = None;
    rig.inspect(true, |f, s, d| {
        stopped = Some(s.raw.clone());
        let held = stop_text::slow(&waited(f, 1), f, s, d, &[]).unwrap();
        reports.push(held.finish(None));
    });
    let input = object! {"header"=>header.unwrap(), "stopped"=>stopped.unwrap(), "command"=>COMMAND,"news"=>news};
    let node = PathBuf::from(std::env::var_os("SQUEAL_NODE").unwrap());
    assert!(node.is_absolute());
    let mut child = Command::new(node)
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."))
        .env_clear()
        .env("TZ", "UTC")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .args(["--import", "tsx", "--input-type=module", "--eval", ORACLE])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.to_string().as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let expected = squeal_json::parse(std::str::from_utf8(&output.stdout).unwrap()).unwrap();
    assert_eq!(reports.len(), expected.as_array().unwrap().len());
    for (rust, ts) in reports.iter().zip(expected.as_array().unwrap()) {
        assert_eq!(rust, ts.as_js_str().unwrap());
    }
}
