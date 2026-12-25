//! 032-665: the record of a start keeps its first failures and counts the rest.
use super::*;
use squeal_text::detail::checks::Validity;

fn at(i: usize) -> (&'static str, usize, &'static str, Validity) {
    let (kind, k) = [("test", 0), ("test", 0), ("file", 1), ("setup", 2)][i % 4];
    let (word, validity) = [
        ("current", Validity::Current),
        ("pending", Validity::Pending),
        ("stale", Validity::Stale),
        ("unknown", Validity::Unknown),
        ("current", Validity::Current),
    ][i % 5];
    (kind, k, word, validity)
}

fn failure(i: usize) -> Failure {
    let (kind, _, validity, _) = at(i);
    let check = object! {
        "kind"=>kind, "project"=>"", "testPath"=>format!("x{i}.ts"), "fullName"=>"case", "name"=>"s"
    };
    let raw = object! {
        "check"=>check, "validity"=>validity, "observedAt"=>7,
        "summary"=>"why", "location"=>Value::Null, "recordedUnknown"=>true
    };
    Failure::decode(&raw, "failure").unwrap()
}

#[test]
fn a_start_says_the_same_whether_it_knows_or_counts_what_it_cannot_name() {
    let raw = object! {"revision"=>9,"testFileCounts"=>object!{"current"=>900,"pending"=>1,"stale"=>0,"unknown"=>0}};
    let d = Display {
        command: &"sq".into(),
        zone: &UTC,
    };
    let known: Vec<_> = (0..1000).map(failure).collect();
    let more = More::count((200..1000).map(|i| (at(i).1, at(i).3)));
    assert_eq!(More::decode(&more.to_value(), "more").unwrap(), more);
    let (h, w) = (RecordedHeader::decode(&raw).unwrap(), J::from("w"));
    let all = report(&h, &known, &w);
    let kept = RecordedRegistration {
        more,
        ..report(&h, &known[..200], &w)
    };
    for max in [MESSAGE_CAP, 1000, 500] {
        let text = all.render_complete(&d, max).unwrap();
        assert_eq!(kept.render_complete(&d, max).unwrap(), text, "{max}");
    }
    let first = kept.render_first_stop(&d, MESSAGE_CAP).unwrap();
    assert_eq!(first, all.render_first_stop(&d, MESSAGE_CAP).unwrap());
    assert_eq!(kept.status(&d).unwrap(), all.status(&d).unwrap());
}

/// All that is kept has room, and still the text says that there are more.
#[test]
fn failures_that_are_only_counted_are_always_disclosed() {
    let raw = object! {"revision"=>9,"testFileCounts"=>object!{"current"=>900,"pending"=>0,"stale"=>0,"unknown"=>0}};
    let d = Display {
        command: &"sq".into(),
        zone: &UTC,
    };
    let (h, w) = (RecordedHeader::decode(&raw).unwrap(), J::from("w"));
    let known = [failure(0)];
    for n in [0, 1] {
        let r = RecordedRegistration {
            more: More::count(vec![(0, Validity::Current); 40_000]),
            ..report(&h, &known[..n], &w)
        };
        let text = r.render_complete(&d, MESSAGE_CAP).unwrap();
        let text = text.as_str().unwrap();
        let total = 40_000 + n;
        assert!(
            text.contains(&format!("Known failures: {total} ({total} tests)")),
            "{text}"
        );
        assert!(
            text.contains("Not shown: 40000 more known failures (40000 tests)."),
            "{text}"
        );
        assert_eq!(text.contains("FAIL  "), n == 1);
    }
}
