//! 032-1034. Runs of pytest give no coverage records, so what they say changes
//! no score, and the scores of all files are not judged again after them.
use super::*;

#[test]
fn a_result_of_pytest_has_no_score_judged_again() {
    let test = "import os, time
def test_works():
    while not os.path.exists('../go'): time.sleep(.01)
";
    let two = Two::new(Pytest, test);
    let root = &two.repo.root;
    let config = root.join("squeal.config.json");
    let text = fs::read_to_string(&config).unwrap();
    let on = r#""coverage":{"enabled":true},"complexity":{"enabled":true}"#;
    let text = text.replace(r#""coverage":{"enabled":false}"#, on);
    assert!(text.contains(on));
    fs::write(&config, text).unwrap();
    let h = two.start(root);
    // It has judged once, while the test runs.
    wait(|| {
        h.last().is_ok_and(|o| {
            let p = o.analysis[0];
            o.running && p.revision == Some(0) && !p.pending
        })
    });
    let before = h.last().unwrap().coverage.passes;
    fs::write(root.with_file_name("go"), "").unwrap();
    current(&h, None);
    wait(|| {
        let o = h.last().unwrap();
        !o.running && !o.analysis[0].pending
    });
    assert_eq!(h.last().unwrap().coverage.passes, before);
    end_all([h]);
}
