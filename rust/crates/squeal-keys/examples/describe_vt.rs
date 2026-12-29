//! Public failure-description microbenchmark. From rust/, copy this file into
//! the same location on the baseline, then in both trees run:
//! cargo build --locked --release -p squeal-keys --example describe_vt
//! Alternate target/release/examples/describe_vt from the two builds on one CPU.

use squeal_keys::failure::{CheckError, describe_failure};
use squeal_keys::volatile::{TempRoots, VtPattern};
use std::hint::black_box;
use std::time::Instant;

fn main() {
    let roots = TempRoots::new(&["/tmp"]);
    let plain = "expected 1 to equal 2\n    at test/file.ts:1:2\n";
    let color = "\x1b[31mexpected 1 to equal 2\x1b[0m\n";
    let link = "\x1b]8;;https://example.org\x1b\\link\x1b]8;;\x1b\\\n";
    let open = "\x1b]0;title";
    let mut cases = vec![
        ("plain", plain.to_owned(), 2000),
        ("color", color.to_owned(), 2000),
        ("link", link.to_owned(), 2000),
        ("open-tiny", open.to_owned(), 2000),
        ("diff", plain.to_owned(), 1),
        ("plain-stack", plain.repeat(65536 / plain.len()), 100),
        ("color-stack", color.repeat(65536 / color.len()), 50),
        ("links", link.repeat(65536 / link.len()), 50),
        (
            "closed",
            format!("{}\x07ok", open.repeat(65536 / open.len())),
            50,
        ),
        (
            "mixed",
            format!("{link}{}", open.repeat(16384 / open.len())),
            1,
        ),
    ];
    for size in [4096, 16384, 65536, 131072] {
        cases.push(("open", open.repeat(size / open.len()), 1));
    }
    println!("case bytes iterations ns/call fingerprint_units summary_units");
    for (name, message, iterations) in cases {
        let diff = (name == "diff").then(|| format!("- a\n+ {}", open.repeat(16384 / open.len())));
        let bytes = message.len() + diff.as_ref().map_or(0, String::len);
        let errors = [CheckError {
            name: "AssertionError".into(),
            message: message.into(),
            location: None,
            diff: diff.map(Into::into),
            code: None,
            causes: vec![],
            phase: None,
            recorder: None,
        }];
        let describe = || describe_failure(&roots, VtPattern::Node24_21, black_box(&errors), None);
        if iterations > 1 {
            black_box(describe()); // Warm the regex caches.
        }
        let start = Instant::now();
        let sample = describe();
        for _ in 1..iterations {
            black_box(describe());
        }
        let ns = start.elapsed().as_nanos() / iterations as u128;
        println!(
            "{name} {bytes} {iterations} {ns} {} {}",
            sample.fingerprint.len_utf16(),
            sample.summary.len_utf16()
        );
    }
}
