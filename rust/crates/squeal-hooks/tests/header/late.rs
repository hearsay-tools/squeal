use squeal_hooks::header::*;
use squeal_json::{Value, object};
use squeal_text::decode::number;

pub fn bound(v: &Value) -> f64 {
    let files: Vec<_> = v["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| BoundFile {
            ms: number(&f["ms"], "ms").ok(),
            width: number(&f["width"], "width").unwrap(),
            part: f["part"].as_js_str().unwrap(),
        })
        .collect();
    let timing = Timings {
        tier_size: v["tierSize"].as_i64().unwrap() as usize,
        first_delays: &[5., 15.],
        completed: &[CompletedTier {
            started_at: 3.,
            ended_at: 10.,
            estimate_ms: 5.,
        }],
    };
    timing.bound_ms(&files)
}

pub fn notice(row: &Value, d: &Display) -> Value {
    let h = Header::decode(&row["header"], true).unwrap();
    let v = &row["own"];
    let input = &row["input"];
    let part = "".into();
    let at = 150000.;
    let created_at = Some(at - input["age"].as_i64().unwrap_or(90000) as f64);
    let owed: Vec<_> = v["owed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| OwedFile {
            path: o["file"]["path"].as_js_str().unwrap(),
            from: o["from"].as_i64().unwrap(),
            created_at,
            timing: BoundFile {
                ms: number(&input["duration"], "duration").ok(),
                width: 1.,
                part: &part,
            },
            overrunning: false,
        })
        .collect();
    let edits = Edits {
        since: 2,
        refined: v["refined"].as_bool().unwrap(),
        files: v["files"].as_i64().unwrap() as usize,
        unknown: v["unknown"].as_i64().unwrap() as usize,
        owed: &owed,
        revision_created_at: created_at,
        timing: Timings::default(),
    };
    let delivery = if input["failed"].as_bool() == Some(true) {
        Delivery::Failed
    } else {
        Delivery::Tool
    };
    let notes = h.late_notes(&input["slot"], delivery, &edits, at, d.command);
    let news = News {
        own: edits.count(true),
        late: notes.late,
        caught_up: notes.caught_up,
        saw_edit: input["saw"].as_bool().filter(|v| *v).map(|_| edits.files),
        ..Default::default()
    };
    let text = (notes.line.is_some() || news.saw_edit.is_some()).then(|| {
        h.context(
            d,
            news,
            false,
            &Changes::default(),
            Headline::default(),
            notes.line.as_ref(),
        )
        .unwrap()
    });
    object! {"mark"=>notes.mark.unwrap_or_else(||"keep".into()),"text"=>text}
}

#[test]
fn stale_views_and_unshown_off_boundary_counts_cannot_clear_a_notice() {
    let v = object! {"revision"=>4,"daemon"=>object!{"state"=>"alive","lastHeartbeatAt"=>1000}};
    let edits = Edits {
        since: 0,
        files: 1,
        unknown: 0,
        refined: true,
        owed: &[],
        revision_created_at: None,
        timing: Timings::default(),
    };
    let probe = |fresh, delivery| {
        Header::decode(&v, fresh).unwrap().late_notes(
            &3.into(),
            delivery,
            &edits,
            1000.,
            &"cmd".into(),
        )
    };
    for n in [
        probe(false, Delivery::Tool),
        probe(false, Delivery::Other { shown_all: true }),
        probe(true, Delivery::Other { shown_all: false }),
    ] {
        assert!(n.line.is_none() && n.mark.is_none());
    }
    let shown = probe(true, Delivery::Other { shown_all: true });
    assert!(shown.line.is_none());
    assert_eq!(shown.mark, Some(Value::Null));
}
