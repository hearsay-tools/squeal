use squeal_json::{Value, parse};
use squeal_wire::tree::{tree_members, tree_pathspecs};

fn unhex(hex: &str) -> Vec<u8> {
    assert!(hex.is_ascii() && hex.len().is_multiple_of(2));
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn typescript_path_bounds_and_raw_membership() {
    let mut counts = [0; 2];
    for line in include_str!("../../../../test/contracts/path-bounds/path-bounds.jsonl")
        .lines()
        .skip(1)
    {
        let case = parse(line).unwrap();
        let kind = case["kind"].as_str().unwrap();
        if matches!(kind, "listing-pathspecs" | "pytest-argv") {
            continue;
        }
        let input = &case["input"];
        let output = &case["output"];
        let paths: Vec<_> = input["paths"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p.as_js_str().unwrap().clone())
            .collect();
        let specs = tree_pathspecs(&paths);
        let name = case["name"].as_str().unwrap();
        match kind {
            "tree-paths" => {
                counts[0] += 1;
                let got = specs.map_or(Value::Null, |v| {
                    Value::Array(v.into_iter().map(Value::from).collect())
                });
                assert_eq!(&got, output.get("pathspecs").unwrap(), "{name}");
            }
            "tree-members" => {
                counts[1] += 1;
                assert_eq!(
                    output["wholeTree"].as_bool().unwrap(),
                    specs.is_none(),
                    "{name}"
                );
                let names: Vec<_> = input["listedHex"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| unhex(v.as_str().unwrap()))
                    .collect();
                let members = tree_members(&paths, names.iter().map(Vec::as_slice));
                assert_eq!(
                    Value::Array(members.into_iter().map(Value::from).collect()),
                    output["members"],
                    "{name}"
                );
            }
            _ => panic!("unknown kind {kind}"),
        }
    }
    assert_eq!(counts, [5, 4]);
}
