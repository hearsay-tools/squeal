use super::*;
use squeal_json::{JsString, parse};
use squeal_store::{StoreKind, dump, read};

#[test]
fn ts_written_utf16_survives_rust_and_independent_store_readback() -> rusqlite::Result<()> {
    let tmp = tempfile::tempdir().unwrap();
    let cut = JsString::from("🦊").slice(0, 1);
    let hash = line_hash(&cut.to_string_lossy());
    let added = r#"[{"rule":"local/one","message":"\ud83e","severity":"error","line":1,"column":1,"lineHash":"9193ae73cb3dd283"}]"#;
    let removed = r#"[{"rule":"local/\udfff","message":"\ud83e","severity":"error","line":1,"column":1,"lineHash":"9193ae73cb3dd283"}]"#;
    if !oracle(
        r#"
        import { openLintStore } from './src/core/lint/store/open.ts';
        import { lintFingerprint, lineHash } from './src/core/lint/fingerprint.ts';
        const db = openLintStore(JSON.parse(process.argv[1]), {lint:{enabled:true}});
        const check = {path:'src/a.ts',tool:'eslint'};
        const message = '🦊'.slice(0,1);
        const added = [{rule:'local/one',message,severity:'error',line:1,column:1,lineHash:lineHash('debugger;')}];
        const removed = [{...added[0],rule:'local/\udfff'}];
        const fingerprint = lintFingerprint(added);
        db.results.put({check,key:'ts',outcome:'fail',findings:added,fingerprint,toolVersion:'10',lintedAt:1},1);
        db.transitions.append([{worktreeId:'w',check,kind:'fail-changed',added,removed,revision:1,at:1}]);
        db.close();
        process.stdout.write(JSON.stringify([Buffer.from(message).toString('hex'),lineHash(message),
            fingerprint,JSON.stringify(added),JSON.stringify(removed)]));
    "#,
        tmp.path().to_str().unwrap().into(),
        array!["efbfbd", hash, "e3ae6069a83d39c9", added, removed],
    ) {
        return Ok(());
    }
    let db = LintStore::open_scratch(&tmp.path().join("squeal"))?;
    let mut result = db.result(&entry().check, "ts")?.unwrap();
    assert_eq!(result.fingerprint, lint_fingerprint(&result.findings));
    let transitions = db.history("w", &result.check)?;
    assert_eq!(transitions.len(), 1);
    assert_eq!(transitions[0].change.added, result.findings);
    assert_eq!(transitions[0].change.removed.len(), 1);
    result.key = "rust".into();
    db.put_result(&result, 2)?;
    db.append(&transitions)?;
    let rows = read(db.path(), StoreKind::Lint, dump::rows).unwrap();
    assert_eq!(rows.len(), 5);
    for (index, key, text) in [
        (1, "findings", added),
        (2, "findings", added),
        (3, "added", added),
        (4, "added", added),
        (3, "removed", removed),
        (4, "removed", removed),
    ] {
        let record = parse(&rows[index]).unwrap();
        assert_eq!(record["row"][key]["text"], text);
        assert_eq!(record["decoded"][key], parse(text).unwrap());
    }
    Ok(())
}

#[test]
fn utf16_identity_is_not_the_lossy_display_label() {
    let mut e = entry();
    let raw = |s: &str| parse(s).unwrap().as_js_str().unwrap().clone();
    let mut f = e.change.added.remove(0);
    f.rule = Some("react-hooks/exhaustive-deps".into());
    f.message = raw(
        r#""\ud83e🦊 Hook (at line 1) change on every render\udfff Hook (at line 7) change on every render""#,
    );
    let mut moved = f.clone();
    moved.message = raw(
        r#""\ud83e🦊 Hook (at line 2) change on every render\udfff Hook (at line 7) change on every render""#,
    );
    let mut replaced = moved.clone();
    replaced.message = moved.message.to_string_lossy().into_owned().into();
    let before = [f];
    let after = [replaced.clone(), moved];
    let delta = match_findings(&before, &after);
    assert_eq!(delta.added, [replaced]);
    assert!(delta.removed.is_empty());
    let json = |items: &[LintFinding]| items.iter().map(Value::from).collect::<Vec<_>>();
    oracle(
        r#"
        import { lintFingerprint, findingMessage } from './src/core/lint/fingerprint.ts';
        const [before,after] = JSON.parse(process.argv[1]);
        process.stdout.write(JSON.stringify([lintFingerprint(before), lintFingerprint(after), findingMessage(before[0])]));
    "#,
        array![json(&before), json(&after)],
        array![
            lint_fingerprint(&before),
            lint_fingerprint(&after),
            finding_message(&before[0])
        ],
    );

    let mut one = before[0].clone();
    one.rule = Some(raw(r#""rule\udfff""#));
    one.message = raw(r#""\ufeff \ud83e \n details""#);
    e.change.added.push(one.clone());
    let single = e.clone();
    one.rule = None;
    e.change.added.push(one.clone());
    one.message = "�".into();
    e.change.added.push(one);
    assert!(lint_entry_line(&e).ends_with("+1 rule�, +1 �, +1 �"));
    assert!(lint_entry_line(&single).ends_with("+1 rule� (�)"));
    oracle(
        r#"
        import {lintEntryLine} from './src/core/lint/surface/format.ts';
        const lines = JSON.parse(process.argv[1]).map(e => Buffer.from(lintEntryLine(e)).toString());
        process.stdout.write(JSON.stringify(lines));
    "#,
        array![single.json(), e.json()],
        array![lint_entry_line(&single), lint_entry_line(&e)],
    );
}
