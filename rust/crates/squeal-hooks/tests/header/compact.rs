use super::*;

const CODE: &str = "Complexity: 0 functions over 20; sq code lists them.";

fn fixture(name: &str) -> Value {
    object! {
        "revision"=>7,"groupTiers"=>array![group("suite",1),group(name,0)],
        "testFileCounts"=>object!{"current"=>1,"pending"=>0,"stale"=>0,"unknown"=>1}
    }
}

#[test]
fn first_answer_after_full_suite_policy_and_code() {
    let d = Display {
        command: &"sq".into(),
        zone: &UTC,
    };
    let known = failures(1);
    let worktree = "w".into();
    let code = J::from(CODE);
    assert_eq!(code.len_utf16() + 1, 53);
    for (side, shift) in [(None, 0), (Some(&code), 53)] {
        for n in [7328, 7329, 7484] {
            let name = "w".repeat(n - shift);
            let raw = fixture(&name);
            let policy = full_suite_reason(&Header::decode(&raw, true).unwrap(), d.command);
            assert_eq!(policy.len_utf16() + 2, 156);
            let h = RecordedHeader::decode(&raw).unwrap();
            let r = RecordedRegistration {
                code: side,
                ..report(&h, &known, &worktree)
            };
            let ordinary = r.render_complete(&d, 8000).unwrap();
            assert_eq!(ordinary.len_utf16(), n + 516);
            let text = r
                .render_complete(&d, 8000 - policy.len_utf16() - 2)
                .unwrap();
            if n == 7328 {
                assert_eq!(text, ordinary);
            }
            let joined = format!("{}\n\n{}", policy.as_str().unwrap(), text.as_str().unwrap());
            assert!(joined.encode_utf16().count() <= 8000);
            assert!(joined.contains("`sq run --all`"));
            assert_eq!(joined.contains(CODE), side.is_some());
            assert!(joined.contains(&format!("`sq run {name} --wait 60000`")));
            assert!(joined.contains("`sq status`"));
            assert!(joined.ends_with("Full output: sq why 'x.ts > case0'"));
        }
    }
}
