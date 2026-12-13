use super::*;
use crate::service::{HistoryAccess, HistoryRequest};

#[test]
fn peer_edit_without_regressions_resumes() {
    let f = Fixture::new();
    let g = open(&f.service, &f.settings);
    let hook = before(&f.settings, Harness::ClaudeCode, "Write", None);
    let value = HistoryAccess(&f.service)
        .admit(
            &f.settings,
            &hook,
            HistoryRequest::Prepare(None),
            end(),
            |h| Ok(hooks::drive(h.call()?, &hook)?.encode()?),
        )
        .unwrap();
    assert!(
        matches!(Reply::decode(&value).unwrap(), Reply::Answer { generation: Some(seen), report: None, answer: Answer::Silent } if seen == g)
    );
    assert_eq!(state(&f.service, &f.settings), (false, None));
}
