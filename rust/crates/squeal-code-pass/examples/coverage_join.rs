//! cargo build --locked --release -p squeal-code-pass --example coverage_join
//! Run target/release/examples/coverage_join [stress] once per sample.
//! Times the public join, not counting, I/O, fixture creation or result checks.
use squeal_code_pass::{
    count::{Language, count_file},
    crap::join_coverage,
    store::CoverageSource,
};
use std::{fmt::Write, hint::black_box, time::Instant};

fn sample(mode: &str, n: usize, reps: usize) {
    let mut text = String::new();
    for i in 0..n {
        match mode {
            "one-line" => write!(text, "function f{i}(x){{return x?x+1:0;}} "),
            "nested" => writeln!(
                text,
                "function f{i}(x) {{\n return () => {{\n  return x;\n }};\n}}"
            ),
            _ => writeln!(
                text,
                "function f{i}(x) {{\n if(x) return x + 1;\n return 0;\n}}"
            ),
        }
        .unwrap();
    }
    let count = count_file(&text, Language::Typescript, None);
    assert!(count.errors.is_empty());
    let functions = &count.functions;
    assert_eq!(functions.len(), if mode == "nested" { 2 * n } else { n });
    let lines = functions.iter().map(|f| f.range.end_line).max().unwrap();
    let mut source = CoverageSource {
        path: "test.ts".into(),
        blob: count.blob,
        lines: vec![255; (lines as usize).div_ceil(8)],
        covered: vec![255; (lines as usize).div_ceil(8)],
        functions: functions
            .iter()
            .map(|f| {
                let r = f.range;
                [
                    r.start_line,
                    r.start_column - 1,
                    r.end_line,
                    r.end_column - 2,
                    1,
                ]
            })
            .collect(),
    };
    if mode == "partial" {
        source.functions = source.functions.into_iter().step_by(2).collect();
    }
    let sources = vec![
        &source;
        match mode {
            "empty" => 0,
            "multi" => 10,
            _ => 1,
        }
    ];
    let mut ns = 0;
    for _ in 0..reps {
        let t = Instant::now();
        let joined = black_box(join_coverage(functions, &sources, mode == "partial"));
        ns += t.elapsed().as_nanos();
        assert_eq!(joined.len(), functions.len());
        for j in joined {
            assert_eq!(j.run_by.len(), sources.len());
            assert_eq!(j.coverage, if sources.is_empty() { 0. } else { 1. });
        }
    }
    println!(
        "{mode},{},{},{reps},{}",
        functions.len(),
        text.len(),
        ns / reps as u128
    );
}
fn main() {
    println!("mode,functions,bytes,reps,ns_per_join");
    for (n, reps) in [(1, 2000), (20, 200), (100, 50), (1000, 3), (5000, 1)] {
        sample("join", n, reps);
    }
    sample("multi", 1000, 2);
    sample("nested", 500, 3);
    sample("partial", 1000, 3);
    sample("empty", 5000, 1);
    sample("one-line", 5000, 1);
    if std::env::args().nth(1).as_deref() == Some("stress") {
        // Multiline cases beyond the normal 512 KiB file limit.
        sample("join", 10000, 1);
        sample("join", 40000, 1);
    }
}
