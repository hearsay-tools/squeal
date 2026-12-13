use squeal_hooks::header::*;
use squeal_json::{JsString as J, object};
use squeal_text::zone::UTC;

fn report<'a>(
    header: &'a RecordedHeader,
    known: &'a [Failure],
    worktree: &'a J,
) -> RecordedRegistration<'a> {
    RecordedRegistration {
        header,
        known,
        worktree,
        now: 90000.,
        code: None,
        lint: None,
        ignored_config: &[],
    }
}

#[test]
fn a_match_at_registration_is_not_a_workspace_claim() {
    let raw = object! {"revision"=>9,"testFileCounts"=>object!{"current"=>1,"pending"=>0,"stale"=>0,"unknown"=>0}};
    assert!(Header::decode(&raw, false).is_err());
    let h = RecordedHeader::decode(&raw).unwrap();
    let d = Display {
        command: &"squeal".into(),
        zone: &UTC,
    };
    let text = report(&h, &[], &"w".into())
        .render_complete(&d, 4000)
        .unwrap();
    assert_eq!(
        text,
        J::from(
            "SQUEAL · registered at revision 9\nRecorded at revision 9; workspace not confirmed.\nKnown failures: 0; 1 of 1 test file matched recorded inputs."
        )
    );
}
