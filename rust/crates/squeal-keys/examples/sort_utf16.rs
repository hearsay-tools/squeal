//! Release microbenchmark of the public sorting paths, including allocation/drop.
//! Usage: cargo run --release -p squeal-keys --example sort_utf16 -- CASE SIZE ITERS

use squeal_keys::js::{sort_utf16, sorted_unique};
use std::{hint::black_box, time::Instant};

fn paths(case: &str, size: usize) -> Vec<String> {
    let mut values: Vec<_> = (0..size)
        .map(|i| {
            let id = if case == "duplicates" { i % 100 } else { i };
            let suffix = match case {
                "unicode" => ["é", "中", "\u{10000}", "😀", "\u{E000}", "\u{FFFF}"][i % 6],
                "late-unicode" if i + 1 == size => "😀",
                _ => "",
            };
            let prefix = if case == "long" {
                "src/very/long/shared/component/path/".repeat(16)
            } else {
                "src/shared/component/".to_owned()
            };
            format!("{prefix}{id:08}{suffix}/test.ts")
        })
        .collect();
    // Fixed seed and permutation, identical across releases and machines.
    if case == "reverse" {
        values.reverse();
    } else if case != "sorted" {
        let mut state = 0x1234_5678_u64;
        for i in (1..size).rev() {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            values.swap(i, (state % (i as u64 + 1)) as usize);
        }
    }
    values
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let case = &args[1];
    let size: usize = args[2].parse().expect("size");
    let iterations: u32 = args[3].parse().expect("iterations");
    let values = paths(case, size);
    // Verify every timed shape against the original UTF-16 definition.
    let mut expected = values.clone();
    expected.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    let mut actual = values.clone();
    sort_utf16(&mut actual);
    assert_eq!(actual, expected);
    expected.dedup();
    assert_eq!(sorted_unique(&values), expected);

    for mode in ["sort", "unique"] {
        let start = Instant::now();
        for _ in 0..iterations {
            if mode == "sort" {
                let mut out = black_box(&values).clone();
                sort_utf16(black_box(&mut out));
                black_box(out);
            } else {
                black_box(sorted_unique(black_box(&values)));
            }
        }
        println!(
            "{case}\t{size}\t{mode}\t{:.3}",
            start.elapsed().as_secs_f64() * 1e9 / f64::from(iterations)
        );
    }
}
