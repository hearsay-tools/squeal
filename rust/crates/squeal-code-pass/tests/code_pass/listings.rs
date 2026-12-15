use squeal_code_pass::listings::*;
use squeal_json::{Value, parse};

fn strings(value: &Value) -> Vec<&str> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect()
}

#[test]
fn listing_pathspec_contract() {
    let contract = include_str!("../../../../../test/contracts/path-bounds/path-bounds.jsonl");
    let mut cases = Vec::new();
    for line in contract.lines() {
        let vector = parse(line).unwrap();
        if vector["kind"].as_str() != Some("listing-pathspecs") {
            continue;
        }
        let name = vector["name"].as_str().unwrap();
        let listings = strings(&vector["input"]["listings"]);
        let directories = listing_directories(&listings);
        let expected = &vector["output"];
        assert_eq!(directories, strings(&expected["directories"]), "{name}");
        assert_eq!(
            listing_pathspecs(&directories),
            strings(&expected["pathspecs"]),
            "{name}"
        );
        cases.push(name.to_owned());
    }
    assert_eq!(
        cases,
        [
            "few",
            "100 directories",
            "101 directories",
            "16 KiB exactly",
            "16 KiB and 1 byte"
        ]
    );
}

#[test]
fn raw_names_match_only_on_byte_boundaries() {
    use squeal_json::JsString;
    let bad = b"bad-\xff.txt".as_slice();
    let real = JsString::from("bad-�.txt");
    let bytes = byte_name(&real).unwrap();
    assert_ne!(bad, bytes);
    assert_eq!(decoded_name(bad), "bad-�.txt");
    assert_eq!(text_name(bad), None);
    assert_eq!(text_name(bytes), real.as_str());
    assert_eq!(byte_name(&JsString::from_utf16(vec![0xd800])), None);
    assert_eq!(text_name(b"\xed\xa0\x80"), None);
    assert!(byte_names(b"").is_empty());
    assert_eq!(byte_names(b"a\0\0b"), [b"a".as_slice(), b"", b"b"]);
    let output = "bad-�.txt\0bad-�.txt/a/b\0bad-�.txt2\0";
    let mut names = byte_names(output.as_bytes());
    names.extend(byte_names(b"bad-\xff.txt\0bad-\xff.txt/a/b\0"));
    assert_eq!(names_below(&names, &[bytes].into()), names[..2]);
    assert_eq!(names_below(&names, &[b".".as_slice()].into()), names);
}
