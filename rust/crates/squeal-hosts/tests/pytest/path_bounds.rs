use squeal_hosts::pytest::batches::split;
use squeal_json::{Value, parse, to_string};

#[test]
fn every_pytest_argv_vector() {
    let mut count = 0;
    for line in include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/contracts/path-bounds/path-bounds.jsonl"
    ))
    .lines()
    {
        let vector = parse(line).unwrap();
        if vector["kind"] != "pytest-argv" {
            continue;
        }
        count += 1;
        let input = &vector["input"];
        let paths = |key: &str| {
            input[key]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| p.as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        let alone = input
            .get("alone")
            .map(|_| paths("alone"))
            .unwrap_or_default();
        let batches = split(
            input["root"].as_str().unwrap().as_ref(),
            input["cwd"].as_str().unwrap().as_ref(),
            &paths("files"),
            input["batchSize"].as_i64().unwrap() as usize,
            |p| alone.iter().any(|a| a == p),
        );
        let actual: Vec<Vec<_>> = batches
            .into_iter()
            .map(|batch| batch.into_iter().map(|f| f.arg).collect())
            .collect();
        assert_eq!(
            to_string(&Value::from(actual)),
            to_string(&vector["output"]["batches"]),
            "{:?}",
            vector["name"]
        );
    }
    assert!(count >= 6);
    eprintln!("{count} pytest-argv vectors verified");
}
