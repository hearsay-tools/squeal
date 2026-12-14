use squeal_hooks::{Generation, LifecycleReply, Reply};
use squeal_json::{Value, array, object};

const G: &str = "g0123456789abcdef0123456789abcdef";

#[test]
fn kept_is_a_lifecycle_disposition_not_an_answer_or_a_receipt() {
    let encoded = object! {"hook" => array![1, "kept", G]};
    let kept = LifecycleReply::Kept(Generation(G.into()));
    assert!(LifecycleReply::decode(&encoded).unwrap() == kept);
    assert_eq!(kept.encode().unwrap(), encoded);
    assert!(Reply::decode(&encoded).is_err());
    for payload in [
        array![1, "kept"],
        array![1, "kept", Value::Null],
        array![1, "kept", "r0123456789abcdef0123456789abcdef"],
        array![1, "kept", G, true],
        array![1, "opened", G, "kept"],
    ] {
        assert!(LifecycleReply::decode(&object! {"hook" => payload}).is_err());
    }
}
