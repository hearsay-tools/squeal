//! 032-1177. A failed start rests the files, but the project has a failure.
use super::repo;

#[test]
#[ignore = "requires pnpm install"]
fn global_setup_fails_once_and_recovers_across_a_restart() {
    let r = repo("", "");
    r.put(
        "squeal.config.json",
        r#"{"baseline":{"onStart":"lookup-only"},"coverage":{"enabled":false}}"#,
    );
    r.put(
        "vitest.config.mjs",
        "export default {test:{globalSetup:['./setup.mjs']}};",
    );
    r.put("setup.mjs", "import fs from 'node:fs';export default function(){if(!fs.existsSync('../ready'))throw Error('missing service')}");
    let all = ["run", "--all", "--wait", "20000"];
    let transitions = || {
        r.db().query_row("SELECT group_concat(kind || ':' || to_outcome) FROM (SELECT c.kind, t.to_outcome FROM transitions t JOIN checks c ON t.check_id=c.id ORDER BY t.id)", [], |row| row.get::<_, Option<String>>(0)).unwrap()
    };
    for _ in 0..2 {
        let text = r.cli(&all, 3);
        assert!(
            text.contains("setup.mjs") && text.contains("missing service"),
            "{text}"
        );
        let status = r.json(&["status", "--full", "--json"], 0);
        let failures = status["knownFailures"].as_array().unwrap();
        assert_eq!(failures.len(), 1, "{status}");
        assert_eq!(failures[0]["check"]["kind"], "setup", "{status}");
        assert_eq!(failures[0]["check"]["testPath"], "setup.mjs");
        assert!(
            failures[0]["summary"]
                .as_str()
                .unwrap()
                .contains("missing service")
        );
        assert_eq!(transitions().as_deref(), Some("setup:fail"));
        assert_eq!(
            r.db()
                .query_row("SELECT count(*) FROM results", [], |row| row
                    .get::<_, i64>(0))
                .unwrap(),
            0
        );
    }
    r.cli(&["stop"], 0);
    r.put("../ready", "yes");
    r.cli(&all, 0);
    let status = r.json(&["status", "--full", "--json"], 0);
    assert!(
        status["knownFailures"].as_array().unwrap().is_empty(),
        "{status}"
    );
    assert_eq!(transitions().as_deref(), Some("setup:fail,setup:pass"));
}
