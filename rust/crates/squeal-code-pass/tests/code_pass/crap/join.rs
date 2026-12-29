//! Compare every field against the original exhaustive TypeScript join.
use super::{source, tsx};
use squeal_code_pass::{
    count::{CodeRange, Language, count_file},
    crap::join_coverage,
};
use squeal_json::{Value, object, parse, to_string};

#[test]
fn unmapped_body_respects_enclosing_hits_in_order() {
    let count = count_file(super::TEXT, Language::Typescript, None);
    let mut record = source(&count.blob, 1);
    // Only the middle span encloses the function. Its contradictory copy
    // prefers a hit for an unmapped child, unlike a direct ambiguous match.
    record.functions = vec![[1, 0, 1, 3, 1], [1, 0, 4, 0, 0], [2, 0, 5, 0, 1]];
    let joined = join_coverage(&count.functions, &[&record], false);
    assert_eq!(joined[0].ran, Some(false));
    record.functions.insert(2, [1, 0, 4, 0, 1]);
    let joined = join_coverage(&count.functions, &[&record], false);
    assert_eq!(joined[0].ran, Some(true));
    assert_eq!(joined[0].run_by, [0]);
}

#[test]
fn coverage_join_matches_exhaustive_search() {
    // Nested, crossing, coincident and same-line counts, in and out of source order.
    let mut spans = [
        [1, 0, 8, 2],
        [2, 1, 4, 8],
        [2, 1, 4, 8],
        [3, 0, 6, 3],
        [4, 9, 4, 13],
        [4, 14, 4, 20],
        [5, 0, 8, 0],
        [6, 3, 7, 9],
    ];
    let template = count_file(super::TEXT, Language::Typescript, None)
        .functions
        .remove(0);
    let mut cases = Vec::new();
    let mut actual = Vec::new();
    for turn in 0..spans.len() {
        if turn > 0 {
            spans.rotate_left(1);
        }
        let functions: Vec<_> = spans
            .iter()
            .map(|&[a, b, c, d]| {
                let mut f = template.clone();
                f.range = CodeRange {
                    start_line: a,
                    start_column: b + 1,
                    end_line: c,
                    end_column: d + 2,
                };
                f
            })
            .collect();
        // Missing entries, opposing hits at one span, wrapped starts, slack
        // boundaries and a short last token that can only join by start.
        for offset in -4..=3 {
            let mut first = source("blob", 1);
            first.lines = vec![0b1101_1110];
            first.covered = vec![0b0100_1110];
            first.functions = vec![
                [1, 0, 8, 2, 0],
                [2, 1, 4, 8, 0],
                [4, 14, 4, 20 + offset, 1],
                [2, 1, 4, 8, 1],
                [4, 8, 4, 13 + offset, 0],
                [5, 0, 8, 1, 1],
            ];
            first.functions.rotate_left(turn % 6);
            let mut second = source("blob", 0);
            second.lines = vec![0b1111_0001];
            second.covered = vec![0b0011_0001];
            second.functions = vec![[2, 0, 6, 3 + offset, 1], [1, 0, 7, 9, 0]];
            for sources in [vec![], vec![&first], vec![&second], vec![&first, &second]] {
                let ranges: Vec<_> = functions.iter().map(|f| f.range.json()).collect();
                let records: Vec<_> = sources.iter().map(|s| {
                    object! {
                        "lines" => s.lines[0] as i64,
                        "covered" => s.covered[0] as i64,
                        "functions" => s.functions.iter().map(|h| h.to_vec()).collect::<Vec<_>>()
                    }
                }).collect();
                cases.push(object! {"ranges" => ranges, "sources" => records});
                for bound in [false, true] {
                    let joined = join_coverage(&functions, &sources, bound);
                    let results: Vec<_> = joined
                        .iter()
                        .map(|j| {
                            object! {
                                "lines" => j.lines, "covered" => j.covered, "ran" => j.ran,
                                "runBy" => j.run_by.iter().map(|&i| i as i64).collect::<Vec<_>>(),
                                "coverage" => j.coverage
                            }
                        })
                        .collect();
                    actual.push(Value::from(results));
                }
            }
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cases.json");
    std::fs::write(&path, to_string(&Value::from(cases))).unwrap();
    let script = r#"
        import { readFileSync } from 'node:fs';
        import { joinCoverage } from './src/core/code/crap/join.ts';
        const bits = n => Buffer.from([n]).toString('base64');
        const cases = JSON.parse(readFileSync(process.argv[1]));
        console.log(JSON.stringify(cases.flatMap(({ranges, sources}) => {
            const functions = ranges.map(range => ({range}));
            const records = sources.map(s => ({...s, lines:bits(s.lines), covered:bits(s.covered)}));
            return [false,true].map(bound => joinCoverage(functions, records, bound));
        })));
    "#;
    let Some(stdout) = tsx(script, &path) else {
        return;
    };
    let expected = parse(&stdout).unwrap();
    for (i, joined) in actual.iter().enumerate() {
        assert_eq!(to_string(joined), to_string(&expected[i]), "case {i}");
    }
}
