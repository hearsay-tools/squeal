use super::{bed::*, listed::stored};
use crate::assembly::{
    host::facts::{At, Place},
    *,
};
use squeal_policy::Kind;

/// 032-1130: a result arrived while this run held its claim. The claim
/// then went back on the queue, with no second peer lookup at the same key.
#[test]
fn relisting_a_queued_hit_pays_only_background_debt() {
    use squeal_scheduler::{End, Grant, Step};
    let _turn = Turn::take();
    for (runner, place, settings, request, owed) in [
        (Kind::Pytest, Place::PytestHere, "", false, true),
        (
            Kind::Vitest,
            Place::JsHere,
            r#""checks":[{"name":"suite","runner":"vitest","at":"manual"}],"#,
            false,
            true,
        ),
        (
            Kind::Vitest,
            Place::JsHere,
            r#""checks":[{"name":"suite","runner":"vitest","at":"pause"}],"#,
            false,
            true,
        ),
        (Kind::NodeTest, Place::JsHere, "", true, true),
        (Kind::NodeTest, Place::JsHere, "", false, false),
    ] {
        let at = At {
            runner: Some(runner),
            place,
        };
        let mut bed = Bed::new(at, settings);
        let file = TestFileRef::new("p", "a.test.js");
        bed.e.owe([file.clone()]);
        bed.publish();
        let e = &mut bed.e;
        let (id, listed) = e.inventory.files(&e.ledger).next().unwrap();
        assert_eq!(listed, file);
        let work = e.work(&e.inventory, id, &file);
        let key = work.key.as_str();
        assert!(e.owes(&file, Some(key)));
        let flight = if runner == Kind::NodeTest {
            let Step::Start(tier) = e.scheduler.step(e.now, |ask| Some(Grant::local(ask.want)))
            else {
                panic!("expected a start")
            };
            Some(tier)
        } else {
            None
        };
        let (_, mut hit) = stored(&(file.clone(), key.to_owned()));
        hit.run.run_id = "import:ci".into();
        hit.run.worktree = "import:ci".into();
        e.outcomes.take_over(&e.ledger, &file, hit).unwrap();
        if let Some(tier) = flight {
            assert!(e.owes(&file, Some(key)), "never clear a running claim");
            assert!(e.scheduler.finish(tier.id, End::NotStarted, []));
        }
        if request {
            assert!(e.scheduler.request(id, key));
        }
        assert_eq!(
            e.owes(&file, Some(key)),
            owed,
            "{at:?} {settings} {request}"
        );
        bed.end();
    }
}
