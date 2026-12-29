//! 032-1135: inputs that select nothing are a hint, not a result.
use super::Repo;

#[test]
fn unmatched_inputs_follow_the_listing_and_each_rules_order() {
    let r = Repo::new();
    std::fs::create_dir(r.root.join("elsewhere")).unwrap();
    r.put(
        "squeal.config.json",
        r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]},
           {"name":"other","cwd":"elsewhere","include":["*.test.mjs"]}],
           "inputs":{"x.test.mjs":["*.txt","!skip.txt","!*.mjs","missing.dat"],
           "y.test.mjs":["missing.dat"],"elsewhere/**":["*.txt"]}}"#,
    );
    r.put("present.txt", "");
    let notes = || {
        r.cli(&["run", "--all", "--wait", "20000"], 0);
        r.cli(&["status", "--notes"], 0)
    };
    for _ in 0..2 {
        let text = notes();
        for why in [
            r#"inputs key "y.test.mjs" matches no test file"#,
            r#"inputs glob "missing.dat" matches no file"#,
            r#"inputs glob "!skip.txt" removes no file the globs before it select"#,
            r#"inputs glob "!*.mjs" removes no file the globs before it select"#,
        ] {
            assert_eq!(text.matches(why).count(), 1, "{text}");
        }
        assert!(!text.contains("elsewhere/**"), "{text}");
        assert!(!text.contains(r#"inputs glob "*.txt""#), "{text}");
        r.cli(&["stop"], 0);
    }
    r.put("missing.dat", "");
    r.put("skip.txt", "");
    r.put("y.test.mjs", "import t from 'node:test'; t('y',()=>{});");
    let text = notes();
    for pattern in ["missing.dat", "skip.txt", "inputs key"] {
        assert!(!text.contains(pattern), "{text}");
    }
    assert!(text.contains("!*.mjs"), "{text}");
    r.put(
        "squeal.config.json",
        r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"inputs":["testdata/**"]}"#,
    );
    let text = notes();
    assert!(text.contains("testdata/**"), "{text}");
    assert!(!text.contains("!*.mjs"), "{text}");
}
