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
    let expected = run(ORACLE, input);
    assert_eq!(reports.len(), expected.as_array().unwrap().len());
    for (rust, ts) in reports.iter().zip(expected.as_array().unwrap()) {
        assert_eq!(rust, ts.as_js_str().unwrap());
    }
}

fn run(script: &str, input: squeal_json::Value) -> squeal_json::Value {
    let node = PathBuf::from(std::env::var_os("SQUEAL_NODE").unwrap());
    assert!(node.is_absolute());
    let mut child = Command::new(node)
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."))
        .env_clear()
        .env("TZ", "UTC")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .args(["--import", "tsx", "--input-type=module", "--eval", script])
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
    squeal_json::parse(std::str::from_utf8(&output.stdout).unwrap()).unwrap()
}

#[test]
#[ignore = "requires pnpm install and an explicit Node executable"]
fn outage_contrasts_preserve_the_subjects_and_last_hold_remedies() {
    // TS sees retained validity. Rust checks the same two subjects against
    // real witnesses but has no proof for the contents after the later edit.
    let ts = run(
        r#"
import {readFileSync} from 'node:fs';
import {currentFilesText} from './src/core/delivery/header.ts';
import {fullSuiteReason} from './src/harness/shared/text.ts';
import {requiredFailuresReason,lastHoldText} from './src/harness/shared/stop-text.ts';
const {command} = JSON.parse(readFileSync(0,'utf8'));
const header = {revision:2, daemon:{state:'down'},
    testFileCounts:{current:2,pending:0,stale:0,unknown:0},
    awaitingInstall:true,fullSuite:{atCurrentRevision:false,lastCompletedRevision:2}};
const failures = ['a','b'].map(testPath=>({observedAt:1,validity:'current',
    check:{kind:'test',project:'app',testPath,fullName:'red0'}}));
process.stdout.write(JSON.stringify([
    currentFilesText(header,command),fullSuiteReason(header,command),
    requiredFailuresReason(2,failures,f=>f.check.testPath==='a'?'later':'earlier'),
    lastHoldText(['later','earlier'],command),
]));
"#,
        object! {"command"=>COMMAND},
    );
    assert_eq!(
        ts[0],
        "2 test files are current (run on the files as they are now)."
    );
    assert_eq!(
        ts[1],
        "Squeal policy stop.requireFullSuite is on and no full-suite checkpoint completed at revision 2; the last one completed at revision 2. `'/path to/sq' run --all` starts one."
    );
    assert_eq!(
        ts[2],
        concat!(
            "Squeal policy checks puts the later group at stop and the later group ran at revision 2: 1 check fails: [app] a > red0.\n",
            "Squeal policy checks puts the earlier group at stop and the earlier group ran at revision 2: 1 check fails: [app] b > red0."
        )
    );
    witness::failures(1).recorded(false, |s| {
        let f = s.facts.as_ref().unwrap();
        let t = stop_text::slow(&waited(f,1), f, &s.status, s.display, &s.untold).unwrap().finish(None);
        let (reason, body) = t.as_str().unwrap().split_once("\n\n").unwrap();
        assert_eq!(reason,format!(concat!(
            "Squeal policy checks puts the later group at stop. Recorded for the later group at revision 2: 1 matched failure: [app] a > red0 (failed at revision 1).\n",
            "Squeal policy checks puts the earlier group at stop. Recorded for the earlier group at revision 2: 1 matched failure: [app] b > red0 (failed at revision 1).\n{}"
        ),ts[3].as_str().unwrap()));
        assert!(body.contains("workspace not verified") && body.contains("Listed test files: 2 matched"));
    });
}
