use super::*;

#[test]
fn first_stop_fits_the_open_manual_action_and_both_sides_before_failures() {
    let d = Display {
        command: &"sq".into(),
        zone: &UTC,
    };
    let code = J::from(format!("Complexity: {}", "x".repeat(40)));
    let lint = J::from("Lint: one finding; `sq lint`");
    let worktree = "w".into();
    let known = failures(1);
    for n in [4595, 5000] {
        let name = "w".repeat(n);
        // Match 169's 9,978-unit disclosure before adding the 53-unit Code line.
        let note = format!("Optimizer off: {}", "x".repeat(239));
        let raw = object! {
            "optimizerOff"=>note,
            "revision"=>7, "groupTiers"=>array![group("suite",1), group(&name,0)],
            "testFileCounts"=>object!{"current"=>1,"pending"=>0,"unknown"=>1,"stale"=>0}
        };
        let fresh = Header::decode(&raw, true).unwrap();
        let recorded = RecordedHeader::decode(&raw).unwrap();
        if n == 4595 {
            let bare = report(&recorded, &known, &worktree)
                .render_complete(&d, MESSAGE_CAP)
                .unwrap();
            assert_eq!(bare.len_utf16(), 9978);
            assert!(
                bare.as_str()
                    .unwrap()
                    .contains("Not shown: 1 more known failure")
            );
            assert_eq!(code.len_utf16() + 1, 53);
        }
        let warning = J::from(format!("Not applied: {}", "a".repeat(160)));
        let live = Registration {
            header: &fresh,
            known: &known,
            worktree: &worktree,
            now: 90000.,
            code: Some(&code),
            lint: Some(&lint),
            ignored_config: &[warning],
        };
        let saved = RecordedRegistration {
            code: Some(&code),
            lint: Some(&lint),
            ..report(&recorded, &known, &worktree)
        };
        for max in [8000, MESSAGE_CAP] {
            for (recorded, text) in [
                (true, saved.render_complete(&d, max)),
                (false, live.render_complete(&d, max)),
            ] {
                let text = text.unwrap();
                assert!(text.len_utf16() <= max);
                let s = text.as_str().unwrap();
                assert_eq!(s.contains("workspace not confirmed"), recorded);
                assert_eq!(s.contains("matched recorded inputs"), recorded);
                assert!(!s.contains("suite"));
                let mut rest = s;
                for part in [
                    "Known failures: 1 (1 test); 1 of 2 test files",
                    "`sq status` counts the rest",
                    "1 not run at revision 7",
                    &format!("`sq run {name} --wait 60000`"),
                    code.as_str().unwrap(),
                    lint.as_str().unwrap(),
                    "FAIL  x.ts > case0",
                    "Full output: sq why 'x.ts > case0'",
                ] {
                    rest = rest
                        .split_once(part)
                        .unwrap_or_else(|| panic!("missing or out of order: {part}"))
                        .1;
                }
            }
        }
    }
}
