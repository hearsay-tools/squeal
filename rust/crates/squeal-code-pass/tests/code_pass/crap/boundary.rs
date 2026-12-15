use super::*;
use std::{io::ErrorKind, process::Command};

// score.ts needs no packages: Node 26 can read it even in Rust-only CI.
pub(super) fn compare_node_26(cases: &[(f64, f64)]) {
    let script = r#"
        if (!process.versions.node.startsWith('26.')) {
            console.log('not Node 26');
            process.exit(0);
        }
        const {crapScore} = await import('./src/core/code/crap/score.ts');
        const bytes = Buffer.alloc(8);
        for (const coverage of process.argv.slice(1)) {
            bytes.writeDoubleBE(crapScore(36, Number(coverage)));
            console.log(bytes.toString('hex'));
        }
    "#;
    let result = Command::new("node")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.."))
        .args(["--input-type=module", "-e", script])
        .args(cases.iter().map(|(fraction, _)| fraction.to_string()))
        .output();
    let output = match result {
        Err(e) if e.kind() == ErrorKind::NotFound => return,
        other => other.unwrap(),
    };
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    if output.stdout == b"not Node 26\n" {
        return;
    }
    let expected: String = cases
        .iter()
        .map(|(_, score)| format!("{:016x}\n", score.to_bits()))
        .collect();
    assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
    eprintln!(
        "{} bit-exact live Node 26 crapScore comparisons",
        cases.len()
    );
}

#[test]
fn one_of_six_lines_at_cc_36_fails_and_crosses_once_on_rejudgment() {
    let dir = tempfile::tempdir().unwrap();
    let db = Store::create_scratch(dir.path()).unwrap();
    let text = format!(
        "function f(a){{\n{}{}\n}}",
        " if(a) return;".repeat(35),
        "\n a++;".repeat(5)
    );
    let file = count_source(&mut Pass::new("w", ObjectFormat::Sha1), &db, "x.ts", &text);
    let record = CoverageRecord {
        sources: vec![CoverageSource {
            path: "x.ts".into(),
            blob: file.blob,
            lines: vec![126],
            covered: vec![2],
            functions: vec![[1, 0, 8, 0, 1]],
        }],
        unread: vec![],
    };
    db.put_parts("k", 4, &record, 1).unwrap();
    let mut step = Step::new("w", 1, 1, 786.0);
    step.loaders
        .insert("x.ts", vec![Loader::ready("z.ts", "k")]);
    assert_eq!(step.run(&db).unwrap().judged, 1);
    let states = db.states("w", "x.ts").unwrap();
    assert_eq!(states[0].value, Some(36.0));
    let mut prior = states[1].clone();
    assert_eq!(prior.measure, Measure::Crap);
    assert_eq!(prior.threshold, Some(786.0));
    assert_eq!(prior.outcome, Outcome::Fail);
    assert_eq!(
        prior.value.unwrap().to_bits(),
        786.0000000000001_f64.to_bits()
    );

    // Simulate the same inputs judged by Node 22 before cutover. Reading
    // unchanged inputs must not silently rewrite the old PASS.
    prior.outcome = Outcome::Pass;
    prior.value = Some(786.0);
    db.put_state("w", &prior).unwrap();
    step.revision = 2;
    step.at = 2;
    assert_eq!(step.run(&db).unwrap().judged, 0);
    assert_eq!(db.states("w", "x.ts").unwrap()[1], prior);

    // A freshly recorded run at the same coverage rejudges the function.
    db.put_parts("k", 4, &record, 3).unwrap();
    step.revision = 3;
    step.at = 3;
    assert_eq!(step.run(&db).unwrap().transitions, 1);
    assert_eq!(step.run(&db).unwrap().transitions, 0);
    let history = db.history("w", &prior.check).unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].kind, "pass-to-fail");
    assert_eq!(history[0].from_value, Some(786.0));
    assert_eq!(history[0].to_value, Some(786.0000000000001));
}
