//! Spec 032 D9, review wave 1 B1: `number` prints what `JSON.stringify` prints, ties included.
//!
//! `data/numbers.txt` holds one finite double per line, its bits in hex and the text Node printed
//! for `JSON.stringify(x)`: zeros, the subnormal and normal limits, both sides of the `1e21` and
//! `1e-7` thresholds, every power of ten, powers of two, 1,500 integers plus a dyadic fraction
//! (their exact decimals are short and end in 5, so two shortest candidates can tie), and 2,000
//! random bit patterns. Written once by a seeded script outside the repository (seed 20261211)
//! with Node 26.13 on 2026-12-11; Node 22.19 printed the same bytes. No Node runs here.

use squeal_json::number;

const TABLE: &str = include_str!("data/numbers.txt");

fn rows() -> impl Iterator<Item = (f64, &'static str)> {
    TABLE.lines().map(|line| {
        let (bits, text) = line.split_once(' ').expect("`<bits> <text>`");
        let bits = u64::from_str_radix(bits, 16).expect("hex bits");
        (f64::from_bits(bits), text)
    })
}

#[test]
fn prints_what_node_printed_for_every_value_in_the_table() {
    let mut differ = Vec::new();
    let mut count = 0;
    for (x, expected) in rows() {
        count += 1;
        let actual = number(x);
        if actual != expected {
            differ.push(format!(
                "{:016x}: expected {expected} actual {actual}",
                x.to_bits()
            ));
        }
    }
    assert!(count >= 2_000, "{count} values");
    assert!(
        differ.is_empty(),
        "{} of {count} differ:\n{}",
        differ.len(),
        differ.join("\n")
    );
}

#[test]
// Each literal is its double's exact value, which lies halfway between two shortest candidates.
#[allow(clippy::excessive_precision)]
fn a_tie_between_two_shortest_candidates_takes_the_even_one() {
    // Node 26.13 and 22.19: JSON.stringify(1.00000762939453125), JSON.stringify(1797000653556.03125).
    assert_eq!(number(1.00000762939453125), "1.0000076293945312");
    assert_eq!(number(1797000653556.03125), "1797000653556.0312");
    assert_eq!(number(-1797000653556.03125), "-1797000653556.0312");
}
