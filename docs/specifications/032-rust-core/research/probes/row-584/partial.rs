// Appended inside the existing boundary/first_part.rs test module.
#[test]
#[ignore = "row 584 red fixture; paired Node executables required"]
fn row584_partial_fix_waits_for_unrelated_listing() {
    let mut r = Repo::new();
    r.run("x", FAIL);
    r.told("x.test.mjs", "PASS -> FAIL");
    r.restarted(PASS);
    r.end_run();
    wait_for(|| r.ended("x", PASS));
    let mut offered = 0;
    let mut silent = 0;
    let mut refused = 0;
    for _ in 0..5 {
        let began = Instant::now();
        match r.try_hook() {
            Ok(Reply::Answer {
                report: Some(report),
                answer: Answer::Context(text),
                ..
            }) => {
                if text.as_str().unwrap().contains("FAIL -> PASS") {
                    offered += 1;
                }
                vote(&r.f, &r.id, &tool(), report, false);
            }
            Ok(_) => silent += 1,
            Err(_) => refused += 1,
        }
        eprintln!(
            "ROW584 PARTIAL offered={offered} silent={silent} refused={refused} ms={}",
            began.elapsed().as_millis()
        );
    }
    assert_eq!(r.keys(), 1);
    r.list();
    r.told("x.test.mjs", "FAIL -> PASS");
    r.silent();
    eprintln!("ROW584 PARTIAL delivered_after_release=true");
    assert_eq!(
        offered, 5,
        "an unrelated incomplete listing withheld the edited file's saved fix: silent={silent}, refused={refused}"
    );
}
