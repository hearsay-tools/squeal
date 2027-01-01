mod boundary;
mod checks;
mod cost;
mod memory;
mod sequences;
mod writes;

use squeal_code_pass::{
    count::{Language, count_file},
    crap::*,
    pass::{Pass, Policy, Read, Source},
    store::*,
};
use squeal_keys::files::ObjectFormat;
use std::path::Path;

fn count_source(p: &mut Pass, db: &Store, path: &str, text: &str) -> Source {
    let file = Source::bytes(text.as_bytes(), ObjectFormat::Sha1);
    p.update(path, Some(file.clone()), 1);
    p.run(db, &Policy::default(), 1, 1, |_| {
        Read::Bytes(text.as_bytes().into())
    })
    .unwrap();
    file
}

fn source(blob: &str, hit: i64) -> CoverageSource {
    CoverageSource {
        path: "a.ts".into(),
        blob: blob.into(),
        lines: vec![7],
        covered: vec![if hit == 1 { 7 } else { 0 }],
        functions: vec![[1, 0, 3, 0, hit]],
    }
}
/// Tests with a current key that load these paths, and nothing else.
pub(super) fn load<'a>(step: &mut Step<'a>, paths: &[&str], tests: &[(&'a str, &'a str)]) {
    let mut names = Names::default();
    for (slot, path) in paths.iter().enumerate() {
        names.set(slot, path);
    }
    step.names = names.into();
    let walk: std::sync::Arc<dyn Walk> = std::sync::Arc::new((0..paths.len()).collect::<Vec<_>>());
    step.tests = (tests.iter())
        .map(|&(test_path, key)| Loader {
            project: "",
            test_path,
            condition: Condition::Ready(key),
            until: None,
            runner: None,
            walk: walk.clone(),
        })
        .collect();
}
const TEXT: &str = "function f(){\n return a || b\n}";

// Spec 032 D14/D15: these are Node 26.13.0's results, including when
// cargo test runs without Node, or with the Node 22 support floor on PATH.
#[test]
fn canonical_crap_scores_are_bit_exact() {
    assert_eq!(
        score(36.0, 1.0 / 6.0).to_bits(),
        786.0000000000001_f64.to_bits()
    );
    let cases: [(f64, f64); 8] = [
        (1.0 / 3.0, 420.0000000000001),
        (1.0 / 6.0, 786.0000000000001),
        (1.0 / 7.0, 852.1399416909624),
        (2.0 / 7.0, 508.3032069970846),
        (5.0 / 6.0, 42.0),
        (1.0 / 10.0, 980.7840000000001),
        (0.94, 36.279936),
        (0.95, 36.0),
    ];
    for (coverage, expected) in cases {
        assert_eq!(
            score(36.0, coverage).to_bits(),
            expected.to_bits(),
            "coverage {coverage}"
        );
    }
    boundary::compare_node_26(&cases);
}

#[test]
fn score_and_ambiguous_spans() {
    assert_eq!(score(8., 0.5), 16.);
    assert_eq!(score(8., 0.95), 8.);
    assert_eq!(score(8., -2.), 72.);
    let f = count_file(TEXT, Language::Typescript, None);
    let mut s = source(&f.blob, 1);
    s.functions.push([1, 0, 3, 0, 0]);
    let j = join_coverage(&f.functions, &[&s], false);
    assert_eq!((j[0].ran, j[0].covered), (None, 0));
    let good = source(&f.blob, 1);
    let j = join_coverage(&f.functions, &[&s, &good], false);
    assert_eq!(j[0].run_by, [1]);
    assert_eq!(j[0].coverage, 1.);
}
#[test]
fn coverage_step_tracks_crossings_gaps_and_removed() {
    let dir = tempfile::tempdir().unwrap();
    let db = Store::create_scratch(dir.path()).unwrap();
    let mut p = Pass::new("w", ObjectFormat::Sha1);
    let file = count_source(&mut p, &db, "a.ts", TEXT);
    let id = db.states("w", "a.ts").unwrap()[0].check.clone();
    let mut step = Step::new("w", 1, 1, 3.);
    load(&mut step, &["a.ts"], &[("test.ts", "k")]);
    let put = |hit| {
        db.put_parts(
            "k",
            4,
            &CoverageRecord {
                sources: vec![source(&file.blob, hit)],
                unread: vec![],
            },
            1,
        )
        .unwrap()
    };
    put(1);
    assert_eq!(step.run(&db).unwrap().transitions, 0);
    put(0);
    step.revision = 2;
    assert_eq!(step.run(&db).unwrap().transitions, 2);
    assert_eq!(db.states("w", "a.ts").unwrap()[1].value, Some(6.));
    assert_eq!(step.run(&db).unwrap().judged, 0);
    db.put_coverage(
        "k",
        4,
        &CoverageRecord {
            sources: vec![source("wrong", 1)],
            unread: vec![],
        }
        .encode(),
        4,
    )
    .unwrap();
    assert_eq!(step.run(&db).unwrap().transitions, 0);
    assert_eq!(db.states("w", "a.ts").unwrap()[1].outcome, Outcome::Fail);
    put(1);
    step.revision = 3;
    assert_eq!(step.run(&db).unwrap().transitions, 2);
    put(0);
    step.revision = 4;
    assert_eq!(step.run(&db).unwrap().transitions, 2);
    p.update("a.ts", None, 5);
    p.run(&db, &Policy::default(), 5, 10, |_| panic!()).unwrap();
    let history = db.history("w", &id).unwrap();
    assert_eq!(history.len(), 8);
    assert_eq!(history[6].kind, "removed");
    assert_eq!(history[7].measure, Measure::Uncovered);
}

fn tsx(script: &str, path: &Path) -> Option<String> {
    use squeal_exec::{Call, Policy as ExecPolicy, output_text};
    use std::{ffi::OsStr, time::Duration};
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    if !repo.join("node_modules/tsx").exists() {
        eprintln!("live coverage oracle needs pnpm install");
        return None;
    }
    let args = [
        OsStr::new("--import"),
        OsStr::new("tsx"),
        OsStr::new("--input-type=module"),
        OsStr::new("-e"),
        OsStr::new(script),
        path.as_os_str(),
    ];
    let mut call = Call::new("node", &args);
    call.cwd = Some(&repo);
    let stdout = output_text(&call, &ExecPolicy::exec_file(Duration::from_secs(15))).unwrap();
    Some(stdout)
}

#[test]
fn typescript_reads_our_manifest_and_we_join_its_compressed_parts() {
    use squeal_json::{Value, object, parse, to_string};
    let dir = tempfile::tempdir().unwrap();
    let db = Store::create_scratch(dir.path()).unwrap();
    db.put_parts(
        "rust",
        4,
        &CoverageRecord {
            sources: vec![source("🦀", 1)],
            unread: vec!["ż.ts".into()],
        },
        7,
    )
    .unwrap();
    let script = r#"
        import { DatabaseSync } from 'node:sqlite';
        import { Connection } from './src/core/store/connection.ts';
        import { createCoverageRepo } from './src/core/code/store/coverage.ts';
        import { shareRecord } from './src/core/code/coverage/parts.ts';
        import { decodeRecord } from './src/core/code/coverage/record.ts';
        import { countFile } from './src/core/code/count/index.ts';
        import { joinCoverage } from './src/core/code/crap/join.ts';
        import { SOURCE, TESTED } from './test/code/crap/fixture.ts';
        const conn = new Connection(new DatabaseSync(process.argv[1]));
        const coverage = createCoverageRepo(conn);
        const read = decodeRecord(coverage.get({resultKey:'rust',providerVersion:4}));
        if(read.sources[0].blob !== '🦀' || read.unread[0] !== 'ż.ts') throw Error('bad record');
        const sources = [TESTED, {...TESTED,functions:[],covered:''},
            {...TESTED,path:'long',functions:Array(300).fill([1,0,1,1,1])}];
        const record = {v:1,sources,unread:[]};
        await coverage.putParts({resultKey:'js',providerVersion:4},shareRecord(record,4),9);
        conn.close();
        const {functions}=await countFile(SOURCE,'typescript');
        const cases = [[TESTED], [sources[1]], sources.slice(0,2), []];
        console.log(JSON.stringify({SOURCE, joins:cases.flatMap(s=>[false,true].map(b=>joinCoverage(functions,s,b)))}));
    "#;
    let Some(stdout) = tsx(script, db.path()) else {
        return;
    };
    let oracle = parse(&stdout).unwrap();
    let record = CoverageRecord::decode(&db.coverage("js", 4).unwrap().unwrap()).unwrap();
    assert_eq!(record.sources[2].functions.len(), 300);
    let count = count_file(
        oracle["SOURCE"].as_str().unwrap(),
        Language::Typescript,
        None,
    );
    let mut joins = Vec::new();
    for sources in [
        &record.sources[0..1],
        &record.sources[1..2],
        &record.sources[..2],
        &[],
    ] {
        for bound in [false, true] {
            let joined =
                join_coverage(&count.functions, &sources.iter().collect::<Vec<_>>(), bound);
            joins.push(joined.iter().map(|j|object!{
                "lines"=>j.lines,"covered"=>j.covered,"ran"=>j.ran,
                "runBy"=>j.run_by.iter().map(|&i|i as i64).collect::<Vec<_>>(),"coverage"=>j.coverage
            }).collect::<Vec<_>>());
        }
    }
    assert_eq!(to_string(&Value::from(joins)), to_string(&oracle["joins"]));
    eprintln!(
        "8 live joinCoverage comparisons on {} functions",
        count.functions.len()
    );
}

#[test]
fn early_evidence_only_judges_failures_once_and_never_fails_from_a_subset() {
    let dir = tempfile::tempdir().unwrap();
    let db = Store::create_scratch(dir.path()).unwrap();
    let file = count_source(&mut Pass::new("w", ObjectFormat::Sha1), &db, "a.ts", TEXT);
    let mut step = Step::new("w", 1, 1, 3.);
    let save = |hit| {
        db.put_parts(
            "a",
            4,
            &CoverageRecord {
                sources: vec![source(&file.blob, hit)],
                unread: vec![],
            },
            1,
        )
        .unwrap()
    };
    let a = ("test.ts", "a");
    let b = ("slow.ts", "b");
    let summary = || db.meta("coverage:w").unwrap().unwrap();
    save(0);
    load(&mut step, &["a.ts"], &[a, b]);
    assert_eq!(step.run(&db).unwrap().judged, 0);
    assert!(!summary().contains("\"early\""));
    load(&mut step, &["a.ts"], &[a]);
    assert_eq!(step.run(&db).unwrap().transitions, 0);
    assert_eq!(db.states("w", "a.ts").unwrap()[1].outcome, Outcome::Fail);
    step.revision = 2;
    load(&mut step, &["a.ts"], &[a, b]);
    assert_eq!(step.run(&db).unwrap().judged, 1);
    assert!(summary().contains("\"early\""));
    assert_eq!(step.run(&db).unwrap().judged, 0);
    step.threshold = 7.;
    assert_eq!(step.run(&db).unwrap().transitions, 0);
    assert_eq!(db.states("w", "a.ts").unwrap()[1].outcome, Outcome::Fail);
    save(1);
    step.revision = 3;
    assert_eq!(step.run(&db).unwrap().transitions, 2);
    assert!(summary().contains("\"pending\""));
    step.tests.clear();
    assert_eq!(step.run(&db).unwrap().transitions, 0);
    assert!(summary().contains("no-loader"));
    assert!(
        db.states("w", "a.ts").unwrap()[1..]
            .iter()
            .all(|s| s.outcome == Outcome::Unknown)
    );
    assert!(db.meta("coverage:w:a.ts").unwrap().is_none());
}

#[test]
fn borrowed_rejudge_and_remove_checks_at_one_revision() {
    use rusqlite::{Connection, OpenFlags};
    let dirs = [(); 2].map(|_| tempfile::tempdir().unwrap());
    let [db, expected] = dirs
        .each_ref()
        .map(|d| Store::create_scratch(d.path()).unwrap());
    let mut reader =
        Connection::open_with_flags(db.path(), OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let mut p = Pass::new("w", ObjectFormat::Sha1);
    let file = count_source(&mut p, &db, "a.ts", TEXT);
    count_source(
        &mut Pass::new("w", ObjectFormat::Sha1),
        &expected,
        "a.ts",
        TEXT,
    );
    let mut step = Step::new("w", 1, 1, 3.);
    load(&mut step, &["a.ts"], &[("z.ts", "k")]);
    let mut memory = Memory::default();
    for (round, hit, transitions) in [
        (0, None, 0),
        (1, Some(0), 0),
        (2, None, 2),
        (3, None, 0),
        (4, Some(0), 2),
        (5, None, 0),
        (6, None, 0),
    ] {
        step.at = round;
        step.uncovered = round < 5;
        step.crap = round < 6;
        if let Some(hit) = hit {
            for store in [&db, &expected] {
                let record = CoverageRecord {
                    sources: vec![source(&file.blob, hit)],
                    unread: vec![],
                };
                if round == 4 {
                    store.put_coverage("k", 4, &record.encode(), 1).unwrap();
                } else {
                    store.put_parts("k", 4, &record, 1).unwrap();
                }
            }
        }
        let want = step.run(&expected).unwrap();
        let tx = reader.transaction().unwrap();
        let cursor = step.read(&mut memory, &tx).unwrap();
        tx.commit().unwrap();
        if round == 1 {
            // A second result lands after the timestamp snapshot. The outstanding
            // plan must still judge the first manifest, the next one the recovery.
            let record = CoverageRecord {
                sources: vec![source(&file.blob, 1)],
                unread: vec![],
            };
            for store in [&db, &expected] {
                store.put_parts("k", 4, &record, 1).unwrap();
            }
        }
        let plan = cursor.plan(&mut memory);
        let tx = reader.transaction().unwrap();
        let inputs = plan.read(&tx).unwrap();
        tx.commit().unwrap();
        let batch = inputs.compute().unwrap();
        assert_eq!(batch.report(), &want);
        assert_eq!(batch.report().transitions, transitions);
        if round == 3 {
            assert_eq!(batch.report().judged, 0);
        }
        super::store::replay(&db, &expected, move |tx| batch.apply(tx));
    }
    let states = db.states("w", "a.ts").unwrap();
    assert_eq!(states.len(), 1);
    assert_eq!(db.history("w", &states[0].check).unwrap().len(), 4);
    assert!(db.meta("coverage:w:a.ts").unwrap().is_none());
}
