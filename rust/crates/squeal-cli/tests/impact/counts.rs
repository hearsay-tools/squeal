use super::{run, seeded};
use squeal_json::{parse, to_string};

#[test]
fn first_line_counts_require_the_exact_js_path() {
    for (mode, path, unknown, loaded) in [
        ("surrogate-count", r#""a\ud800.js""#, "1.125", "0"),
        ("surrogate-no-count", r#""a\ud800.js""#, "1.125", "0"),
        ("replacement-count", "\"a�.js\"", "0", "1.125"),
    ] {
        let dir = seeded(mode);
        let out = run(dir.path(), &["impact", "--json"], 0);
        assert!(out.stderr.is_empty());
        let answer = parse(std::str::from_utf8(&out.stdout).unwrap()).unwrap();
        assert_eq!(answer["v"], 3);
        let file = answer["files"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| to_string(&f["path"]) == path)
            .unwrap();
        assert_eq!(to_string(&file["coverage"]["unknown"]), unknown, "{mode}");
        assert_eq!(to_string(&file["coverage"]["loadedOnly"]), loaded, "{mode}");
    }
}
