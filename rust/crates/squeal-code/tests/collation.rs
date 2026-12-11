//! Spec 032 D10: `Collation` orders the corpus in `test/contracts/cli/collation-<locale>.txt`
//! as Node's ICU `localeCompare` does. Each line is `<` or `=` and a JSON string: `<` when the
//! string sorts after the line above, `=` when it ties with it.

use std::cmp::Ordering;

use squeal_code::collate::Collation;

fn corpus(locale: &str) -> Vec<(char, String)> {
    let path = format!(
        "{}/../../../test/contracts/cli/collation-{locale}.txt",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).expect("the corpus file is readable");
    text.lines()
        .map(|line| {
            let (sign, json) = line.split_once(' ').expect("a sign and a string");
            let value = squeal_json::parse(json).expect("a JSON string");
            let squeal_json::Value::String(s) = value else {
                panic!("not a string: {line}")
            };
            (
                sign.chars().next().expect("a sign"),
                s.to_string_lossy().into_owned(),
            )
        })
        .collect()
}

fn check(locale: &str) {
    let lines = corpus(locale);
    assert!(lines.len() >= 1000, "{} strings", lines.len());
    let collation = Collation::new(locale);
    let mut wrong = Vec::new();
    for pair in lines.windows(2) {
        let [(_, a), (sign, b)] = pair else {
            unreachable!()
        };
        let expected = if *sign == '=' {
            Ordering::Equal
        } else {
            Ordering::Less
        };
        let got = collation.compare(a, b);
        if got != expected {
            wrong.push(format!("{a:?} vs {b:?}: Node {expected:?}, Rust {got:?}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {} pairs differ in {locale}:\n{}",
        wrong.len(),
        lines.len() - 1,
        wrong.join("\n")
    );

    let mut reversed: Vec<&str> = lines.iter().rev().map(|(_, s)| s.as_str()).collect();
    reversed.sort_by(|a, b| collation.compare(a, b));
    for (got, (_, want)) in reversed.iter().zip(&lines) {
        assert_eq!(collation.compare(got, want), Ordering::Equal);
    }
}

#[test]
fn orders_the_corpus_as_node_in_the_default_locale() {
    check("en-US");
}

#[test]
fn orders_the_corpus_as_node_in_a_tailored_locale() {
    check("pl-PL");
}
