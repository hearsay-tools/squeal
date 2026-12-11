mod common;

#[test]
fn sections_golden() {
    let cases = common::golden("sections", &[]);
    for case in &cases {
        let _ = common::stores(case);
    }
}
