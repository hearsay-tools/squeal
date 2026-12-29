//! Release-only renderer probe. See `runtime_readers.md` for paired runs and limits.
use std::{hint::black_box, time::Instant};

use squeal_text::{
    detail::runtime::{RuntimeFilesStatus, RuntimeReader, runtime_files_lines},
    views::TestFileRef,
};

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let shape = args.get(1).map_or("shared", String::as_str);
    let n: usize = args.get(2).map_or("1000", String::as_str).parse().unwrap();
    let repeats: usize = args.get(3).map_or("1", String::as_str).parse().unwrap();
    let status = RuntimeFilesStatus {
        pending: shape == "pending",
        notes: vec![],
        readers: (0..n)
            .map(|i| RuntimeReader {
                test_file: TestFileRef {
                    project: match shape {
                        "projects" => format!("p{i:05}").into(),
                        "typical" => format!("p{}", i % 4).into(),
                        _ => "".into(),
                    },
                    path: format!(
                        "test/f{:05}.test.ts",
                        if shape == "duplicates" { 0 } else { i }
                    )
                    .into(),
                },
                paths: vec![if shape == "heads" {
                    format!("db{i:05}.sqlite").into()
                } else {
                    "db.sqlite".into()
                }],
                conflicts: if shape == "conflicts" {
                    vec![("db.sqlite".into(), "source file".into())]
                } else {
                    vec![]
                },
            })
            .collect(),
    };
    let expected = runtime_files_lines(Some(&status));
    if std::env::var_os("RUNTIME_READERS_OUTPUT").is_some() {
        println!(
            "{}",
            squeal_json::to_string(&squeal_json::Value::Array(
                expected.iter().cloned().map(Into::into).collect()
            ))
        );
        return;
    }
    let start = Instant::now();
    for _ in 0..repeats {
        let out = black_box(runtime_files_lines(black_box(Some(&status))));
        assert_eq!(out, expected);
    }
    println!(
        "{shape},{n},{repeats},{:.6},{}",
        start.elapsed().as_secs_f64() * 1000.0 / repeats as f64,
        expected.len()
    );
}
